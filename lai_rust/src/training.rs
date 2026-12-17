//! Entrenamiento LoRA/QLoRA en CPU.
//! REQ-015
//!
//! La ejecución real se delega a `llama-finetune` de llama.cpp, que es el
//! entrenador CPU soportado oficialmente (ver
//! `llama.cpp/examples/training/README.md`). No se reimplementa el
//! entrenamiento: se construye el comando, se convierte el dataset JSONL al
//! formato de texto que espera `llama-finetune` y se reportan solo datos
//! medidos (duración real, ruta del modelo de salida y la pérdida que el
//! binario imprima). Si el binario o el modelo no existen, se falla de forma
//! explícita en lugar de simular un resultado.
//!
//! NOTA: `llama-finetune` realiza fine-tune COMPLETO (reescribe todos los pesos),
//! no LoRA real. Esto causa olvido catastrófico (−10 pp, McNemar p=0.0008, ADR-0011).
//! El backend por defecto es Python/PEFT (`lora_train.py`), que sí hace LoRA
//! real. [`to_aprender_mapping`] mapea esta configuración a la API de
//! `aprender-train` (feature `lora-aprender`, ADR-0014) con validación
//! falsable; sustituir el entrenamiento por ese backend exige antes el smoke
//! de carga en llama.cpp y la auditoría de olvido REQ-048 (paso 4–5 del ADR),
//! no se declara hecho sin esa evidencia.
//!
//! Variables de entorno:
//! - `LAI_FINETUNE_BIN`: ruta al binario (por defecto `llama-finetune` en PATH).
//! - `LAI_FINETUNE_EXTRA_ARGS`: argumentos adicionales separados por espacios.
//! - `LAI_LORA_TRAIN_PY`: script Python/PEFT (por defecto `lora_train.py`).

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{Instant, SystemTime, UNIX_EPOCH};

/// Configuración de entrenamiento LoRA/QLoRA.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LoRAConfig {
    pub rank: usize,
    pub alpha: f32,
    pub dropout: f32,
    pub target_modules: Vec<String>,
    pub learning_rate: f64,
    pub epochs: usize,
    pub batch_size: usize,
    pub qlora: bool,
    pub gradient_accumulation_steps: usize,
    pub max_seq_length: usize,
    pub warmup_steps: usize,
    pub weight_decay: f64,
    pub seed: u64,
    // FIM mid-training (Sugerencia 2): habilitar Fill-in-the-Middle mid-training
    // como fase previa al LoRA/QLoRA. Los datos FIM usan tokens
    // <fim_prefix>, <fim_middle>, <fim_suffix>.
    pub fim_mid_training: bool,
    /// Ratio de muestras FIM en los datos (0.0-1.0). Default: 0.0 (sin FIM).
    pub fim_ratio: f32,
    /// Tokens FIM específicos (default: tokens Qwen/Gemma/Llama estándar).
    pub fim_prefix_token: Option<String>,
    pub fim_middle_token: Option<String>,
    pub fim_suffix_token: Option<String>,
}

impl Default for LoRAConfig {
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

/// Configuración de entrenamiento.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TrainingConfig {
    pub base_model_path: PathBuf,
    pub adapter_output: PathBuf,
    pub data_path: PathBuf,
    pub lora_config: LoRAConfig,
    pub validation_data_path: Option<PathBuf>,
    pub log_interval: usize,
    pub save_interval: usize,
}

impl Default for TrainingConfig {
    fn default() -> Self {
        Self {
            base_model_path: PathBuf::from(""),
            adapter_output: PathBuf::from("adapter.gguf"),
            data_path: PathBuf::from("train.jsonl"),
            lora_config: LoRAConfig::default(),
            validation_data_path: None,
            log_interval: 10,
            save_interval: 1,
        }
    }
}

/// Resultado de entrenamiento. `training_loss` contiene solo valores impresos
/// por `llama-finetune`; si el binario no los imprime, queda vacío (nunca se
/// inventan).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TrainingResult {
    pub adapter_path: PathBuf,
    pub training_loss: Vec<f32>,
    pub validation_metrics: Option<ValidationMetrics>,
    pub duration_secs: u64,
    pub config: LoRAConfig,
    pub base_model: String,
}

