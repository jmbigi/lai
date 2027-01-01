//! Tool RAG + Active Inference Integration (REQ-051, REQ-054, REQ-055).
//!
//! Combines DeBERTa-v3-small Tool Classifier (TinyAgent style) with
//! Active Inference (VFE/EFE/EIG) for intelligent tool selection and planning.
//!
//! Referencias:
//! - TinyAgent (arXiv:2409.00608): DeBERTa-v3-small multi-label, recall 0.998
//! - Friston et al. (2017) Active Inference: A Process Theory
//! - Da Costa et al. (2020) Active inference on discrete state-spaces
//! - Friston et al. (2015) Active Inference, epistemic value, and vicarious trial and error

use anyhow::Result;
use std::collections::{HashMap, HashSet};

#[cfg(feature = "active-inference")]
use crate::active_inference::ActiveInferenceEngine;
#[cfg(not(feature = "active-inference"))]
use crate::active_inference::SimpleAgent;
use crate::tools::ToolSchema;

/// Configuración para Tool RAG + Active Inference
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct ToolRAGConfig {
    /// Habilitar DeBERTa classifier para filtrado de tools
    pub enable_classifier: bool,
    /// Habilitar Active Inference para planificación
    pub enable_active_inference: bool,
    /// Umbral de confianza para classifier (0.0-1.0)
    pub classifier_threshold: f32,
    /// Umbral EIG para considerar una acción epistémica
    pub eig_threshold: f32,
    /// Máximo número de tools a enviar al LLM (tras filtrado)
    pub max_tools: usize,
    /// Configuración del clasificador
    pub classifier_config: Option<crate::tool_classifier::ToolClassifierConfig>,
    /// Configuración Active Inference
    pub ai_config: Option<AIConfig>,
}

impl Default for ToolRAGConfig {
    fn default() -> Self {
        Self {
            enable_classifier: true,
            enable_active_inference: true,
            classifier_threshold: 0.05,
            eig_threshold: 0.3,
            max_tools: 10,
            classifier_config: None,
            ai_config: None,
        }
    }
}

/// Configuración simplificada de Active Inference
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct AIConfig {
    /// Horizonte de planificación (T)
    pub planning_horizon: usize,
    /// Factor de temperatura para softmax de políticas
    pub policy_temperature: f32,
    /// Peso del valor epistémico vs pragmático
    pub epistemic_weight: f32,
    /// Umbral de EIG para considerar una acción epistémica
    pub eig_threshold: f32,
    /// Habilitar T-maze test mode para debugging
    pub tmaze_test_mode: bool,
}

impl Default for AIConfig {
    fn default() -> Self {
        Self {
            planning_horizon: 2,
            policy_temperature: 1.0,
            epistemic_weight: 1.0,
            eig_threshold: 0.3,
            tmaze_test_mode: false,
        }
    }
}

/// Resultado de selección de tools
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct ToolSelection {
    /// Tools seleccionados para enviar al LLM
    pub selected_tools: Vec<String>,
    /// Tools filtrados (no enviados)
    pub filtered_tools: Vec<String>,
    /// Probabilidades del classifier
    pub probabilities: HashMap<String, f32>,
    /// Valor EIG estimado para cada tool
    pub eig_values: HashMap<String, f32>,
    /// Si se usó Active Inference para la selección
    pub used_active_inference: bool,
    /// EFE por tool seleccionado (mismo orden que `selected_tools`); vacío
    /// si no hubo inferencia activa. REQ-059: alimenta la telemetría VFE/EIG.
    #[serde(default)]
    pub efe_values: Vec<f64>,
}

/// Plan generado por Active Inference
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct AIPlan {
    /// Secuencia de pasos (tool + args)
    pub steps: Vec<AIPlanStep>,
    /// EIG total estimado
    pub total_eig: f32,
    /// VFE (Variational Free Energy) estimado
    pub vfe: f32,
    /// EFE (Expected Free Energy) estimado
    pub efe: f32,
}

