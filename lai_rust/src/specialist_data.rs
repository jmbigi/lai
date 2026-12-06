//! Síntesis de datos de entrenamiento **verificados por contrato**.
//!
//! Principio: la calidad de los datos no depende de qué modelo los generó, sino
//! de que cada muestra haya pasado un oráculo ejecutable. Un modelo pequeño
//! produce muchos candidatos; los incorrectos se descartan **antes** de entrar
//! en el dataset, así que el modelo nunca aprende de sus propios errores.
//!
//! Flujo (rejection sampling con contrato):
//!
//! ```text
//! tarea + contrato
//!        |
//!        v
//!   N candidatos (modelo base, temperatura alta)
//!        |
//!        v
//!   ejecutar contrato  --falla--> descartar
//!        |
//!       pasa
//!        v
//!   dedup + decontaminación + split determinista
//!        |
//!        v
//!   train.jsonl / val.jsonl + manifest.json
//! ```
//!
//! La generación se inyecta como función, de modo que el pipeline es testeable
//! sin modelo y el mismo código sirve para cualquier LLM local.

use crate::contract::{Case, Contract};
use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::collections::HashSet;
use std::path::Path;

/// Una tarea con su contrato de aceptación.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TaskSpec {
    pub id: String,
    pub task: String,
    /// Casos `expresión == esperado`, igual que en `contract.rs`.
    pub contract: Vec<String>,
    /// Lenguaje del candidato. Hoy solo `python` está soportado.
    #[serde(default = "default_language")]
    pub language: String,
    /// Nombre del archivo/módulo donde se evaluará (sin extensión).
    #[serde(default = "default_entry")]
    pub entry: String,
}

fn default_language() -> String {
    "python".into()
}
fn default_entry() -> String {
    "solution".into()
}

impl TaskSpec {
    pub fn contract(&self) -> Contract {
        let mut cases = Vec::new();
        for line in &self.contract {
            if let Some((call, expected)) = line.split_once("==") {
                let call = call.trim();
                let expected = expected.trim();
                if !call.is_empty() && !expected.is_empty() {
                    cases.push(Case {
                        call: call.to_string(),
                        expected: expected.to_string(),
                    });
                }
            }
        }
        Contract { cases }
    }
}

/// Configuración de la síntesis.
#[derive(Debug, Clone)]
pub struct SynthesisConfig {
    /// Candidatos por tarea (intentos independientes).
    pub candidates_per_task: usize,
    /// Fracción reservada a validación (0.0–1.0).
    pub val_fraction: f64,
    /// Semilla para el split determinista.
    pub seed: u64,
    /// Máximo de muestras por tarea aceptadas (evita que una tarea fácil
    /// domine el dataset).
    pub max_accepted_per_task: usize,
}

impl Default for SynthesisConfig {
    fn default() -> Self {
        Self {
            candidates_per_task: 4,
            val_fraction: 0.15,
            seed: 42,
            max_accepted_per_task: 2,
        }
    }
}

/// Una muestra aceptada.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AcceptedSample {
    pub prompt: String,
    pub completion: String,
    pub task_id: String,
    /// SHA-256 del contrato que superó: trazabilidad hacia el oráculo.
    pub contract_sha256: String,
    /// Intento (1-based) en que se aceptó.
    pub attempt: usize,
}

/// Estadísticas por tarea, para poder publicar la tasa de aceptación real.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TaskStats {
    pub task_id: String,
    pub attempts: usize,
    pub accepted: usize,
    pub rejected: usize,
    pub discard_reasons: Vec<String>,
}

/// Resultado completo de la síntesis.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SynthesisReport {
    pub tasks: usize,
    pub candidates_generated: usize,
    pub accepted: usize,
    pub rejected: usize,
    pub duplicates_removed: usize,
    pub decontaminated: usize,
    pub train_samples: usize,
    pub val_samples: usize,
    pub acceptance_rate: f64,
    pub per_task: Vec<TaskStats>,
    pub config: SynthesisConfigReport,
    /// SHA-256 del conjunto de entrenamiento, para verificar que no cambió.
    pub train_sha256: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SynthesisConfigReport {
    pub candidates_per_task: usize,
    pub val_fraction: f64,
    pub seed: u64,
    pub max_accepted_per_task: usize,
}