/// Métricas de validación.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ValidationMetrics {
    pub perplexity: f32,
    pub accuracy: f32,
    pub latency_ms_avg: u64,
    pub memory_mb: u32,
}

/// Manifiesto reproducible de una corrida de entrenamiento (Regla 19).
///
/// Registra el SHA-256 del dataset y de la configuración completa, más los
/// hiperparámetros que afectan al resultado. Permite auditar después qué datos
/// y qué receta produjeron un adaptador, sin confiar en el nombre del archivo.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct TrainingManifest {
    pub data_sha256: String,
    pub config_sha256: String,
    pub seed: u64,
    pub epochs: usize,
    pub qlora: bool,
    pub rank: usize,
    pub created_at_unix: u64,
}

impl TrainingManifest {
    fn hash_bytes(bytes: &[u8]) -> String {
        format!("{:x}", Sha256::digest(bytes))
    }

    pub fn for_config(config: &TrainingConfig, data_path: &Path) -> Result<Self, String> {
        let data = std::fs::read(data_path)
            .map_err(|e| format!("No se pudo leer {}: {e}", data_path.display()))?;
        let config_json = serde_json::to_string(config).map_err(|e| e.to_string())?;
        let created_at_unix = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|duration| duration.as_secs())
            .unwrap_or(0);
        Ok(Self {
            data_sha256: Self::hash_bytes(&data),
            config_sha256: Self::hash_bytes(config_json.as_bytes()),
            seed: config.lora_config.seed,
            epochs: config.lora_config.epochs,
            qlora: config.lora_config.qlora,
            rank: config.lora_config.rank,
            created_at_unix,
        })
    }

    pub fn save(&self, path: &Path) -> Result<(), String> {
        let json = serde_json::to_string_pretty(self).map_err(|e| e.to_string())?;
        std::fs::write(path, json)
            .map_err(|e| format!("No se pudo escribir {}: {e}", path.display()))
    }
}

/// Entrenador LoRA/QLoRA en CPU (delegado a Python/PEFT para LoRA real).
/// REQ-015
///
/// Usa `lora_train.py` (Python/PEFT) para entrenamiento LoRA/QLoRA real con
/// exportación GGUF. Evita olvido catastrófico de `llama-finetune` (fine-tune completo).
///
/// Variables de entorno:
/// - `LAI_LORA_TRAIN_PY`: ruta al script Python (por defecto `lora_train.py` en directorio actual).
/// - `LAI_PYTHON_BIN`: binario Python (por defecto `python3`).
pub struct LoRATrainer {
    pub config: TrainingConfig,
    pub device: String,
    pub base_model_name: String,
}

impl LoRATrainer {
    pub fn new(config: TrainingConfig) -> Result<Self, String> {
        Ok(Self {
            config,
            device: "cpu".to_string(),
            base_model_name: String::new(),
        })
    }

    /// Resuelve el script de entrenamiento Python.
    fn lora_train_script() -> String {
        std::env::var("LAI_LORA_TRAIN_PY").unwrap_or_else(|_| "lora_train.py".to_string())
    }

    /// Resuelve el binario Python.
    fn python_bin() -> String {
        std::env::var("LAI_PYTHON_BIN").unwrap_or_else(|_| "python3".to_string())
    }

