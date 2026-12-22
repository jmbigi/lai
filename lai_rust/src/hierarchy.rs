//! hierarchy.rs - Arbol de planificacion determinista y profundidad adaptativa.
//!
//! REQ-008: raiz -> fases topologicas -> pasos. Los nodos que exceden la
//! capacidad del ejecutor se marcan; no se inventan hijos semanticos.

use crate::decomposition::{
    Decomposer, DecompositionPolicy, DecompositionRequest, DeterministicValidator,
};
use crate::llm::LlmClient;
use crate::planner::{validate_plan_dag, Plan, PlanStep, VerificationScope};
use crate::routing::{
    BudgetStatus, ModelRegistry, RiskLevel, RouteRequest, RoutingDecision, RoutingPolicy,
    TaskClass, TaskConstraint,
};
use crate::subagent_executor::execute_tree as execute_subagent_tree;
use crate::tools::ToolRegistry;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::Path;

/// Limites de la jerarquia. La profundidad no es un hiperparametro libre: se
/// corta en `max_depth` y cada nodo se evalua contra la capacidad del perfil.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct HierarchyPolicy {
    #[serde(default = "default_max_depth")]
    pub max_depth: u32,
    #[serde(default = "default_max_children")]
    pub max_children: u32,
    #[serde(default = "default_split_utilization")]
    pub split_utilization: f64,
    #[serde(default = "default_min_leaf_tokens")]
    pub min_leaf_tokens: u32,
    #[serde(default = "default_max_nodes")]
    pub max_nodes: u32,
}

fn default_max_depth() -> u32 {
    std::env::var("LAI_MAX_DEPTH")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(4)
}

fn default_max_children() -> u32 {
    std::env::var("LAI_MAX_CHILDREN")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(8)
}

fn default_split_utilization() -> f64 {
    0.75
}

fn default_min_leaf_tokens() -> u32 {
    256
}

fn default_max_nodes() -> u32 {
    std::env::var("LAI_MAX_NODES")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(128)
}

impl Default for HierarchyPolicy {
    fn default() -> Self {
        Self {
            max_depth: default_max_depth(),
            max_children: default_max_children(),
            split_utilization: default_split_utilization(),
            min_leaf_tokens: default_min_leaf_tokens(),
            max_nodes: default_max_nodes(),
        }
    }
}

impl HierarchyPolicy {
    pub fn validate(&self) -> Result<(), String> {
        if self.max_depth == 0 {
            return Err("max_depth debe ser >= 1".to_string());
        }
        if self.max_children < 2 {
            return Err("max_children debe ser >= 2".to_string());
        }
        if !self.split_utilization.is_finite()
            || self.split_utilization <= 0.0
            || self.split_utilization > 1.0
        {
            return Err("split_utilization debe estar en (0, 1]".to_string());
        }
        if self.min_leaf_tokens == 0 {
            return Err("min_leaf_tokens debe ser > 0".to_string());
        }
        if self.max_nodes < 3 {
            return Err("max_nodes debe ser >= 3".to_string());
        }
        Ok(())
    }
}

/// Estado de descomposicion de un nodo. `Required` es una senal, no una
/// expansion: la Fase 1 no crea hijos semanticos.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(tag = "status", rename_all = "snake_case")]
pub enum DecompositionStatus {
    Leaf,
    Required {
        suggested_children: u32,
        required_tokens: u32,
        capacity_tokens: u32,
        reason: String,
    },
    DepthLimit {
        required_tokens: u32,
        capacity_tokens: u32,
    },
    RoutingUnavailable {
        reason: String,
    },
}

impl DecompositionStatus {
    pub fn label(&self) -> String {
        match self {
            Self::Leaf => "leaf".to_string(),
            Self::Required {
                suggested_children,
                required_tokens,
                capacity_tokens,
                ..
            } => format!(
                "required ({} hijos sugeridos; {} > {} tokens)",
                suggested_children, required_tokens, capacity_tokens
            ),
            Self::DepthLimit {
                required_tokens,
                capacity_tokens,
            } => format!(
                "depth_limit ({} > {} tokens)",
                required_tokens, capacity_tokens
            ),
            Self::RoutingUnavailable { reason } => {
                format!("routing_unavailable ({})", reason)
            }
        }
    }
}

/// Registro de salida de herramienta para agregación semántica.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct ToolOutputRecord {
    pub tool_name: String,
    pub output: String,
}

/// Nodo del arbol. Conserva la trazabilidad del routing y del paso original.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct HierarchyNode {
    pub id: String,
    pub parent_id: Option<String>,
    pub depth: u32,
    pub name: String,
    pub description: String,
    pub task_class: TaskClass,
    pub estimated_tokens: u32,
    pub risk_level: RiskLevel,
    pub verification: VerificationScope,
    pub routing: Option<RoutingDecision>,
    pub decomposition: DecompositionStatus,
    pub children: Vec<HierarchyNode>,
    // Agregación semántica de resultados de hijos (Roadmap P1 #9 / ROMA).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub aggregated_summary: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub key_findings: Option<Vec<String>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub aggregation_confidence: Option<f32>,
    // Contratos de harness decomposition (WP-E). Opcionales y hacia atrás:
    // el plan determinista actual no asigna owner/profile por etapa todavía.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub stage: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub owner_model: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub owner_profile: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub artifact_contract: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub success_criterion: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fallback_policy: Option<String>,
    // Salidas de herramientas para agregación semántica (no serializadas en JSON del plan).
    #[serde(skip)]
    pub tool_outputs: Vec<ToolOutputRecord>,
}

