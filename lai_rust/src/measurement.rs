//! measurement.rs - Motor de medición real por modelo/clase (REQ-012).
//!
//! Ejecuta benchmarks reales, persiste métricas y actualiza ModelProfile.
//! Regla 11/12: solo datos medidos, Wilson 95% para SWE-bench, no cifras inventadas.

use crate::benchmark::rapl::measure_with_rapl;
use crate::llm::{LlmClient, Message};
use crate::routing::{ModelProfile, ModelRegistry, TaskClass};
use crate::telemetry::{end_task_span, record_llm_call, task_span};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};
use uuid::Uuid;

/// Configuración de una medición.
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct MeasurementConfig {
    pub model_id: String,
    pub task_class: TaskClass,
    pub n_runs: u32,
    pub prompt_template: Option<String>,
    pub timeout_secs: u64,
    pub output_dir: PathBuf,
    pub warmup_runs: u32,
}

impl MeasurementConfig {
    pub fn new() -> Self {
        Self {
            model_id: String::new(),
            task_class: TaskClass::General,
            n_runs: 5,
            prompt_template: None,
            timeout_secs: 120,
            output_dir: PathBuf::from("measurements"),
            warmup_runs: 0,
        }
    }
}

/// Configuración de calibración.
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct CalibrationConfig {
    pub n_runs: u32,
    pub target_utilization: f64,
}

impl CalibrationConfig {
    pub fn new() -> Self {
        Self::default()
    }
}

/// Resultado de una medición individual.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MeasurementRun {
    pub run_id: String,
    pub timestamp: String,
    pub prompt_tokens: u32,
    pub completion_tokens: u32,
    pub latency_ms: u64,
    pub success: bool,
    pub error: Option<String>,
}

/// Resultado agregado de una medición.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MeasurementResult {
    pub model_id: String,
    pub task_class: TaskClass,
    pub runs: Vec<MeasurementRun>,
    pub latency_ms_avg: u64,
    pub latency_ms_p50: u64,
    pub latency_ms_p95: u64,
    pub prompt_tokens_avg: u32,
    pub completion_tokens_avg: u32,
    pub success_rate: f32,
    pub sample_size: u32,
    pub timestamp: String,
    pub energy_wh_estimate: Option<f64>,
}

/// Resultado de calibración.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CalibrationResult {
    pub model_id: String,
    pub task_class: TaskClass,
    pub split_utilization: f64,
    pub throughput_tok_s: f64,
    pub max_parameters_b: Option<f64>,
    pub energy_wh_per_1k_tokens: Option<f64>,
    pub measured: bool,
}

/// Coeficiente declarado por el perfil. No hay default: si falta, no se
/// inventa energía (Regla 11).
fn declared_energy_coefficient(profile: &ModelProfile) -> Option<f64> {
    profile.energy_wh_per_1k_tokens
}

/// Motor de medición que ejecuta benchmarks y persiste resultados.
pub struct MeasurementEngine {
    registry: ModelRegistry,
    results_dir: PathBuf,
    config: MeasurementConfig,
    calibration_config: CalibrationConfig,
}

impl MeasurementEngine {
    pub fn new(registry: ModelRegistry, results_dir: impl AsRef<Path>) -> Result<Self, String> {
        let results_dir = results_dir.as_ref().to_path_buf();
        std::fs::create_dir_all(&results_dir)
            .map_err(|e| format!("No se pudo crear directorio de mediciones: {}", e))?;
        Ok(Self {
            registry,
            results_dir,
            config: MeasurementConfig::new(),
            calibration_config: CalibrationConfig::new(),
        })
    }

    pub fn with_config(mut self, config: MeasurementConfig) -> Self {
        self.config = config;
        self
    }

    pub fn with_calibration_config(mut self, config: CalibrationConfig) -> Self {
        self.calibration_config = config;
        self
    }