    /// Entrena el adaptador LoRA/QLoRA real usando Python/PEFT.
    pub async fn train(&mut self) -> Result<TrainingResult, String> {
        let start_time = Instant::now();

        let base_model = &self.config.base_model_path;
        if !base_model.exists() {
            return Err(format!(
                "Modelo base no encontrado: {}",
                base_model.display()
            ));
        }
        if !self.config.data_path.exists() {
            return Err(format!(
                "Datos de entrenamiento no encontrados: {}",
                self.config.data_path.display()
            ));
        }

        let lc = &self.config.lora_config;
        let script = Self::lora_train_script();
        let python = Self::python_bin();

        eprintln!(
            "🔧 LoRA/QLoRA training (Python/PEFT): rank={}, alpha={}, qlora={}, epochs={}",
            lc.rank, lc.alpha, lc.qlora, lc.epochs
        );

        let target_modules = lc.target_modules.join(",");

        // Restaura el soporte FIM que tenía el backend Rust anterior: el
        // dataset se pre-formatea aquí y el script Python lo carga como texto
        // plano cuando la extensión es .txt.
        let data_path = if lc.fim_mid_training && lc.fim_ratio > 0.0 {
            self.materialize_training_text()?
        } else {
            self.config.data_path.clone()
        };

        // Manifiesto reproducible antes de entrenar: dataset + config con SHA-256.
        let manifest = TrainingManifest::for_config(&self.config, &data_path)?;
        let manifest_path = self.config.adapter_output.with_extension("manifest.json");
        if let Some(parent) = manifest_path.parent() {
            if !parent.as_os_str().is_empty() {
                std::fs::create_dir_all(parent)
                    .map_err(|e| format!("No se pudo crear {}: {e}", parent.display()))?;
            }
        }
        manifest.save(&manifest_path)?;
        eprintln!(
            "📋 Manifiesto de entrenamiento: {}",
            manifest_path.display()
        );

        let mut cmd = Command::new(&python);
        cmd.arg(&script)
            .arg("--model")
            .arg(base_model)
            .arg("--data")
            .arg(&data_path)
            .arg("--output")
            .arg(&self.config.adapter_output)
            .arg("--rank")
            .arg(lc.rank.to_string())
            .arg("--alpha")
            .arg(lc.alpha.to_string())
            .arg("--dropout")
            .arg(lc.dropout.to_string())
            .arg("--target-modules")
            .arg(&target_modules)
            .arg("--learning-rate")
            .arg(format!("{}", lc.learning_rate))
            .arg("--epochs")
            .arg(lc.epochs.to_string())
            .arg("--batch-size")
            .arg(lc.batch_size.to_string())
            .arg("--grad-accum")
            .arg(lc.gradient_accumulation_steps.to_string())
            .arg("--max-seq-len")
            .arg(lc.max_seq_length.to_string())
            .arg("--warmup-steps")
            .arg(lc.warmup_steps.to_string())
            .arg("--weight-decay")
            .arg(format!("{}", lc.weight_decay))
            .arg("--seed")
            .arg(lc.seed.to_string())
            .arg("--device")
            .arg(&self.device);

        if lc.qlora {
            cmd.arg("--qlora").arg("--quant-bits").arg("4");
        }

        if let Some(val_path) = &self.config.validation_data_path {
            cmd.arg("--val-data").arg(val_path);
        }

        cmd.arg("--log-interval")
            .arg(self.config.log_interval.to_string())
            .arg("--save-interval")
            .arg(self.config.save_interval.to_string());

        eprintln!("🚀 Launching Python/PEFT LoRA training...");

        let output = cmd.output().map_err(|e| {
            format!(
                "No se pudo ejecutar '{} {}': {}. Instala dependencias: pip install transformers peft bitsandbytes accelerate safetensors",
                python, script, e
            )
        })?;

        if !output.status.success() {
            let stderr = String::from_utf8_lossy(&output.stderr);
            let stdout = String::from_utf8_lossy(&output.stdout);
            return Err(format!(
                "LoRA training falló (código {:?}):\nstdout: {}\nstderr: {}",
                output.status.code(),
                stdout.trim(),
                stderr.trim()
            ));
        }

        // Extraer pérdida del stdout (el script la imprime al final)
        let stdout = String::from_utf8_lossy(&output.stdout);
        let training_loss = parse_losses(&stdout);

        if !self.config.adapter_output.exists() {
            return Err(format!(
                "Entrenamiento terminó pero no generó el adaptador esperado: {}",
                self.config.adapter_output.display()
            ));
        }

        self.base_model_name = base_model.to_string_lossy().to_string();

        Ok(TrainingResult {
            adapter_path: self.config.adapter_output.clone(),
            training_loss,
            validation_metrics: None,
            duration_secs: start_time.elapsed().as_secs(),
            config: self.config.lora_config.clone(),
            base_model: self.base_model_name.clone(),
        })
    }

