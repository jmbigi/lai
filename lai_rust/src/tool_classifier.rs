//! Tool Classifier Service - DeBERTa-v3-small multi-label classification (REQ-051, REQ-054).
//!
//! Combines keyword-based heuristic with DeBERTa-v3-small multi-label classification.
//! Falls back to heuristic when model is not available.
//!
//! Referencias:
//! - TinyAgent (arXiv:2409.00608): DeBERTa-v3-small 16-label multi-label, recall 0.998
//! - DispatchQA (EMNLP 2025): sintético query→function_call
//! - Salesforce XLAM: 60k function calling samples

use std::collections::{HashMap, HashSet};
use std::path::Path;
use std::process::Command;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

/// Tras una inferencia lenta o fallida, se usa la heurística por palabras clave
/// durante el resto del proceso. Sin esto cada consulta relanzaba `python3` +
/// torch y recargaba el modelo (medido 2026-12-16: la medición de recall quedó
/// bloqueada minutos con 105 consultas).
static DEBERTA_DISABLED: AtomicBool = AtomicBool::new(false);

/// Tool labels (orden fijo = índice en vector de salida)
pub const TOOL_LABELS: [&str; 16] = [
    "read_file",
    "write_file",
    "edit",
    "replace_lines",
    "grep",
    "find_files",
    "list_dir",
    "run_command",
    "bash",
    "run_python",
    "apply_patch",
    "repo_map",
    "todo",
    "load_tools",
    "git_add",
    "git_commit",
];

/// Keywords heuristic para clasificación simple (fallback hasta que el modelo esté listo)
const TOOL_KEYWORDS: &[(&str, &[&str])] = &[
    (
        "read_file",
        &[
            "lee",
            "read",
            "muestra",
            "ver",
            "cat",
            "head",
            "tail",
            "ver archivo",
        ],
    ),
    (
        "write_file",
        &[
            "escribe",
            "write",
            "crea",
            "create",
            "nuevo archivo",
            "sobrescribe",
        ],
    ),
    (
        "edit",
        &[
            "edita",
            "edit",
            "cambia",
            "modifica",
            "replace",
            "sustituye",
        ],
    ),
    (
        "replace_lines",
        &["reemplaza líneas", "replace lines", "líneas", "lineas"],
    ),
    ("grep", &["busca", "grep", "search", "buscar", "encuentra"]),
    (
        "find_files",
        &[
            "encuentra archivos",
            "find files",
            "lista archivos",
            "list files",
        ],
    ),
    (
        "list_dir",
        &["lista", "list", "directorio", "directory", "ls"],
    ),
    (
        "run_command",
        &["ejecuta", "run", "comando", "command", "bash", "shell"],
    ),
    ("bash", &["bash", "shell", "terminal", "comando"]),
    ("run_python", &["python", "py ", "script", "ejecuta python"]),
    (
        "apply_patch",
        &["patch", "diff", "aplica parche", "apply patch"],
    ),
    (
        "repo_map",
        &["mapa", "map", "símbolos", "symbols", "repo map"],
    ),
    ("todo", &["todo", "tareas", "tasks", "plan"]),
    ("load_tools", &["carga tools", "load tools", "herramientas"]),
    ("git_add", &["git add", "add"]),
    ("git_commit", &["git commit", "commit"]),
];

/// Resultado de clasificación
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct ToolClassification {
    pub tools: Vec<String>,
    pub probabilities: std::collections::HashMap<String, f32>,
    pub above_threshold: Vec<String>,
}

/// Configuración del clasificador
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct ToolClassifierConfig {
    pub model_path: String,
    pub tokenizer_path: String,
    pub threshold: f32,
    pub max_length: usize,
}

impl Default for ToolClassifierConfig {
    fn default() -> Self {
        Self {
            model_path: "/home/kubuntu/lai/experiments/especializacion/out/deberta_tool_classifier"
                .to_string(),
            tokenizer_path:
                "/home/kubuntu/lai/experiments/especializacion/out/deberta_tool_classifier"
                    .to_string(),
            threshold: 0.05,
            max_length: 256,
        }
    }
}

/// Clasificador simple basado en palabras clave (fallback hasta que el modelo DeBERTa esté listo)
pub struct ToolClassifier {
    config: ToolClassifierConfig,
    initialized: bool,
}

impl ToolClassifier {
    pub fn new(config: ToolClassifierConfig) -> Self {
        Self {
            config,
            initialized: false,
        }
    }

    fn ensure_initialized(&mut self) -> anyhow::Result<()> {
        if self.initialized {
            return Ok(());
        }
        // Cargar modelo DeBERTa real cuando esté disponible (REQ-054)
        self.initialized = true;
        Ok(())
    }

