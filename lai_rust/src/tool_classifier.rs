//! Tool Classifier Service - DeBERTa-v3-small multi-label classification (REQ-051, REQ-054).
//!
//! Simple keyword-based heuristic classifier (fallback until DeBERTa model is ready).
//!
//! Referencias:
//! - TinyAgent (arXiv:2409.00608): DeBERTa-v3-small 16-label multi-label, recall 0.998
//! - DispatchQA (EMNLP 2025): sintético query→function_call
//! - Salesforce XLAM: 60k function calling samples

use anyhow::Result;
use std::collections::{HashMap, HashSet};

/// Tool labels (orden fijo = índice en vector de salida)
pub const TOOL_LABELS: [&str; 16] = [
    "read_file", "write_file", "edit", "replace_lines", "grep",
    "find_files", "list_dir", "run_command", "bash", "run_python",
    "apply_patch", "repo_map", "todo", "load_tools", "git_add", "git_commit",
];

/// Keywords heuristic para clasificación simple (fallback hasta que el modelo esté listo)
const TOOL_KEYWORDS: &[(&str, &[&str])] = &[
    ("read_file", &["lee", "read", "muestra", "ver", "cat", "head", "tail", "ver archivo"]),
    ("write_file", &["escribe", "write", "crea", "create", "nuevo archivo", "sobrescribe"]),
    ("edit", &["edita", "edit", "cambia", "modifica", "replace", "sustituye"]),
    ("replace_lines", &["reemplaza líneas", "replace lines", "líneas", "lineas"]),
    ("grep", &["busca", "grep", "search", "buscar", "encuentra"]),
    ("find_files", &["encuentra archivos", "find files", "lista archivos", "list files"]),
    ("list_dir", &["lista", "list", "directorio", "directory", "ls"]),
    ("run_command", &["ejecuta", "run", "comando", "command", "bash", "shell"]),
    ("bash", &["bash", "shell", "terminal", "comando"]),
    ("run_python", &["python", "py ", "script", "ejecuta python"]),
    ("apply_patch", &["patch", "diff", "aplica parche", "apply patch"]),
    ("repo_map", &["mapa", "map", "símbolos", "symbols", "repo map"]),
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
            model_path: "/home/kubuntu/lai/experiments/especializacion/out/deberta_tool_classifier".to_string(),
            tokenizer_path: "/home/kubuntu/lai/experiments/especializacion/out/deberta_tool_classifier".to_string(),
            threshold: 0.5,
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

    /// Clasifica una query usando heurística de palabras clave (fallback)
    pub fn classify(&mut self, query: &str) -> anyhow::Result<ToolClassification> {
        self.ensure_initialized()?;
        
        let query_lower = query.to_lowercase();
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
        let mut above_threshold: Vec<String> = Vec::new();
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
        let mut probabilities: HashMap<String, f32> = HashMap::new();
        for tool in TOOL_LABELS {
            probabilities.insert(tool.to_string(), 0.0);
        }
        for (tool, &score) in &scores {
            let max_score = scores.values().fold(0.0f32, |a, &b| a.max(b));
            if max_score > 0.0 {
                probabilities.insert(tool.clone(), score / max_score);
            }
        }
        
        // Tools above threshold
        let above_threshold: Vec<String> = scores.iter()
            .filter(|(_, &s)| s > 0.0)
            .map(|(t, _)| t.clone())
            .collect();
        
        Ok(ToolClassification {
            tools: if tools.is_empty() { vec!["read_file".to_string()] } else { tools },
            probabilities: HashMap::new(),
            above_threshold,
        })
    }
    
    /// Filters tool schemas to only include predicted tools
    pub fn filter_tools(&mut self, all_schemas: &[crate::tools::ToolSchema], query: &str) -> anyhow::Result<Vec<crate::tools::ToolSchema>> {
        let classification = self.classify(query)?;
        let predicted: HashSet<String> = classification.above_threshold.iter().cloned().collect();
        
        let mut filtered = Vec::new();
        for s in all_schemas {
            if classification.above_threshold.contains(&s.name) || essential_tools().contains(&s.name.as_str()) {
                filtered.push(s.clone());
            }
        }
        
        Ok(filtered)
    }
}

fn essential_tools() -> HashSet<&'static str> {
    ["read_file", "write_file", "edit", "replace_lines", "grep"].into_iter().collect()
}

// Global singleton
static TOOL_CLASSIFIER: std::sync::OnceLock<std::sync::Mutex<Option<ToolClassifier>>> = std::sync::OnceLock::new();

fn get_classifier_lock() -> std::sync::MutexGuard<'static, Option<ToolClassifier>> {
    static INSTANCE: std::sync::OnceLock<std::sync::Mutex<Option<ToolClassifier>>> = std::sync::OnceLock::new();
    INSTANCE.get_or_init(|| std::sync::Mutex::new(None)).lock().unwrap()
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
        Ok(vec!["read_file".to_string(), "write_file".to_string(), "grep".to_string()])
    }
}

/// Filter tool schemas based on query
pub fn filter_tool_schemas(query: &str, all_schemas: &[crate::tools::ToolSchema]) -> anyhow::Result<Vec<crate::tools::ToolSchema>> {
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
        let mut classifier = ToolClassifier::new(ToolClassifierConfig::default());
        let result = classifier.classify("lee el archivo src/main.rs").unwrap();
        assert!(result.tools.contains(&"read_file".to_string()));
        
        let result = classifier.classify("busca TODO en todo el proyecto").unwrap();
        assert!(result.tools.contains(&"grep".to_string()));
        
        let result = classifier.classify("crea un nuevo archivo config.yaml").unwrap();
        assert!(result.tools.contains(&"write_file".to_string()));
    }
}