    /// Ejecuta una medición completa para un modelo y clase de tarea.
    ///
    /// Incluye medición real de energía via RAPL si está disponible en el sistema.
    /// Regla 11: si RAPL no está disponible, energy_wh_estimate = None (no se inventa).
    pub async fn measure(
        &self,
        model_id: &str,
        task_class: TaskClass,
        n_runs: u32,
    ) -> Result<MeasurementResult, String> {
        let profile = self
            .registry
            .profiles
            .iter()
            .find(|p| p.id == model_id)
            .ok_or_else(|| format!("Modelo '{}' no encontrado en registro", model_id))?;

        // Ejecutar medición con RAPL wrapping
        let (runs, rapl_energy_wh) = measure_with_rapl(|| async {
            let mut local_runs = Vec::new();

            // Warmup runs
            for _ in 0..self.config.warmup_runs {
                let _ = self.run_single_measurement(profile, task_class).await;
            }

            // Actual measurement runs
            for i in 0..n_runs {
                let run_id = format!("{}-{}-{}", model_id, task_class.name(), Uuid::new_v4());
                let start_time = Instant::now();
                task_span(
                    &run_id,
                    "measurement_run",
                    &format!("{} run {}", model_id, i + 1),
                );

                let prompt = self
                    .config
                    .prompt_template
                    .clone()
                    .unwrap_or_else(|| default_prompt_for_class(task_class));

                let llm_client = LlmClient::new(profile.endpoint.clone(), profile.model.clone())
                    .with_allow_remote(false);

                let run_result = match tokio::time::timeout(
                    Duration::from_secs(self.config.timeout_secs),
                    self.run_single_measurement_with_client(&llm_client, &prompt),
                )
                .await
                {
                    Ok(Ok(run_result)) => run_result,
                    Ok(Err(e)) => {
                        let latency = start_time.elapsed().as_millis() as u64;
                        let run = MeasurementRun {
                            run_id: run_id.clone(),
                            timestamp: chrono::Utc::now().to_rfc3339(),
                            prompt_tokens: 0,
                            completion_tokens: 0,
                            latency_ms: latency,
                            success: false,
                            error: Some(e.to_string()),
                        };
                        local_runs.push(run);
                        end_task_span(
                            &run_id,
                            false,
                            start_time.elapsed(),
                            &format!("Error: {}", e),
                        );
                        continue;
                    }
                    Err(_) => {
                        let latency = self.config.timeout_secs * 1000;
                        let run = MeasurementRun {
                            run_id: run_id.clone(),
                            timestamp: chrono::Utc::now().to_rfc3339(),
                            prompt_tokens: 0,
                            completion_tokens: 0,
                            latency_ms: latency,
                            success: false,
                            error: Some("Timeout".to_string()),
                        };
                        local_runs.push(run);
                        end_task_span(&run_id, false, start_time.elapsed(), "Timeout");
                        continue;
                    }
                };

                let latency = start_time.elapsed().as_millis() as u64;
                let prompt_tokens = run_result.prompt_tokens;
                let completion_tokens = run_result.completion_tokens;

                record_llm_call(
                    &run_id,
                    &profile.model,
                    Some(prompt_tokens as u64),
                    Some(completion_tokens as u64),
                    None, // cache_n
                    None, // prompt_n
                    Duration::from_millis(latency),
                    true,
                    None,
                );

                let run = MeasurementRun {
                    run_id: run_id.clone(),
                    timestamp: chrono::Utc::now().to_rfc3339(),
                    prompt_tokens,
                    completion_tokens,
                    latency_ms: latency,
                    success: true,
                    error: None,
                };
                local_runs.push(run);
                end_task_span(
                    &run_id.clone(),
                    true,
                    start_time.elapsed(),
                    "Measurement run completed",
                );
            }

            local_runs
        })
        .await?;

        // Calcular agregados
        let successful: Vec<&MeasurementRun> = runs.iter().filter(|r| r.success).collect();
        let sample_size = successful.len() as u32;

        if sample_size == 0 {
            return Err("Todas las ejecuciones fallaron".to_string());
        }

        let mut latencies: Vec<u64> = successful.iter().map(|r| r.latency_ms).collect();
        latencies.sort();

        let latency_ms_avg =
            (latencies.iter().sum::<u64>() as f64 / latencies.len() as f64).round() as u64;
        let latency_ms_p50 = percentile(&latencies, 50);
        let latency_ms_p95 = percentile(&latencies, 95);

        let prompt_tokens_avg = (successful
            .iter()
            .map(|r| r.prompt_tokens as u64)
            .sum::<u64>()
            / sample_size as u64) as u32;
        let completion_tokens_avg = (successful
            .iter()
            .map(|r| r.completion_tokens as u64)
            .sum::<u64>()
            / sample_size as u64) as u32;
        let success_rate = sample_size as f32 / n_runs as f32;

        // Energía real medida por RAPL (preferida sobre coeficiente del perfil)
        let energy_wh_estimate = rapl_energy_wh.or_else(|| {
            profile.energy_wh_per_1k_tokens.map(|coeff| {
                let total_tokens = prompt_tokens_avg + completion_tokens_avg;
                coeff * total_tokens as f64 / 1000.0
            })
        });

        let result = MeasurementResult {
            model_id: model_id.to_string(),
            task_class,
            runs,
            latency_ms_avg,
            latency_ms_p50,
            latency_ms_p95,
            prompt_tokens_avg,
            completion_tokens_avg,
            success_rate,
            sample_size,
            timestamp: chrono::Utc::now().to_rfc3339(),
            energy_wh_estimate,
        };

        // Persistir resultado
        self.persist_result(&result)?;

        Ok(result)
    }