/// Paso individual en el plan
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct AIPlanStep {
    pub tool: String,
    pub args: serde_json::Value,
    pub eig: f32,
    pub rationale: String,
}

/// Servicio principal: Tool RAG + Active Inference
pub struct ToolRAGService {
    config: ToolRAGConfig,
    classifier: Option<crate::tool_classifier::ToolClassifier>,
    #[cfg(feature = "active-inference")]
    ai_agent: Option<ActiveInferenceEngine>,
    #[cfg(not(feature = "active-inference"))]
    ai_agent: Option<SimpleAgent>,
    initialized: bool,
}

impl ToolRAGService {
    pub fn new(config: ToolRAGConfig) -> Self {
        Self {
            config,
            classifier: None,
            ai_agent: None,
            initialized: false,
        }
    }

    /// Inicializa el clasificador y agente AI
    fn ensure_initialized(&mut self) -> Result<()> {
        if self.initialized {
            return Ok(());
        }

        // Inicializar classifier
        if self.config.enable_classifier {
            let config = self.config.classifier_config.clone().unwrap_or_default();
            self.classifier = Some(crate::tool_classifier::ToolClassifier::new(config));
        }

        // Inicializar Active Inference agent
        if self.config.enable_active_inference {
            #[cfg(feature = "active-inference")]
            {
                let crate::active_inference::GenerativeMatrices { a, b, c, d } =
                    crate::active_inference::build_tmaze_pomdp();
                let engine = crate::active_inference::ActiveInferenceEngine::new(a, b, c, d)
                    .map_err(|e| anyhow::anyhow!("ActiveInferenceEngine init failed: {}", e))?;
                self.ai_agent = Some(engine);
            }
            #[cfg(not(feature = "active-inference"))]
            {
                self.ai_agent = Some(SimpleAgent::new());
            }
        }

        self.initialized = true;
        Ok(())
    }

