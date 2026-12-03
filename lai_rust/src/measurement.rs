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
use std::io::Write;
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

/// Registro de medición para registry append-only (Regla 13).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MeasurementRecord {
    pub run_id: String,
    pub timestamp: String,
    pub model: String,
    pub task_class: TaskClass,
    pub prompt_tokens: u32,
    pub completion_tokens: u32,
    pub time_ms: u64,
    pub energy_wh: Option<f64>,
    pub success: bool,
    pub error: Option<String>,
    pub run_type: String, // "measurement", "calibration", "benchmark"
    pub metadata: serde_json::Value,
}

/// Configuración de calibración.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CalibrationConfig {
    pub n_runs: u32,
    pub target_utilization: f32,
}

impl Default for CalibrationConfig {
    fn default() -> Self {
        Self {
            n_runs: 5,
            target_utilization: 0.5,
        }
    }
}

/// Resultado de calibración.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CalibrationResult {
    pub model: String,
    pub split_utilization: f32,
    pub max_parameters_b: Option<u64>,
    pub throughput_tok_s: f64,
    pub energy_wh_per_1k_tokens: Option<f64>,
    pub measured: bool,
    pub timestamp: String,
}

/// Motor de medición.
/// REQ-012
pub struct MeasurementEngine {
    pub registry: ModelRegistry,
    pub results_path: PathBuf,
    pub config: MeasurementConfig,
    calibration_config: CalibrationConfig,
}

impl MeasurementEngine {
    pub fn new(registry: ModelRegistry, results_path: PathBuf) -> Self {
        Self {
            registry,
            results_path,
            config: MeasurementConfig::default(),
            calibration_config: CalibrationConfig::default(),
        }
    }

    pub fn with_config(mut self, config: MeasurementConfig) -> Self {
        self.config = config;
        self
    }