/// Arbol completo de un plan.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Hierarchy {
    pub version: u32,
    pub plan_id: String,
    pub task_description: String,
    pub created_at: String,
    pub policy: HierarchyPolicy,
    pub routing_policy: RoutingPolicy,
    pub root: HierarchyNode,
    pub total_estimated_tokens: u32,
    pub max_depth_reached: u32,
    pub node_count: u32,
    pub warnings: Vec<String>,
}

/// Resumen agregado. Un total incompleto se representa como `None`, nunca 0.0.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct CostSummary {
    pub prompt_tokens: u32,
    pub completion_tokens: u32,
    pub total_tokens: u32,
    pub estimated_usd: Option<f64>,
    pub estimated_energy_wh: Option<f64>,
    pub nodes_with_estimate: u32,
    pub nodes_without_estimate: u32,
    pub budget_exceeded_nodes: u32,
    pub budget_unverifiable_nodes: u32,
}

impl CostSummary {
    pub fn render(&self) -> String {
        let usd = self
            .estimated_usd
            .map(|value| format!("{:.6} USD", value))
            .unwrap_or_else(|| "sin datos".to_string());
        let energy = self
            .estimated_energy_wh
            .map(|value| format!("{:.6} Wh", value))
            .unwrap_or_else(|| "sin datos".to_string());
        format!(
            "Coste: {} tokens (prompt {}, completion {}); {}; {}; nodos con coste {}/{}; presupuesto excedido {}; no verificable {}",
            self.total_tokens,
            self.prompt_tokens,
            self.completion_tokens,
            usd,
            energy,
            self.nodes_with_estimate,
            self.nodes_with_estimate + self.nodes_without_estimate,
            self.budget_exceeded_nodes,
            self.budget_unverifiable_nodes
        )
    }
}

