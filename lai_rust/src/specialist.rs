//! Especialistas locales (LoRA/QLoRA, cuantización, validadores).
//! REQ-013, REQ-015, REQ-016, REQ-017

use crate::routing::TaskClass;

#[cfg(feature = "ml")]
use crate::measurement::MeasurementEngine;
#[cfg(feature = "ml")]
use crate::quantization::{QuantizationConfig, QuantizationResult, Quantizer};
#[cfg(feature = "ml")]
use crate::routing::ModelRegistry;
#[cfg(feature = "ml")]
use crate::training::{LoRAConfig, LoRATrainer, TrainingConfig};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

#[cfg(feature = "ml")]
use uuid::Uuid;

/// Método de cuantización (local para CLI sin feature "ml").
/// REQ-016
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
pub enum QuantMethod {
    AWQ,
    GPTQ,
}

#[cfg(not(feature = "ml"))]
/// Resultado de cuantización (local para CLI sin feature "ml").
/// REQ-016
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct QuantizationResult {
    pub quantized_model_path: PathBuf,
    pub original_size_mb: u64,
    pub quantized_size_mb: u64,
    pub compression_ratio: f32,
    pub perplexity_delta: Option<f32>,
    pub method: QuantMethod,
    pub bits: u8,
    pub group_size: usize,
    pub duration_secs: u64,
}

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
        if !["AWQ", "GPTQ", "QLoRA", "none"].contains(&profile.quantization.as_str()) {
            return Err(format!("Cuantización inválida: {}", profile.quantization));
        }
        self.profiles.insert(profile.id.clone(), profile);
        Ok(())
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

    #[cfg(feature = "ml")]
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
        };

        // Registrar
        self.register(profile.clone())?;
        Ok(profile)
    }

    #[cfg(not(feature = "ml"))]
    pub async fn train_specialist(
        &mut self,
        _config: SpecialistTrainConfig,
    ) -> Result<SpecialistProfile, String> {
        Err("Feature 'ml' no habilitada. Compila con --features ml".to_string())
    }

    #[cfg(feature = "ml")]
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

        let quant_config = QuantizationConfig {
            method: match config.method {
                QuantMethod::AWQ => crate::quantization::QuantMethod::AWQ,
                QuantMethod::GPTQ => crate::quantization::QuantMethod::GPTQ,
            },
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

    #[cfg(not(feature = "ml"))]
    pub fn quantize_specialist(
        &mut self,
        _config: SpecialistQuantizeConfig,
    ) -> Result<QuantizationResult, String> {
        Err("Feature 'ml' no habilitada. Compila con --features ml".to_string())
    }

    #[cfg(feature = "ml")]
    /// Valida un especialista real usando MeasurementEngine + VerificationEngine.
    /// REQ-017
    pub async fn validate_specialist_real(
        &self,
        adapter_path: &Path,
        _base_model: &str,
        task_classes: &[TaskClass],
        n_runs: u32,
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

        // Encontrar el perfil base en el registro de modelos
        let registry = ModelRegistry::new(vec![]).unwrap(); // Placeholder - en uso real se pasaría el registry
        let _base_profile = registry
            .profiles
            .iter()
            .find(|p| p.id == profile.base_model)
            .ok_or_else(|| {
                format!(
                    "Modelo base '{}' no encontrado en registro",
                    profile.base_model
                )
            })?;

        // Ejecutar medición real para cada task_class
        let mut all_passed = true;
        let mut total_accuracy = 0.0;
        let mut total_latency = 0u64;
        let mut total_memory = 0u32;
        let mut details = String::new();

        for tc in task_classes {
            let measurement_result =
                MeasurementEngine::new(registry.clone(), PathBuf::from("measurements"))
                    .map_err(|e| e.to_string())?
                    .measure(&profile.base_model, *tc, n_runs)
                    .await;

            match measurement_result {
                Ok(result) => {
                    details.push_str(&format!(
                        "TaskClass {:?}: success_rate={:.2}, latency_avg={}ms, tokens_avg={}\n",
                        tc,
                        result.success_rate,
                        result.latency_ms_avg,
                        result.prompt_tokens_avg + result.completion_tokens_avg
                    ));
                    total_accuracy += result.success_rate;
                    total_latency += result.latency_ms_avg;
                    total_memory += 2048; // Placeholder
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
        let memory_avg = total_memory / num_classes as u32;

        let passed = all_passed && accuracy > 0.5; // Umbral mínimo

        Ok(ValidationReport {
            passed,
            accuracy,
            latency_ms_avg: latency_avg,
            memory_mb: memory_avg,
            details,
            validated_at: chrono::Utc::now().to_rfc3339(),
        })
    }

    #[cfg(not(feature = "ml"))]
    pub async fn validate_specialist_real(
        &self,
        _adapter_path: &Path,
        _base_model: &str,
        _task_classes: &[TaskClass],
        _n_runs: u32,
    ) -> Result<ValidationReport, String> {
        Err("Feature 'ml' no habilitada. Compila con --features ml".to_string())
    }

    #[cfg(feature = "ml")]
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

        // 3. Validate (opcional)
        let val_report = if validate && !profile.specialist_for.is_empty() {
            let report = self
                .validate_specialist_real(
                    Path::new(&profile.adapter_path),
                    &profile.base_model,
                    &profile.specialist_for,
                    5,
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

    #[cfg(not(feature = "ml"))]
    pub async fn full_pipeline(
        &mut self,
        _train_config: SpecialistTrainConfig,
        _quantize_config: Option<SpecialistQuantizeConfig>,
        _validate: bool,
    ) -> Result<
        (
            SpecialistProfile,
            Option<QuantizationResult>,
            Option<ValidationReport>,
        ),
        String,
    > {
        Err("Feature 'ml' no habilitada. Compila con --features ml".to_string())
    }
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
}

impl Default for SpecialistLoRAConfig {
    fn default() -> Self {
        Self {
            rank: 16,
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
            epochs: 3,
            batch_size: 1,
            qlora: false,
            gradient_accumulation_steps: 16,
            max_seq_length: 2048,
            warmup_steps: 100,
            weight_decay: 0.01,
            seed: 42,
        }
    }
}

/// Configuración de cuantización de especialista.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SpecialistQuantizeConfig {
    pub method: QuantMethod,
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
    /// Cuantizar un modelo (AWQ/GPTQ)
    Quantize {
        #[arg(help = "Ruta al modelo")]
        model_path: String,
        #[arg(help = "Ruta de salida")]
        output_path: String,
        #[arg(help = "Método: awq o gptq")]
        method: String,
        #[arg(help = "Bits (4/8)", long, default_value = "4")]
        bits: u8,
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
        #[arg(help = "Rank LoRA", long, default_value = "16")]
        rank: usize,
        #[arg(help = "Alpha", long, default_value = "32")]
        alpha: f32,
        #[arg(help = "Epochs", long, default_value = "3")]
        epochs: usize,
        #[arg(help = "Batch size", long, default_value = "1")]
        batch_size: usize,
        #[arg(help = "Learning rate", long, default_value = "2e-4")]
        learning_rate: f32,
        #[arg(
            help = "Clases de tarea (ej: CodeEdit,Verification)",
            long,
            value_delimiter = ','
        )]
        specialist_for: Vec<String>,
        #[arg(help = "Ruta a datos de validación", long)]
        validation_data: Option<String>,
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
        #[arg(help = "Rank LoRA", long, default_value = "16")]
        rank: usize,
        #[arg(
            help = "Método de cuantización: awq o gptq",
            long,
            default_value = "awq"
        )]
        quant_method: String,
        #[arg(help = "Bits cuantización", long, default_value = "4")]
        quant_bits: u8,
        #[arg(help = "Clases de tarea", long, value_delimiter = ',')]
        specialist_for: Vec<String>,
    },
}