    pub fn with_calibration_config(mut self, config: CalibrationConfig) -> Self {
        self.calibration_config = config;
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

        for _ in 0..self.config.n_runs {
            match self.run_single_measurement(&llm_client, task_class).await {
                Ok((p_tokens, c_tokens, latency_ms)) => {
                    prompt_tokens.push(p_tokens);
                    completion_tokens.push(c_tokens);
                    latencies.push(latency_ms);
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
            (prompt_tokens.iter().sum::<u32>() as f64 / self.config.n_runs as f64).round() as u32;
        let completion_tokens_avg =
            (completion_tokens.iter().sum::<u32>() as f64 / self.config.n_runs as f64).round() as u32;
        let latency_ms_avg =
            (latencies.iter().sum::<u64>() as f64 / self.config.n_runs as f64).round() as u64;

        let prompt_tokens_std = if self.config.n_runs > 1 {
            let mean = prompt_tokens.iter().sum::<u32>() as f64 / self.config.n_runs as f64;
            let variance = prompt_tokens
                .iter()
                .map(|&x| (x as f64 - prompt_tokens.iter().sum::<u32>() as f64 / self.config.n_runs as f64).powi(2))
                .sum::<f64>()
                / (self.config.n_runs - 1) as f64;
            variance.sqrt().round() as u32
        } else {
            0
        };

        let completion_tokens_std = if self.config.n_runs > 1 {
            let mean = completion_tokens.iter().sum::<u32>() as f64 / self.config.n_runs as f64;
            let variance = completion_tokens
                .iter()
                .map(|&x| (x as f64 - completion_tokens.iter().sum::<u32>() as f64 / self.config.n_runs as f64).powi(2))
                .sum::<f64>()
                / (self.config.n_runs - 1) as f64;
            variance.sqrt().round() as u32
        } else {
            0
        };

        let latency_ms_std = if self.config.n_runs > 1 {
            let mean = latencies.iter().sum::<u64>() as f64 / self.config.n_runs as f64;
            let variance = latencies
                .iter()
                .map(|&x| (x as f64 - latencies.iter().sum::<u64>() as f64 / self.config.n_runs as f64).powi(2))
                .sum::<f64>()
                / (self.config.n_runs - 1) as f64;
            variance.sqrt().round() as u64
        } else {
            0
        };

        let success_rate = latencies.len() as f32 / self.config.n_runs as f32;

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
            prompt_tokens_avg: prompt_tokens_avg as u32,
            prompt_tokens_std,
            completion_tokens_avg: completion_tokens_avg as u32,
            completion_tokens_std,
            latency_ms_avg: latency_ms_avg as u64,
            latency_ms_std,
            energy_wh_estimate,
            success_rate,
            sample_size: self.config.n_runs,
            timestamp: chrono::Utc::now().to_rfc3339(),
        };

        // Guardar resultado
        self.save_result(&result)?;

        // Registrar en registry append-only (Regla 13)
        self.record_measurement(model_id, task_class, &result)?;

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

    /// Registra medición en registry append-only (Regla 13).
    fn record_measurement(
        &self,
        model: &str,
        task_class: TaskClass,
        result: &MeasurementResult,
    ) -> Result<(), String> {
        let dir = self.results_path.join("registry");
        fs::create_dir_all(&dir).map_err(|e| format!("Error creando directorio: {}", e))?;

        let file = dir.join("registry.jsonl");
        let record = MeasurementRecord {
            run_id: uuid::Uuid::new_v4().to_string(),
            timestamp: chrono::Utc::now().to_rfc3339(),
            model: model.to_string(),
            task_class,
            prompt_tokens: result.prompt_tokens_avg,
            completion_tokens: result.completion_tokens_avg,
            time_ms: result.latency_ms_avg,
            energy_wh: result.energy_wh_estimate,
            success: true,
            error: None,
            run_type: "measurement".to_string(),
            metadata: serde_json::json!({
                "prompt_tokens_avg": result.prompt_tokens_avg,
                "completion_tokens_avg": result.completion_tokens_avg,
                "latency_ms_std": result.latency_ms_std,
                "success_rate": result.success_rate,
            }),
        };

        let json = serde_json::to_string(&record).map_err(|e| e.to_string())?;
        fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(&file)
            .map_err(|e| format!("Error abriendo registry: {}", e))?
            .write_all(format!("{}\n", json).as_bytes())
            .map_err(|e| format!("Error escribiendo registry: {}", e))?;

        Ok(())
    }

    /// Calibra split_utilization midiendo throughput real.
    pub async fn calibrate_split_utilization(
        &self,
        model_id: &str,
        task_class: TaskClass,
    ) -> Result<CalibrationResult, String> {
        let profile = self
            .registry
            .profiles()
            .iter()
            .find(|p| p.id == model_id)
            .ok_or_else(|| format!("Modelo no encontrado: {}", model_id))?;

        let llm_client = LlmClient::new(profile.endpoint.clone(), profile.model.clone())
            .with_allow_remote(false);

        // Ejecutar N runs con diferentes tamaños de contexto para encontrar sweet spot
        let mut best_utilization = 0.5f32;
        let mut best_throughput = 0.0f64;

        for utilization in [0.3f32, 0.4, 0.5, 0.6, 0.7, 0.8] {
            let mut throughputs = Vec::new();

            for _ in 0..self.calibration_config.n_runs {
                let prompt = self.build_measurement_prompt(TaskClass::CodeEdit);
                let start = Instant::now();

                let outcome = tokio::time::timeout(
                    Duration::from_secs(self.config.timeout_secs),
                    LlmClient::new(
                        profile.endpoint.clone(),
                        profile.model.clone(),
                    )
                    .with_allow_remote(false)
                    .chat_with_native_tools(
                        vec![Message {
                            role: "user".to_string(),
                            content: format!("{} (contexto: {}%)", "Escribe una función Rust que calcule el factorial.", utilization * 100.0),
                            tool_calls: None,
                            tool_call_id: None,
                            name: None,
                        }],
                        None,
                        None,
                    ),
                )
                .await;

                if let Ok(Ok(outcome)) = outcome {
                    let latency_ms = outcome.usage.get("completion_tokens").and_then(|v| v.as_u64()).unwrap_or(1) as f64;
                    let tokens = outcome.usage.get("completion_tokens").and_then(|v| v.as_u64()).unwrap_or(1) as f64;
                    let throughput = tokens / (outcome.timings.as_ref().and_then(|t| t.get("total_ms")).and_then(|v| v.as_u64()).unwrap_or(1) as f64 / 1000.0);
                    throughputs.push(throughput);
                }
            }

            if !throughputs.is_empty() {
                let avg_throughput = throughputs.iter().sum::<f64>() / throughputs.len() as f64;
                if avg_throughput > best_throughput {
                    best_throughput = avg_throughput;
                    best_utilization = utilization;
                }
            }
        }

        // Estimar max_parameters_b basado en VRAM disponible (simplificado)
        let max_parameters_b: Option<u64> = None;

        // Estimación energía
        let energy_wh_per_1k_tokens: Option<f64> = None;

        let result = CalibrationResult {
            model: model_id.to_string(),
            split_utilization: best_utilization,
            max_parameters_b,
            throughput_tok_s: best_throughput,
            energy_wh_per_1k_tokens: None,
            measured: true,
            timestamp: chrono::Utc::now().to_rfc3339(),
        };

        // Guardar calibración en registry
        self.record_calibration(&result)?;

        Ok(result)
    }

    fn record_calibration(&self, result: &CalibrationResult) -> Result<(), String> {
        let dir = self.results_path.join("registry");
        fs::create_dir_all(&dir).map_err(|e| format!("Error creando directorio: {}", e))?;

        let file = dir.join("registry.jsonl");
        let record = MeasurementRecord {
            run_id: uuid::Uuid::new_v4().to_string(),
            timestamp: result.timestamp.clone(),
            model: result.model.clone(),
            task_class: TaskClass::CodeEdit, // Default para calibración
            prompt_tokens: 0,
            completion_tokens: 0,
            time_ms: 0,
            energy_wh: None,
            success: true,
            error: None,
            run_type: "calibration".to_string(),
            metadata: serde_json::json!({
                "split_utilization": result.split_utilization,
                "throughput_tok_s": result.throughput_tok_s,
                "max_parameters_b": result.max_parameters_b,
                "energy_wh_per_1k_tokens": result.energy_wh_per_1k_tokens,
                "measured": result.measured,
            }),
        };

        let json = serde_json::to_string(&record).map_err(|e| e.to_string())?;
        fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(&dir.join("registry.jsonl"))
            .map_err(|e| format!("Error abriendo registry: {}", e))?
            .write_all(format!("{}\n", json).as_bytes())
            .map_err(|e| format!("Error escribiendo registry: {}", e))?;

        Ok(())
    }

    /// Genera DOCS/MODELOS_LOCALES.md desde registry.
    pub fn generate_modelos_locales_md(&self) -> Result<(), String> {
        let registry_file = self.results_path.join("registry").join("registry.jsonl");
        if !registry_file.exists() {
            return Err("Registry no existe".to_string());
        }

        let content = fs::read_to_string(&registry_file).map_err(|e| e.to_string())?;
        let mut models: std::collections::BTreeMap<String, Vec<MeasurementRecord>> = std::collections::BTreeMap::new();

        for line in content.lines() {
            if let Ok(record) = serde_json::from_str::<MeasurementRecord>(line) {
                models.entry(record.model.clone()).or_default().push(record);
            }
        }

        let mut md = String::new();
        md.push_str("# Modelos Locales Medidos\n\n");
        md.push_str(&format!("Generado: {}\n\n", chrono::Utc::now().to_rfc3339()));
        md.push_str("| Modelo | Clase | Runs | Tokens Promedio | Latencia (ms) | Throughput (tok/s) | Energía (Wh/1k) | Medido |\n");
        md.push_str("|--------|-------|------|-----------------|---------------|-------------------|-----------------|--------|\n");

        for (model, records) in models {
            let measured_records: Vec<_> = records.iter().filter(|r| r.run_type == "measurement").collect();
            let cal_records: Vec<_> = records.iter().filter(|r| r.run_type == "calibration").collect();

            let total_runs = measured_records.len();
            let avg_tokens = if !measured_records.is_empty() {
                measured_records.iter().map(|r| r.prompt_tokens + r.completion_tokens).sum::<u32>() as f64 / measured_records.len() as f64
            } else { 0.0 };

            let avg_latency = if !measured_records.is_empty() {
                measured_records.iter().map(|r| r.time_ms).sum::<u64>() as f64 / measured_records.len() as f64
            } else { 0.0 };

            let cal = cal_records.first();
            let throughput = cal.map(|c| c.metadata.get("throughput_tok_s").and_then(|v| v.as_f64()).unwrap_or(0.0)).unwrap_or(0.0);
            let energy = cal.and_then(|c| c.metadata.get("energy_wh_per_1k_tokens").and_then(|v| v.as_f64()));

            md.push_str(&format!(
                "| {} | {:?} | {} | {:.0} | {:.0} | {:.1} | {} | {} |\n",
                model,
                "CodeEdit", // Simplificado
                measured_records.len(),
                avg_tokens,
                avg_latency,
                throughput,
                energy.map_or("N/A".to_string(), |e| format!("{:.4}", e)),
                if measured_records.iter().any(|r| r.metadata.get("measured").and_then(|v| v.as_bool()).unwrap_or(false)) { "Sí" } else { "No" }
            ));
        }

        let output_path = PathBuf::from("DOCS/MODELOS_LOCALES.md");
        fs::write(&output_path, md).map_err(|e| e.to_string())?;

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
        assert_eq!(config.warmup_runs, 1);
    }

    #[test]
    fn calibration_config_defaults() {
        let config = CalibrationConfig::default();
        assert_eq!(config.n_runs, 5);
        assert_eq!(config.target_utilization, 0.5);
    }

    #[test]
    fn calibration_result_serialization() {
        let result = CalibrationResult {
            model: "test-model".to_string(),
            split_utilization: 0.5,
            max_parameters_b: Some(7_000_000_000),
            throughput_tok_s: 25.5,
            energy_wh_per_1k_tokens: Some(0.045),
            measured: true,
            timestamp: chrono::Utc::now().to_rfc3339(),
        };
        let json = serde_json::to_string(&result).unwrap();
        assert!(json.contains("test-model"));
        assert!(json.contains("measured"));
    }

    #[test]
    fn measurement_record_serialization() {
        let record = MeasurementRecord {
            run_id: uuid::Uuid::new_v4().to_string(),
            timestamp: chrono::Utc::now().to_rfc3339(),
            model: "test-model".to_string(),
            task_class: TaskClass::CodeEdit,
            prompt_tokens: 100,
            completion_tokens: 50,
            time_ms: 1000,
            energy_wh: Some(0.5),
            success: true,
            error: None,
            run_type: "measurement".to_string(),
            metadata: serde_json::json!({}),
        };
        let json = serde_json::to_string(&record).unwrap();
        assert!(json.contains("test-model"));
        assert!(json.contains("measurement"));
    }
}