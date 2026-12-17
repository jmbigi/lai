//! Descomposición semántica de nodos jerárquicos con LLM local y validador determinista.
//! REQ-009, REQ-010

use crate::hierarchy::{DecompositionStatus, HierarchyNode};
use crate::llm::{LlmClient, Message};
use crate::routing::RiskLevel;
use crate::telemetry::{end_task_span, record_llm_call, task_span};
use anyhow::Result;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use std::time::Duration;
use uuid::Uuid;

/// Solicitud de descomposición para un nodo padre.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DecompositionRequest {
    pub parent_node: HierarchyNode,
    pub available_tools: Vec<String>,
    pub context_budget: u32,
    pub max_children: u32,
}

/// Resultado de la descomposición.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DecompositionResult {
    pub children: Vec<HierarchyNode>,
    pub warnings: Vec<String>,
}

/// Hijo propuesto por el LLM (schema estricto para parsing).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProposedChild {
    pub id: String,
    pub name: String,
    pub description: String,
    #[serde(default)]
    pub tool: Option<String>,
    #[serde(default)]
    pub arguments: serde_json::Value,
    #[serde(default)]
    pub depends_on: Vec<String>,
    pub estimated_tokens: u32,
    pub risk_level: String,
}

/// Política de descomposición (límites duros).
/// REQ-009
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DecompositionPolicy {
    pub max_depth: u32,
    pub max_children: u32,
    pub max_nodes: u32,
    pub token_budget: u32,
    pub time_budget_secs: u64,
    pub split_utilization: f32,
}

impl Default for DecompositionPolicy {
    fn default() -> Self {
        Self {
            max_depth: 3,
            max_children: 5,
            max_nodes: 50,
            token_budget: 50000,
            time_budget_secs: 1800,
            split_utilization: 0.5,
        }
    }
}

/// Respuesta estructurada esperada del LLM.
#[derive(Debug, Clone, Serialize, Deserialize)]
struct DecompositionResponse {
    pub children: Vec<ProposedChild>,
}

/// Validador 100% determinista (sin LLM).
/// REQ-009: validación estricta de hijos propuestos.
#[derive(Clone)]
pub struct DeterministicValidator {
    available_tools: BTreeSet<String>,
    context_budget: u32,
    max_children: u32,
    policy: DecompositionPolicy,
    current_depth: u32,
    existing_nodes: u32,
}

impl DeterministicValidator {
    pub fn new(available_tools: Vec<String>, context_budget: u32, max_children: u32) -> Self {
        Self {
            available_tools: available_tools.into_iter().collect(),
            context_budget,
            max_children,
            policy: DecompositionPolicy::default(),
            current_depth: 0,
            existing_nodes: 0,
        }
    }

    pub fn with_policy(mut self, policy: DecompositionPolicy) -> Self {
        self.policy = policy;
        self
    }

    pub fn with_context(mut self, current_depth: u32, existing_nodes: u32) -> Self {
        self.current_depth = current_depth;
        self.existing_nodes = existing_nodes;
        self
    }