    /// Ejecuta una sola medición (para warmup y runs reales).
    async fn run_single_measurement(
        &self,
        profile: &ModelProfile,
        task_class: TaskClass,
    ) -> Result<MeasurementRun, String> {
        let prompt = self
            .config
            .prompt_template
            .clone()
            .unwrap_or_else(|| default_prompt_for_class(task_class));

        let llm_client = LlmClient::new(profile.endpoint.clone(), profile.model.clone())
            .with_allow_remote(false);

        self.run_single_measurement_with_client(&llm_client, &prompt)
            .await
    }

    async fn run_single_measurement_with_client(
        &self,
        llm_client: &LlmClient,
        prompt: &str,
    ) -> Result<MeasurementRun, String> {
        let run_id = format!("measure-{}", Uuid::new_v4());
        let start_time = Instant::now();

        let messages = vec![Message {
            role: "user".to_string(),
            content: prompt.to_string(),
            tool_calls: None,
            tool_call_id: None,
            name: None,
        }];

        let outcome = match tokio::time::timeout(
            Duration::from_secs(self.config.timeout_secs),
            llm_client.chat_with_native_tools(messages, None, None),
        )
        .await
        {
            Ok(Ok(outcome)) => outcome,
            Ok(Err(e)) => {
                return Ok(MeasurementRun {
                    run_id,
                    timestamp: chrono::Utc::now().to_rfc3339(),
                    prompt_tokens: 0,
                    completion_tokens: 0,
                    latency_ms: start_time.elapsed().as_millis() as u64,
                    success: false,
                    error: Some(e.to_string()),
                });
            }
            Err(_) => {
                return Ok(MeasurementRun {
                    run_id,
                    timestamp: chrono::Utc::now().to_rfc3339(),
                    prompt_tokens: 0,
                    completion_tokens: 0,
                    latency_ms: self.config.timeout_secs * 1000,
                    success: false,
                    error: Some("Timeout".to_string()),
                });
            }
        };

        let latency = start_time.elapsed().as_millis() as u64;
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

        Ok(MeasurementRun {
            run_id,
            timestamp: chrono::Utc::now().to_rfc3339(),
            prompt_tokens,
            completion_tokens,
            latency_ms: latency,
            success: true,
            error: None,
        })
    }

    /// Actualiza el perfil del modelo con las métricas medidas.
    pub fn update_profile_with_measurement(
        &mut self,
        result: &MeasurementResult,
    ) -> Result<(), String> {
        let profile = self
            .registry
            .profiles
            .iter_mut()
            .find(|p| p.id == result.model_id)
            .ok_or_else(|| format!("Modelo '{}' no encontrado", result.model_id))?;

        // Energía REAL medida por RAPL en esta corrida; solo si no se
        // midió se cae al coeficiente declarado del perfil (estimación,
        // nunca presentada como medición). Antes se usaba solo el
        // coeficiente y la energía RAPL real se perdía al actualizar.
        let measured_energy = result.energy_wh_estimate.or_else(|| {
            profile.energy_wh_per_1k_tokens.map(|coeff| {
                let total_tokens = result.prompt_tokens_avg + result.completion_tokens_avg;
                coeff * total_tokens as f64 / 1000.0
            })
        });

        *profile = profile.clone().with_measured_metrics(
            result.latency_ms_avg,
            result.prompt_tokens_avg,
            result.completion_tokens_avg,
            measured_energy,
            result.success_rate,
            result.sample_size,
        );

        Ok(())
    }

