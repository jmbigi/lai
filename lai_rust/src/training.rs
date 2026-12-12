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
//! Backend LoRA real (`aprender-train` v0.76+) tiene conflictos de dependencias
//! (candle-core, arrow) y no tiene binario CLI. Pendiente: evaluar alternativas
//! (axolotl-rs, PEFT bindings, o PR llama.cpp LoRA nativo).
//!
//! Variables de entorno:
//! - `LAI_FINETUNE_BIN`: ruta al binario (por defecto `llama-finetune` en PATH).
//! - `LAI_FINETUNE_EXTRA_ARGS`: argumentos adicionales separados por espacios.

use serde::{Deserialize, Serialize};
use std::path::PathBuf;
use std::process::Command;
use std::time::Instant;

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

/// Entrenador LoRA/QLoRA en CPU (delegado a `llama-finetune`).
/// REQ-015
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

    /// Resuelve el binario de entrenamiento desde el entorno.
    fn finetune_bin() -> String {
        std::env::var("LAI_FINETUNE_BIN").unwrap_or_else(|_| "llama-finetune".to_string())
    }

    /// Optimizador para `llama-finetune`.
    ///
    /// Medido en este equipo (15 GB RAM): `adamw` revienta el proceso
    /// (`GGML_ASSERT(ndata > 0)` tras quedarse sin memoria para los estados del
    /// optimizador); `sgd` completa con pérdidas reales. Por eso el default es
    /// `sgd`, y `LAI_FINETUNE_OPTIMIZER=adamw` permite elegirlo en equipos con
    /// más memoria. Un valor vacío o en blanco se trata como no definido.
    fn finetune_optimizer() -> String {
        std::env::var("LAI_FINETUNE_OPTIMIZER")
            .ok()
            .map(|v| v.trim().to_string())
            .filter(|v| !v.is_empty())
            .unwrap_or_else(|| "sgd".to_string())
    }

    /// Entrena el adaptador delegando en `llama-finetune`.
    pub async fn train(&mut self) -> Result<TrainingResult, String> {
        let start_time = Instant::now();

        let base_model = &self.config.base_model_path;
        if !base_model.exists() {
            return Err(format!(
                "Modelo base no encontrado: {} (se requiere un GGUF FP32 para llama-finetune)",
                base_model.display()
            ));
        }
        if !self.config.data_path.exists() {
            return Err(format!(
                "Datos de entrenamiento no encontrados: {}",
                self.config.data_path.display()
            ));
        }

        // Convertir JSONL {prompt, completion} a texto plano que espera
        // llama-finetune (--file). Se usa un separador de muestra por línea.
        let train_txt = self.materialize_training_text()?;

        let bin = Self::finetune_bin();
        let lc = &self.config.lora_config;
        let optimizer = Self::finetune_optimizer();
        eprintln!("🔧 llama-finetune: optimizer={optimizer}");
        // Honestidad de superficie (P1.26): `llama-finetune` no acepta rank,
        // alpha ni congelado de capas. Aceptamos esos flags por compatibilidad
        // con la CLI, pero no se aplican: el resultado es un fine-tune completo.
        eprintln!(
            "⚠️  llama-finetune hace fine-tune COMPLETO: --rank/--alpha se aceptan \
             pero no se aplican (el binario no expone LoRA en entrenamiento). \
             La salida pesa lo mismo que el modelo base. Audita el olvido antes \
             de usarla (REQ-048)."
        );
        // Contexto de entrenamiento acotado; igual para c/b/ub (requisito de
        // llama-finetune). 512 es el valor del ejemplo oficial.
        let train_ctx = lc.max_seq_length.clamp(64, 2048);

        let mut cmd = Command::new(&bin);
        cmd.arg("-m")
            .arg(base_model)
            .arg("-f")
            .arg(&train_txt)
            .arg("-o")
            .arg(&self.config.adapter_output)
            // Sin GPU en entrenamiento CPU.
            .arg("-ngl")
            .arg("0")
            // llama-finetune exige n_ctx == n_batch == n_ubatch para que las
            // proyecciones K/V reciban gradiente (ver README del ejemplo).
            .arg("-c")
            .arg(train_ctx.to_string())
            .arg("-b")
            .arg(train_ctx.to_string())
            .arg("-ub")
            .arg(train_ctx.to_string())
            .arg("--epochs")
            .arg(lc.epochs.to_string())
            .arg("-lr")
            .arg(format!("{}", lc.learning_rate))
            .arg("-wd")
            .arg(format!("{}", lc.weight_decay))
            // Medido en este equipo (15 GB RAM): `adamw` revienta el proceso
            // (`GGML_ASSERT(ndata > 0)` tras el OOM de los estados del
            // optimizador) y `sgd` completa. El default es el que funciona;
            // `LAI_FINETUNE_OPTIMIZER` permite elegir adamw en equipos con más
            // memoria, sin ocultar el cambio: se informa por stderr.
            .arg("--optimizer")
            .arg(optimizer)
            .arg("--seed")
            .arg(lc.seed.to_string());

        if let Ok(extra) = std::env::var("LAI_FINETUNE_EXTRA_ARGS") {
            for arg in extra.split_whitespace() {
                cmd.arg(arg);
            }
        }

        let output = cmd.output().map_err(|e| {
            format!(
                "No se pudo ejecutar '{}': {}. Instala llama.cpp y define LAI_FINETUNE_BIN si no está en PATH.",
                bin, e
            )
        })?;

        if !output.status.success() {
            let stderr = String::from_utf8_lossy(&output.stderr);
            return Err(format!(
                "llama-finetune falló (código {:?}): {}",
                output.status.code(),
                stderr.trim()
            ));
        }

        // Extraer pérdidas realmente impresas por el binario (best-effort).
        let combined = format!(
            "{}\n{}",
            String::from_utf8_lossy(&output.stdout),
            String::from_utf8_lossy(&output.stderr)
        );
        let training_loss = parse_losses(&combined);

        if !self.config.adapter_output.exists() {
            return Err(format!(
                "llama-finetune terminó pero no generó el modelo de salida esperado: {}",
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

        let previous = std::env::var("LAI_FINETUNE_BIN").ok();
        std::env::set_var("LAI_FINETUNE_BIN", "/nonexistent/llama-finetune-xyz");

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
            Some(v) => std::env::set_var("LAI_FINETUNE_BIN", v),
            None => std::env::remove_var("LAI_FINETUNE_BIN"),
        }

        assert!(
            err.contains("No se pudo ejecutar"),
            "el error debe decir que no se pudo ejecutar: {err}"
        );
        assert!(
            err.contains("LAI_FINETUNE_BIN"),
            "el error debe indicar cómo resolverlo: {err}"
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
}

#[cfg(test)]
mod optimizer_tests {
    use super::*;
    use std::sync::Mutex;

    static ENV_LOCK: Mutex<()> = Mutex::new(());

    /// Regresión: el default DEBE ser `sgd`. Con `adamw` fijo, el pipeline
    /// abortaba en este equipo con `GGML_ASSERT(ndata > 0)` (OOM de los estados
    /// del optimizador) y no generaba adaptador. Este test falla si alguien
    /// vuelve a fijar `adamw` como default.
    #[test]
    fn optimizer_defaults_to_sgd() {
        let _g = ENV_LOCK.lock().unwrap();
        let prev = std::env::var("LAI_FINETUNE_OPTIMIZER").ok();
        std::env::remove_var("LAI_FINETUNE_OPTIMIZER");
        assert_eq!(LoRATrainer::finetune_optimizer(), "sgd");
        if let Some(v) = prev {
            std::env::set_var("LAI_FINETUNE_OPTIMIZER", v);
        }
    }

    #[test]
    fn optimizer_honours_env_override() {
        let _g = ENV_LOCK.lock().unwrap();
        let prev = std::env::var("LAI_FINETUNE_OPTIMIZER").ok();
        std::env::set_var("LAI_FINETUNE_OPTIMIZER", "adamw");
        assert_eq!(LoRATrainer::finetune_optimizer(), "adamw");
        std::env::set_var("LAI_FINETUNE_OPTIMIZER", "   ");
        assert_eq!(LoRATrainer::finetune_optimizer(), "sgd");
        match prev {
            Some(v) => std::env::set_var("LAI_FINETUNE_OPTIMIZER", v),
            None => std::env::remove_var("LAI_FINETUNE_OPTIMIZER"),
        }
    }
}