impl Hierarchy {
    pub fn from_plan(
        plan: &Plan,
        registry: &ModelRegistry,
        routing_policy: &RoutingPolicy,
        policy: HierarchyPolicy,
    ) -> Result<Self, String> {
        policy.validate()?;
        validate_plan_dag(plan)?;

        let waves = topological_waves(plan)?;
        let estimated_nodes = 1usize
            .saturating_add(waves.len())
            .saturating_add(plan.steps.len());
        if estimated_nodes > policy.max_nodes as usize {
            return Err(format!(
                "El plan necesita {} nodos y max_nodes es {}",
                estimated_nodes, policy.max_nodes
            ));
        }

        let mut warnings = Vec::new();
        let total_estimated_tokens = plan
            .steps
            .iter()
            .map(|step| step.estimated_tokens.max(1))
            .fold(0u32, u32::saturating_add);

        if plan.total_estimated_tokens > 0 && plan.total_estimated_tokens != total_estimated_tokens
        {
            warnings.push(format!(
                "PLAN.json declara {} tokens pero la suma de pasos es {}",
                plan.total_estimated_tokens, total_estimated_tokens
            ));
        }

        let mut phases = Vec::new();
        let mut required_nodes = 0u32;
        let mut depth_limited_nodes = 0u32;
        let mut routing_unavailable_nodes = 0u32;

        for (index, wave) in waves.iter().enumerate() {
            let phase_id = format!("phase-{}", index + 1);
            let mut children = Vec::new();
            for step in wave {
                let node = build_step_node(step, &phase_id, 2, registry, routing_policy, &policy);
                match &node.decomposition {
                    DecompositionStatus::Required { .. } => required_nodes += 1,
                    DecompositionStatus::DepthLimit { .. } => depth_limited_nodes += 1,
                    DecompositionStatus::RoutingUnavailable { .. } => {
                        routing_unavailable_nodes += 1
                    }
                    DecompositionStatus::Leaf => {}
                }
                if let Some(routing) = &node.routing {
                    for warning in &routing.warnings {
                        warnings.push(format!("{}: {}", node.id, warning));
                    }
                }
                children.push(node);
            }

            let phase_tokens = wave
                .iter()
                .map(|step| step.estimated_tokens.max(1))
                .fold(0u32, u32::saturating_add);
            let phase_risk = wave
                .iter()
                .map(|step| RiskLevel::parse(&step.risk_level))
                .max()
                .unwrap_or(RiskLevel::Medium);

            phases.push(HierarchyNode {
                id: phase_id.clone(),
                parent_id: Some("root".to_string()),
                depth: 1,
                name: format!("Fase {}", index + 1),
                description: format!("Ola topologica {} con {} paso(s)", index + 1, wave.len()),
                task_class: TaskClass::General,
                estimated_tokens: phase_tokens,
                risk_level: phase_risk,
                verification: plan.verification_scope.clone(),
                routing: None,
                decomposition: DecompositionStatus::Leaf,
                children,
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
            });
        }

        if required_nodes > 0 {
            warnings.push(format!(
                "{} nodo(s) requieren descomposicion; la Fase 1 no crea hijos semanticos",
                required_nodes
            ));
        }
        if depth_limited_nodes > 0 {
            warnings.push(format!(
                "{} nodo(s) alcanzaron max_depth sin poder descomponerse",
                depth_limited_nodes
            ));
        }
        if routing_unavailable_nodes > 0 {
            warnings.push(format!(
                "{} nodo(s) no tienen modelo capaz",
                routing_unavailable_nodes
            ));
        }

        let root_risk = phases
            .iter()
            .map(|phase| phase.risk_level)
            .max()
            .unwrap_or(RiskLevel::Medium);
        let root = HierarchyNode {
            id: "root".to_string(),
            parent_id: None,
            depth: 0,
            name: "Plan".to_string(),
            description: plan.task_description.clone(),
            task_class: TaskClass::General,
            estimated_tokens: total_estimated_tokens,
            risk_level: root_risk,
            verification: plan.verification_scope.clone(),
            routing: None,
            decomposition: DecompositionStatus::Leaf,
            children: phases,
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

        let max_depth_reached = max_depth(&root);
        let node_count = count_nodes(&root);

        Ok(Self {
            version: 1,
            plan_id: plan.id.clone(),
            task_description: plan.task_description.clone(),
            created_at: chrono::Utc::now().to_rfc3339(),
            policy,
            routing_policy: routing_policy.clone(),
            root,
            total_estimated_tokens,
            max_depth_reached,
            node_count,
            warnings,
        })
    }

    pub fn save(&self, path: &Path) -> Result<(), String> {
        let json = serde_json::to_string_pretty(self).map_err(|e| e.to_string())?;
        fs::write(path, json).map_err(|e| format!("No se pudo escribir {}: {}", path.display(), e))
    }

    pub fn load(path: &Path) -> Result<Self, String> {
        let content = fs::read_to_string(path)
            .map_err(|e| format!("No se pudo leer {}: {}", path.display(), e))?;
        let hierarchy: Self = serde_json::from_str(&content)
            .map_err(|e| format!("PLAN_TREE.json invalido en {}: {}", path.display(), e))?;
        hierarchy.validate()?;
        Ok(hierarchy)
    }

    /// Verifica invariantes del árbol cargado: ids únicos, conteo y profundidad
    /// declarados coherentes. `load` lo aplica para no aceptar un
    /// `PLAN_TREE.json` corrupto o editado a mano.
    pub fn validate(&self) -> Result<(), String> {
        if self.plan_id.trim().is_empty() {
            return Err("PLAN_TREE.json sin plan_id".to_string());
        }
        let mut ids = std::collections::HashSet::new();
        validate_node_ids(&self.root, &mut ids)?;
        let nodes = count_nodes(&self.root);
        if nodes != self.node_count {
            return Err(format!(
                "PLAN_TREE.json declara {} nodos y el árbol tiene {}",
                self.node_count, nodes
            ));
        }
        let depth = max_depth(&self.root);
        if depth != self.max_depth_reached {
            return Err(format!(
                "PLAN_TREE.json declara profundidad {} y el árbol alcanza {}",
                self.max_depth_reached, depth
            ));
        }
        Ok(())
    }

    pub fn render_tree(&self) -> String {
        let mut output = String::new();
        output.push_str(&format!(
            "Arbol del plan {} ({} nodos, profundidad maxima {})\n",
            self.plan_id, self.node_count, self.max_depth_reached
        ));
        render_node(&self.root, 0, &mut output);
        output
    }

    pub fn cost_summary(&self) -> CostSummary {
        let mut decisions = Vec::new();
        collect_decisions(&self.root, &mut decisions);

        let prompt_tokens = decisions
            .iter()
            .map(|decision| decision.estimated.prompt_tokens)
            .fold(0u32, u32::saturating_add);
        let completion_tokens = decisions
            .iter()
            .map(|decision| decision.estimated.completion_tokens)
            .fold(0u32, u32::saturating_add);
        let total_tokens = decisions
            .iter()
            .map(|decision| decision.estimated.total_tokens)
            .fold(0u32, u32::saturating_add);

        let estimated_usd = if decisions.is_empty() {
            None
        } else {
            decisions.iter().try_fold(0.0, |total, decision| {
                decision.estimated.usd.map(|value| total + value)
            })
        };
        let estimated_energy_wh = if decisions.is_empty() {
            None
        } else {
            decisions.iter().try_fold(0.0, |total, decision| {
                decision.estimated.energy_wh.map(|value| total + value)
            })
        };

        CostSummary {
            prompt_tokens,
            completion_tokens,
            total_tokens,
            estimated_usd,
            estimated_energy_wh,
            nodes_with_estimate: decisions
                .iter()
                .filter(|decision| decision.estimated.usd.is_some())
                .count() as u32,
            nodes_without_estimate: decisions
                .iter()
                .filter(|decision| decision.estimated.usd.is_none())
                .count() as u32,
            budget_exceeded_nodes: decisions
                .iter()
                .filter(|decision| decision.budget_status == BudgetStatus::Exceeded)
                .count() as u32,
            budget_unverifiable_nodes: decisions
                .iter()
                .filter(|decision| decision.budget_status == BudgetStatus::Unverifiable)
                .count() as u32,
        }
    }

    pub fn find_node(&self, id: &str) -> Option<&HierarchyNode> {
        find_node(&self.root, id)
    }

    /// Descompone un nodo específico (Required/DepthLimit) generando hijos semánticos.
    /// REQ-009
    pub async fn decompose_node(
        &mut self,
        node_id: &str,
        registry: &ModelRegistry,
        routing_policy: &RoutingPolicy,
        policy: &DecompositionPolicy,
    ) -> Result<(), String> {
        // Clone the node to avoid borrow checker issues
        let node_clone = self.find_node(node_id).cloned();
        if let Some(mut node) = node_clone {
            self.decompose_node_internal(&mut node, registry, routing_policy, policy)
                .await?;
            // Update the node in the tree
            if let Some(node_ref) = self.find_node_mut(node_id) {
                *node_ref = node;
            }
            Ok(())
        } else {
            Err(format!("Nodo no encontrado: {}", node_id))
        }
    }

    async fn decompose_node_internal(
        &mut self,
        node: &mut HierarchyNode,
        registry: &ModelRegistry,
        routing_policy: &RoutingPolicy,
        policy: &DecompositionPolicy,
    ) -> Result<(), String> {
        // Solo descomponer nodos Required o DepthLimit
        match &node.decomposition {
            DecompositionStatus::Required { .. } | DecompositionStatus::DepthLimit { .. } => {}
            _ => {
                return Err(format!(
                    "Nodo {} no requiere descomposición: {:?}",
                    node.id, node.decomposition
                ))
            }
        }

        // Obtener routing del nodo (o asignar uno si no tiene)
        let routing = if let Some(routing) = &node.routing {
            routing.clone()
        } else {
            let request = build_route_request_static(node);
            registry.route(&request, routing_policy)?
        };

        // Crear LLM client con el modelo seleccionado
        let llm_client = LlmClient::new(
            routing.selected.endpoint.clone(),
            routing.selected.model.clone(),
        );

        // Herramientas disponibles (schema de tools del registry)
        let tool_registry = ToolRegistry::new();
        let available_tools: Vec<String> = tool_registry
            .get_tools_schema()
            .into_iter()
            .map(|s| s.name)
            .collect();

        // Presupuesto de contexto: capacidad del modelo * utilización
        let context_budget = routing
            .selected
            .capacity_tokens(policy.split_utilization as f64);

        // Max hijos según policy
        let max_children = policy.max_children;

        // Validador determinista
        let validator =
            DeterministicValidator::new(available_tools.clone(), context_budget, max_children)
                .with_policy(policy.clone());

        // Descompositor
        let mut decomposer = Decomposer::new(llm_client, validator, policy.clone());

        // Ejecutar descomposición
        let request = DecompositionRequest {
            parent_node: node.clone(),
            available_tools,
            context_budget,
            max_children,
        };

        let mut result = decomposer.decompose(request).await?;

        // Asignar routing a cada hijo
        for child in &mut result.children {
            let child_request = build_route_request_static(child);
            match registry.route(&child_request, routing_policy) {
                Ok(decision) => child.routing = Some(decision),
                Err(e) => {
                    child.decomposition = DecompositionStatus::RoutingUnavailable { reason: e };
                }
            }
        }

        // Reemplazar hijos del nodo
        node.children = result.children;
        node.decomposition = DecompositionStatus::Leaf; // Ahora es hoja con hijos

        // Actualizar contadores
        self.node_count = count_nodes(&self.root);
        self.max_depth_reached = max_depth(&self.root);
        self.warnings.extend(result.warnings);

        Ok(())
    }

    /// Descompone todos los nodos Required/DepthLimit del árbol recursivamente.
    /// REQ-009
    pub async fn decompose_all(
        &mut self,
        registry: &ModelRegistry,
        routing_policy: &RoutingPolicy,
        policy: DecompositionPolicy,
    ) -> Result<Vec<String>, String> {
        let mut decomposed_ids = Vec::new();
        // Collect node IDs first to avoid borrow checker issues
        let node_ids: Vec<String> = self.collect_decomposable_nodes(&self.root);
        for node_id in node_ids {
            self.decompose_node(&node_id, registry, routing_policy, &policy)
                .await?;
            decomposed_ids.push(node_id);
        }
        Ok(decomposed_ids)
    }

    fn collect_decomposable_nodes(&self, node: &HierarchyNode) -> Vec<String> {
        let mut ids = Vec::new();
        if matches!(
            node.decomposition,
            DecompositionStatus::Required { .. } | DecompositionStatus::DepthLimit { .. }
        ) {
            ids.push(node.id.clone());
        }
        for child in &node.children {
            ids.extend(self.collect_decomposable_nodes(child));
        }
        ids
    }

    /// Ejecuta el árbol completo: descompone y ejecuta hojas con subagentes.
    /// REQ-010
    pub async fn execute_tree(
        &mut self,
        registry: &ModelRegistry,
        routing_policy: &RoutingPolicy,
        max_iterations: u32,
        plan_budget: Option<u32>,
        repair_budget: Option<u32>,
    ) -> Result<crate::change_engine::ExecutionResult, String> {
        execute_subagent_tree(
            self,
            registry,
            routing_policy,
            max_iterations,
            plan_budget,
            repair_budget,
        )
        .await
    }

    /// Busca un nodo mutable por ID.
    pub fn find_node_mut(&mut self, id: &str) -> Option<&mut HierarchyNode> {
        find_node_mut(&mut self.root, id)
    }
}

fn build_step_node(
    step: &PlanStep,
    parent_id: &str,
    depth: u32,
    registry: &ModelRegistry,
    routing_policy: &RoutingPolicy,
    policy: &HierarchyPolicy,
) -> HierarchyNode {
    let task_class = infer_task_class(step);
    let constraint = if step.tool.is_some() {
        TaskConstraint::SchemaBound
    } else {
        TaskConstraint::OpenEnded
    };
    let risk_level = RiskLevel::parse(&step.risk_level);
    let required_tokens = step.estimated_tokens.max(1);
    let completion_tokens = (required_tokens / 4).clamp(64, 2048);
    let request = RouteRequest {
        task_class,
        constraint,
        risk: risk_level,
        estimated_prompt_tokens: required_tokens,
        estimated_completion_tokens: completion_tokens,
        requires_reasoning: constraint == TaskConstraint::OpenEnded
            || risk_level >= RiskLevel::High,
    };

    let (routing, decomposition) = match registry.route(&request, routing_policy) {
        Ok(decision) => {
            let capacity_tokens = decision.selected.capacity_tokens(policy.split_utilization);
            let decomposition =
                if required_tokens <= capacity_tokens || required_tokens < policy.min_leaf_tokens {
                    DecompositionStatus::Leaf
                } else if depth >= policy.max_depth {
                    DecompositionStatus::DepthLimit {
                        required_tokens,
                        capacity_tokens,
                    }
                } else {
                    let suggested_children = if capacity_tokens == 0 {
                        policy.max_children
                    } else {
                        required_tokens
                            .saturating_add(capacity_tokens.saturating_sub(1))
                            .checked_div(capacity_tokens)
                            .unwrap_or(1)
                            .clamp(2, policy.max_children)
                    };
                    DecompositionStatus::Required {
                        suggested_children,
                        required_tokens,
                        capacity_tokens,
                        reason: format!(
                            "el paso necesita {} tokens y la capacidad del perfil '{}' es {}",
                            required_tokens, decision.selected.id, capacity_tokens
                        ),
                    }
                };
            (Some(decision), decomposition)
        }
        Err(reason) => (None, DecompositionStatus::RoutingUnavailable { reason }),
    };

    HierarchyNode {
        id: step.id.clone(),
        parent_id: Some(parent_id.to_string()),
        depth,
        name: step.name.clone(),
        description: step.description.clone(),
        task_class,
        estimated_tokens: required_tokens,
        risk_level,
        verification: step.verification_scope.clone(),
        routing,
        decomposition,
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
    }
}

fn infer_task_class(step: &PlanStep) -> TaskClass {
    let tool = step.tool.as_deref().unwrap_or("");
    let text = format!("{} {}", step.name, step.description).to_ascii_lowercase();
    match tool {
        "read_file" | "grep" | "glob" | "list_files" | "list_dir" => TaskClass::Extraction,
        "write_file" | "edit" | "apply_patch" | "replace_lines" => TaskClass::CodeEdit,
        "run_command" | "run_python" => {
            if text.contains("test")
                || text.contains("lint")
                || text.contains("build")
                || text.contains("check")
                || text.contains("verify")
            {
                TaskClass::Verification
            } else {
                TaskClass::ToolCalling
            }
        }
        "git_status" | "git_diff" | "git_log" | "git_add" | "git_commit" | "git_rollback"
        | "git_undo" => TaskClass::ToolCalling,
        "" => {
            if text.contains("review") {
                TaskClass::CodeReview
            } else if text.contains("plan") || text.contains("design") || text.contains("analyze") {
                TaskClass::Planning
            } else {
                TaskClass::General
            }
        }
        _ => TaskClass::ToolCalling,
    }
}

fn topological_waves(plan: &Plan) -> Result<Vec<Vec<PlanStep>>, String> {
    let mut in_degree: BTreeMap<String, usize> = BTreeMap::new();
    let mut adjacency: BTreeMap<String, Vec<String>> = BTreeMap::new();

    for step in &plan.steps {
        in_degree.insert(step.id.clone(), 0);
        adjacency.insert(step.id.clone(), Vec::new());
    }

    for step in &plan.steps {
        for dependency in &step.depends_on {
            let degree = in_degree
                .get_mut(&step.id)
                .ok_or_else(|| format!("Paso duplicado o invalido en el plan: {}", step.id))?;
            *degree = degree.saturating_add(1);
            adjacency
                .get_mut(dependency)
                .ok_or_else(|| format!("Dependencia inexistente: {}", dependency))?
                .push(step.id.clone());
        }
    }

    let mut ready: BTreeSet<String> = in_degree
        .iter()
        .filter(|(_, degree)| **degree == 0)
        .map(|(id, _)| id.clone())
        .collect();
    let mut waves = Vec::new();
    let mut processed = 0usize;

    while !ready.is_empty() {
        let wave_ids: Vec<String> = ready.iter().cloned().collect();
        ready.clear();
        let mut wave = Vec::new();

        for id in wave_ids {
            let step = plan
                .steps
                .iter()
                .find(|step| step.id == id)
                .ok_or_else(|| format!("Paso inexistente: {}", id))?
                .clone();
            processed += 1;
            if let Some(neighbors) = adjacency.get(&id) {
                for neighbor in neighbors {
                    let degree = in_degree
                        .get_mut(neighbor)
                        .ok_or_else(|| format!("Dependencia inexistente: {}", neighbor))?;
                    *degree = degree.saturating_sub(1);
                    if *degree == 0 {
                        ready.insert(neighbor.clone());
                    }
                }
            }
            wave.push(step);
        }

        waves.push(wave);
    }

    if processed != plan.steps.len() {
        return Err("El plan contiene ciclos".to_string());
    }

    Ok(waves)
}

fn render_node(node: &HierarchyNode, indent: usize, output: &mut String) {
    let prefix = "  ".repeat(indent);
    let model = node
        .routing
        .as_ref()
        .map(|decision| decision.selected.id.as_str())
        .unwrap_or("-");
    output.push_str(&format!(
        "{}{} [{}] tokens={} risk={} model={} {}\n",
        prefix,
        node.name,
        node.id,
        node.estimated_tokens,
        node.risk_level,
        model,
        node.decomposition.label()
    ));
    for child in &node.children {
        render_node(child, indent + 1, output);
    }
}

fn collect_decisions<'a>(node: &'a HierarchyNode, decisions: &mut Vec<&'a RoutingDecision>) {
    if let Some(routing) = &node.routing {
        decisions.push(routing);
    }
    for child in &node.children {
        collect_decisions(child, decisions);
    }
}

