//! Especialistas locales (LoRA/QLoRA, cuantización, validadores).
//! REQ-013, REQ-015, REQ-016, REQ-017

use crate::benchmark::memory::MemoryMetrics;
use crate::measurement::{MeasurementConfig, MeasurementEngine};
use crate::quantization::{QuantizationConfig, QuantizationResult, Quantizer};
use crate::routing::{ModelRegistry, TaskClass};
use crate::training::{LoRAConfig, LoRATrainer, TrainingConfig};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use uuid::Uuid;

/// Re-exporta el método de cuantización para la API de especialistas.
/// REQ-016
pub use crate::quantization::QuantMethod;

/// Perfil de especialista.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SpecialistProfile {
    pub id: String,
    pub base_model: String,
    pub adapter_path: String,
    pub quantization: String,
    pub specialist_for: Vec<TaskClass>,
    pub validation_report: Option<ValidationReport>,
    pub created_at: String,
    /// Configuración LoRA usada para entrenar este especialista (opcional, para validación).
    pub lora_config: Option<SpecialistLoRAConfig>,
    /// Veredicto de la auditoría de olvido (REQ-048). `None` = no auditado.
    #[serde(default)]
    pub forgetting_audit: Option<ForgettingAuditSummary>,
}

/// Resumen serializable de la auditoría de olvido (REQ-048).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ForgettingAuditSummary {
    pub pairs_used: usize,
    pub delta_pp: f64,
    pub mcnemar_p: f64,
    pub mde_pp: f64,
    pub deployable: bool,
}

impl ForgettingAuditSummary {
    /// Construye el resumen a partir del informe completo.
    pub fn from_report(report: &crate::forgetting_audit::AuditReport) -> Self {
        Self {
            pairs_used: report.pairs_used,
            delta_pp: report.delta_pp,
            mcnemar_p: report.mcnemar_p,
            mde_pp: report.mde_pp,
            deployable: matches!(
                report.verdict,
                crate::forgetting_audit::AuditVerdict::Deployable
            ),
        }
    }
}

/// Reporte de validación de especialista.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ValidationReport {
    pub passed: bool,
    pub accuracy: f32,
    pub latency_ms_avg: u64,
    pub memory_mb: u32,
    pub details: String,
    pub validated_at: String,
}

/// Registro de especialistas.
/// REQ-013
pub struct SpecialistRegistry {
    pub profiles: BTreeMap<String, SpecialistProfile>,
}

impl SpecialistRegistry {
    pub fn new() -> Self {
        Self {
            profiles: BTreeMap::new(),
        }
    }

    pub fn register(&mut self, profile: SpecialistProfile) -> Result<(), String> {
        if self.profiles.contains_key(&profile.id) {
            return Err(format!("Especialista ya existe: {}", profile.id));
        }
        if profile.specialist_for.is_empty() {
            return Err("specialist_for no puede estar vacío".to_string());
        }
        if !["AWQ", "GPTQ", "QLoRA", "LoRA", "none"].contains(&profile.quantization.as_str()) {
            return Err(format!("Cuantización inválida: {}", profile.quantization));
        }
        self.profiles.insert(profile.id.clone(), profile);
        Ok(())
    }

    /// Registra un especialista **entrenado** exigiendo una auditoría de olvido
    /// desplegable (REQ-048). Rechaza si el veredicto no es `Deployable`.
    ///
    /// Se separa de [`register`] para no romper el registro de artefactos que
    /// no se entrenaron aquí (cuantizaciones, presets).
    pub fn register_trained(
        &mut self,
        mut profile: SpecialistProfile,
        report: &crate::forgetting_audit::AuditReport,
    ) -> Result<(), String> {
        let summary = ForgettingAuditSummary::from_report(report);
        if !summary.deployable {
            return Err(match &report.verdict {
                crate::forgetting_audit::AuditVerdict::Rejected { reason } => format!(
                    "auditoría de olvido rechazada ({} pares, {:+.2} pp): {reason}",
                    summary.pairs_used, summary.delta_pp
                ),
                crate::forgetting_audit::AuditVerdict::Inconclusive { reason } => {
                    format!("auditoría de olvido inconcluyente: {reason}")
                }
                crate::forgetting_audit::AuditVerdict::Deployable => unreachable!(),
            });
        }
        profile.forgetting_audit = Some(summary);
        self.register(profile)
    }

    pub fn get(&self, id: &str) -> Option<&SpecialistProfile> {
        self.profiles.get(id)
    }

    pub fn list(&self) -> Vec<&SpecialistProfile> {
        self.profiles.values().collect()
    }

    pub fn list_for_task_class(&self, task_class: &TaskClass) -> Vec<&SpecialistProfile> {
        self.profiles
            .values()
            .filter(|p| p.specialist_for.contains(task_class))
            .collect()
    }

    /// Entrena un especialista LoRA/QLoRA.
    /// REQ-015, REQ-017
    pub async fn train_specialist(
        &mut self,
        config: SpecialistTrainConfig,
    ) -> Result<SpecialistProfile, String> {
        // Validar configuración
        if !Path::new(&config.base_model_path).exists() {
            return Err(format!(
                "Modelo base no encontrado: {}",
                config.base_model_path
            ));
        }
        if !Path::new(&config.data_path).exists() {
            return Err(format!(
                "Datos de entrenamiento no encontrados: {}",
                config.data_path
            ));
        }

        // Crear configuración de entrenamiento
        let training_config = TrainingConfig {
            base_model_path: PathBuf::from(&config.base_model_path),
            adapter_output: PathBuf::from(&config.adapter_output),
            data_path: PathBuf::from(&config.data_path),
            lora_config: LoRAConfig {
                rank: config.lora_config.rank,
                alpha: config.lora_config.alpha,
                dropout: config.lora_config.dropout,
                target_modules: config.lora_config.target_modules.clone(),
                learning_rate: config.lora_config.learning_rate as f64,
                epochs: config.lora_config.epochs,
                batch_size: config.lora_config.batch_size,
                qlora: config.lora_config.qlora,
                gradient_accumulation_steps: config.lora_config.gradient_accumulation_steps,
                max_seq_length: config.lora_config.max_seq_length,
                warmup_steps: config.lora_config.warmup_steps,
                weight_decay: config.lora_config.weight_decay as f64,
                seed: config.lora_config.seed,
                fim_mid_training: config.lora_config.fim_mid_training,
                fim_ratio: config.lora_config.fim_ratio,
                fim_prefix_token: config.lora_config.fim_prefix_token.clone(),
                fim_middle_token: config.lora_config.fim_middle_token.clone(),
                fim_suffix_token: config.lora_config.fim_suffix_token.clone(),
            },
            validation_data_path: config.validation_data_path.map(PathBuf::from),
            log_interval: config.log_interval,
            save_interval: config.save_interval,
        };

        // Entrenar
        let mut trainer = LoRATrainer::new(training_config)?;
        let result = trainer.train().await?;

        // Crear perfil de especialista
        let profile = SpecialistProfile {
            id: Uuid::new_v4().to_string(),
            base_model: config.base_model_path,
            adapter_path: result.adapter_path.to_string_lossy().to_string(),
            quantization: if config.lora_config.qlora {
                "QLoRA".to_string()
            } else {
                "LoRA".to_string()
            },
            specialist_for: config.specialist_for,
            validation_report: None,
            created_at: chrono::Utc::now().to_rfc3339(),
            lora_config: Some(config.lora_config.clone()),
            forgetting_audit: None,
        };

        // Registrar
        self.register(profile.clone())?;
        Ok(profile)
    }