    /// Selecciona tools usando classifier + Active Inference
    pub fn select_tools(
        &mut self,
        query: &str,
        available_tools: &[ToolSchema],
    ) -> Result<ToolSelection> {
        self.ensure_initialized()?;

        let mut selected = Vec::new();
        let mut filtered = Vec::new();
        let mut probabilities = HashMap::new();
        let mut eig_values = HashMap::new();
        let mut used_ai = false;

        // 1. Clasificador: obtener tools predichos
        if self.config.enable_classifier {
            if let Some(ref mut _classifier) = self.classifier {
                let tools = crate::tool_classifier::classify_tools(query, None)?;
                for tool in tools {
                    selected.push(tool);
                }
            }
        }

        // 2. Active Inference: EIG exacto de un POMDP binario específico de la
        // herramienta (estado oculto: irrelevante/relevante para la consulta).
        // `information_gain` calcula I(S;O|a) en nats; ya no se usan constantes
        // estáticas por nombre de herramienta.
        if self.config.enable_active_inference && self.ai_agent.is_some() {
            used_ai = true;
            // H2 (pre-registrado): seleccionar top-k por utilidad
            // U = relevancia + 0.25 * EIG exacto en lugar de un umbral fijo.
            // El umbral descartaba casi todas las herramientas (0,47 de media
            // en el A/B n=80 de desarrollo). Se fija λ=0.25 antes del holdout.
            let mut ranked: Vec<(String, f64, f64, f64)> = crate::tool_rag::TOOL_LABELS
                .iter()
                .map(|tool| {
                    let (eig, relevance, efe) = Self::tool_eig_and_efe(query, tool);
                    (tool.to_string(), relevance, eig, efe)
                })
                .collect();
            for (tool, relevance, eig, _) in &ranked {
                eig_values.insert(tool.clone(), *eig as f32);
                probabilities.insert(tool.clone(), *relevance as f32);
            }
            ranked.sort_by(|a, b| {
                let ua = a.1 + 0.25 * a.2;
                let ub = b.1 + 0.25 * b.2;
                ub.partial_cmp(&ua)
                    .unwrap_or(std::cmp::Ordering::Equal)
                    .then_with(|| b.1.partial_cmp(&a.1).unwrap_or(std::cmp::Ordering::Equal))
                    .then_with(|| a.0.cmp(&b.0))
            });
            let ai_k = self.config.max_tools.min(5);
            for (tool, _, _, _) in ranked.into_iter().take(ai_k) {
                if !selected.contains(&tool) {
                    selected.push(tool);
                }
            }
        }

        // Filtrar: solo herramientas disponibles
        let available: HashSet<&str> = available_tools.iter().map(|s| s.name.as_str()).collect();
        let mut final_selected = Vec::new();
        for tool in selected {
            if available.contains(tool.as_str()) && final_selected.len() < self.config.max_tools {
                final_selected.push(tool);
            }
        }

        // Siempre incluir tools esenciales
        for essential in ["read_file", "write_file", "edit", "replace_lines", "grep"] {
            if !final_selected.contains(&essential.to_string()) {
                final_selected.push(essential.to_string());
            }
        }

        // Filtrar duplicados y limitar
        let mut seen = HashSet::new();
        final_selected.retain(|tool| seen.insert(tool.clone()));
        final_selected.truncate(self.config.max_tools);

        // Tools filtrados (no seleccionados)
        for tool in available_tools {
            if !final_selected.contains(&tool.name) {
                filtered.push(tool.name.clone());
            }
        }

        // EFE por tool seleccionado (REQ-059): en el mismo orden que
        // `selected_tools` para que la traza VFE/EIG sea alineable.
        let mut efe_values = Vec::new();
        if used_ai {
            for tool in &final_selected {
                let (_, _, efe) = Self::tool_eig_and_efe(query, tool);
                efe_values.push(efe);
            }
        }

        Ok(ToolSelection {
            selected_tools: final_selected,
            filtered_tools: filtered,
            probabilities,
            eig_values,
            used_active_inference: used_ai,
            efe_values,
        })
    }

    /// EIG y EFE exactos para una herramienta sobre un POMDP binario.
    ///
    /// Estado oculto `s ∈ {irrelevante, relevante}`; observación `o ∈ {sin
    /// evidencia, evidencia}`. La probabilidad previa de relevancia sale de los
    /// tokens/sinónimos de la consulta que coinciden con la herramienta. La
    /// matriz A (`p(o|s)`) depende de si la herramienta es epistémica (lectura/
    /// búsqueda) o pragmática (edición/ejecución). B es identidad (observar no
    /// cambia el estado en este horizonte de un paso).
    ///
    /// Devuelve `(eig, prior_relevancia, efe)`.
    fn tool_eig_and_efe(query: &str, tool: &str) -> (f64, f64, f64) {
        let relevance = tool_relevance_prior(query, tool);
        let beliefs = vec![1.0 - relevance, relevance];
        let a = tool_likelihood_matrix(tool);
        let b = vec![vec![vec![1.0, 0.0], vec![0.0, 1.0]]];
        let c = vec![0.0, 1.0];
        let eig = crate::active_inference::information_gain(&a, &b, &beliefs, 0);
        let efe = crate::active_inference::one_step_efe(&a, &b, &c, &beliefs, 0);
        (eig, relevance, efe)
    }