pub fn sha256_hex(bytes: &[u8]) -> String {
    let mut h = Sha256::new();
    h.update(bytes);
    format!("{:x}", h.finalize())
}

fn contract_digest(contract: &Contract) -> String {
    let mut joined = String::new();
    for case in &contract.cases {
        joined.push_str(&case.call);
        joined.push_str(" == ");
        joined.push_str(&case.expected);
        joined.push('\n');
    }
    sha256_hex(joined.as_bytes())
}

/// Normaliza el prompt para deduplicar y decontaminar (sin depender de espacios
/// ni de mayúsculas).
pub fn normalize_task(task: &str) -> String {
    task.split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .to_lowercase()
}

/// Hash estable para el split: no usa RNG, así dos ejecuciones con la misma
/// semilla y los mismos datos producen el mismo reparto.
pub fn split_bucket(task_id: &str, seed: u64) -> f64 {
    let mut h = Sha256::new();
    h.update(seed.to_le_bytes());
    h.update(task_id.as_bytes());
    let digest = h.finalize();
    let n = u64::from_le_bytes(digest[..8].try_into().unwrap_or([0; 8]));
    (n % 10_000) as f64 / 10_000.0
}

/// Genera un candidato para un prompt.
///
/// Se inyecta para poder probar el pipeline sin modelo y para usar cualquier
/// LLM local (Ollama, llama.cpp o un stub en tests).
#[async_trait::async_trait]
pub trait CandidateGenerator: Send + Sync {
    async fn generate(&self, prompt: &str) -> Result<String>;
}

/// Verifica un candidato contra el contrato en un directorio temporal.
fn verify_candidate(
    entry: &str,
    code: &str,
    contract: &Contract,
) -> Result<crate::contract::ContractRun> {
    let dir = tempfile::TempDir::new().context("creando directorio temporal")?;
    let module = dir.path().join(format!("{entry}.py"));
    std::fs::write(&module, code).context("escribiendo candidato")?;
    crate::contract::run_contract(
        contract,
        &module,
        "python3",
        std::time::Duration::from_secs(60),
    )
}