    /// Clasifica una query usando DeBERTa + heurística de palabras clave
    pub fn classify(&mut self, query: &str) -> anyhow::Result<ToolClassification> {
        self.ensure_initialized()?;

        // Try DeBERTa first
        let classifier_disabled = std::env::var("LAI_TOOL_CLASSIFIER")
            .map(|value| {
                matches!(
                    value.trim().to_ascii_lowercase().as_str(),
                    "0" | "false" | "no" | "off"
                )
            })
            .unwrap_or(false);
        let deberta_result = if classifier_disabled
            || DEBERTA_DISABLED.load(Ordering::Relaxed)
            || !Path::new(&self.config.model_path).exists()
        {
            Err(anyhow::anyhow!(
                "clasificador DeBERTa desactivado o modelo ausente"
            ))
        } else {
            deberta_classify(query, self.config.threshold, &self.config.model_path)
        };

        if let Ok(mut deberta_class) = deberta_result {
            // Always include essential tools
            for essential in essential_tools() {
                if !deberta_class.tools.contains(&essential.to_string()) {
                    deberta_class.tools.push(essential.to_string());
                }
            }

            // Ensure probabilities exist for all tools
            for tool in TOOL_LABELS {
                deberta_class
                    .probabilities
                    .entry(tool.to_string())
                    .or_insert(0.0);
            }

            // Combine DeBERTa above_threshold with essential tools
            let mut combined_above = deberta_class.above_threshold;
            for essential in essential_tools() {
                if !combined_above.contains(&essential.to_string()) {
                    combined_above.push(essential.to_string());
                }
            }
            deberta_class.above_threshold = combined_above;

            return Ok(deberta_class);
        }

        // Fallback to keyword heuristic
        let mut scores = HashMap::new();

        // Puntuación por palabras clave
        for (tool, keywords) in TOOL_KEYWORDS {
            let mut score = 0.0;
            for kw in *keywords {
                if query.to_lowercase().contains(kw) {
                    score += 1.0;
                }
            }
            if score > 0.0 {
                scores.insert(tool.to_string(), score);
            }
        }

        // Normalizar y filtrar
        let mut probabilities = HashMap::new();
        let mut tools: Vec<String> = Vec::new();

        let max_score = scores.values().fold(0.0f32, |a, &b| a.max(b));
        if max_score > 0.0 {
            for (tool, &score) in &scores {
                let normalized = score / max_score;
                if normalized >= 0.3 {
                    probabilities.insert(tool.clone(), normalized);
                    if normalized >= 0.5 {
                        tools.push(tool.clone());
                    }
                }
            }
        }

        // Always include at least read_file
        if tools.is_empty() {
            tools.push("read_file".to_string());
        }

        // Fill probabilities for all tools
        for tool in TOOL_LABELS {
            probabilities.entry(tool.to_string()).or_insert(0.0);
        }
        for (tool, &score) in &scores {
            let max_score = scores.values().fold(0.0f32, |a, &b| a.max(b));
            if max_score > 0.0 {
                probabilities.insert(tool.clone(), score / max_score);
            }
        }

        // Tools above threshold
        let above_threshold: Vec<String> = scores
            .iter()
            .filter(|(_, &s)| s > 0.0)
            .map(|(t, _)| t.clone())
            .collect();

        Ok(ToolClassification {
            tools: if tools.is_empty() {
                vec!["read_file".to_string()]
            } else {
                tools
            },
            probabilities,
            above_threshold,
        })
    }

    /// Filters tool schemas to only include predicted tools
    pub fn filter_tools(
        &mut self,
        all_schemas: &[crate::tools::ToolSchema],
        query: &str,
    ) -> anyhow::Result<Vec<crate::tools::ToolSchema>> {
        let classification = self.classify(query)?;

        let mut filtered = Vec::new();
        for s in all_schemas {
            if classification.above_threshold.contains(&s.name)
                || essential_tools().contains(&s.name.as_str())
            {
                filtered.push(s.clone());
            }
        }

        Ok(filtered)
    }
}

fn essential_tools() -> HashSet<&'static str> {
    ["read_file", "write_file", "edit", "replace_lines", "grep"]
        .into_iter()
        .collect()
}

