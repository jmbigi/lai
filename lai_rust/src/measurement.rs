//! Medición real de tiempo/tokens/energía por modelo/clase.
//! REQ-012

use crate::llm::{LlmClient, Message};
use crate::routing::{ModelProfile, ModelRegistry, RoutingPolicy, TaskClass};
use crate::telemetry::{end_task_span, record_llm_call, task_span};
use crate::tools::ModelCost;
use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};
use uuid::Uuid;

/// Configuración de medición.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MeasurementConfig {
    pub n_runs: u32,
    pub timeout_secs: u64,
    pub warmup_runs: u32,
}

impl Default for MeasurementConfig {
    fn default() -> Self {
        Self {
            n_runs: 30,
            timeout_secs: 300,
            warmup_runs: 3,
        }
    }
}

/// Resultado de medición para un modelo/clase.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MeasurementResult {
    pub model_id: String,
    pub task_class: TaskClass,
    pub prompt_tokens_avg: u32,
    pub prompt_tokens_std: u32,
    pub completion_tokens_avg: u32,
    pub completion_tokens_std: u32,
    pub latency_ms_avg: u64,
    pub latency_ms_std: u64,
    pub energy_wh_estimate: Option<f64>,
    pub success_rate: f32,
    pub sample_size: u32,
    pub timestamp: String,
}

/// Motor de medición.
/// REQ-012
pub struct MeasurementEngine {
    pub registry: ModelRegistry,
    pub results_path: PathBuf,
    pub config: MeasurementConfig,
}

impl MeasurementEngine {
    pub fn new(registry: ModelRegistry, results_path: PathBuf) -> Self {
        Self {
            registry,
            results_path,
            config: MeasurementConfig::default(),
        }
    }

    pub fn with_config(mut self, config: MeasurementConfig) -> Self {
        self.config = config;
        self
    }

    /// Ejecuta medición para un modelo y clase de tarea.
    pub async fn measure(
        &self,
        model_id: &str,
        task_class: TaskClass,
        n_runs: u32,
    ) -> Result<MeasurementResult, String> {
        let profile = self
            .registry
            .profiles()
            .iter()
            .find(|p| p.id == model_id)
            .ok_or_else(|| format!("Modelo no encontrado: {}", model_id))?;

        let task_id = format!("measure-{}-{}", model_id, Uuid::new_v4());
        let _span = task_span(
            &task_id,
            "measurement",
            &format!("{}:{:?}", model_id, task_class),
        );

        let llm_client = LlmClient::new(profile.endpoint.clone(), profile.model.clone())
            .with_allow_remote(false);

        // Warmup runs
        for _ in 0..self.config.warmup_runs {
            let _ = self.run_single_measurement(&llm_client, task_class).await;
        }

        // Medición real
        let mut prompt_tokens = Vec::new();
        let mut completion_tokens = Vec::new();
        let mut latencies = Vec::new();
        let mut successes = 0;

        for _ in 0..n_runs {
            match self.run_single_measurement(&llm_client, task_class).await {
                Ok((p_tokens, c_tokens, latency_ms)) => {
                    prompt_tokens.push(p_tokens);
                    completion_tokens.push(c_tokens);
                    latencies.push(latency_ms);
                    successes += 1;
                }
                Err(_) => {
                    // Fallo contado en success_rate
                }
            }
        }

        let sample_size = prompt_tokens.len() as u32;
        if sample_size == 0 {
            return Err("Todas las mediciones fallaron".to_string());
        }

        let prompt_tokens_avg =
            (prompt_tokens.iter().sum::<u32>() as f64 / sample_size as f64).round() as u32;
        let completion_tokens_avg =
            (completion_tokens.iter().sum::<u32>() as f64 / sample_size as f64).round() as u32;
        let latency_ms_avg =
            (latencies.iter().sum::<u64>() as f64 / sample_size as f64).round() as u64;

        let prompt_tokens_std = if sample_size > 1 {
            let mean = prompt_tokens_avg as f64;
            let variance = prompt_tokens
                .iter()
                .map(|&x| (x as f64 - mean).powi(2))
                .sum::<f64>()
                / (sample_size - 1) as f64;
            variance.sqrt().round() as u32
        } else {
            0
        };

        let completion_tokens_std = if sample_size > 1 {
            let mean = completion_tokens_avg as f64;
            let variance = completion_tokens
                .iter()
                .map(|&x| (x as f64 - mean).powi(2))
                .sum::<f64>()
                / (sample_size - 1) as f64;
            variance.sqrt().round() as u32
        } else {
            0
        };

        let latency_ms_std = if sample_size > 1 {
            let mean = latency_ms_avg as f64;
            let variance = latencies
                .iter()
                .map(|&x| (x as f64 - mean).powi(2))
                .sum::<f64>()
                / (sample_size - 1) as f64;
            variance.sqrt().round() as u64
        } else {
            0
        };

        let success_rate = successes as f32 / n_runs as f32;

        // Estimación de energía
        let energy_wh_estimate = if let Some(coeff) = profile.energy_wh_per_1k_tokens {
            let total_tokens = prompt_tokens_avg + completion_tokens_avg;
            Some((total_tokens as f64 / 1000.0) * coeff)
        } else {
            None
        };

        let result = MeasurementResult {
            model_id: model_id.to_string(),
            task_class,
            prompt_tokens_avg,
            prompt_tokens_std,
            completion_tokens_avg,
            completion_tokens_std,
            latency_ms_avg,
            latency_ms_std,
            energy_wh_estimate,
            success_rate,
            sample_size,
            timestamp: chrono::Utc::now().to_rfc3339(),
        };

        // Guardar resultado
        self.save_result(&result)?;

        Ok(result)
    }