    /// Cuantiza un modelo (base o adaptador).
    /// REQ-016, REQ-017
    pub fn quantize_specialist(
        &mut self,
        config: SpecialistQuantizeConfig,
    ) -> Result<QuantizationResult, String> {
        // Validar
        if !Path::new(&config.model_path).exists() {
            return Err(format!("Modelo no encontrado: {}", config.model_path));
        }

        // `llama-quantize` no acepta datos de calibración por flag; la
        // calibración real se hace con importance matrix (`llama-imatrix`).
        // Avisamos en vez de ignorar el parámetro en silencio (P1.19/P1.26).
        if config.calib_path.is_some() {
            eprintln!(
                "aviso: --calib-path no lo usa llama-quantize; genera una importance \
                 matrix con `llama-imatrix` y pásala con LAI_QUANTIZE_EXTRA_ARGS=\"--imatrix <ruta>\"."
            );
        }

        let quant_config = QuantizationConfig {
            method: config.method,
            quant_type: config.quant_type.clone(),
            bits: config.bits,
            group_size: config.group_size,
            model_path: PathBuf::from(&config.model_path),
            output_path: PathBuf::from(&config.output_path),
            calib_path: config.calib_path.map(PathBuf::from),
            calib_samples: config.calib_samples,
            version: config.version,
        };

        let quantizer = Quantizer::new(quant_config);
        quantizer.quantize()
    }

    /// Valida un especialista real usando MeasurementEngine contra un servidor llama.cpp
    /// con el adaptador LoRA cargado. Requiere que el usuario tenga un servidor llama.cpp
    /// ejecutándose con el adaptador (--lora adapter_path).
    /// REQ-017
    pub async fn validate_specialist_real(
        &self,
        adapter_path: &Path,
        base_model: &str,
        task_classes: &[TaskClass],
        n_runs: u32,
    ) -> Result<ValidationReport, String> {
        // Endpoint del servidor llama.cpp que sirve el modelo con el adaptador.
        // Configurable con LAI_LLAMA_ENDPOINT; por defecto localhost:8080/v1.
        let endpoint = std::env::var("LAI_LLAMA_ENDPOINT")
            .unwrap_or_else(|_| "http://localhost:8080/v1".to_string());
        self.validate_at(adapter_path, base_model, task_classes, n_runs, &endpoint)
            .await
    }

    /// Implementación de validación con endpoint explícito (sin mutar el entorno
    /// global). La usa el pipeline tras arrancar un servidor efímero.
    async fn validate_at(
        &self,
        adapter_path: &Path,
        _base_model: &str,
        task_classes: &[TaskClass],
        n_runs: u32,
        endpoint: &str,
    ) -> Result<ValidationReport, String> {
        if !adapter_path.exists() {
            return Err(format!(
                "Adaptador no encontrado: {}",
                adapter_path.display()
            ));
        }

        // Buscar el perfil del especialista
        let profile = self
            .profiles
            .values()
            .find(|p| p.adapter_path == adapter_path.to_string_lossy())
            .ok_or_else(|| {
                format!(
                    "Especialista no registrado para adaptador: {}",
                    adapter_path.display()
                )
            })?;

        let mut total_accuracy = 0.0;
        let mut total_latency = 0u64;
        let mut total_memory_mb = 0u64;
        let mut memory_samples = 0u32;
        let mut all_passed = true;
        let mut details = String::new();

        let model_name = Path::new(&profile.base_model)
            .file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or("specialist")
            .to_string();

        // Crear registro temporal con el especialista como modelo medible.
        let specialist_model_id = format!("specialist-{}", profile.id);
        let mut specialist_profile =
            crate::routing::ModelProfile::new(&specialist_model_id, endpoint, &model_name);
        specialist_profile.measured = true;
        let registry = ModelRegistry::new(vec![specialist_profile]).map_err(|e| e.to_string())?;

        let measurements_dir = PathBuf::from("measurements");
        let engine = MeasurementEngine::new(registry, &measurements_dir)
            .map_err(|e| e.to_string())?
            .with_config(MeasurementConfig {
                n_runs,
                timeout_secs: 120,
                ..Default::default()
            });

        for tc in task_classes {
            // Medir memoria después de cada task_class (aproximación:
            // memoria del proceso actual; si el servidor es local, se podría
            // trackear su PID aparte).
            let result = engine.measure(&specialist_model_id, *tc, n_runs).await;

            let mem_after = MemoryMetrics::current();

            match result {
                Ok(measurement) => {
                    // Usar HWM (high water mark) si está disponible, sino RSS
                    let mem_used = mem_after.hwm_mb.or(mem_after.rss_mb).unwrap_or(0);
                    if mem_used > 0 {
                        total_memory_mb += mem_used;
                        memory_samples += 1;
                    }

                    details.push_str(&format!(
                        "TaskClass {:?}: success_rate={:.2}, latency_avg={}ms, tokens_avg={}, samples={}, mem_mb={}\n",
                        tc,
                        measurement.success_rate,
                        measurement.latency_ms_avg,
                        measurement.prompt_tokens_avg + measurement.completion_tokens_avg,
                        measurement.sample_size,
                        mem_used
                    ));
                    total_accuracy += measurement.success_rate;
                    total_latency += measurement.latency_ms_avg;
                    all_passed = all_passed && measurement.success_rate > 0.5;
                }
                Err(e) => {
                    all_passed = false;
                    details.push_str(&format!("TaskClass {:?}: ERROR - {}\n", tc, e));
                }
            }
        }

        let num_classes = task_classes.len().max(1);
        let accuracy = total_accuracy / num_classes as f32;
        let latency_avg = total_latency / num_classes as u64;
        let memory_avg = if memory_samples > 0 {
            total_memory_mb / memory_samples as u64
        } else {
            0
        } as u32;

        let passed = all_passed && accuracy > 0.5;

        Ok(ValidationReport {
            passed,
            accuracy,
            latency_ms_avg: latency_avg,
            memory_mb: memory_avg,
            details,
            validated_at: chrono::Utc::now().to_rfc3339(),
        })
    }

    /// Pipeline completo: train -> quantize -> validate -> register.
    /// REQ-017
    pub async fn full_pipeline(
        &mut self,
        train_config: SpecialistTrainConfig,
        quantize_config: Option<SpecialistQuantizeConfig>,
        validate: bool,
    ) -> Result<
        (
            SpecialistProfile,
            Option<QuantizationResult>,
            Option<ValidationReport>,
        ),
        String,
    > {
        // 1. Train
        let mut profile = self.train_specialist(train_config).await?;

        // 2. Quantize (opcional)
        let quant_result = if let Some(qconfig) = quantize_config {
            Some(self.quantize_specialist(qconfig)?)
        } else {
            None
        };

        // 3. Validate (opcional). Si no hay un servidor ya escuchando en
        //    LAI_LLAMA_ENDPOINT, se arranca uno local con el modelo cuantizado
        //    (o el adaptador) y se detiene al terminar. El endpoint se pasa
        //    explícitamente (no se muta el entorno global).
        let val_report = if validate && !profile.specialist_for.is_empty() {
            let serve_model = quant_result
                .as_ref()
                .map(|q| q.quantized_model_path.clone())
                .unwrap_or_else(|| PathBuf::from(&profile.adapter_path));
            let (_server, endpoint) = LocalLlamaServer::ensure(&serve_model).await?;
            let report = self
                .validate_at(
                    Path::new(&profile.adapter_path),
                    &profile.base_model,
                    &profile.specialist_for,
                    3,
                    &endpoint,
                )
                .await?;
            profile.validation_report = Some(report.clone());
            // Actualizar en registro
            self.profiles.insert(profile.id.clone(), profile.clone());
            Some(report)
        } else {
            None
        };

        Ok((profile, quant_result, val_report))
    }
}