/// Ejecuta la síntesis completa y escribe los archivos.
pub async fn synthesize(
    tasks: &[TaskSpec],
    config: &SynthesisConfig,
    generator: &dyn CandidateGenerator,
    output_dir: &Path,
) -> Result<SynthesisReport> {
    std::fs::create_dir_all(output_dir)
        .with_context(|| format!("creando {}", output_dir.display()))?;

    let mut accepted: Vec<AcceptedSample> = Vec::new();
    let mut seen_completions: HashSet<String> = HashSet::new();
    let mut seen_tasks: HashSet<String> = HashSet::new();
    let mut per_task = Vec::new();
    let mut candidates_generated = 0usize;
    let mut rejected = 0usize;
    let mut duplicates_removed = 0usize;
    let mut decontaminated = 0usize;

    for spec in tasks {
        // Decontaminación: una tarea repetida no debe entrar dos veces, y una
        // tarea idéntica a otra ya vista se trata como fuga.
        let norm = normalize_task(&spec.task);
        if !seen_tasks.insert(norm) {
            decontaminated += 1;
            per_task.push(TaskStats {
                task_id: spec.id.clone(),
                attempts: 0,
                accepted: 0,
                rejected: 0,
                discard_reasons: vec!["tarea duplicada (decontaminación)".into()],
            });
            continue;
        }

        let contract = spec.contract();
        if contract.is_empty() {
            anyhow::bail!(
                "la tarea '{}' no declara contrato; sin oráculo no se puede verificar",
                spec.id
            );
        }
        let digest = contract_digest(&contract);

        let mut stats = TaskStats {
            task_id: spec.id.clone(),
            attempts: 0,
            accepted: 0,
            rejected: 0,
            discard_reasons: Vec::new(),
        };

        for attempt in 1..=config.candidates_per_task {
            if stats.accepted >= config.max_accepted_per_task {
                break;
            }
            let prompt = build_prompt(spec);
            let code = match generator.generate(&prompt).await {
                Ok(code) => code,
                Err(e) => {
                    stats
                        .discard_reasons
                        .push(format!("intento {attempt}: {e}"));
                    continue;
                }
            };
            candidates_generated += 1;
            stats.attempts += 1;

            match verify_candidate(&spec.entry, &code, &contract) {
                Ok(run) if run.passed => {
                    // Dedup por contenido normalizado del completion.
                    let key = normalize_completion(&code);
                    if !seen_completions.insert(key) {
                        duplicates_removed += 1;
                        stats.discard_reasons.push(format!(
                            "intento {attempt}: duplicado exacto de una muestra previa"
                        ));
                        continue;
                    }
                    accepted.push(AcceptedSample {
                        prompt: spec.task.clone(),
                        completion: code,
                        task_id: spec.id.clone(),
                        contract_sha256: digest.clone(),
                        attempt,
                    });
                    stats.accepted += 1;
                }
                Ok(run) => {
                    rejected += 1;
                    stats.rejected += 1;
                    stats.discard_reasons.push(format!(
                        "intento {attempt}: contrato {}/{}",
                        run.passed_cases, run.total
                    ));
                }
                Err(e) => {
                    rejected += 1;
                    stats.rejected += 1;
                    stats
                        .discard_reasons
                        .push(format!("intento {attempt}: error de verificación: {e}"));
                }
            }
        }

        per_task.push(stats);
    }

    // Split determinista por hash del id.
    let (mut train, mut val): (Vec<AcceptedSample>, Vec<AcceptedSample>) = accepted
        .into_iter()
        .partition(|s| split_bucket(&s.task_id, config.seed) >= config.val_fraction);

    // Orden estable para que el archivo sea reproducible.
    train.sort_by(|a, b| (&a.task_id, a.attempt).cmp(&(&b.task_id, b.attempt)));
    val.sort_by(|a, b| (&a.task_id, a.attempt).cmp(&(&b.task_id, b.attempt)));

    let train_path = output_dir.join("train.jsonl");
    let val_path = output_dir.join("val.jsonl");
    let train_text = to_jsonl(&train)?;
    std::fs::write(&train_path, &train_text)
        .with_context(|| format!("escribiendo {}", train_path.display()))?;
    if !val.is_empty() {
        std::fs::write(&val_path, to_jsonl(&val)?)
            .with_context(|| format!("escribiendo {}", val_path.display()))?;
    }

    let total_attempts: usize = per_task.iter().map(|t| t.attempts).sum();
    let report = SynthesisReport {
        tasks: tasks.len(),
        candidates_generated,
        accepted: train.len() + val.len(),
        rejected,
        duplicates_removed,
        decontaminated,
        train_samples: train.len(),
        val_samples: val.len(),
        acceptance_rate: if total_attempts == 0 {
            0.0
        } else {
            (train.len() + val.len()) as f64 / total_attempts as f64
        },
        per_task,
        config: SynthesisConfigReport {
            candidates_per_task: config.candidates_per_task,
            val_fraction: config.val_fraction,
            seed: config.seed,
            max_accepted_per_task: config.max_accepted_per_task,
        },
        train_sha256: sha256_hex(train_text.as_bytes()),
    };

    let manifest = output_dir.join("manifest.json");
    std::fs::write(&manifest, serde_json::to_string_pretty(&report)?)
        .with_context(|| format!("escribiendo {}", manifest.display()))?;

    Ok(report)
}