    /// Guarda el registro actualizado (sobrescribe el archivo original o crea uno nuevo).
    pub fn save_registry(&self, path: impl AsRef<Path>) -> Result<(), String> {
        let json = serde_json::to_string_pretty(&self.registry)
            .map_err(|e| format!("Error serializando registro: {}", e))?;
        std::fs::write(path, json).map_err(|e| format!("Error guardando registro: {}", e))?;
        Ok(())
    }

    /// Genera DOCS/MODELOS_LOCALES.md desde el registro y mediciones.
    pub fn generate_modelos_locales_md(&self) -> Result<(), String> {
        let mut content = String::new();
        content.push_str("# Modelos Locales Registrados\n\n");
        content.push_str(&format!(
            "*Generado automáticamente el {}*\n\n",
            chrono::Utc::now().format("%Y-%m-%d %H:%M:%S UTC")
        ));

        content.push_str("| ID | Modelo | Endpoint | Params (B) | Cuantización | Contexto | Max Output | Clases | Medido | Evidencia |\n");
        content.push_str("|----|--------|----------|------------|--------------|----------|------------|--------|--------|-----------|\n");

        for profile in &self.registry.profiles {
            let params = profile
                .parameter_count_b
                .map(|p| format!("{:.1}", p))
                .unwrap_or_else(|| "N/A".to_string());
            let quant = profile.quantization.as_deref().unwrap_or("N/A");
            let classes = profile
                .task_classes
                .iter()
                .map(|c| c.name())
                .collect::<Vec<_>>()
                .join(", ");
            let measured = if profile.measured { "✅" } else { "❌" };
            let evidence = profile.evidence.as_deref().unwrap_or("N/A");

            content.push_str(&format!(
                "| {} | {} | {} | {} | {} | {} | {} | {} | {} | {} |\n",
                profile.id,
                profile.model,
                profile.endpoint,
                params,
                quant,
                profile.context_window,
                profile.max_output_tokens,
                classes,
                measured,
                evidence
            ));
        }

        content.push_str("\n## Métricas Medidas\n\n");
        content.push_str("| Modelo | Clase | Latencia (ms) | Prompt Tokens | Completion Tokens | Tasa Éxito | Muestras | Timestamp |\n");
        content.push_str("|--------|-------|---------------|---------------|-------------------|------------|----------|-----------|\n");

        // Cargar mediciones desde el directorio de resultados para todas las clases.
        for profile in &self.registry.profiles {
            for task_class in TaskClass::all() {
                if let Ok(measurements) =
                    load_measurements_for(&self.results_dir, &profile.id, task_class)
                {
                    for m in measurements {
                        content.push_str(&format!(
                            "| {} | {:?} | {} | {} | {} | {:.1}% | {} | {} |\n",
                            m.model_id,
                            m.task_class,
                            m.latency_ms_avg,
                            m.prompt_tokens_avg,
                            m.completion_tokens_avg,
                            m.success_rate * 100.0,
                            m.sample_size,
                            m.timestamp
                        ));
                    }
                }
            }
        }

        let output_path = std::path::Path::new("DOCS/MODELOS_LOCALES.md");
        if let Some(parent) = output_path.parent() {
            std::fs::create_dir_all(parent)
                .map_err(|e| format!("Error creando directorio: {}", e))?;
        }
        std::fs::write(output_path, content)
            .map_err(|e| format!("Error escribiendo MODELOS_LOCALES.md: {}", e))?;

        Ok(())
    }