    /// Escribe el dataset de entrenamiento como texto plano en un archivo
    /// temporal (o reutiliza el original si ya es .txt).
    /// Soporte FIM (Sugerencia 2): si fim_mid_training está habilitado,
    /// formatea las muestras con tokens <fim_prefix>, <fim_middle>, <fim_suffix>.
    fn materialize_training_text(&self) -> Result<PathBuf, String> {
        let src = &self.config.data_path;
        let is_txt = src
            .extension()
            .and_then(|e| e.to_str())
            .map(|e| e.eq_ignore_ascii_case("txt"))
            .unwrap_or(false);
        if is_txt {
            return Ok(src.clone());
        }

        let content = std::fs::read_to_string(src).map_err(|e| e.to_string())?;
        let mut out = String::new();

        // Tokens FIM por defecto (Qwen/Gemma/Llama estándar)
        let fim_prefix = self
            .config
            .lora_config
            .fim_prefix_token
            .as_deref()
            .unwrap_or("<fim_prefix>");
        let fim_middle = self
            .config
            .lora_config
            .fim_middle_token
            .as_deref()
            .unwrap_or("<fim_middle>");
        let fim_suffix = self
            .config
            .lora_config
            .fim_suffix_token
            .as_deref()
            .unwrap_or("<fim_suffix>");

        let use_fim =
            self.config.lora_config.fim_mid_training && self.config.lora_config.fim_ratio > 0.0;

        let mut fim_sample_count = 0;
        let total_samples = content.lines().count();
        let fim_target = (total_samples as f32 * self.config.lora_config.fim_ratio) as usize;

        for line in content.lines() {
            let line = line.trim();
            if line.is_empty() {
                continue;
            }
            match serde_json::from_str::<TrainingSample>(line) {
                Ok(sample) => {
                    let text = match &sample.messages {
                        Some(msgs) if !msgs.is_empty() => msgs
                            .iter()
                            .map(|m| format!("{}: {}", m.role, m.content))
                            .collect::<Vec<_>>()
                            .join("\n"),
                        _ => format!("{} {}", sample.prompt, sample.completion),
                    };

                    if use_fim && fim_sample_count < fim_target {
                        // Formato FIM: <fim_prefix> prompt <fim_suffix> <fim_middle> completion
                        out.push_str(fim_prefix);
                        out.push(' ');
                        out.push_str(text.trim());
                        out.push(' ');
                        out.push_str(fim_suffix);
                        out.push(' ');
                        out.push_str(fim_middle);
                        out.push(' ');
                        // Para FIM, el completion sería el "middle" (lo que va en el medio)
                        // En este formato simple, usamos el completion como middle
                        out.push_str(match &sample.completion {
                            s if !s.is_empty() => s,
                            _ => "<empty>",
                        });
                        fim_sample_count += 1;
                    } else {
                        out.push_str(text.trim());
                    }
                    out.push('\n');
                }
                Err(_) => {
                    // Línea ya en texto plano: se conserva tal cual.
                    out.push_str(line);
                    out.push('\n');
                }
            }
        }

        let out_path = src.with_extension("finetune.txt");
        std::fs::write(&out_path, out).map_err(|e| e.to_string())?;
        Ok(out_path)
    }
}

/// Extrae valores de pérdida impresos por `llama-finetune`.
///
/// Solo reconoce patrones explícitos (`loss = 1.23`, `train loss: 1.23`).
/// Si no hay coincidencias devuelve un vector vacío; nunca rellena con valores
/// inventados.
fn parse_losses(log: &str) -> Vec<f32> {
    let mut losses = Vec::new();
    for token_line in log.lines() {
        let lower = token_line.to_ascii_lowercase();
        if !lower.contains("loss") {
            continue;
        }
        for part in token_line.split(|c: char| c == '=' || c == ':' || c.is_whitespace()) {
            if let Ok(value) = part.trim().parse::<f32>() {
                if value.is_finite() && (0.0..1e6).contains(&value) {
                    losses.push(value);
                    break;
                }
            }
        }
    }
    losses
}

/// Mapeo validado de [`LoRAConfig`] a los parámetros que espera
/// `aprender-train::lora::LoRAConfig` (rank, alpha, módulos destino).
///
/// Existe sin la feature `lora-aprender` a propósito: la validación es
/// lógica pura de lai y debe poder testearse en el build por defecto;
/// solo la construcción del tipo del crate queda tras el `cfg`.
#[derive(Debug, Clone, PartialEq)]
pub struct AprenderMapping {
    pub rank: usize,
    pub alpha: f32,
    pub target_modules: Vec<String>,
    pub qlora: bool,
}