/// Servidor llama.cpp efímero para validación dentro del pipeline.
///
/// Si `LAI_LLAMA_ENDPOINT` ya responde `/health`, no arranca nada. Si no,
/// arranca `llama-server` (binario en `LAI_LLAMA_SERVER_BIN` o `llama-server`
/// del PATH) en un puerto libre de loopback, espera a que esté listo y lo
/// detiene al soltarse. Falla de forma explícita si no puede arrancarlo.
struct LocalLlamaServer {
    child: Option<std::process::Child>,
}

impl LocalLlamaServer {
    /// Devuelve el guard del servidor (si lo arrancó) y el endpoint a usar.
    /// Si ya hay un `LAI_LLAMA_ENDPOINT` vivo, no arranca nada y devuelve ese.
    async fn ensure(model: &Path) -> Result<(Self, String), String> {
        // ¿Ya hay un endpoint configurado y vivo?
        if let Ok(endpoint) = std::env::var("LAI_LLAMA_ENDPOINT") {
            if health_ok(&endpoint).await {
                return Ok((Self { child: None }, endpoint));
            }
        }

        if !model.exists() {
            return Err(format!(
                "No se puede validar: modelo para servir no encontrado: {}",
                model.display()
            ));
        }

        let bin =
            std::env::var("LAI_LLAMA_SERVER_BIN").unwrap_or_else(|_| "llama-server".to_string());
        let port = free_loopback_port()?;
        let endpoint = format!("http://127.0.0.1:{}/v1", port);

        let child = std::process::Command::new(&bin)
            .arg("-m")
            .arg(model)
            .arg("--host")
            .arg("127.0.0.1")
            .arg("--port")
            .arg(port.to_string())
            .arg("-c")
            .arg("4096")
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::null())
            .spawn()
            .map_err(|e| {
                format!(
                    "No se pudo arrancar '{}' para validar: {}. Define LAI_LLAMA_SERVER_BIN o LAI_LLAMA_ENDPOINT.",
                    bin, e
                )
            })?;

        let guard = Self { child: Some(child) };

        // Esperar readiness (hasta ~120 s).
        for _ in 0..240 {
            if health_ok(&endpoint).await {
                return Ok((guard, endpoint));
            }
            tokio::time::sleep(std::time::Duration::from_millis(500)).await;
        }

        Err(format!(
            "llama-server no respondió en {} tras 120 s",
            endpoint
        ))
    }
}

impl Drop for LocalLlamaServer {
    fn drop(&mut self) {
        if let Some(child) = &mut self.child {
            let _ = child.kill();
            let _ = child.wait();
        }
    }
}

async fn health_ok(endpoint: &str) -> bool {
    // llama-server expone `/health` en la raíz; el endpoint de lai termina en
    // `/v1`, así que se prueba la raíz y también `/v1/health` por compatibilidad.
    let base = endpoint.trim_end_matches('/');
    let root = base.strip_suffix("/v1").unwrap_or(base);
    let client = reqwest::Client::new();
    for url in [format!("{root}/health"), format!("{base}/health")] {
        if let Ok(resp) = client
            .get(&url)
            .timeout(std::time::Duration::from_secs(2))
            .send()
            .await
        {
            if resp.status().is_success() {
                return true;
            }
        }
    }
    false
}

fn free_loopback_port() -> Result<u16, String> {
    let listener = std::net::TcpListener::bind("127.0.0.1:0")
        .map_err(|e| format!("No se pudo reservar un puerto local: {}", e))?;
    let port = listener.local_addr().map_err(|e| e.to_string())?.port();
    Ok(port)
}

impl Default for SpecialistRegistry {
    fn default() -> Self {
        Self::new()
    }
}

/// Extensión de especialista para el registro de modelos.
/// REQ-013
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct SpecialistExtension {
    pub adapter_path: Option<String>,
    pub specialist_for: Vec<TaskClass>,
    pub quantization: Option<String>,
    pub validation_report: Option<ValidationReport>,
}

impl SpecialistExtension {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn is_specialist(&self) -> bool {
        self.adapter_path.is_some() && !self.specialist_for.is_empty()
    }

    pub fn supports(&self, task_class: &TaskClass) -> bool {
        self.specialist_for.contains(task_class)
    }
}

/// Configuración de entrenamiento de especialista.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SpecialistTrainConfig {
    pub base_model_path: String,
    pub adapter_output: String,
    pub data_path: String,
    pub lora_config: SpecialistLoRAConfig,
    pub specialist_for: Vec<TaskClass>,
    pub validation_data_path: Option<String>,
    pub log_interval: usize,
    pub save_interval: usize,
}

impl Default for SpecialistTrainConfig {
    fn default() -> Self {
        Self {
            base_model_path: String::new(),
            adapter_output: String::from("adapter.safetensors"),
            data_path: String::from("train.jsonl"),
            lora_config: SpecialistLoRAConfig::default(),
            specialist_for: vec![],
            validation_data_path: None,
            log_interval: 10,
            save_interval: 1,
        }
    }
}

/// Configuración LoRA para specialist.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SpecialistLoRAConfig {
    pub rank: usize,
    pub alpha: f32,
    pub dropout: f32,
    pub target_modules: Vec<String>,
    pub learning_rate: f32,
    pub epochs: usize,
    pub batch_size: usize,
    pub qlora: bool,
    pub gradient_accumulation_steps: usize,
    pub max_seq_length: usize,
    pub warmup_steps: usize,
    pub weight_decay: f32,
    pub seed: u64,
    // FIM mid-training (Sugerencia 2): habilitar Fill-in-the-Middle mid-training
    // como fase previa al LoRA/QLoRA.
    pub fim_mid_training: bool,
    /// Ratio de muestras FIM en los datos (0.0-1.0). Default: 0.0 (sin FIM).
    pub fim_ratio: f32,
    /// Tokens FIM específicos (default: tokens Qwen/Gemma/Llama estándar).
    pub fim_prefix_token: Option<String>,
    pub fim_middle_token: Option<String>,
    pub fim_suffix_token: Option<String>,
}

impl Default for SpecialistLoRAConfig {
    fn default() -> Self {
        // Receta estándar QLoRA (Thinking Machines "LoRA Without Regret", 2025-09):
        // - target_modules: all-linear (atención + MLP), rank 16-32, alpha = 2*rank
        // - learning_rate 2e-4 para QLoRA, batch effectivo ≤ 32
        // - Solo aumentar rank cuando haya underfitting medido en eval held-out
        Self {
            rank: 16,
            alpha: 32.0, // alpha = 2 * rank (receta estándar)
            dropout: 0.05,
            // Receta estándar: all-linear (atención + MLP)
            target_modules: vec![
                "q_proj".to_string(),
                "k_proj".to_string(),
                "v_proj".to_string(),
                "o_proj".to_string(),
                "gate_proj".to_string(),
                "up_proj".to_string(),
                "down_proj".to_string(),
            ],
            learning_rate: 2e-4,
            epochs: 3,
            batch_size: 1,
            qlora: false,
            gradient_accumulation_steps: 16, // batch efectivo = 16
            max_seq_length: 2048,
            warmup_steps: 100,
            weight_decay: 0.01,
            seed: 42,
            fim_mid_training: false,
            fim_ratio: 0.0,
            fim_prefix_token: None,
            fim_middle_token: None,
            fim_suffix_token: None,
        }
    }
}