fn max_depth(node: &HierarchyNode) -> u32 {
    node.children
        .iter()
        .map(max_depth)
        .max()
        .unwrap_or(node.depth)
        .max(node.depth)
}

fn count_nodes(node: &HierarchyNode) -> u32 {
    1 + node
        .children
        .iter()
        .map(count_nodes)
        .fold(0u32, u32::saturating_add)
}

fn validate_node_ids(
    node: &HierarchyNode,
    ids: &mut std::collections::HashSet<String>,
) -> Result<(), String> {
    if !ids.insert(node.id.clone()) {
        return Err(format!("PLAN_TREE.json con id duplicado: {}", node.id));
    }
    for child in &node.children {
        validate_node_ids(child, ids)?;
    }
    Ok(())
}

fn find_node<'a>(node: &'a HierarchyNode, id: &str) -> Option<&'a HierarchyNode> {
    if node.id == id {
        return Some(node);
    }
    for child in &node.children {
        if let Some(found) = find_node(child, id) {
            return Some(found);
        }
    }
    None
}

fn find_node_mut<'a>(node: &'a mut HierarchyNode, id: &str) -> Option<&'a mut HierarchyNode> {
    if node.id == id {
        return Some(node);
    }
    for child in &mut node.children {
        if let Some(found) = find_node_mut(child, id) {
            return Some(found);
        }
    }
    None
}