    /// Valida una lista de hijos propuestos.
    /// Devuelve (válidos, errores).
    pub fn validate(
        &self,
        children: &[ProposedChild],
        parent_id: &str,
    ) -> (Vec<ProposedChild>, Vec<String>) {
        let mut errors = Vec::new();
        let mut valid = Vec::new();
        let mut seen_ids = BTreeSet::new();
        let mut id_to_idx = BTreeMap::new();

        // 1. IDs únicos y formato
        for (idx, child) in children.iter().enumerate() {
            if !seen_ids.insert(child.id.clone()) {
                errors.push(format!("ID duplicado en hijos: {}", child.id));
                continue;
            }
            if child.id.is_empty() {
                errors.push(format!("Hijo {}: ID vacío", idx));
                continue;
            }
            id_to_idx.insert(child.id.clone(), idx);
        }

        // 2. Número de hijos
        if children.len() > self.max_children as usize {
            errors.push(format!(
                "Demasiados hijos: {} > max_children {}",
                children.len(),
                self.max_children
            ));
        }
        if children.is_empty() {
            errors.push("Descomposición vacía: se requiere al menos 1 hijo".to_string());
        }

        // 3. Cada hijo individual
        for child in children {
            let mut child_ok = true;

            // tool existe en registry (o es None para paso de razonamiento)
            if let Some(tool) = &child.tool {
                if !self.available_tools.contains(tool) {
                    errors.push(format!("Hijo {}: tool '{}' no disponible", child.id, tool));
                    child_ok = false;
                }
            }

            // estimated_tokens <= context_budget
            if child.estimated_tokens == 0 {
                errors.push(format!("Hijo {}: estimated_tokens debe ser > 0", child.id));
                child_ok = false;
            } else if child.estimated_tokens > self.context_budget {
                errors.push(format!(
                    "Hijo {}: estimated_tokens {} > context_budget {}",
                    child.id, child.estimated_tokens, self.context_budget
                ));
                child_ok = false;
            }

            // risk_level válido
            let risk_valid = matches!(
                child.risk_level.as_str(),
                "Low" | "Medium" | "High" | "Critical"
            );
            if !risk_valid {
                errors.push(format!(
                    "Hijo {}: risk_level inválido '{}'",
                    child.id, child.risk_level
                ));
                child_ok = false;
            }

            // depends_on: referencias a IDs de hermanos (validación de DAG después)
            for dep in &child.depends_on {
                if !id_to_idx.contains_key(dep) && dep != parent_id {
                    errors.push(format!(
                        "Hijo {}: dependencia desconocida '{}'",
                        child.id, dep
                    ));
                    child_ok = false;
                }
            }

            if child_ok {
                valid.push(child.clone());
            }
        }

        // 4. Policy checks: depth, max_nodes, token_budget, time_budget
        let child_depth = self.current_depth + 1;
        if child_depth > self.policy.max_depth {
            errors.push(format!(
                "Profundidad excedida: {} > max_depth {}",
                child_depth, self.policy.max_depth
            ));
        }

        let projected_nodes = self.existing_nodes + valid.len() as u32;
        if projected_nodes > self.policy.max_nodes {
            errors.push(format!(
                "Nodos totales excedidos: {} > max_nodes {}",
                projected_nodes, self.policy.max_nodes
            ));
        }

        let total_estimated_tokens: u32 = valid.iter().map(|c| c.estimated_tokens).sum();
        if total_estimated_tokens > self.policy.token_budget {
            errors.push(format!(
                "Token budget excedido: {} > token_budget {}",
                total_estimated_tokens, self.policy.token_budget
            ));
        }

        let total_estimated_time: u64 = valid.iter().map(|c| c.estimated_tokens as u64 / 100).sum(); // rough estimate
        if total_estimated_time > self.policy.time_budget_secs {
            errors.push(format!(
                "Time budget excedido: {} > time_budget {}s",
                total_estimated_time, self.policy.time_budget_secs
            ));
        }

        // 5. Validar DAG (no ciclos entre hermanos)
        if !errors.is_empty() || valid.is_empty() {
            return (valid, errors);
        }

        if let Err(cycle_err) = Self::validate_dag(&valid) {
            errors.push(cycle_err);
        }

        (valid, errors)
    }

    fn validate_dag(children: &[ProposedChild]) -> Result<(), String> {
        let mut graph: BTreeMap<String, Vec<String>> = BTreeMap::new();
        let mut indegree: BTreeMap<String, u32> = BTreeMap::new();
        let child_ids: BTreeSet<String> = children.iter().map(|c| c.id.clone()).collect();

        // Solo añadir hijos al grafo inicial
        for child in children {
            graph.entry(child.id.clone()).or_default();
            indegree.entry(child.id.clone()).or_insert(0);
        }

        // Solo añadir aristas entre hijos (ignorar dependencias externas como el padre)
        for child in children {
            for dep in &child.depends_on {
                if child_ids.contains(dep) {
                    graph.entry(dep.clone()).or_default().push(child.id.clone());
                    *indegree.entry(child.id.clone()).or_insert(0) += 1;
                }
            }
        }

        // Kahn
        let mut queue: Vec<String> = indegree
            .iter()
            .filter(|(_, &deg)| deg == 0)
            .map(|(k, _)| k.clone())
            .collect();
        queue.sort();

        let mut visited = 0;
        while let Some(node) = queue.pop() {
            visited += 1;
            if let Some(neighbors) = graph.get(&node) {
                for n in neighbors {
                    let deg = indegree.get_mut(n).unwrap();
                    *deg -= 1;
                    if *deg == 0 {
                        queue.push(n.clone());
                    }
                }
            }
            queue.sort();
        }

        if visited != children.len() {
            return Err("Ciclo detectado en dependencias de hijos".to_string());
        }
        Ok(())
    }
}