/// Expande los shorthand de aprender-train (`all_linear`, `attention`,
/// `qv`, `mlp`) igual que `LoRAConfig::expand_shorthand` del crate;
/// cualquier otro nombre pasa intacto. Duplicar la tabla aquí es
/// deliberado: permite validar sin depender del crate, y el test con la
/// feature contrasta ambas expansiones.
fn expand_target_shorthand(modules: &[String]) -> Vec<String> {
    if modules.len() == 1 {
        match modules[0].as_str() {
            "all_linear" => {
                return [
                    "q_proj",
                    "k_proj",
                    "v_proj",
                    "o_proj",
                    "gate_proj",
                    "up_proj",
                    "down_proj",
                ]
                .iter()
                .map(ToString::to_string)
                .collect()
            }
            "attention" => {
                return ["q_proj", "k_proj", "v_proj", "o_proj"]
                    .iter()
                    .map(ToString::to_string)
                    .collect()
            }
            "qv" => {
                return ["q_proj", "v_proj"]
                    .iter()
                    .map(ToString::to_string)
                    .collect()
            }
            "mlp" => {
                return ["gate_proj", "up_proj", "down_proj"]
                    .iter()
                    .map(ToString::to_string)
                    .collect()
            }
            _ => {}
        }
    }
    modules.to_vec()
}

/// Valida y mapea la configuración de lai a parámetros de aprender-train.
///
/// Falla explícito (nunca recorta en silencio) si: rank es 0, alpha no es
/// finito positivo, o no queda ningún módulo destino tras expandir.
/// `qlora` se propaga tal cual: aprender usa QLoRA cuando el llamador
/// pide base cuantizada 4-bit; aquí solo se transporta la intención.
pub fn to_aprender_mapping(config: &LoRAConfig) -> Result<AprenderMapping, String> {
    if config.rank == 0 {
        return Err("rank debe ser >= 1 para aprender-train".to_string());
    }
    if !config.alpha.is_finite() || config.alpha <= 0.0 {
        return Err(format!(
            "alpha debe ser finito y positivo, recibido {}",
            config.alpha
        ));
    }
    let mut target_modules = expand_target_shorthand(&config.target_modules);
    target_modules.retain(|m| !m.trim().is_empty());
    if target_modules.is_empty() {
        return Err("target_modules no puede quedar vacío tras expandir".to_string());
    }
    Ok(AprenderMapping {
        rank: config.rank,
        alpha: config.alpha,
        target_modules,
        qlora: config.qlora,
    })
}

/// Construye el `entrenar::lora::LoRAConfig` real desde el mapeo.
///
/// El crate `aprender-train` se enlaza con nombre de librería `entrenar`
/// (su `[lib] name`), por eso la ruta es `entrenar::`, no `aprender_train::`.
///
/// Solo existe con la feature `lora-aprender`: sin ella el crate no se
/// enlaza y el binario por defecto no paga su coste de compilación.
#[cfg(feature = "lora-aprender")]
pub fn to_aprender_config(mapping: &AprenderMapping) -> entrenar::lora::LoRAConfig {
    let refs: Vec<&str> = mapping.target_modules.iter().map(String::as_str).collect();
    entrenar::lora::LoRAConfig::new(mapping.rank, mapping.alpha).target_modules(&refs)
}