// Helper para construir RouteRequest desde un nodo (usado en descomposición y ejecución)
fn build_route_request_static(node: &HierarchyNode) -> crate::routing::RouteRequest {
    use crate::routing::{TaskClass, TaskConstraint};
    crate::routing::RouteRequest {
        task_class: node.task_class,
        constraint: if node.routing.as_ref().is_some() {
            TaskConstraint::SchemaBound
        } else {
            TaskConstraint::OpenEnded
        },
        risk: node.risk_level,
        estimated_prompt_tokens: node.estimated_tokens,
        estimated_completion_tokens: (node.estimated_tokens / 4).clamp(64, 2048),
        requires_reasoning: matches!(
            node.task_class,
            TaskClass::Planning | TaskClass::Decomposition
        ),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::planner::{PlanStatus, VerificationScope};
    use crate::routing::ModelProfile;
    use tempfile::tempdir;

    fn scope() -> VerificationScope {
        VerificationScope::default()
    }

    fn step(id: &str, tool: Option<&str>, tokens: u32, depends_on: Vec<&str>) -> PlanStep {
        PlanStep {
            id: id.to_string(),
            name: format!("Step {}", id),
            description: format!("Description for {}", id),
            tool: tool.map(|value| value.to_string()),
            arguments: serde_json::json!({}),
            depends_on: depends_on
                .into_iter()
                .map(|value| value.to_string())
                .collect(),
            verification_scope: scope(),
            estimated_tokens: tokens,
            risk_level: "medium".to_string(),
            contract: Vec::new(),
        }
    }

    fn plan(steps: Vec<PlanStep>) -> Plan {
        let total = steps.iter().map(|step| step.estimated_tokens).sum();
        Plan {
            id: "plan-test".to_string(),
            task_description: "Test plan".to_string(),
            created_at: "2026-12-03T00:00:00Z".to_string(),
            updated_at: "2026-12-03T00:00:00Z".to_string(),
            steps,
            verification_scope: scope(),
            total_estimated_tokens: total,
            status: PlanStatus::Draft,
        }
    }

    fn registry() -> ModelRegistry {
        ModelRegistry::new(vec![
            ModelProfile::new("small", "http://localhost:8080/v1", "small")
                .with_parameters(3.0)
                .with_context(32768, 4096)
                .with_task_classes(TaskClass::all()),
            ModelProfile::new("large", "http://localhost:8080/v1", "large")
                .with_parameters(30.0)
                .with_context(32768, 4096)
                .with_task_classes(TaskClass::all()),
        ])
        .unwrap()
    }

    #[test]
    fn builds_root_phases_and_steps() {
        let plan = plan(vec![
            step("a", Some("read_file"), 1000, vec![]),
            step("b", Some("write_file"), 1000, vec!["a"]),
        ]);
        let hierarchy = Hierarchy::from_plan(
            &plan,
            &registry(),
            &RoutingPolicy::default(),
            HierarchyPolicy::default(),
        )
        .unwrap();

        assert_eq!(hierarchy.root.id, "root");
        assert_eq!(hierarchy.root.children.len(), 2);
        assert_eq!(hierarchy.root.children[0].id, "phase-1");
        assert_eq!(hierarchy.root.children[0].children[0].id, "a");
        assert_eq!(hierarchy.root.children[1].children[0].id, "b");
        assert_eq!(hierarchy.node_count, 5);
        assert_eq!(hierarchy.max_depth_reached, 2);
    }

    #[test]
    fn is_deterministic() {
        let plan = plan(vec![
            step("a", Some("read_file"), 1000, vec![]),
            step("b", Some("write_file"), 1000, vec!["a"]),
        ]);
        let first = Hierarchy::from_plan(
            &plan,
            &registry(),
            &RoutingPolicy::default(),
            HierarchyPolicy::default(),
        )
        .unwrap();
        let second = Hierarchy::from_plan(
            &plan,
            &registry(),
            &RoutingPolicy::default(),
            HierarchyPolicy::default(),
        )
        .unwrap();
        assert_eq!(first.root, second.root);
        assert_eq!(first.node_count, second.node_count);
        assert_eq!(first.warnings, second.warnings);
    }

    #[test]
    fn marks_oversized_node_as_required() {
        let registry = ModelRegistry::new(vec![ModelProfile::new(
            "limited",
            "http://localhost:8080/v1",
            "limited",
        )
        .with_parameters(3.0)
        .with_context(8192, 4096)
        .with_task_classes(TaskClass::all())])
        .unwrap();
        let plan = plan(vec![step("big", Some("read_file"), 4000, vec![])]);
        let hierarchy = Hierarchy::from_plan(
            &plan,
            &registry,
            &RoutingPolicy::default(),
            HierarchyPolicy::default(),
        )
        .unwrap();
        let node = hierarchy.find_node("big").unwrap();
        assert!(matches!(
            node.decomposition,
            DecompositionStatus::Required { .. }
        ));
    }

    #[test]
    fn marks_depth_limit_when_policy_is_shallow() {
        let registry = ModelRegistry::new(vec![ModelProfile::new(
            "limited",
            "http://localhost:8080/v1",
            "limited",
        )
        .with_parameters(3.0)
        .with_context(8192, 4096)
        .with_task_classes(TaskClass::all())])
        .unwrap();
        let plan = plan(vec![step("big", Some("read_file"), 4000, vec![])]);
        let policy = HierarchyPolicy {
            max_depth: 2,
            ..HierarchyPolicy::default()
        };
        let hierarchy =
            Hierarchy::from_plan(&plan, &registry, &RoutingPolicy::default(), policy).unwrap();
        let node = hierarchy.find_node("big").unwrap();
        assert!(matches!(
            node.decomposition,
            DecompositionStatus::DepthLimit { .. }
        ));
    }

    #[test]
    fn marks_routing_unavailable() {
        let registry = ModelRegistry::new(vec![ModelProfile::new(
            "planner",
            "http://localhost:8080/v1",
            "planner",
        )
        .with_parameters(3.0)
        .with_context(32768, 4096)
        .with_task_classes(vec![TaskClass::Planning])])
        .unwrap();
        let plan = plan(vec![step("read", Some("read_file"), 1000, vec![])]);
        let hierarchy = Hierarchy::from_plan(
            &plan,
            &registry,
            &RoutingPolicy::default(),
            HierarchyPolicy::default(),
        )
        .unwrap();
        let node = hierarchy.find_node("read").unwrap();
        assert!(matches!(
            node.decomposition,
            DecompositionStatus::RoutingUnavailable { .. }
        ));
    }

    #[test]
    fn cost_summary_is_none_when_any_estimate_is_missing() {
        let plan = plan(vec![
            step("a", Some("read_file"), 1000, vec![]),
            step("b", Some("write_file"), 1000, vec!["a"]),
        ]);
        let hierarchy = Hierarchy::from_plan(
            &plan,
            &registry(),
            &RoutingPolicy::default(),
            HierarchyPolicy::default(),
        )
        .unwrap();
        let summary = hierarchy.cost_summary();
        assert_eq!(summary.estimated_usd, None);
        assert_eq!(summary.estimated_energy_wh, None);
        assert_eq!(summary.nodes_with_estimate, 0);
        assert_eq!(summary.nodes_without_estimate, 2);
    }

    #[test]
    fn cost_summary_sums_complete_estimates() {
        let registry = ModelRegistry::new(vec![ModelProfile::new(
            "small",
            "http://localhost:8080/v1",
            "small",
        )
        .with_parameters(3.0)
        .with_context(32768, 4096)
        .with_task_classes(TaskClass::all())
        .with_costs(1.0, 2.0)
        .with_energy(10.0)])
        .unwrap();
        let plan = plan(vec![step("a", Some("read_file"), 1000, vec![])]);
        let hierarchy = Hierarchy::from_plan(
            &plan,
            &registry,
            &RoutingPolicy::default(),
            HierarchyPolicy::default(),
        )
        .unwrap();
        let summary = hierarchy.cost_summary();
        assert!(summary.estimated_usd.is_some());
        assert!(summary.estimated_energy_wh.is_some());
        assert_eq!(summary.nodes_with_estimate, 1);
        assert_eq!(summary.nodes_without_estimate, 0);
    }

    #[test]
    fn saves_and_loads_tree() {
        let plan = plan(vec![step("a", Some("read_file"), 1000, vec![])]);
        let hierarchy = Hierarchy::from_plan(
            &plan,
            &registry(),
            &RoutingPolicy::default(),
            HierarchyPolicy::default(),
        )
        .unwrap();
        let dir = tempdir().unwrap();
        let path = dir.path().join("PLAN_TREE.json");
        hierarchy.save(&path).unwrap();
        let loaded = Hierarchy::load(&path).unwrap();
        assert_eq!(hierarchy, loaded);
    }

    fn tampered_tree(plan: &Plan, edit: impl FnOnce(&mut serde_json::Value)) -> String {
        let hierarchy = Hierarchy::from_plan(
            plan,
            &registry(),
            &RoutingPolicy::default(),
            HierarchyPolicy::default(),
        )
        .unwrap();
        let dir = tempdir().unwrap();
        let path = dir.path().join("PLAN_TREE.json");
        hierarchy.save(&path).unwrap();
        let mut value: serde_json::Value =
            serde_json::from_str(&std::fs::read_to_string(&path).unwrap()).unwrap();
        edit(&mut value);
        std::fs::write(&path, serde_json::to_string_pretty(&value).unwrap()).unwrap();
        Hierarchy::load(&path).unwrap_err()
    }

    #[test]
    fn load_rejects_inconsistent_node_count() {
        let plan = plan(vec![step("a", Some("read_file"), 1000, vec![])]);
        let error = tampered_tree(&plan, |value| {
            value["node_count"] = serde_json::json!(999);
        });
        assert!(error.contains("nodos"), "{error}");
    }

    #[test]
    fn load_rejects_duplicate_ids() {
        let plan = plan(vec![step("a", Some("read_file"), 1000, vec![])]);
        let error = tampered_tree(&plan, |value| {
            value["root"]["children"][0]["id"] = serde_json::json!("root");
        });
        assert!(error.contains("duplicado"), "{error}");
    }

    #[test]
    fn load_rejects_depth_mismatch() {
        let plan = plan(vec![step("a", Some("read_file"), 1000, vec![])]);
        let error = tampered_tree(&plan, |value| {
            value["max_depth_reached"] = serde_json::json!(99);
        });
        assert!(error.contains("profundidad"), "{error}");
    }

    #[test]
    fn render_includes_model_and_status() {
        let plan = plan(vec![step("a", Some("read_file"), 1000, vec![])]);
        let hierarchy = Hierarchy::from_plan(
            &plan,
            &registry(),
            &RoutingPolicy::default(),
            HierarchyPolicy::default(),
        )
        .unwrap();
        let rendered = hierarchy.render_tree();
        assert!(rendered.contains("small"));
        assert!(rendered.contains("leaf"));
    }

    #[test]
    fn rejects_missing_dependency() {
        let plan = plan(vec![step("a", Some("read_file"), 1000, vec!["missing"])]);
        let error = Hierarchy::from_plan(
            &plan,
            &registry(),
            &RoutingPolicy::default(),
            HierarchyPolicy::default(),
        )
        .unwrap_err();
        assert!(error.contains("Dependencia inexistente"));
    }

    #[test]
    fn rejects_cycles() {
        let plan = plan(vec![
            step("a", Some("read_file"), 1000, vec!["b"]),
            step("b", Some("write_file"), 1000, vec!["a"]),
        ]);
        let error = Hierarchy::from_plan(
            &plan,
            &registry(),
            &RoutingPolicy::default(),
            HierarchyPolicy::default(),
        )
        .unwrap_err();
        assert!(error.contains("ciclos"));
    }
}