    async fn run_single_measurement(
        &self,
        llm_client: &LlmClient,
        task_class: TaskClass,
    ) -> Result<(u32, u32, u64), String> {
        let prompt = self.build_measurement_prompt(task_class);
        let start = Instant::now();

        let outcome = tokio::time::timeout(
            Duration::from_secs(self.config.timeout_secs),
            llm_client.chat_with_native_tools(
                vec![Message {
                    role: "user".to_string(),
                    content: prompt,
                    tool_calls: None,
                    tool_call_id: None,
                    name: None,
                }],
                None,
                None,
            ),
        )
        .await
        .map_err(|_| "Timeout".to_string())?
        .map_err(|e| format!("LLM error: {}", e))?;

        let latency_ms = start.elapsed().as_millis() as u64;
        let prompt_tokens = outcome
            .usage
            .get("prompt_tokens")
            .and_then(|v| v.as_u64())
            .unwrap_or(0) as u32;
        let completion_tokens = outcome
            .usage
            .get("completion_tokens")
            .and_then(|v| v.as_u64())
            .unwrap_or(0) as u32;

        Ok((prompt_tokens, completion_tokens, latency_ms))
    }

    fn build_measurement_prompt(&self, task_class: TaskClass) -> String {
        match task_class {
            TaskClass::CodeEdit => {
                "Escribe una función Rust que calcule el factorial de un número usando recursión."
                    .to_string()
            }
            TaskClass::CodeReview => {
                "Revisa este código Rust y sugiere mejoras: fn add(a: i32, b: i32) -> i32 { a + b }"
                    .to_string()
            }
            TaskClass::Verification => {
                "Escribe un test unitario para una función que suma dos números.".to_string()
            }
            TaskClass::Extraction => {
                "Extrae los nombres de todas las funciones definidas en este archivo Rust."
                    .to_string()
            }
            TaskClass::Summarization => "Resume en 3 frases qué hace un factorial.".to_string(),
            TaskClass::Planning => {
                "Planifica los pasos para implementar una API REST simple en Rust.".to_string()
            }
            TaskClass::Decomposition => {
                "Descompone la tarea 'implementar autenticación JWT' en subtareas.".to_string()
            }
            _ => "Responde 'OK' si entiendes la tarea.".to_string(),
        }
    }

    fn save_result(&self, result: &MeasurementResult) -> Result<(), String> {
        let dir = self.results_path.join("measurements");
        fs::create_dir_all(&dir).map_err(|e| format!("Error creando directorio: {}", e))?;

        let file = dir.join(format!(
            "{}_{}_{}.json",
            result.model_id.replace('/', "_"),
            format!("{:?}", result.task_class).to_lowercase(),
            chrono::Utc::now().format("%Y%m%d_%H%M%S")
        ));

        let json = serde_json::to_string_pretty(result).map_err(|e| e.to_string())?;
        fs::write(&file, json).map_err(|e| format!("Error guardando: {}", e))?;

        Ok(())
    }

    /// Ejecuta suite completa de benchmarks.
    pub async fn run_benchmark_suite(
        &self,
        model_ids: Vec<String>,
        task_classes: Vec<TaskClass>,
        n_runs: u32,
    ) -> Result<Vec<MeasurementResult>, String> {
        let mut results = Vec::new();
        for model_id in model_ids {
            for task_class in &task_classes {
                match self.measure(&model_id, task_class.clone(), n_runs).await {
                    Ok(result) => results.push(result),
                    Err(e) => eprintln!("Medición falló para {} {:?}: {}", model_id, task_class, e),
                }
            }
        }
        Ok(results)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::routing::{ModelProfile, TaskClass};

    #[test]
    fn measurement_config_defaults() {
        let config = MeasurementConfig::default();
        assert_eq!(config.n_runs, 30);
        assert_eq!(config.timeout_secs, 300);
        assert_eq!(config.warmup_runs, 3);
    }

    #[test]
    fn measurement_result_serialization() {
        let result = MeasurementResult {
            model_id: "test-model".to_string(),
            task_class: TaskClass::CodeEdit,
            prompt_tokens_avg: 100,
            prompt_tokens_std: 10,
            completion_tokens_avg: 50,
            completion_tokens_std: 5,
            latency_ms_avg: 1000,
            latency_ms_std: 100,
            energy_wh_estimate: Some(0.5),
            success_rate: 0.95,
            sample_size: 30,
            timestamp: chrono::Utc::now().to_rfc3339(),
        };
        let json = serde_json::to_string(&result).unwrap();
        assert!(json.contains("test-model"));
        assert!(json.contains("code_edit"));
    }

    #[test]
    fn measurement_config_custom() {
        let config = MeasurementConfig {
            n_runs: 10,
            timeout_secs: 60,
            warmup_runs: 1,
        };
        assert_eq!(config.n_runs, 10);
        assert_eq!(config.timeout_secs, 60);
    }
}