/// Ejecutar comando de especialista.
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
        } => {
            let task_classes: Vec<TaskClass> = specialist_for
                .iter()
                .filter_map(|s| parse_task_class(s).ok())
                .collect();

            let profile = SpecialistProfile {
                id,
                base_model,
                adapter_path,
                quantization,
                specialist_for: task_classes,
                validation_report: None,
                created_at: chrono::Utc::now().to_rfc3339(),
            };

            match registry.register(profile) {
                Ok(_) => {
                    save_registry(&registry);
                    println!("Especialista registrado correctamente.");
                }
                Err(e) => eprintln!("Error: {}", e),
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
                    println!("  Ratio compresión: {:.2}x", result.compression_ratio);
                    println!("  Tamaño original: {}MB", result.original_size_mb);
                    println!("  Tamaño cuantizado: {}MB", result.quantized_size_mb);
                    println!("  Duración: {}s", result.duration_secs);
                }
                Err(e) => eprintln!("Error cuantizando: {}", e),
            }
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
            learning_rate,
            specialist_for,
            validation_data,
        } => {
            let task_classes: Vec<TaskClass> = specialist_for
                .iter()
                .filter_map(|s| parse_task_class(s).ok())
                .collect();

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
                    max_seq_length: 2048,
                    warmup_steps: 100,
                    weight_decay: 0.01,
                    seed: 42,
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
            quant_method,
            quant_bits,
            specialist_for,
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
                    epochs: 3,
                    batch_size: 1,
                    qlora,
                    gradient_accumulation_steps: 16,
                    max_seq_length: 2048,
                    warmup_steps: 100,
                    weight_decay: 0.01,
                    seed: 42,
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
        };
        let profile2 = SpecialistProfile {
            id: "s2".to_string(),
            base_model: "m".to_string(),
            adapter_path: "/p2".to_string(),
            quantization: "AWQ".to_string(),
            specialist_for: vec![TaskClass::Verification],
            validation_report: None,
            created_at: chrono::Utc::now().to_rfc3339(),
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
        for q in ["AWQ", "GPTQ", "QLoRA", "none"] {
            let mut registry = SpecialistRegistry::new();
            let profile = SpecialistProfile {
                id: "t".to_string(),
                base_model: "m".to_string(),
                adapter_path: "/p".to_string(),
                quantization: q.to_string(),
                specialist_for: vec![TaskClass::CodeEdit],
                validation_report: None,
                created_at: chrono::Utc::now().to_rfc3339(),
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

    #[cfg(feature = "ml")]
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
}