/// Configuración de cuantización de especialista.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SpecialistQuantizeConfig {
    pub method: QuantMethod,
    /// Tipo GGUF real (`Q4_K_M`, `Q8_0`, `F16`...). Si está vacío se deriva de `bits`.
    pub quant_type: String,
    pub bits: u8,
    pub group_size: usize,
    pub model_path: String,
    pub output_path: String,
    pub calib_path: Option<String>,
    pub calib_samples: usize,
    pub version: String,
}

impl Default for SpecialistQuantizeConfig {
    fn default() -> Self {
        Self {
            method: QuantMethod::AWQ,
            quant_type: String::new(),
            bits: 4,
            group_size: 128,
            model_path: String::new(),
            output_path: String::new(),
            calib_path: None,
            calib_samples: 512,
            version: "llama.cpp".to_string(),
        }
    }
}

/// Comandos CLI para gestión de especialistas.
/// REQ-013, REQ-015, REQ-016
#[derive(clap::Subcommand, Debug)]
pub enum SpecialistCommands {
    /// Listar especialistas registrados
    List {
        #[arg(help = "Filtrar por clase de tarea", long, value_delimiter = ',')]
        class: Option<Vec<String>>,
    },
    /// Registrar un nuevo especialista
    Register {
        #[arg(help = "ID del especialista")]
        id: String,
        #[arg(help = "Modelo base")]
        base_model: String,
        #[arg(help = "Ruta al adaptador")]
        adapter_path: String,
        #[arg(help = "Método de cuantización: AWQ, GPTQ, QLoRA, none")]
        quantization: String,
        #[arg(help = "Clases de tarea (ej: CodeEdit,Verification)")]
        specialist_for: Vec<String>,
        #[arg(
            long,
            help = "Informe JSON de `lai forgetting-audit`; obligatorio para adaptadores QLoRA/LoRA (REQ-048)"
        )]
        forgetting_audit: Option<String>,
    },
    /// Validar un especialista
    Validate {
        #[arg(help = "ID del especialista")]
        id: String,
        #[arg(help = "Ruta al adaptador")]
        adapter_path: String,
        #[arg(help = "Modelo base")]
        base_model: String,
        #[arg(help = "Clases de tarea", long, value_delimiter = ',')]
        task_classes: Vec<String>,
        #[arg(help = "Número de ejecuciones", long, default_value = "5")]
        n_runs: u32,
    },
    /// Cuantizar un modelo a GGUF con llama-quantize
    Quantize {
        #[arg(help = "Ruta al modelo")]
        model_path: String,
        #[arg(help = "Ruta de salida")]
        output_path: String,
        #[arg(help = "Etiqueta de método: awq o gptq (compatibilidad)")]
        method: String,
        #[arg(help = "Bits (4/8)", long, default_value = "4")]
        bits: u8,
        #[arg(help = "Tipo GGUF real: Q4_K_M, Q5_K_M, Q8_0, F16...", long)]
        quant_type: Option<String>,
        #[arg(help = "Group size", long, default_value = "128")]
        group_size: usize,
        #[arg(help = "Ruta a datos de calibración", long)]
        calib_path: Option<String>,
        #[arg(help = "Muestras de calibración", long, default_value = "512")]
        calib_samples: usize,
    },
    /// Entrenar LoRA/QLoRA
    Train {
        #[arg(help = "Ruta al modelo base")]
        base_model_path: String,
        #[arg(help = "Ruta de salida del adaptador")]
        adapter_output: String,
        #[arg(help = "Ruta a datos de entrenamiento (JSONL)")]
        data_path: String,
        #[arg(help = "Usar QLoRA", long)]
        qlora: bool,
        #[arg(
            help = "Rank LoRA (receta estándar: 16-32; solo subir si hay underfitting medido)",
            long,
            default_value = "16"
        )]
        rank: usize,
        #[arg(
            help = "Alpha (receta estándar: alpha = 2*rank)",
            long,
            default_value = "32"
        )]
        alpha: f32,
        #[arg(help = "Epochs", long, default_value = "3")]
        epochs: usize,
        #[arg(
            help = "Batch size (receta estándar: batch efectivo ≤ 32)",
            long,
            default_value = "1"
        )]
        batch_size: usize,
        #[arg(
            help = "Contexto de entrenamiento (c=b=ub). Con el build 12578 y \
                    modelos pequeños, 512 aborta con GGML_ASSERT(ndata > 0); \
                    256 completa. Sube solo si tu binario/modelo lo soporta.",
            long,
            default_value = "256"
        )]
        max_seq_length: usize,
        #[arg(
            help = "Learning rate (receta estándar QLoRA: 2e-4)",
            long,
            default_value = "2e-4"
        )]
        learning_rate: f32,
        #[arg(
            help = "Clases de tarea (ej: CodeEdit,Verification)",
            long,
            value_delimiter = ','
        )]
        specialist_for: Vec<String>,
        #[arg(help = "Ruta a datos de validación", long)]
        validation_data: Option<String>,
        // FIM mid-training (Sugerencia 2)
        #[arg(help = "Habilitar FIM mid-training (Fill-in-the-Middle)", long)]
        fim_mid_training: bool,
        #[arg(help = "Ratio de muestras FIM (0.0-1.0)", long, default_value = "0.0")]
        fim_ratio: f32,
        #[arg(help = "Token FIM prefix", long)]
        fim_prefix_token: Option<String>,
        #[arg(help = "Token FIM middle", long)]
        fim_middle_token: Option<String>,
        #[arg(help = "Token FIM suffix", long)]
        fim_suffix_token: Option<String>,
    },
    /// Sintetizar datos de entrenamiento verificados por contrato (rejection sampling)
    Synthesize {
        #[arg(help = "JSONL de tareas: {\"id\",\"task\",\"contract\":[\"f(x) == y\"]}")]
        tasks_path: String,
        #[arg(help = "Directorio de salida (train.jsonl, val.jsonl, manifest.json)")]
        output_dir: String,
        #[arg(long, help = "Modelo local que genera los candidatos")]
        model: String,
        #[arg(
            long,
            default_value = "http://localhost:11434/v1",
            help = "Base URL local"
        )]
        base_url: String,
        #[arg(long, default_value = "4", help = "Candidatos por tarea")]
        candidates: usize,
        #[arg(long, default_value = "0.15", help = "Fracción de validación (0-1)")]
        val_fraction: f64,
        #[arg(long, default_value = "42", help = "Semilla del split determinista")]
        seed: u64,
        #[arg(
            long,
            default_value = "2",
            help = "Máximo de muestras aceptadas por tarea"
        )]
        max_per_task: usize,
        #[arg(
            long,
            help = "Descomponer el contrato en sub-objetivos cuando la tarea completa falla"
        )]
        decompose: bool,
    },
    /// Pipeline completo: train -> quantize -> validate
    Pipeline {
        #[arg(help = "Ruta al modelo base")]
        base_model_path: String,
        #[arg(help = "Ruta a datos de entrenamiento (JSONL)")]
        data_path: String,
        #[arg(help = "Ruta de salida del adaptador")]
        adapter_output: String,
        #[arg(help = "Ruta de salida del modelo cuantizado")]
        quant_output: String,
        #[arg(help = "Usar QLoRA", long)]
        qlora: bool,
        #[arg(
            help = "Rank LoRA (receta estándar: 16-32; solo subir si hay underfitting medido)",
            long,
            default_value = "16"
        )]
        rank: usize,
        #[arg(help = "Epochs de entrenamiento", long, default_value = "1")]
        epochs: usize,
        #[arg(
            help = "Contexto de entrenamiento (c=b=ub). Con el build 12578 y \
                    modelos pequeños, 512 aborta con GGML_ASSERT(ndata > 0); \
                    256 completa. Sube solo si tu binario/modelo lo soporta.",
            long,
            default_value = "256"
        )]
        max_seq_length: usize,
        #[arg(
            help = "Etiqueta de método: awq o gptq (compatibilidad)",
            long,
            default_value = "awq"
        )]
        quant_method: String,
        #[arg(help = "Tipo GGUF real: Q4_K_M, Q8_0, F16...", long)]
        quant_type: Option<String>,
        #[arg(help = "Bits cuantización", long, default_value = "4")]
        quant_bits: u8,
        #[arg(help = "Clases de tarea", long, value_delimiter = ',')]
        specialist_for: Vec<String>,
        // FIM mid-training (Sugerencia 2)
        #[arg(help = "Habilitar FIM mid-training (Fill-in-the-Middle)", long)]
        fim_mid_training: bool,
        #[arg(help = "Ratio de muestras FIM (0.0-1.0)", long, default_value = "0.0")]
        fim_ratio: f32,
        #[arg(help = "Token FIM prefix", long)]
        fim_prefix_token: Option<String>,
        #[arg(help = "Token FIM middle", long)]
        fim_middle_token: Option<String>,
        #[arg(help = "Token FIM suffix", long)]
        fim_suffix_token: Option<String>,
    },
}