    /// Genera un plan usando Active Inference
    pub fn generate_plan(&mut self, query: &str, available_tools: &[ToolSchema]) -> Result<AIPlan> {
        self.ensure_initialized()?;

        let mut steps = Vec::new();
        let mut total_eig = 0.0;
        let mut total_vfe = 0.0;
        let mut total_efe = 0.0;

        if self.config.enable_active_inference {
            // First, select tools (this may initialize ai_agent)
            let tools = self.select_tools(query, available_tools)?;

            // Then use ai_agent if available
            if self.ai_agent.is_some() {
                // Usar Active Inference para planificar
                #[cfg(feature = "active-inference")]
                let _ctx = {
                    // Con feature: usar test T-maze real
                    let _ = crate::active_inference::tmaze_causality_gate();
                    "epistemic"
                };
                #[cfg(not(feature = "active-inference"))]
                let _ctx = if crate::active_inference::run_tmaze_epistemic_test(1, true) > 0.9 {
                    "epistemic"
                } else {
                    "pragmatic"
                };

                for (i, tool) in tools.selected_tools.iter().enumerate() {
                    let (eig, relevance, efe) = Self::tool_eig_and_efe(query, tool);
                    total_eig += eig as f32;
                    total_efe += efe as f32;

                    steps.push(AIPlanStep {
                        tool: tool.clone(),
                        args: serde_json::json!({}),
                        eig: eig as f32,
                        rationale: format!(
                            "Paso {}: usar {} para {} (EIG={:.3}, relevancia={:.2}, EFE={:.3})",
                            i + 1,
                            tool,
                            query,
                            eig,
                            relevance,
                            efe
                        ),
                    });
                }

                // Sin observación todavía no hay VFE que reportar: se deja 0.0
                // en vez de inventar 0.5 (Regla 6).
                total_vfe = 0.0;
            }
        }

        Ok(AIPlan {
            steps,
            total_eig,
            vfe: total_vfe,
            efe: total_efe,
        })
    }
}

// Tool labels del rango EIG (las 27 herramientas del registro; el clasificador
// DeBERTa mantiene sus 16 etiquetas propias en `tool_classifier::TOOL_LABELS`).
pub const TOOL_LABELS: [&str; 27] = [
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
    "git_status",
    "git_diff",
    "git_rollback",
    "git_undo",
    "git_worktree_add",
    "git_worktree_list",
    "git_worktree_remove",
    "git_blame",
    "session_fork",
    "web_search",
    "web_fetch",
];

/// Tokens de consulta normalizados (minúsculas, sin tildes simples).
fn query_tokens(query: &str) -> Vec<String> {
    query
        .to_lowercase()
        .split(|c: char| !c.is_alphanumeric() && c != '_')
        .filter(|t| !t.is_empty())
        .map(|t| {
            t.replace('á', "a")
                .replace('é', "e")
                .replace('í', "i")
                .replace('ó', "o")
                .replace('ú', "u")
        })
        .collect()
}