/// Muestra de entrenamiento.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TrainingSample {
    #[serde(default)]
    pub prompt: String,
    #[serde(default)]
    pub completion: String,
    #[serde(default)]
    pub messages: Option<Vec<ChatMessage>>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ChatMessage {
    pub role: String,
    pub content: String,
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    #[test]
    fn lora_config_defaults() {
        let config = LoRAConfig::default();
        assert_eq!(config.rank, 16);
        assert_eq!(config.alpha, 32.0);
        assert_eq!(config.dropout, 0.05);
        assert!(!config.qlora);
    }

    #[test]
    fn lora_config_custom() {
        let config = LoRAConfig {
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
        let config = TrainingConfig::default();
        assert_eq!(config.lora_config.epochs, 3);
        assert_eq!(config.lora_config.batch_size, 1);
    }

    #[test]
    fn manifest_hashes_dataset_and_config() {
        let dir = tempfile::tempdir().unwrap();
        let data = dir.path().join("train.jsonl");
        std::fs::write(&data, "{\"a\":1}\n").unwrap();
        let config = TrainingConfig {
            data_path: data.clone(),
            adapter_output: dir.path().join("adapter.gguf"),
            ..TrainingConfig::default()
        };

        let first = TrainingManifest::for_config(&config, &data).unwrap();
        let second = TrainingManifest::for_config(&config, &data).unwrap();
        assert_eq!(first.data_sha256, second.data_sha256);
        assert_eq!(first.config_sha256, second.config_sha256);

        std::fs::write(&data, "{\"a\":2}\n").unwrap();
        let changed_data = TrainingManifest::for_config(&config, &data).unwrap();
        assert_ne!(first.data_sha256, changed_data.data_sha256);

        let mut changed_config = config.clone();
        changed_config.lora_config.seed = 7;
        let changed_seed = TrainingManifest::for_config(&changed_config, &data).unwrap();
        assert_ne!(changed_data.config_sha256, changed_seed.config_sha256);
        assert_eq!(changed_seed.seed, 7);
    }

    #[test]
    fn training_result_serialization() {
        let result = TrainingResult {
            adapter_path: PathBuf::from("adapter.gguf"),
            training_loss: vec![1.0, 0.8, 0.6],
            validation_metrics: None,
            duration_secs: 3600,
            config: LoRAConfig::default(),
            base_model: "qwen3-8b".to_string(),
        };
        let json = serde_json::to_string(&result).unwrap();
        assert!(json.contains("adapter.gguf"));
        assert!(json.contains("qwen3-8b"));
    }

    #[test]
    fn validation_metrics_serialization() {
        let metrics = ValidationMetrics {
            perplexity: 10.5,
            accuracy: 0.85,
            latency_ms_avg: 500,
            memory_mb: 2048,
        };
        let json = serde_json::to_string(&metrics).unwrap();
        assert!(json.contains("perplexity"));
        assert!(json.contains("accuracy"));
    }

    #[test]
    fn parse_losses_extracts_reported_values() {
        let log = "\
train loss = 2.3456\n\
val loss: 1.2\n\
some other line without metric\n\
loss 0.75\n";
        let losses = parse_losses(log);
        assert_eq!(losses, vec![2.3456, 1.2, 0.75]);
    }

    #[test]
    fn parse_losses_returns_empty_when_absent() {
        let losses = parse_losses("nothing to see here\nno metrics at all\n");
        assert!(losses.is_empty());
    }

    #[test]
    fn materialize_training_text_converts_jsonl() {
        let dir = tempfile::tempdir().unwrap();
        let jsonl = dir.path().join("train.jsonl");
        std::fs::write(
            &jsonl,
            "{\"prompt\":\"hola\",\"completion\":\"mundo\"}\n\
             {\"messages\":[{\"role\":\"user\",\"content\":\"pregunta\"},{\"role\":\"assistant\",\"content\":\"respuesta\"}]}\n",
        )
        .unwrap();

        let trainer = LoRATrainer::new(TrainingConfig {
            data_path: jsonl.clone(),
            ..Default::default()
        })
        .unwrap();
        let txt_path = trainer.materialize_training_text().unwrap();
        let txt = std::fs::read_to_string(txt_path).unwrap();
        assert!(txt.contains("hola mundo"));
        assert!(txt.contains("user: pregunta"));
        assert!(txt.contains("assistant: respuesta"));
    }

    /// F2: si `llama-finetune` no está instalado, el error debe ser explícito
    /// y accionable (nombrar el binario y `LAI_FINETUNE_BIN`), nunca un éxito
    /// silencioso ni un adaptador inventado.
    #[test]
    fn train_fails_explicitly_when_finetune_binary_is_missing() {
        use std::sync::Mutex;
        static ENV_LOCK: Mutex<()> = Mutex::new(());
        let _guard = ENV_LOCK.lock().unwrap();

        let dir = tempfile::tempdir().unwrap();
        let model = dir.path().join("model.gguf");
        std::fs::write(&model, b"not a real gguf").unwrap();
        let data = dir.path().join("train.jsonl");
        std::fs::write(&data, "{\"prompt\":\"a\",\"completion\":\"b\"}\n").unwrap();

        let previous = std::env::var("LAI_LORA_TRAIN_PY").ok();
        std::env::set_var("LAI_LORA_TRAIN_PY", "/nonexistent/lora_train-xyz.py");

        let mut trainer = LoRATrainer::new(TrainingConfig {
            base_model_path: model,
            adapter_output: dir.path().join("adapter.gguf"),
            data_path: data,
            ..Default::default()
        })
        .unwrap();
        let rt = tokio::runtime::Runtime::new().unwrap();
        let err = rt.block_on(trainer.train()).unwrap_err();

        match previous {
            Some(v) => std::env::set_var("LAI_LORA_TRAIN_PY", v),
            None => std::env::remove_var("LAI_LORA_TRAIN_PY"),
        }

        assert!(
            err.contains("No se pudo ejecutar") || err.contains("can't open file"),
            "el error debe decir que no se pudo ejecutar: {err}"
        );
        assert!(
            err.contains("lora_train"),
            "el error debe indicar el script: {err}"
        );
        // No debe quedar un adaptador falso.
        assert!(!dir.path().join("adapter.gguf").exists());
    }

    #[test]
    fn train_fails_explicitly_without_base_model() {
        let trainer_config = TrainingConfig {
            base_model_path: PathBuf::from("/nonexistent/model.gguf"),
            data_path: PathBuf::from("/nonexistent/train.jsonl"),
            ..Default::default()
        };
        let mut trainer = LoRATrainer::new(trainer_config).unwrap();
        let rt = tokio::runtime::Runtime::new().unwrap();
        let err = rt.block_on(trainer.train()).unwrap_err();
        assert!(err.contains("Modelo base no encontrado"));
    }

    #[test]
    fn aprender_mapping_carries_validated_config() {
        let mapping = to_aprender_mapping(&LoRAConfig::default()).unwrap();
        assert_eq!(mapping.rank, 16);
        assert_eq!(mapping.alpha, 32.0);
        assert!(!mapping.qlora);
        assert_eq!(mapping.target_modules.len(), 7);
        assert!(mapping.target_modules.contains(&"q_proj".to_string()));
        assert!(mapping.target_modules.contains(&"down_proj".to_string()));
    }

    #[test]
    fn aprender_mapping_rejects_invalid_config() {
        let rank_zero = LoRAConfig {
            rank: 0,
            ..Default::default()
        };
        let err = to_aprender_mapping(&rank_zero).unwrap_err();
        assert!(err.contains("rank"), "error debe nombrar rank: {err}");

        let bad_alpha = LoRAConfig {
            alpha: f32::NAN,
            ..Default::default()
        };
        let err = to_aprender_mapping(&bad_alpha).unwrap_err();
        assert!(err.contains("alpha"), "error debe nombrar alpha: {err}");

        let no_targets = LoRAConfig {
            target_modules: vec!["  ".to_string()],
            ..Default::default()
        };
        let err = to_aprender_mapping(&no_targets).unwrap_err();
        assert!(
            err.contains("target_modules"),
            "error debe nombrar target_modules: {err}"
        );
    }

    #[test]
    fn aprender_mapping_expands_shorthand() {
        let config = LoRAConfig {
            rank: 32,
            alpha: 64.0,
            qlora: true,
            target_modules: vec!["attention".to_string()],
            ..Default::default()
        };
        let mapping = to_aprender_mapping(&config).unwrap();
        assert!(mapping.qlora);
        assert_eq!(
            mapping.target_modules,
            vec![
                "q_proj".to_string(),
                "k_proj".to_string(),
                "v_proj".to_string(),
                "o_proj".to_string()
            ]
        );
    }

    #[cfg(feature = "lora-aprender")]
    #[test]
    fn aprender_config_matches_upstream_type() {
        use entrenar::lora::LoRAConfig as UpstreamConfig;
        let mapping = to_aprender_mapping(&LoRAConfig::default()).unwrap();
        let upstream = to_aprender_config(&mapping);
        assert_eq!(upstream.rank, 16);
        assert_eq!(upstream.alpha, 32.0);
        assert_eq!(upstream.num_target_modules(), 7);
        assert!(upstream.should_apply("q_proj", Some(0)));
        assert!(!upstream.should_apply("embed_tokens", Some(0)));
        // La expansión local y la del crate deben coincidir (misma tabla).
        let crate_side = UpstreamConfig::expand_shorthand(&["attention".to_string()]);
        assert_eq!(crate_side.len(), 4);
    }
}