/// Ejecutar comando de especialista.
/// Carga un `AuditReport` serializado por `lai forgetting-audit --json`.
fn load_audit_report(path: &str) -> Result<crate::forgetting_audit::AuditReport, String> {
    let text = std::fs::read_to_string(path)
        .map_err(|e| format!("no se pudo leer el informe de auditoría {path}: {e}"))?;
    serde_json::from_str(&text).map_err(|e| format!("{path} no es un AuditReport válido: {e}"))
}

pub async fn cmd_specialist(command: SpecialistCommands) {
    let mut registry = SpecialistRegistry::new();

    // Cargar registro existente si existe
    let registry_path = PathBuf::from("specialist_registry.json");
    if registry_path.exists() {
        let content = std::fs::read_to_string(&registry_path).unwrap_or_default();
        if let Ok(profiles) = serde_json::from_str::<BTreeMap<String, SpecialistProfile>>(&content)
        {
            registry.profiles = profiles;
        }
    }

    match command {
        SpecialistCommands::List { class } => {
            let profiles = if let Some(classes) = class {
                let mut result = Vec::new();
                for c in classes {
                    if let Ok(tc) = parse_task_class(&c) {
                        result.extend(registry.list_for_task_class(&tc));
                    }
                }
                result
            } else {
                registry.list()
            };

            if profiles.is_empty() {
                println!("No hay especialistas registrados.");
            } else {
                for p in profiles {
                    println!("ID: {}", p.id);
                    println!("  Base: {}", p.base_model);
                    println!("  Adapter: {}", p.adapter_path);
                    println!("  Quant: {}", p.quantization);
                    println!("  For: {:?}", p.specialist_for);
                    if let Some(v) = &p.validation_report {
                        println!(
                            "  Validation: passed={}, acc={:.2}, latency={}ms",
                            v.passed, v.accuracy, v.latency_ms_avg
                        );
                    }
                    println!();
                }
            }
        }
        SpecialistCommands::Register {
            id,
            base_model,
            adapter_path,
            quantization,
            specialist_for,
            forgetting_audit,
        } => {
            let task_classes: Vec<TaskClass> = specialist_for
                .iter()
                .filter_map(|s| parse_task_class(s).ok())
                .collect();

            let is_trained = matches!(quantization.as_str(), "QLoRA" | "LoRA");
            let profile = SpecialistProfile {
                id,
                base_model,
                adapter_path,
                quantization,
                specialist_for: task_classes,
                validation_report: None,
                created_at: chrono::Utc::now().to_rfc3339(),
                lora_config: None,
                forgetting_audit: None,
            };

            let result = match forgetting_audit {
                Some(path) => match load_audit_report(&path) {
                    Ok(report) => registry.register_trained(profile, &report),
                    Err(e) => Err(e),
                },
                None if is_trained => Err(
                    "un adaptador QLoRA/LoRA requiere auditoría de olvido: pasa \
                     --forgetting-audit con el JSON de `lai forgetting-audit` (REQ-048)"
                        .to_string(),
                ),
                None => registry.register(profile),
            };

            match result {
                Ok(_) => {
                    save_registry(&registry);
                    println!("Especialista registrado correctamente.");
                }
                Err(e) => {
                    eprintln!("Error: {}", e);
                    std::process::exit(2);
                }
            }
        }
        SpecialistCommands::Validate {
            id: _,
            adapter_path,
            base_model,
            task_classes,
            n_runs,
        } => {
            let task_classes: Vec<TaskClass> = task_classes
                .iter()
                .filter_map(|s| parse_task_class(s).ok())
                .collect();

            match registry
                .validate_specialist_real(
                    Path::new(&adapter_path),
                    &base_model,
                    &task_classes,
                    n_runs,
                )
                .await
            {
                Ok(report) => {
                    println!("Validación completada:");
                    println!("  Passed: {}", report.passed);
                    println!("  Accuracy: {:.2}", report.accuracy);
                    println!("  Latency avg: {}ms", report.latency_ms_avg);
                    println!("  Memory: {}MB", report.memory_mb);
                    println!("  Details:\n{}", report.details);
                }
                Err(e) => eprintln!("Error validando: {}", e),
            }
        }
        SpecialistCommands::Quantize {
            model_path,
            output_path,
            method,
            bits,
            quant_type,
            group_size,
            calib_path,
            calib_samples,
        } => {
            let quant_method = match method.to_lowercase().as_str() {
                "awq" => QuantMethod::AWQ,
                "gptq" => QuantMethod::GPTQ,
                _ => {
                    eprintln!("Método inválido: {} (use awq o gptq)", method);
                    return;
                }
            };

            let config = SpecialistQuantizeConfig {
                method: quant_method,
                quant_type: quant_type.unwrap_or_default(),
                bits,
                group_size,
                model_path,
                output_path,
                calib_path,
                calib_samples,
                version: "llama.cpp".to_string(),
            };

            match registry.quantize_specialist(config) {
                Ok(result) => {
                    println!("Cuantización completada:");
                    println!("  Modelo: {}", result.quantized_model_path.display());
                    println!("  Tipo GGUF: {}", result.quant_type);
                    println!("  Ratio compresión: {:.2}x", result.compression_ratio);
                    println!("  Tamaño original: {}MB", result.original_size_mb);
                    println!("  Tamaño cuantizado: {}MB", result.quantized_size_mb);
                    println!("  Duración: {}s", result.duration_secs);
                }
                Err(e) => eprintln!("Error cuantizando: {}", e),
            }
        }
        SpecialistCommands::Synthesize {
            tasks_path,
            output_dir,
            model,
            base_url,
            candidates,
            val_fraction,
            seed,
            max_per_task,
            decompose,
        } => {
            cmd_synthesize(
                &tasks_path,
                &output_dir,
                &model,
                &base_url,
                candidates,
                val_fraction,
                seed,
                max_per_task,
                decompose,
            )
            .await;
        }
        SpecialistCommands::Train {
            base_model_path,
            adapter_output,
            data_path,
            qlora,
            rank,
            alpha,
            epochs,
            batch_size,
            max_seq_length,
            learning_rate,
            specialist_for,
            validation_data,
            fim_mid_training,
            fim_ratio,
            fim_prefix_token,
            fim_middle_token,
            fim_suffix_token,
        } => {
            // Fallar ANTES de entrenar: sin clases de tarea el registro rechaza
            // el perfil al final y se pierden horas de cómputo (bug observado el
            // 2026-12-09: 16 min de entrenamiento tirados por este motivo).
            if specialist_for.is_empty() {
                eprintln!(
                    "Error: falta --specialist-for. Indica al menos una clase de tarea \
                     (ej: --specialist-for CodeEdit). Sin ella el adaptador no se puede \
                     registrar y el entrenamiento se descartaría."
                );
                std::process::exit(2);
            }
            let task_classes: Vec<TaskClass> = specialist_for
                .iter()
                .filter_map(|s| parse_task_class(s).ok())
                .collect();
            let unknown: Vec<&String> = specialist_for
                .iter()
                .filter(|s| parse_task_class(s).is_err())
                .collect();
            if !unknown.is_empty() {
                eprintln!(
                    "Error: clase(s) de tarea desconocida(s): {unknown:?}. \
                     Válidas: CodeEdit, Verification, General, etc."
                );
                std::process::exit(2);
            }

            let config = SpecialistTrainConfig {
                base_model_path,
                adapter_output,
                data_path,
                lora_config: SpecialistLoRAConfig {
                    rank,
                    alpha,
                    dropout: 0.05,
                    target_modules: vec![
                        "q_proj".to_string(),
                        "k_proj".to_string(),
                        "v_proj".to_string(),
                        "o_proj".to_string(),
                        "gate_proj".to_string(),
                        "up_proj".to_string(),
                        "down_proj".to_string(),
                    ],
                    learning_rate,
                    epochs,
                    batch_size,
                    qlora,
                    gradient_accumulation_steps: 16,
                    max_seq_length,
                    warmup_steps: 100,
                    weight_decay: 0.01,
                    seed: 42,
                    fim_mid_training,
                    fim_ratio,
                    fim_prefix_token,
                    fim_middle_token,
                    fim_suffix_token,
                },
                specialist_for: task_classes,
                validation_data_path: validation_data,
                log_interval: 10,
                save_interval: 1,
            };

            match registry.train_specialist(config).await {
                Ok(profile) => {
                    save_registry(&registry);
                    println!("Entrenamiento completado:");
                    println!("  ID: {}", profile.id);
                    println!("  Adaptador: {}", profile.adapter_path);
                    println!("  Base: {}", profile.base_model);
                }
                Err(e) => eprintln!("Error entrenando: {}", e),
            }
        }
        SpecialistCommands::Pipeline {
            base_model_path,
            data_path,
            adapter_output,
            quant_output,
            qlora,
            rank,
            epochs,
            max_seq_length,
            quant_method,
            quant_type,
            quant_bits,
            specialist_for,
            fim_mid_training,
            fim_ratio,
            fim_prefix_token,
            fim_middle_token,
            fim_suffix_token,
        } => {
            let task_classes: Vec<TaskClass> = specialist_for
                .iter()
                .filter_map(|s| parse_task_class(s).ok())
                .collect();

            let train_config = SpecialistTrainConfig {
                base_model_path: base_model_path.clone(),
                adapter_output: adapter_output.clone(),
                data_path: data_path.clone(),
                lora_config: SpecialistLoRAConfig {
                    rank,
                    alpha: 32.0,
                    dropout: 0.05,
                    target_modules: vec![
                        "q_proj".to_string(),
                        "k_proj".to_string(),
                        "v_proj".to_string(),
                        "o_proj".to_string(),
                        "gate_proj".to_string(),
                        "up_proj".to_string(),
                        "down_proj".to_string(),
                    ],
                    learning_rate: 2e-4,
                    epochs,
                    batch_size: 1,
                    qlora,
                    gradient_accumulation_steps: 16,
                    max_seq_length,
                    warmup_steps: 100,
                    weight_decay: 0.01,
                    seed: 42,
                    fim_mid_training,
                    fim_ratio,
                    fim_prefix_token: fim_prefix_token.clone(),
                    fim_middle_token: fim_middle_token.clone(),
                    fim_suffix_token: fim_suffix_token.clone(),
                },
                specialist_for: task_classes.clone(),
                validation_data_path: None,
                log_interval: 10,
                save_interval: 1,
            };

            let quant_method = match quant_method.to_lowercase().as_str() {
                "awq" => QuantMethod::AWQ,
                "gptq" => QuantMethod::GPTQ,
                _ => {
                    eprintln!("Método inválido: {} (use awq o gptq)", quant_method);
                    return;
                }
            };

            let quant_config = SpecialistQuantizeConfig {
                method: quant_method,
                quant_type: quant_type.unwrap_or_default(),
                bits: quant_bits,
                group_size: 128,
                model_path: adapter_output.clone(),
                output_path: quant_output,
                calib_path: None,
                calib_samples: 512,
                version: "llama.cpp".to_string(),
            };

            match registry
                .full_pipeline(train_config, Some(quant_config), true)
                .await
            {
                Ok((profile, quant_result, val_report)) => {
                    save_registry(&registry);
                    println!("Pipeline completado:");
                    println!("  Especialista: {}", profile.id);
                    if let Some(qr) = quant_result {
                        println!(
                            "  Cuantizado: {} (ratio {:.2}x)",
                            qr.quantized_model_path.display(),
                            qr.compression_ratio
                        );
                    }
                    if let Some(vr) = val_report {
                        println!("  Validación: passed={}, acc={:.2}", vr.passed, vr.accuracy);
                    }
                }
                Err(e) => eprintln!("Error en pipeline: {}", e),
            }
        }
    }
}