/// Descompositor: usa LLM local + validador determinista.
/// REQ-009, REQ-010
pub struct Decomposer {
    pub llm_client: LlmClient,
    pub model_name: String,
    pub validator: DeterministicValidator,
    pub policy: DecompositionPolicy,
    pub max_retries: u32,
}

impl Decomposer {
    pub fn new(
        llm_client: LlmClient,
        validator: DeterministicValidator,
        policy: DecompositionPolicy,
    ) -> Self {
        let model_name = llm_client.model().to_string();
        Self {
            llm_client,
            model_name,
            validator,
            policy,
            max_retries: 3,
        }
    }

    pub fn with_max_retries(mut self, max_retries: u32) -> Self {
        self.max_retries = max_retries;
        self
    }

    /// Ejecuta la descomposición con reintentos guiados por validador.
    pub async fn decompose(
        &mut self,
        request: DecompositionRequest,
    ) -> Result<DecompositionResult, String> {
        let task_id = format!("decompose-{}", Uuid::new_v4());
        let start_time = std::time::Instant::now();
        task_span(&task_id, "decomposition", &request.parent_node.name);

        let mut last_errors = Vec::new();
        let mut warnings = Vec::new();

        for attempt in 0..=self.max_retries {
            let prompt = self.build_prompt(&request, &last_errors);

            // Nota: el routing real se hace en hierarchy.rs antes de llamar aquí.
            // Aquí asumimos que el llm_client ya tiene el modelo/endpoint correcto.

            // Un árbol de descomposición puede superar 4096 tokens; truncado
            // deja de ser JSON y el reintento gasta un turno entero.
            let outcome = self
                .llm_client
                .chat_with_native_tools_max_tokens(
                    vec![Message {
                        role: "user".to_string(),
                        content: prompt,
                        tool_calls: None,
                        tool_call_id: None,
                        name: None,
                    }],
                    None,
                    None,
                    8192,
                )
                .await
                .map_err(|e| format!("LLM error en descomposición: {}", e))?;

            record_llm_call(
                &task_id,
                &self.model_name,
                outcome.usage.get("prompt_tokens").and_then(|v| v.as_u64()),
                outcome
                    .usage
                    .get("completion_tokens")
                    .and_then(|v| v.as_u64()),
                outcome
                    .timings
                    .as_ref()
                    .and_then(|t| t.get("cache_n"))
                    .and_then(|v| v.as_u64()),
                outcome
                    .timings
                    .as_ref()
                    .and_then(|t| t.get("prompt_n"))
                    .and_then(|v| v.as_u64()),
                Duration::from_millis(
                    outcome
                        .timings
                        .as_ref()
                        .and_then(|v| v.get("total_ms"))
                        .and_then(|v| v.as_u64())
                        .unwrap_or(0),
                ),
                true,
                None,
            );

            let response_text = outcome.message.content;
            // Tolera fences markdown y texto alrededor del objeto JSON, igual
            // que el planificador (los modelos pequeños rara vez obedecen
            // «solo JSON»).
            let parsed: Result<DecompositionResponse, String> =
                crate::planner::extract_json_object(&response_text).and_then(|v| {
                    serde_json::from_value(v)
                        .map_err(|e| format!("JSON de descomposición inválido: {e}"))
                });

            match parsed {
                Ok(resp) => {
                    // Configurar validador con contexto del nodo padre
                    let validator_with_context = self
                        .validator
                        .clone()
                        .with_policy(self.policy.clone())
                        .with_context(
                            request.parent_node.depth,
                            self.estimate_existing_nodes(&request.parent_node),
                        );

                    let (valid_children, errors) =
                        validator_with_context.validate(&resp.children, &request.parent_node.id);
                    if errors.is_empty() {
                        // Convertir a HierarchyNode
                        let mut hierarchy_children = Vec::new();
                        for child in valid_children {
                            let hn = HierarchyNode {
                                id: child.id,
                                parent_id: Some(request.parent_node.id.clone()),
                                depth: request.parent_node.depth + 1,
                                name: child.name,
                                description: child.description,
                                task_class: request.parent_node.task_class,
                                estimated_tokens: child.estimated_tokens,
                                risk_level: RiskLevel::parse(&child.risk_level),
                                verification: request.parent_node.verification.clone(),
                                routing: None, // Se asigna en hierarchy.rs
                                decomposition: DecompositionStatus::Leaf,
                                children: Vec::new(),
                                aggregated_summary: None,
                                key_findings: None,
                                aggregation_confidence: None,
                                stage: None,
                                owner_model: None,
                                owner_profile: None,
                                artifact_contract: None,
                                success_criterion: None,
                                fallback_policy: None,
                                tool_outputs: Vec::new(),
                            };
                            hierarchy_children.push(hn);
                        }
                        end_task_span(
                            &task_id,
                            true,
                            start_time.elapsed(),
                            "Decomposition successful",
                        );
                        return Ok(DecompositionResult {
                            children: hierarchy_children,
                            warnings,
                        });
                    } else {
                        last_errors = errors;
                        warnings.push(format!(
                            "Intento {}: {}",
                            attempt + 1,
                            last_errors.join("; ")
                        ));
                    }
                }
                Err(e) => {
                    last_errors = vec![format!("JSON inválido: {}", e)];
                    warnings.push(format!("Intento {}: JSON parse error", attempt + 1));
                }
            }

            if attempt < self.max_retries {
                // Feedback para siguiente intento (en diseño real se haría multi-turn)
            }
        }

        end_task_span(
            &task_id,
            false,
            start_time.elapsed(),
            &format!(
                "Decomposition failed after {} attempts",
                self.max_retries + 1
            ),
        );
        Err(format!(
            "Descomposición falló tras {} intentos. Últimos errores: {}",
            self.max_retries + 1,
            last_errors.join("; ")
        ))
    }