/// Palabras clave (español/inglés) asociadas a cada herramienta.
fn tool_keywords(tool: &str) -> &'static [&'static str] {
    match tool {
        "read_file" => &[
            "read",
            "leer",
            "lee",
            "inspect",
            "ver",
            "open",
            "abrir",
            "file",
            "archivo",
            "contenido",
            "lines",
        ],
        "write_file" => &[
            "write", "escribir", "create", "crear", "generar", "generate", "nuevo", "new", "file",
            "archivo",
        ],
        "edit" => &[
            "edit",
            "editar",
            "change",
            "cambiar",
            "modify",
            "modificar",
            "fix",
            "arreglar",
            "corregir",
            "update",
            "actualizar",
        ],
        "replace_lines" => &[
            "replace",
            "reemplazar",
            "line",
            "linea",
            "range",
            "rango",
            "edit",
            "cambiar",
        ],
        "grep" => &[
            "grep",
            "search",
            "buscar",
            "busca",
            "encontrar",
            "find",
            "pattern",
            "patron",
            "contiene",
            "texto",
            "match",
        ],
        "find_files" => &[
            "find",
            "buscar",
            "archivos",
            "files",
            "glob",
            "nombre",
            "name",
            "localizar",
        ],
        "list_dir" => &[
            "list",
            "listar",
            "directory",
            "directorio",
            "carpeta",
            "folder",
            "ls",
            "estructura",
        ],
        "run_command" => &[
            "run", "ejecutar", "command", "comando", "test", "tests", "pytest", "cargo", "npm",
            "build", "shell",
        ],
        "bash" => &[
            "bash", "shell", "terminal", "command", "comando", "ejecutar", "script",
        ],
        "run_python" => &["python", "script", "ejecutar", "run", "py"],
        "apply_patch" => &["patch", "parche", "diff", "apply", "aplicar", "cambio"],
        "repo_map" => &[
            "map",
            "mapa",
            "estructura",
            "structure",
            "simbolos",
            "symbols",
            "repo",
            "modulos",
        ],
        "todo" => &[
            "todo",
            "plan",
            "tarea",
            "task",
            "pendiente",
            "checklist",
            "pasos",
        ],
        "load_tools" => &[
            "tools",
            "herramientas",
            "load",
            "cargar",
            "descubrir",
            "discover",
        ],
        "git_add" => &["git", "add", "stage", "agregar", "preparar"],
        "git_commit" => &["commit", "git", "confirmar", "guardar"],
        "git_status" => &[
            "git",
            "status",
            "estado",
            "cambios",
            "working",
            "tree",
            "modificados",
        ],
        "git_diff" => &["git", "diff", "diferencias", "comparar", "cambios"],
        "git_rollback" => &["git", "rollback", "revertir", "restaurar", "volver"],
        "git_undo" => &["git", "undo", "deshacer", "ultimo", "commit", "reset"],
        "git_worktree_add" => &["git", "worktree", "add", "añadir", "crear", "rama"],
        "git_worktree_list" => &["git", "worktree", "list", "listar", "ramas", "arboles"],
        "git_worktree_remove" => &["git", "worktree", "remove", "eliminar", "borrar", "quitar"],
        "git_blame" => &["git", "blame", "autor", "linea", "quien", "historia"],
        "session_fork" => &["sesion", "session", "fork", "bifurcar", "clonar", "rama"],
        "web_search" => &["web", "search", "buscar", "internet", "online", "busqueda"],
        "web_fetch" => &[
            "web",
            "fetch",
            "url",
            "http",
            "descargar",
            "pagina",
            "enlace",
        ],
        _ => &[],
    }
}

/// Baseline estático del A/B de inferencia activa (WP3, Regla 18).
///
/// Devuelve las `k` herramientas con mayor `tool_relevance_prior` (empate por
/// nombre). Usa la misma señal léxica que alimenta el prior del EIG, sin EIG.
pub fn static_keyword_baseline(
    query: &str,
    available_tools: &[ToolSchema],
    k: usize,
) -> Vec<String> {
    let mut scored: Vec<(String, f64)> = available_tools
        .iter()
        .map(|tool| (tool.name.clone(), tool_relevance_prior(query, &tool.name)))
        .collect();
    scored.sort_by(|a, b| {
        b.1.partial_cmp(&a.1)
            .unwrap_or(std::cmp::Ordering::Equal)
            .then_with(|| a.0.cmp(&b.0))
    });
    scored.into_iter().take(k).map(|(name, _)| name).collect()
}

/// Probabilidad previa (0..1) de que la herramienta sea relevante para la consulta.
fn tool_relevance_prior(query: &str, tool: &str) -> f64 {
    let tokens = query_tokens(query);
    if tokens.is_empty() {
        return 0.15;
    }
    let mut score = 0.10_f64;
    if tool
        .split('_')
        .any(|part| !part.is_empty() && tokens.iter().any(|t| t == part))
    {
        score += 0.45;
    }
    let keywords = tool_keywords(tool);
    let matched = keywords
        .iter()
        .filter(|kw| tokens.iter().any(|t| t == *kw))
        .count();
    if matched > 0 {
        score += 0.35 * (matched as f64 / 2.0).min(1.0);
    }
    score.clamp(0.05, 0.95)
}