/// Parsea string a TaskClass.
fn parse_task_class(s: &str) -> Result<TaskClass, String> {
    match s.to_lowercase().as_str() {
        "codeedit" | "code_edit" => Ok(TaskClass::CodeEdit),
        "verification" => Ok(TaskClass::Verification),
        "planning" => Ok(TaskClass::Planning),
        "decomposition" => Ok(TaskClass::Decomposition),
        "codereview" | "code_review" => Ok(TaskClass::CodeReview),
        "summarization" => Ok(TaskClass::Summarization),
        "extraction" => Ok(TaskClass::Extraction),
        "classification" => Ok(TaskClass::Classification),
        "toolcalling" | "tool_calling" => Ok(TaskClass::ToolCalling),
        "general" => Ok(TaskClass::General),
        _ => Err(format!("TaskClass desconocida: {}", s)),
    }
}

/// Guarda el registro de especialistas.
fn save_registry(registry: &SpecialistRegistry) {
    let profiles_map: BTreeMap<String, SpecialistProfile> = registry.profiles.clone();
    let json = serde_json::to_string_pretty(&profiles_map).unwrap_or_default();
    let _ = std::fs::write("specialist_registry.json", json);
}

/// Generador que usa un LLM local (Ollama/llama.cpp) para sintetizar datos.
struct LlmGenerator {
    client: crate::llm::LlmClient,
}