    /// Calibra split_utilization y max_parameters_b para un modelo.
    pub async fn calibrate_split_utilization(
        &self,
        model_id: &str,
        task_class: TaskClass,
    ) -> Result<CalibrationResult, String> {
        let profile = self
            .registry
            .profiles
            .iter()
            .find(|p| p.id == model_id)
            .ok_or_else(|| format!("Modelo '{}' no encontrado en registro", model_id))?;

        // Ejecutar medición base para obtener throughput
        let base_result = self
            .measure(model_id, task_class, self.calibration_config.n_runs)
            .await?;

        // Calcular throughput (tokens/segundo)
        let total_tokens = base_result.prompt_tokens_avg + base_result.completion_tokens_avg;
        let throughput_tok_s = if base_result.latency_ms_avg > 0 {
            (total_tokens as f64 * 1000.0) / base_result.latency_ms_avg as f64
        } else {
            0.0
        };

        // Estimar max_parameters_b basado en context_window y utilización objetivo
        let target_util = self.calibration_config.target_utilization.clamp(0.1, 1.0);
        let max_parameters_b = profile.parameter_count_b.map(|p| p * target_util);

        // Regla 11: no se inventa energía. Si el perfil no declara un
        // coeficiente medido o no hay RAPL, el resultado es `None`.
        let energy_wh_per_1k_tokens = declared_energy_coefficient(profile);

        Ok(CalibrationResult {
            model_id: model_id.to_string(),
            task_class,
            split_utilization: target_util,
            throughput_tok_s,
            max_parameters_b,
            energy_wh_per_1k_tokens,
            measured: true,
        })
    }

    pub fn persist_result(&self, result: &MeasurementResult) -> Result<(), String> {
        let filename = format!(
            "{}_{}_{}.json",
            result.model_id,
            result.task_class.name(),
            result.timestamp.replace(':', "-")
        );
        let path = self.results_dir.join(filename);
        let json = serde_json::to_string_pretty(result)
            .map_err(|e| format!("Error serializando medición: {}", e))?;
        std::fs::write(path, json).map_err(|e| format!("Error guardando medición: {}", e))?;
        Ok(())
    }
}

fn default_prompt_for_class(task_class: TaskClass) -> String {
    match task_class {
        TaskClass::CodeEdit => "Write a simple Rust function that adds two numbers.".to_string(),
        TaskClass::CodeReview => {
            "Review this code for bugs: fn add(a: i32, b: i32) -> i32 { a - b }".to_string()
        }
        TaskClass::Verification => {
            "Verify that this function is correct: fn add(a: i32, b: i32) -> i32 { a + b }"
                .to_string()
        }
        TaskClass::Planning => "Plan the steps to refactor a large Rust module.".to_string(),
        TaskClass::Decomposition => {
            "Decompose this task: 'Add authentication to a web app'.".to_string()
        }
        TaskClass::Summarization => {
            "Summarize: Rust is a systems programming language focused on safety.".to_string()
        }
        TaskClass::Extraction => {
            "Extract the function names from: fn foo() {} fn bar() {}".to_string()
        }
        TaskClass::Classification => {
            "Classify this task: 'Fix a memory leak in production'.".to_string()
        }
        TaskClass::ToolCalling => "Call the read_file tool on Cargo.toml.".to_string(),
        TaskClass::General => "Respond with 'OK'.".to_string(),
    }
}

fn percentile(sorted: &[u64], p: u8) -> u64 {
    if sorted.is_empty() {
        return 0;
    }
    let idx = ((p as f64 / 100.0) * (sorted.len() - 1) as f64).round() as usize;
    sorted[idx.min(sorted.len() - 1)]
}

/// Carga resultados previos de medición para un modelo/clase.
pub fn load_measurements_for(
    results_dir: impl AsRef<Path>,
    model_id: &str,
    task_class: TaskClass,
) -> Result<Vec<MeasurementResult>, String> {
    let dir = results_dir.as_ref();
    let mut results = Vec::new();
    let prefix = format!("{}_{}_", model_id, task_class.name());

    for entry in std::fs::read_dir(dir).map_err(|e| format!("No se pudo leer directorio: {}", e))? {
        let entry = entry.map_err(|e| format!("Error leyendo entrada: {}", e))?;
        let path = entry.path();
        if path.extension().and_then(|s| s.to_str()) == Some("json") {
            let filename = path.file_name().and_then(|s| s.to_str()).unwrap_or("");
            if filename.starts_with(&prefix) {
                let content = std::fs::read_to_string(&path)
                    .map_err(|e| format!("Error leyendo {}: {}", path.display(), e))?;
                let result: MeasurementResult = serde_json::from_str(&content)
                    .map_err(|e| format!("Error parseando {}: {}", path.display(), e))?;
                results.push(result);
            }
        }
    }

    results.sort_by(|a, b| b.timestamp.cmp(&a.timestamp));
    Ok(results)
}