    fn build_prompt(&self, request: &DecompositionRequest, previous_errors: &[String]) -> String {
        let tools_desc = request.available_tools.join(", ");
        let mut prompt = format!(
            r#"Eres un planificador que descompone una tarea compleja en pasos atómicos ejecutables por un modelo pequeño (SLM).

TAREA PADRE: {}
DESCRIPCIÓN: {}

HERRAMIENTAS DISPONIBLES: {}
PRESUPUESTO DE CONTEXTO POR HIJO: {} tokens
MÁXIMO HIJOS: {}

ESQUEMA DE SALIDA (JSON estricto, SIN markdown, SIN texto extra):
{{
  "children": [
    {{
      "id": "string único",
      "name": "nombre corto",
      "description": "qué hace este paso",
      "tool": "nombre_tool_o_null",
      "arguments": {{}},
      "depends_on": ["id_hermano1"],
      "estimated_tokens": 512,
      "risk_level": "Low|Medium|High|Critical"
    }}
  ]
}}

REGLAS:
1. Cada hijo debe ser EJECUTABLE por un SLM (paso atómico, una herramienta o razonamiento breve).
2. estimated_tokens ≤ presupuesto ({}) por hijo.
3. tool debe ser uno de: {} (o null para paso de razonamiento).
4. depends_on solo a IDs de hermanos en esta lista.
5. risk_level: Low|Medium|High|Critical.
6. Máximo {} hijos.
7. IDs únicos, sin ciclos en depends_on.
"#,
            request.parent_node.name,
            request.parent_node.description,
            tools_desc,
            request.context_budget,
            request.max_children,
            request.context_budget,
            tools_desc,
            request.max_children
        );

        if !previous_errors.is_empty() {
            prompt.push_str(&format!(
                "\n\nERRORES PREVIOS (corrige):\n{}\n",
                previous_errors.join("\n")
            ));
        }

        prompt
    }