#[async_trait::async_trait]
impl crate::specialist_data::CandidateGenerator for LlmGenerator {
    async fn generate(&self, prompt: &str) -> anyhow::Result<String> {
        // `/no_think` evita que los modelos con razonamiento gasten el turno
        // pensando en vez de emitiendo código.
        let content = self
            .client
            .chat(&format!("/no_think {prompt}"))
            .await
            .map_err(|e| anyhow::anyhow!("generación fallida: {e}"))?;
        Ok(extract_python_block(&content))
    }
}

/// Extrae el bloque de código de una respuesta; si no hay vallas, devuelve el
/// texto tal cual (el contrato decidirá si sirve).
fn extract_python_block(content: &str) -> String {
    if let Some(start) = content.find("```python") {
        let after = &content[start + "```python".len()..];
        if let Some(end) = after.find("```") {
            return after[..end].trim().to_string();
        }
    }
    if let Some(start) = content.find("```") {
        let after = &content[start + 3..];
        if let Some(end) = after.find("```") {
            let body = after[..end].trim();
            // Quita una posible etiqueta de lenguaje en la primera línea.
            if let Some((first, rest)) = body.split_once('\n') {
                if !first.contains(' ') && first.chars().all(|c| c.is_alphanumeric()) {
                    return rest.trim().to_string();
                }
            }
            return body.to_string();
        }
    }
    content.trim().to_string()
}