/// Matriz A (`p(o|s)`) de 2 observaciones × 2 estados (irrelevante, relevante).
fn tool_likelihood_matrix(tool: &str) -> Vec<Vec<f64>> {
    let epistemic = matches!(
        tool,
        "read_file" | "grep" | "find_files" | "list_dir" | "repo_map" | "load_tools"
    );
    let (sens, fp) = if epistemic {
        (0.90, 0.15)
    } else {
        (0.75, 0.30)
    };
    // obs 0 = sin evidencia, obs 1 = evidencia
    vec![vec![1.0 - fp, 1.0 - sens], vec![fp, sens]]
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tools::{ToolProfile, ToolRegistry};

    #[test]
    fn all_registry_tools_have_eig_labels_and_keywords() {
        let tools = ToolRegistry::new().get_tools_schema_for(ToolProfile::Full);
        assert_eq!(
            TOOL_LABELS.len(),
            tools.len(),
            "27 herramientas del registro"
        );
        for tool in &tools {
            assert!(
                TOOL_LABELS.contains(&tool.name.as_str()),
                "{} sin etiqueta EIG",
                tool.name
            );
            assert!(
                !tool_keywords(&tool.name).is_empty(),
                "{} sin keywords",
                tool.name
            );
        }
    }

    #[test]
    fn test_tool_selection_with_classifier() {
        let mut service = ToolRAGService::new(ToolRAGConfig::default());
        let tools = ToolRegistry::new().get_tools_schema_for(ToolProfile::Full);

        let result = service
            .select_tools("lee el archivo src/main.rs", &tools)
            .unwrap();
        assert!(result.selected_tools.contains(&"read_file".to_string()));
    }

    #[test]
    fn test_active_inference_plan() {
        let mut service = ToolRAGService::new(ToolRAGConfig {
            enable_active_inference: true,
            ..Default::default()
        });
        let tools = ToolRegistry::new().get_tools_schema_for(ToolProfile::Full);
        let plan = service
            .generate_plan("lee archivo y busca TODO", &tools)
            .unwrap();
        assert!(!plan.steps.is_empty());
        assert_eq!(plan.vfe, 0.0, "sin observación no se inventa VFE");
        assert!(plan.efe.is_finite());
    }

    #[test]
    fn exact_eig_depends_on_query_and_tool_class() {
        let (grep_eig, grep_rel, _) =
            ToolRAGService::tool_eig_and_efe("busca con grep el patron en los archivos", "grep");
        let (commit_eig, commit_rel, _) = ToolRAGService::tool_eig_and_efe(
            "busca con grep el patron en los archivos",
            "git_commit",
        );
        assert!(grep_rel > commit_rel, "relevancia dependiente de consulta");
        assert!(grep_eig > 0.0 && commit_eig > 0.0, "EIG exacto positivo");
        assert_ne!(
            grep_eig, commit_eig,
            "EIG no puede ser constante por herramienta"
        );

        let (grep_eig_edit, _, _) =
            ToolRAGService::tool_eig_and_efe("edita la funcion y ejecuta pytest", "grep");
        assert_ne!(
            grep_eig, grep_eig_edit,
            "la misma herramienta cambia de EIG con la creencia de la consulta"
        );
    }

    #[test]
    fn select_tools_reports_exact_nonconstant_eig_values() {
        let mut service = ToolRAGService::new(ToolRAGConfig {
            enable_active_inference: true,
            ..Default::default()
        });
        let tools = ToolRegistry::new().get_tools_schema_for(ToolProfile::Full);
        let selection = service
            .select_tools("edit the file and run pytest", &tools)
            .unwrap();
        assert!(selection.used_active_inference);
        assert!(!selection.eig_values.is_empty());
        let unique: HashSet<i32> = selection
            .eig_values
            .values()
            .map(|v| (v * 10_000.0) as i32)
            .collect();
        assert!(unique.len() > 1, "EIG debe variar entre herramientas");
        // La relevancia pragmática alta incluye edit aunque su EIG sea menor.
        assert!(selection.selected_tools.contains(&"edit".to_string()));
    }
}