    /// Estima el número de nodos existentes en el árbol a partir del nodo padre.
    fn estimate_existing_nodes(&self, node: &HierarchyNode) -> u32 {
        // Cuenta recursiva simple: 1 (padre) + hijos + descendientes
        fn count_nodes(node: &HierarchyNode) -> u32 {
            1 + node.children.iter().map(count_nodes).sum::<u32>()
        }
        count_nodes(node)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn validator_accepts_valid_children() {
        let validator = DeterministicValidator::new(
            vec!["write_file".to_string(), "read_file".to_string()],
            2048,
            4,
        );
        let children = vec![
            ProposedChild {
                id: "child-1".to_string(),
                name: "Read original".to_string(),
                description: "Read the large file".to_string(),
                tool: Some("read_file".to_string()),
                arguments: serde_json::json!({}),
                depends_on: vec![],
                estimated_tokens: 512,
                risk_level: "Low".to_string(),
            },
            ProposedChild {
                id: "child-2".to_string(),
                name: "Write part 1".to_string(),
                description: "Write first part".to_string(),
                tool: Some("write_file".to_string()),
                arguments: serde_json::json!({}),
                depends_on: vec!["child-1".to_string()],
                estimated_tokens: 512,
                risk_level: "Low".to_string(),
            },
        ];
        let (valid, errors) = validator.validate(&children, "parent-1");
        assert!(errors.is_empty(), "Errors: {:?}", errors);
        assert_eq!(valid.len(), 2);
    }

    #[test]
    fn validator_rejects_duplicate_ids() {
        let validator = DeterministicValidator::new(vec!["write_file".to_string()], 2048, 4);
        let children = vec![
            ProposedChild {
                id: "c1".to_string(),
                name: "A".to_string(),
                description: "".to_string(),
                tool: Some("write_file".to_string()),
                arguments: serde_json::json!({}),
                depends_on: vec![],
                estimated_tokens: 512,
                risk_level: "Low".to_string(),
            },
            ProposedChild {
                id: "c1".to_string(),
                name: "B".to_string(),
                description: "".to_string(),
                tool: Some("write_file".to_string()),
                arguments: serde_json::json!({}),
                depends_on: vec![],
                estimated_tokens: 512,
                risk_level: "Low".to_string(),
            },
        ];
        let (_, errors) = validator.validate(&children, "p1");
        assert!(errors.iter().any(|e| e.contains("duplicado")));
    }

    #[test]
    fn validator_rejects_unknown_tool() {
        let validator = DeterministicValidator::new(vec!["read_file".to_string()], 2048, 4);
        let children = vec![ProposedChild {
            id: "c1".to_string(),
            name: "A".to_string(),
            description: "".to_string(),
            tool: Some("unknown_tool".to_string()),
            arguments: serde_json::json!({}),
            depends_on: vec![],
            estimated_tokens: 512,
            risk_level: "Low".to_string(),
        }];
        let (_, errors) = validator.validate(&children, "p1");
        assert!(errors.iter().any(|e| e.contains("no disponible")));
    }

    #[test]
    fn validator_rejects_excess_tokens() {
        let validator = DeterministicValidator::new(vec!["write_file".to_string()], 1024, 4);
        let children = vec![ProposedChild {
            id: "c1".to_string(),
            name: "A".to_string(),
            description: "".to_string(),
            tool: Some("write_file".to_string()),
            arguments: serde_json::json!({}),
            depends_on: vec![],
            estimated_tokens: 2048,
            risk_level: "Low".to_string(),
        }];
        let (_, errors) = validator.validate(&children, "p1");
        assert!(errors.iter().any(|e| e.contains("context_budget")));
    }

    #[test]
    fn validator_rejects_invalid_risk() {
        let validator = DeterministicValidator::new(vec!["write_file".to_string()], 2048, 4);
        let children = vec![ProposedChild {
            id: "c1".to_string(),
            name: "A".to_string(),
            description: "".to_string(),
            tool: Some("write_file".to_string()),
            arguments: serde_json::json!({}),
            depends_on: vec![],
            estimated_tokens: 512,
            risk_level: "Extreme".to_string(),
        }];
        let (_, errors) = validator.validate(&children, "p1");
        assert!(errors.iter().any(|e| e.contains("risk_level inválido")));
    }

    #[test]
    fn validator_rejects_cycle() {
        let validator = DeterministicValidator::new(vec!["write_file".to_string()], 2048, 4);
        let children = vec![
            ProposedChild {
                id: "c1".to_string(),
                name: "A".to_string(),
                description: "".to_string(),
                tool: Some("write_file".to_string()),
                arguments: serde_json::json!({}),
                depends_on: vec!["c2".to_string()],
                estimated_tokens: 512,
                risk_level: "Low".to_string(),
            },
            ProposedChild {
                id: "c2".to_string(),
                name: "B".to_string(),
                description: "".to_string(),
                tool: Some("write_file".to_string()),
                arguments: serde_json::json!({}),
                depends_on: vec!["c1".to_string()],
                estimated_tokens: 512,
                risk_level: "Low".to_string(),
            },
        ];
        let (_, errors) = validator.validate(&children, "p1");
        assert!(errors.iter().any(|e| e.contains("Ciclo")));
    }

    #[test]
    fn validator_rejects_unknown_dependency() {
        let validator = DeterministicValidator::new(vec!["write_file".to_string()], 2048, 4);
        let children = vec![ProposedChild {
            id: "c1".to_string(),
            name: "A".to_string(),
            description: "".to_string(),
            tool: Some("write_file".to_string()),
            arguments: serde_json::json!({}),
            depends_on: vec!["nonexistent".to_string()],
            estimated_tokens: 512,
            risk_level: "Low".to_string(),
        }];
        let (_, errors) = validator.validate(&children, "p1");
        assert!(errors.iter().any(|e| e.contains("dependencia desconocida")));
    }

    #[test]
    fn validator_rejects_zero_tokens() {
        let validator = DeterministicValidator::new(vec!["write_file".to_string()], 2048, 4);
        let children = vec![ProposedChild {
            id: "c1".to_string(),
            name: "A".to_string(),
            description: "".to_string(),
            tool: Some("write_file".to_string()),
            arguments: serde_json::json!({}),
            depends_on: vec![],
            estimated_tokens: 0,
            risk_level: "Low".to_string(),
        }];
        let (_, errors) = validator.validate(&children, "p1");
        assert!(errors.iter().any(|e| e.contains("> 0")));
    }

    #[test]
    fn validator_rejects_too_many_children() {
        let validator = DeterministicValidator::new(vec!["write_file".to_string()], 2048, 2);
        let children = vec![
            ProposedChild {
                id: "c1".to_string(),
                name: "A".to_string(),
                description: "".to_string(),
                tool: Some("write_file".to_string()),
                arguments: serde_json::json!({}),
                depends_on: vec![],
                estimated_tokens: 512,
                risk_level: "Low".to_string(),
            },
            ProposedChild {
                id: "c2".to_string(),
                name: "B".to_string(),
                description: "".to_string(),
                tool: Some("write_file".to_string()),
                arguments: serde_json::json!({}),
                depends_on: vec![],
                estimated_tokens: 512,
                risk_level: "Low".to_string(),
            },
            ProposedChild {
                id: "c3".to_string(),
                name: "C".to_string(),
                description: "".to_string(),
                tool: Some("write_file".to_string()),
                arguments: serde_json::json!({}),
                depends_on: vec![],
                estimated_tokens: 512,
                risk_level: "Low".to_string(),
            },
        ];
        let (_, errors) = validator.validate(&children, "p1");
        assert!(errors.iter().any(|e| e.contains("Demasiados hijos")));
    }

    #[test]
    fn validator_allows_null_tool() {
        let validator = DeterministicValidator::new(vec!["write_file".to_string()], 2048, 4);
        let children = vec![ProposedChild {
            id: "c1".to_string(),
            name: "Think".to_string(),
            description: "Reasoning step".to_string(),
            tool: None,
            arguments: serde_json::json!({}),
            depends_on: vec![],
            estimated_tokens: 512,
            risk_level: "Low".to_string(),
        }];
        let (valid, errors) = validator.validate(&children, "p1");
        assert!(errors.is_empty());
        assert_eq!(valid.len(), 1);
        assert!(valid[0].tool.is_none());
    }

    #[test]
    fn validator_allows_dependency_on_parent() {
        let validator = DeterministicValidator::new(vec!["write_file".to_string()], 2048, 4);
        let children = vec![ProposedChild {
            id: "c1".to_string(),
            name: "A".to_string(),
            description: "".to_string(),
            tool: Some("write_file".to_string()),
            arguments: serde_json::json!({}),
            depends_on: vec!["parent-1".to_string()],
            estimated_tokens: 512,
            risk_level: "Low".to_string(),
        }];
        let (valid, errors) = validator.validate(&children, "parent-1");
        eprintln!("Errors: {:?}", errors);
        assert!(errors.is_empty(), "Errors: {:?}", errors);
        assert_eq!(valid.len(), 1);
    }
}