/// `lai specialist synthesize`: genera datos SOLO de candidatos que pasan el
/// contrato. Un modelo débil produce menos datos, no datos peores.
#[allow(clippy::too_many_arguments)]
async fn cmd_synthesize(
    tasks_path: &str,
    output_dir: &str,
    model: &str,
    base_url: &str,
    candidates: usize,
    val_fraction: f64,
    seed: u64,
    max_per_task: usize,
    decompose: bool,
) {
    use crate::specialist_data::{load_tasks, synthesize, synthesize_decomposed, SynthesisConfig};

    let tasks = match load_tasks(std::path::Path::new(tasks_path)) {
        Ok(t) => t,
        Err(e) => {
            eprintln!("No se pudieron cargar las tareas: {e}");
            std::process::exit(1);
        }
    };
    if tasks.is_empty() {
        eprintln!("El archivo de tareas está vacío: {tasks_path}");
        std::process::exit(1);
    }

    let config = SynthesisConfig {
        candidates_per_task: candidates.max(1),
        val_fraction: val_fraction.clamp(0.0, 1.0),
        seed,
        max_accepted_per_task: max_per_task.max(1),
    };
    let generator = LlmGenerator {
        client: crate::llm::LlmClient::new(base_url.to_string(), model.to_string()),
    };

    println!(
        "Sintetizando {} tareas con {} ({} candidatos/tarea)…",
        tasks.len(),
        model,
        config.candidates_per_task
    );

    let outcome = if decompose {
        synthesize_decomposed(
            &tasks,
            &config,
            &generator,
            std::path::Path::new(output_dir),
        )
        .await
    } else {
        synthesize(
            &tasks,
            &config,
            &generator,
            std::path::Path::new(output_dir),
        )
        .await
    };
    match outcome {
        Ok(report) => {
            println!("Tareas:              {}", report.tasks);
            println!("Candidatos generados: {}", report.candidates_generated);
            println!("Aceptados (contrato): {}", report.accepted);
            println!("Rechazados:           {}", report.rejected);
            println!("Duplicados:           {}", report.duplicates_removed);
            println!("Decontaminados:       {}", report.decontaminated);
            println!("train.jsonl:          {}", report.train_samples);
            println!("val.jsonl:            {}", report.val_samples);
            println!(
                "Tasa de aceptación:   {:.1}%",
                report.acceptance_rate * 100.0
            );
            println!("train_sha256:         {}", report.train_sha256);
            println!("Manifiesto:           {output_dir}/manifest.json");

            for t in &report.per_task {
                if t.accepted == 0 && !t.discard_reasons.is_empty() {
                    println!(
                        "  ⚠ {}: 0/{} aceptados — {}",
                        t.task_id,
                        t.attempts,
                        t.discard_reasons.join("; ")
                    );
                }
            }

            if report.accepted == 0 && report.sub_goal_samples == 0 {
                eprintln!(
                    "\n❌ Ningún candidato superó su contrato: no se generó dataset. \
                     Un dataset vacío es mejor que uno con datos incorrectos."
                );
                std::process::exit(1);
            }
        }
        Err(e) => {
            eprintln!("Síntesis fallida: {e}");
            std::process::exit(1);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::routing::TaskClass;

    #[test]
    fn specialist_registry_register() {
        let mut registry = SpecialistRegistry::new();
        let profile = SpecialistProfile {
            id: "test-specialist".to_string(),
            base_model: "qwen3-8b".to_string(),
            adapter_path: "/path/to/adapter".to_string(),
            quantization: "QLoRA".to_string(),
            specialist_for: vec![TaskClass::CodeEdit],
            validation_report: None,
            created_at: chrono::Utc::now().to_rfc3339(),
            lora_config: None,
            forgetting_audit: None,
        };
        assert!(registry.register(profile).is_ok());
        assert!(registry.get("test-specialist").is_some());
    }

    #[test]
    fn specialist_registry_duplicate_rejected() {
        let mut registry = SpecialistRegistry::new();
        let profile = SpecialistProfile {
            id: "dup".to_string(),
            base_model: "m".to_string(),
            adapter_path: "/p".to_string(),
            quantization: "QLoRA".to_string(),
            specialist_for: vec![TaskClass::CodeEdit],
            validation_report: None,
            created_at: chrono::Utc::now().to_rfc3339(),
            lora_config: None,
            forgetting_audit: None,
        };
        registry.register(profile.clone()).unwrap();
        assert!(registry.register(profile).is_err());
    }

    #[test]
    fn specialist_registry_empty_specialist_for_rejected() {
        let mut registry = SpecialistRegistry::new();
        let profile = SpecialistProfile {
            id: "empty".to_string(),
            base_model: "m".to_string(),
            adapter_path: "/p".to_string(),
            quantization: "QLoRA".to_string(),
            specialist_for: vec![],
            validation_report: None,
            created_at: chrono::Utc::now().to_rfc3339(),
            lora_config: None,
            forgetting_audit: None,
        };
        assert!(registry.register(profile).is_err());
    }

    #[test]
    fn specialist_registry_invalid_quantization_rejected() {
        let mut registry = SpecialistRegistry::new();
        let profile = SpecialistProfile {
            id: "invalid".to_string(),
            base_model: "m".to_string(),
            adapter_path: "/p".to_string(),
            quantization: "INVALID".to_string(),
            specialist_for: vec![TaskClass::CodeEdit],
            validation_report: None,
            created_at: chrono::Utc::now().to_rfc3339(),
            lora_config: None,
            forgetting_audit: None,
        };
        assert!(registry.register(profile).is_err());
    }

    #[test]
    fn specialist_registry_list_for_task_class() {
        let mut registry = SpecialistRegistry::new();
        let profile1 = SpecialistProfile {
            id: "s1".to_string(),
            base_model: "m".to_string(),
            adapter_path: "/p1".to_string(),
            quantization: "QLoRA".to_string(),
            specialist_for: vec![TaskClass::CodeEdit],
            validation_report: None,
            created_at: chrono::Utc::now().to_rfc3339(),
            lora_config: None,
            forgetting_audit: None,
        };
        let profile2 = SpecialistProfile {
            id: "s2".to_string(),
            base_model: "m".to_string(),
            adapter_path: "/p2".to_string(),
            quantization: "AWQ".to_string(),
            specialist_for: vec![TaskClass::Verification],
            validation_report: None,
            created_at: chrono::Utc::now().to_rfc3339(),
            lora_config: None,
            forgetting_audit: None,
        };
        registry.register(profile1).unwrap();
        registry.register(profile2).unwrap();

        let code_edit = registry.list_for_task_class(&TaskClass::CodeEdit);
        assert_eq!(code_edit.len(), 1);
        assert_eq!(code_edit[0].id, "s1");

        let verification = registry.list_for_task_class(&TaskClass::Verification);
        assert_eq!(verification.len(), 1);
        assert_eq!(verification[0].id, "s2");
    }

    #[test]
    fn specialist_extension_is_specialist() {
        let mut ext = SpecialistExtension::new();
        assert!(!ext.is_specialist());
        ext.adapter_path = Some("/path".to_string());
        ext.specialist_for = vec![TaskClass::CodeEdit];
        assert!(ext.is_specialist());
    }

    #[test]
    fn specialist_extension_supports() {
        let mut ext = SpecialistExtension::new();
        ext.specialist_for = vec![TaskClass::CodeEdit, TaskClass::Verification];
        assert!(ext.supports(&TaskClass::CodeEdit));
        assert!(ext.supports(&TaskClass::Verification));
        assert!(!ext.supports(&TaskClass::Planning));
    }

    #[test]
    fn valid_quantizations() {
        for q in ["AWQ", "GPTQ", "QLoRA", "LoRA", "none"] {
            let mut registry = SpecialistRegistry::new();
            let profile = SpecialistProfile {
                id: "t".to_string(),
                base_model: "m".to_string(),
                adapter_path: "/p".to_string(),
                quantization: q.to_string(),
                specialist_for: vec![TaskClass::CodeEdit],
                validation_report: None,
                created_at: chrono::Utc::now().to_rfc3339(),
                lora_config: None,
                forgetting_audit: None,
            };
            assert!(
                registry.register(profile).is_ok(),
                "Quantization {} should be valid",
                q
            );
        }
    }

    #[test]
    fn validation_report_serialization() {
        let report = ValidationReport {
            passed: true,
            accuracy: 0.95,
            latency_ms_avg: 100,
            memory_mb: 512,
            details: "OK".to_string(),
            validated_at: chrono::Utc::now().to_rfc3339(),
        };
        let json = serde_json::to_string(&report).unwrap();
        assert!(json.contains("passed"));
        assert!(json.contains("accuracy"));
    }

    #[test]
    fn lora_config_defaults() {
        let config = SpecialistLoRAConfig::default();
        assert_eq!(config.rank, 16);
        assert_eq!(config.alpha, 32.0);
        assert_eq!(config.dropout, 0.05);
        assert!(!config.qlora);
    }

    #[test]
    fn lora_config_custom() {
        let config = SpecialistLoRAConfig {
            rank: 8,
            alpha: 16.0,
            qlora: true,
            ..Default::default()
        };
        assert_eq!(config.rank, 8);
        assert!(config.qlora);
    }

    #[test]
    fn training_config_defaults() {
        let config = SpecialistTrainConfig::default();
        assert_eq!(config.lora_config.rank, 16);
        assert_eq!(config.lora_config.epochs, 3);
        assert_eq!(config.lora_config.batch_size, 1);
    }

    #[test]
    fn quantization_config_defaults() {
        let config = SpecialistQuantizeConfig::default();
        assert_eq!(config.method, QuantMethod::AWQ);
        assert_eq!(config.bits, 4);
        assert_eq!(config.group_size, 128);
    }

    #[test]
    fn quantizer_new() {
        let config = QuantizationConfig::default();
        let quantizer = Quantizer::new(config);
        assert_eq!(
            quantizer.config.method,
            crate::quantization::QuantMethod::AWQ
        );
    }

    #[test]
    fn parse_task_class_valid() {
        assert!(parse_task_class("CodeEdit").is_ok());
        assert!(parse_task_class("Verification").is_ok());
        assert!(parse_task_class("code_edit").is_ok());
    }

    #[test]
    fn parse_task_class_invalid() {
        assert!(parse_task_class("InvalidClass").is_err());
    }

    fn audit_profile(id: &str) -> SpecialistProfile {
        SpecialistProfile {
            id: id.to_string(),
            base_model: "qwen3-8b".to_string(),
            adapter_path: "/path/to/adapter".to_string(),
            quantization: "QLoRA".to_string(),
            specialist_for: vec![TaskClass::CodeEdit],
            validation_report: None,
            created_at: chrono::Utc::now().to_rfc3339(),
            lora_config: None,
            forgetting_audit: None,
        }
    }

    fn report(base: bool, adapted: bool, n: usize) -> crate::forgetting_audit::AuditReport {
        let items: Vec<crate::forgetting_audit::ItemOutcome> = (0..n)
            .map(|i| crate::forgetting_audit::ItemOutcome {
                id: format!("i{i}"),
                base_correct: base,
                adapted_correct: adapted,
            })
            .collect();
        crate::forgetting_audit::audit(&items, 1.0)
    }

    #[test]
    fn trained_specialist_requires_deployable_audit() {
        let mut registry = SpecialistRegistry::new();
        // 100 ítems donde el adaptado falla: rechazo, no registro.
        let bad = report(true, false, 100);
        let err = registry
            .register_trained(audit_profile("bad"), &bad)
            .expect_err("un adaptador con olvido debe rechazarse");
        assert!(
            err.contains("auditoría de olvido"),
            "error inesperado: {err}"
        );
        assert!(registry.get("bad").is_none());
    }

    #[test]
    fn trained_specialist_with_clean_audit_is_registered() {
        let mut registry = SpecialistRegistry::new();
        // Base y adaptado idénticos → inconcluyente → tampoco se registra.
        let same = report(true, true, 100);
        assert!(registry
            .register_trained(audit_profile("same"), &same)
            .is_err());

        // Adaptado que rescata 5 de 100 → desplegable.
        let items: Vec<crate::forgetting_audit::ItemOutcome> = (0..100)
            .map(|i| crate::forgetting_audit::ItemOutcome {
                id: format!("i{i}"),
                base_correct: i >= 5,
                adapted_correct: true,
            })
            .collect();
        let good = crate::forgetting_audit::audit(&items, 1.0);
        registry
            .register_trained(audit_profile("good"), &good)
            .expect("un adaptador auditado y desplegable debe registrarse");
        let stored = registry.get("good").expect("debe estar registrado");
        let summary = stored.forgetting_audit.as_ref().expect("resumen guardado");
        assert_eq!(summary.pairs_used, 100);
        assert!(summary.deployable);
    }
}