/// Llama al script Python de inferencia DeBERTa
fn deberta_classify(
    query: &str,
    threshold: f32,
    model_path: &str,
) -> anyhow::Result<ToolClassification> {
    let mut command = Command::new("python3");
    command.args([
        "/home/kubuntu/lai/experiments/especializacion/infer_tool_classifier.py",
        query,
        &threshold.to_string(),
        model_path,
    ]);
    let started = Instant::now();
    let output = match crate::tools::run_with_timeout(command, Duration::from_secs(15)) {
        Ok(output) => output,
        Err(error) => {
            DEBERTA_DISABLED.store(true, Ordering::Relaxed);
            eprintln!(
                "⚠ Clasificador DeBERTa no disponible ({error}); se usa la heurística \
                 por palabras clave para el resto del proceso"
            );
            return Err(error);
        }
    };
    if started.elapsed() > Duration::from_secs(3) {
        DEBERTA_DISABLED.store(true, Ordering::Relaxed);
        eprintln!(
            "⚠ Clasificador DeBERTa lento ({:.1}s por consulta); se usa la heurística \
             por palabras clave para el resto del proceso",
            started.elapsed().as_secs_f64()
        );
    }

    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        return Err(anyhow::anyhow!("DeBERTa inference failed: {}", stderr));
    }

    let stdout = String::from_utf8(output.stdout)?;
    let result: serde_json::Value = serde_json::from_str(stdout.trim())?;

    if let Some(error) = result.get("error") {
        return Err(anyhow::anyhow!("DeBERTa error: {}", error));
    }

    let tools = result["tools"]
        .as_array()
        .map(|arr| {
            arr.iter()
                .filter_map(|v| v.as_str().map(|s| s.to_string()))
                .collect()
        })
        .unwrap_or_default();

    let probabilities = result["probabilities"]
        .as_object()
        .map(|obj| {
            obj.iter()
                .filter_map(|(k, v)| v.as_f64().map(|f| (k.clone(), f as f32)))
                .collect()
        })
        .unwrap_or_default();

    let above_threshold = result["above_threshold"]
        .as_array()
        .map(|arr| {
            arr.iter()
                .filter_map(|v| v.as_str().map(|s| s.to_string()))
                .collect()
        })
        .unwrap_or_default();

    Ok(ToolClassification {
        tools,
        probabilities,
        above_threshold,
    })
}

// Global singleton (una única instancia perezosa para todo el proceso).
fn get_classifier_lock() -> std::sync::MutexGuard<'static, Option<ToolClassifier>> {
    static INSTANCE: std::sync::OnceLock<std::sync::Mutex<Option<ToolClassifier>>> =
        std::sync::OnceLock::new();
    INSTANCE
        .get_or_init(|| std::sync::Mutex::new(None))
        .lock()
        .unwrap()
}

/// Initialize global classifier
pub fn init_tool_classifier(config: ToolClassifierConfig) -> anyhow::Result<()> {
    let mut guard = crate::tool_classifier::get_classifier_lock();
    *guard = Some(ToolClassifier::new(config));
    Ok(())
}

/// Classify query and return predicted tools
pub fn classify_tools(query: &str, _threshold: Option<f32>) -> anyhow::Result<Vec<String>> {
    let mut guard = get_classifier_lock();
    if guard.is_none() {
        *guard = Some(ToolClassifier::new(ToolClassifierConfig::default()));
    }
    if let Some(ref mut classifier) = guard.as_mut() {
        let result = classifier.classify(query)?;
        Ok(result.tools)
    } else {
        Ok(vec![
            "read_file".to_string(),
            "write_file".to_string(),
            "grep".to_string(),
        ])
    }
}

/// Filter tool schemas based on query
pub fn filter_tool_schemas(
    query: &str,
    all_schemas: &[crate::tools::ToolSchema],
) -> anyhow::Result<Vec<crate::tools::ToolSchema>> {
    let mut guard = crate::tool_classifier::get_classifier_lock();
    if guard.is_none() {
        *guard = Some(ToolClassifier::new(ToolClassifierConfig::default()));
    }
    if let Some(ref mut classifier) = guard.as_mut() {
        classifier.filter_tools(all_schemas, query)
    } else {
        Ok(Vec::new())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_keyword_classification() {
        let config = ToolClassifierConfig {
            model_path: "/nonexistent/deberta-tool-classifier".to_string(),
            tokenizer_path: "/nonexistent/deberta-tool-classifier".to_string(),
            ..ToolClassifierConfig::default()
        };
        let mut classifier = ToolClassifier::new(config);
        let result = classifier.classify("lee el archivo src/main.rs").unwrap();
        assert!(result.tools.contains(&"read_file".to_string()));

        let result = classifier
            .classify("busca TODO en todo el proyecto")
            .unwrap();
        assert!(result.tools.contains(&"grep".to_string()));

        let result = classifier
            .classify("crea un nuevo archivo config.yaml")
            .unwrap();
        assert!(result.tools.contains(&"write_file".to_string()));
    }

    /// Regresión 2026-12-16: con el modelo ausente no se debe lanzar
    /// `python3`+torch por consulta; la heurística responde en el acto.
    #[test]
    fn missing_model_uses_keywords_without_spawning_python() {
        let config = ToolClassifierConfig {
            model_path: "/nonexistent/deberta-tool-classifier".to_string(),
            tokenizer_path: "/nonexistent/deberta-tool-classifier".to_string(),
            ..ToolClassifierConfig::default()
        };
        let mut classifier = ToolClassifier::new(config);
        let started = std::time::Instant::now();
        for _ in 0..20 {
            let result = classifier.classify("lee el archivo src/main.rs").unwrap();
            assert!(
                result
                    .probabilities
                    .get("read_file")
                    .copied()
                    .unwrap_or(0.0)
                    > 0.0
            );
        }
        assert!(
            started.elapsed() < std::time::Duration::from_secs(2),
            "20 consultas con el modelo ausente no deben lanzar Python"
        );
    }
}