fn normalize_completion(code: &str) -> String {
    code.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// Prompt de síntesis: pide solo código y enumera los casos del contrato.
pub fn build_prompt(spec: &TaskSpec) -> String {
    let mut p = String::from("Write ONLY valid Python code, no markdown, no explanations.\n");
    p.push_str(&format!("Task: {}\n", spec.task));
    let contract = spec.contract();
    if !contract.is_empty() {
        p.push_str(&contract.as_prompt_section());
    }
    p
}

fn to_jsonl(samples: &[AcceptedSample]) -> Result<String> {
    let mut out = String::new();
    for s in samples {
        // Formato compatible con `llama-finetune` (prompt/completion) y con el
        // materializador de `training.rs`.
        let line = serde_json::json!({
            "prompt": s.prompt,
            "completion": s.completion,
            "task_id": s.task_id,
            "contract_sha256": s.contract_sha256,
        });
        out.push_str(&serde_json::to_string(&line)?);
        out.push('\n');
    }
    Ok(out)
}

/// Carga tareas desde JSONL (`{"id","task","contract":[...]}`).
pub fn load_tasks(path: &Path) -> Result<Vec<TaskSpec>> {
    let text =
        std::fs::read_to_string(path).with_context(|| format!("leyendo {}", path.display()))?;
    let mut tasks = Vec::new();
    for (i, line) in text.lines().enumerate() {
        let line = line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let spec: TaskSpec = serde_json::from_str(line)
            .with_context(|| format!("línea {}: JSON inválido", i + 1))?;
        tasks.push(spec);
    }
    Ok(tasks)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn spec(id: &str, task: &str, cases: &[&str]) -> TaskSpec {
        TaskSpec {
            id: id.into(),
            task: task.into(),
            contract: cases.iter().map(|s| s.to_string()).collect(),
            language: "python".into(),
            entry: "solution".into(),
        }
    }

    /// Generador de prueba: devuelve la siguiente respuesta de una cola.
    struct QueueGenerator {
        responses: std::sync::Mutex<Vec<&'static str>>,
    }

    impl QueueGenerator {
        fn new(responses: Vec<&'static str>) -> Self {
            Self {
                responses: std::sync::Mutex::new(responses),
            }
        }
    }

    #[async_trait::async_trait]
    impl CandidateGenerator for QueueGenerator {
        async fn generate(&self, _prompt: &str) -> Result<String> {
            let mut q = self.responses.lock().unwrap();
            if q.is_empty() {
                anyhow::bail!("sin más respuestas")
            } else {
                Ok(q.remove(0).to_string())
            }
        }
    }

    #[tokio::test]
    async fn only_candidates_that_pass_the_contract_are_kept() {
        let tasks = vec![spec("double", "Return double of x", &["f(2) == 4"])];
        // 1º incorrecto, 2º correcto.
        let gen = QueueGenerator::new(vec![
            "def f(x):\n    return x + 1\n",
            "def f(x):\n    return x * 2\n",
        ]);
        let dir = tempfile::TempDir::new().unwrap();
        let cfg = SynthesisConfig {
            candidates_per_task: 3,
            val_fraction: 0.0,
            max_accepted_per_task: 5,
            ..Default::default()
        };
        let report = synthesize(&tasks, &cfg, &gen, dir.path()).await.unwrap();
        assert_eq!(report.accepted, 1);
        assert_eq!(report.rejected, 1);
        assert_eq!(report.train_samples, 1);
        assert_eq!(report.val_samples, 0);

        let train = std::fs::read_to_string(dir.path().join("train.jsonl")).unwrap();
        assert!(train.contains("return x * 2"));
        assert!(
            !train.contains("return x + 1"),
            "no debe entrar el incorrecto"
        );
    }

    #[tokio::test]
    async fn a_wrong_model_yields_no_training_data_instead_of_garbage() {
        let tasks = vec![spec("double", "Return double of x", &["f(2) == 4"])];
        // Todas incorrectas.
        let gen = QueueGenerator::new(vec![
            "def f(x):\n    return x + 1\n",
            "def f(x):\n    return 0\n",
            "def f(x):\n    return x\n",
        ]);
        let dir = tempfile::TempDir::new().unwrap();
        let cfg = SynthesisConfig {
            candidates_per_task: 3,
            val_fraction: 0.0,
            ..Default::default()
        };
        let report = synthesize(&tasks, &cfg, &gen, dir.path()).await.unwrap();
        assert_eq!(report.accepted, 0);
        assert_eq!(report.rejected, 3);
        assert_eq!(report.acceptance_rate, 0.0);
        let train = std::fs::read_to_string(dir.path().join("train.jsonl")).unwrap();
        assert!(
            train.is_empty(),
            "el dataset debe quedar vacío, no con errores"
        );
    }

    #[tokio::test]
    async fn duplicate_completions_are_removed() {
        let tasks = vec![spec("double", "Return double of x", &["f(2) == 4"])];
        let gen = QueueGenerator::new(vec![
            "def f(x):\n    return x * 2\n",
            "def f(x):\n    return  x  *  2\n", // mismo código, distinto espaciado
        ]);
        let dir = tempfile::TempDir::new().unwrap();
        let cfg = SynthesisConfig {
            candidates_per_task: 3,
            val_fraction: 0.0,
            max_accepted_per_task: 5,
            ..Default::default()
        };
        let report = synthesize(&tasks, &cfg, &gen, dir.path()).await.unwrap();
        assert_eq!(report.accepted, 1);
        assert_eq!(report.duplicates_removed, 1);
    }

    #[tokio::test]
    async fn duplicate_tasks_are_decontaminated() {
        let tasks = vec![
            spec("a", "Return double of x", &["f(2) == 4"]),
            spec("b", "  return DOUBLE of x ", &["f(2) == 4"]),
        ];
        let gen = QueueGenerator::new(vec!["def f(x):\n    return x * 2\n"]);
        let dir = tempfile::TempDir::new().unwrap();
        let cfg = SynthesisConfig {
            candidates_per_task: 1,
            val_fraction: 0.0,
            ..Default::default()
        };
        let report = synthesize(&tasks, &cfg, &gen, dir.path()).await.unwrap();
        assert_eq!(report.decontaminated, 1);
        assert_eq!(report.accepted, 1);
    }

    #[test]
    fn split_is_deterministic_for_the_same_seed() {
        let a = split_bucket("task-1", 42);
        let b = split_bucket("task-1", 42);
        assert_eq!(a, b);
        assert!((0.0..1.0).contains(&a));
        // Semillas distintas pueden cambiar el bucket (no se exige que siempre).
        assert_ne!(split_bucket("task-1", 42), split_bucket("task-1", 43));
    }

    #[tokio::test]
    async fn tasks_without_contract_are_rejected() {
        let tasks = vec![spec("x", "do something", &[])];
        let gen = QueueGenerator::new(vec!["def f(): pass\n"]);
        let dir = tempfile::TempDir::new().unwrap();
        let err = synthesize(&tasks, &SynthesisConfig::default(), &gen, dir.path())
            .await
            .unwrap_err();
        assert!(err.to_string().contains("contrato"));
    }

    #[tokio::test]
    async fn manifest_records_acceptance_rate_and_hash() {
        let tasks = vec![spec("double", "Return double of x", &["f(2) == 4"])];
        let gen = QueueGenerator::new(vec!["def f(x):\n    return x * 2\n"]);
        let dir = tempfile::TempDir::new().unwrap();
        let cfg = SynthesisConfig {
            candidates_per_task: 1,
            val_fraction: 0.0,
            ..Default::default()
        };
        synthesize(&tasks, &cfg, &gen, dir.path()).await.unwrap();
        let manifest = std::fs::read_to_string(dir.path().join("manifest.json")).unwrap();
        let report: SynthesisReport = serde_json::from_str(&manifest).unwrap();
        assert_eq!(report.accepted, 1);
        assert_eq!(report.train_sha256.len(), 64);
        assert!(report.per_task[0].attempts >= 1);
    }

    #[test]
    fn load_tasks_reads_jsonl_and_skips_comments() {
        let dir = tempfile::TempDir::new().unwrap();
        let path = dir.path().join("tasks.jsonl");
        std::fs::write(
            &path,
            "# comentario\n{\"id\":\"a\",\"task\":\"t\",\"contract\":[\"f(1) == 1\"]}\n",
        )
        .unwrap();
        let tasks = load_tasks(&path).unwrap();
        assert_eq!(tasks.len(), 1);
        assert_eq!(tasks[0].id, "a");
    }

    #[test]
    fn normalize_task_ignores_case_and_whitespace() {
        assert_eq!(
            normalize_task("  Return  DOUBLE of x "),
            "return double of x"
        );
    }
}