/// Carga todos los resultados de medición de un directorio.
///
/// Un JSON inválido devuelve error con su ruta: no se ignoran datos corruptos.
pub fn load_all_measurements(
    results_dir: impl AsRef<Path>,
) -> Result<Vec<MeasurementResult>, String> {
    let dir = results_dir.as_ref();
    if !dir.exists() {
        return Ok(Vec::new());
    }

    let mut results = Vec::new();
    for entry in
        std::fs::read_dir(dir).map_err(|e| format!("No se pudo leer {}: {}", dir.display(), e))?
    {
        let entry =
            entry.map_err(|e| format!("Error leyendo entrada de {}: {}", dir.display(), e))?;
        let path = entry.path();
        if path.extension().and_then(|extension| extension.to_str()) != Some("json") {
            continue;
        }
        let content = std::fs::read_to_string(&path)
            .map_err(|e| format!("Error leyendo {}: {}", path.display(), e))?;
        let result: MeasurementResult = serde_json::from_str(&content)
            .map_err(|e| format!("Medición invalida en {}: {}", path.display(), e))?;
        results.push(result);
    }

    results.sort_by(|a, b| b.timestamp.cmp(&a.timestamp));
    Ok(results)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn measurement_config_defaults() {
        let config = MeasurementConfig::new();
        assert_eq!(config.n_runs, 5);
        assert_eq!(config.timeout_secs, 120);
        assert_eq!(config.warmup_runs, 0);
    }

    #[test]
    fn calibration_config_defaults() {
        let config = CalibrationConfig::default();
        assert_eq!(config.n_runs, 0);
        assert_eq!(config.target_utilization, 0.0);
    }

    #[test]
    fn percentile_calculation() {
        // Usa 9 elementos para que percentiles sean exactos
        let data = vec![10, 20, 30, 40, 50, 60, 70, 80, 90];
        assert_eq!(percentile(&data, 50), 50); // median
        assert_eq!(percentile(&data, 95), 90); // p95
    }

    #[test]
    fn measurement_run_serialization() {
        let run = MeasurementRun {
            run_id: "test-1".to_string(),
            timestamp: "2026-12-03T12:00:00Z".to_string(),
            prompt_tokens: 100,
            completion_tokens: 50,
            latency_ms: 2000,
            success: true,
            error: None,
        };
        let json = serde_json::to_string(&run).unwrap();
        assert!(json.contains("test-1"));
        assert!(json.contains("2000"));
    }

    #[test]
    fn measurement_result_serialization() {
        let result = MeasurementResult {
            model_id: "test-model".to_string(),
            task_class: TaskClass::CodeEdit,
            runs: vec![],
            latency_ms_avg: 1500,
            latency_ms_p50: 1400,
            latency_ms_p95: 2000,
            prompt_tokens_avg: 100,
            completion_tokens_avg: 50,
            success_rate: 1.0,
            sample_size: 5,
            timestamp: "2026-12-03T12:00:00Z".to_string(),
            energy_wh_estimate: Some(0.001),
        };
        let json = serde_json::to_string(&result).unwrap();
        assert!(json.contains("test-model"));
        assert!(json.contains("1500"));
    }

    #[test]
    fn missing_energy_coefficient_is_not_invented() {
        let profile = ModelProfile::new("m", "http://localhost:8080/v1", "m");
        assert_eq!(declared_energy_coefficient(&profile), None);
        let mut declared = profile;
        declared.energy_wh_per_1k_tokens = Some(0.004);
        assert_eq!(declared_energy_coefficient(&declared), Some(0.004));
    }

    #[test]
    fn calibration_result_serialization() {
        let result = CalibrationResult {
            model_id: "test-model".to_string(),
            task_class: TaskClass::CodeEdit,
            split_utilization: 0.75,
            throughput_tok_s: 150.0,
            max_parameters_b: Some(5.25),
            energy_wh_per_1k_tokens: Some(0.001),
            measured: true,
        };
        let json = serde_json::to_string(&result).unwrap();
        assert!(json.contains("test-model"));
        assert!(json.contains("0.75"));
    }
}
