//! Ejecución de subagentes LLM por nodo hoja con budget, checkpoint y rollback.
//! REQ-010

use crate::adaptive_routing::{AdaptiveConfig, AdaptiveModelRegistry, AdaptiveRouter};
use crate::aggregation::{AggregationRequest, Aggregator, DeterministicAggregationValidator};
use crate::change_engine::ChangeEngine;
use crate::hierarchy::HierarchyNode;
use crate::llm::{LlmClient, Message};
use crate::measurement::MeasurementEngine;
use crate::telemetry::{
    end_task_span, record_llm_call, record_tool_call, record_verification, task_span,
};
use crate::tools::{ModelCost, ToolContext, ToolRegistry, ToolResponseType};
use crate::verification_engine::VerificationEngine;
use anyhow::Result;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::path::PathBuf;
use std::time::{Duration, Instant};
use uuid::Uuid;

/// Configuración del subagente.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SubAgentConfig {
    pub max_tokens: u32,
    pub max_tool_calls: u32,
    pub timeout_secs: u64,
    pub verify_each_step: bool,
}

impl Default for SubAgentConfig {
    fn default() -> Self {
        Self {
            max_tokens: 8192,
            max_tool_calls: 10,
            timeout_secs: 120,
            verify_each_step: true,
        }
    }
}

/// Registro de una llamada a herramienta durante la ejecución.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ToolCallRecord {
    pub tool: String,
    pub arguments: serde_json::Value,
    pub result: serde_json::Value,
    pub duration_ms: u64,
    pub success: bool,
}

/// Resultado de la ejecución de un subagente.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SubAgentResult {
    pub success: bool,
    pub output: String,
    pub tool_calls: Vec<ToolCallRecord>,
    pub checkpoints: Vec<String>,
    pub cost: ModelCost,
    pub duration_ms: u64,
}

/// Ejecutor de subagentes para nodos hoja.
/// REQ-010
pub struct SubAgentExecutor {
    pub config: SubAgentConfig,
    pub llm_client: LlmClient,
    pub tool_registry: ToolRegistry,
    pub change_engine: ChangeEngine,
    pub verification_engine: VerificationEngine,
    pub measurement_engine: Option<MeasurementEngine>,
}

impl SubAgentExecutor {
    pub fn new(
        config: SubAgentConfig,
        llm_client: LlmClient,
        tool_registry: ToolRegistry,
        change_engine: ChangeEngine,
        verification_engine: VerificationEngine,
    ) -> Self {
        Self {
            config,
            llm_client,
            tool_registry,
            change_engine,
            verification_engine,
            measurement_engine: None,
        }
    }

    pub fn with_measurement_engine(mut self, engine: MeasurementEngine) -> Self {
        self.measurement_engine = Some(engine);
        self
    }

    /// Revierte, en orden inverso, los checkpoints acotados tomados antes de
    /// cada tool call. No usa `ChangeEngine::rollback`, que recorre el
    /// workspace completo y borraría archivos ajenos al subagente.
    fn rollback_all(&self, checkpoints: &[String]) -> Result<(), String> {
        for id in checkpoints.iter().rev() {
            self.change_engine
                .rollback_paths(id)
                .map_err(|e| format!("Rollback falló en checkpoint {}: {}", id, e))?;
        }
        Ok(())
    }

    /// Ejecuta un nodo hoja (Leaf) y devuelve el resultado.
    pub async fn execute_leaf(&mut self, node: &HierarchyNode) -> Result<SubAgentResult, String> {
        let task_id = format!("subagent-{}-{}", node.id, Uuid::new_v4());
        let start_time = Instant::now();
        task_span(&task_id, "subagent_execution", &node.name);

        // Validar que es hoja
        if !matches!(
            node.decomposition,
            crate::hierarchy::DecompositionStatus::Leaf
        ) {
            return Err(format!(
                "Nodo {} no es hoja (Leaf), no se puede ejecutar como subagente",
                node.id
            ));
        }

        // Validar que tiene routing asignado
        let routing = node
            .routing
            .as_ref()
            .ok_or_else(|| format!("Nodo {} no tiene routing asignado", node.id))?;

        // Configurar LLM client con el modelo/endpoint del routing
        self.llm_client = LlmClient::new(
            routing.selected.endpoint.clone(),
            routing.selected.model.clone(),
        )
        .with_allow_remote(false); // Regla 4: local-only por defecto

        // Checkpoint inicial: no se crea uno vacío. Los checkpoints se toman
        // por paso, solo con los paths que el tool declara, y el rollback es
        // acotado (nunca recorre ni borra el resto del workspace).
        let mut checkpoints: Vec<String> = Vec::new();

        // Construir prompt para el subagente
        let prompt = self.build_agent_prompt(node);
        let available_tools = self.get_available_tools(node);

        let mut total_cost = ModelCost::default();
        let mut total_prompt_tokens: u32 = 0;
        let mut total_completion_tokens: u32 = 0;
        let mut tool_calls = Vec::new();
        let final_output: String;
        let mut tool_call_count = 0;
        let mut llm_calls: u32 = 0;
        let mut session_budget = crate::session_budget::SessionBudget::from_env();

        // Bucle de tool calls (máx max_tool_calls)
        loop {
            if tool_call_count >= self.config.max_tool_calls {
                let msg = format!(
                    "Límite de tool calls alcanzado ({})",
                    self.config.max_tool_calls
                );
                self.rollback_all(&checkpoints)?;
                end_task_span(&task_id, false, start_time.elapsed(), &msg);
                return Ok(SubAgentResult {
                    success: false,
                    output: msg,
                    tool_calls,
                    checkpoints,
                    cost: total_cost,
                    duration_ms: start_time.elapsed().as_millis() as u64,
                });
            }

            let prompt_message = Message {
                role: "user".to_string(),
                content: prompt.clone(),
                tool_calls: None,
                tool_call_id: None,
                name: None,
            };
            let reserve_tokens = crate::session_budget::estimate_prompt_tokens(
                std::slice::from_ref(&prompt_message),
                &available_tools,
            )
            .saturating_add(self.config.max_tokens as u64);
            match session_budget.check_call(reserve_tokens, 0) {
                crate::session_budget::BudgetDecision::Allow => {}
                crate::session_budget::BudgetDecision::Warning(reason) => {
                    println!("⚠ Subagente {}: presupuesto: {reason}", node.id);
                }
                crate::session_budget::BudgetDecision::Blocked(reason) => {
                    let msg = format!("Presupuesto de sesión agotado: {reason}");
                    self.rollback_all(&checkpoints)?;
                    end_task_span(&task_id, false, start_time.elapsed(), &msg);
                    return Ok(SubAgentResult {
                        success: false,
                        output: msg,
                        tool_calls,
                        checkpoints,
                        cost: total_cost,
                        duration_ms: start_time.elapsed().as_millis() as u64,
                    });
                }
            }

            // Llamada al LLM con timeout
            let outcome = match tokio::time::timeout(
                Duration::from_secs(self.config.timeout_secs),
                self.llm_client.chat_with_native_tools(
                    vec![prompt_message],
                    Some(available_tools.clone()),
                    None,
                ),
            )
            .await
            {
                Ok(Ok(outcome)) => outcome,
                Ok(Err(e)) => {
                    let msg = format!("Error LLM: {}", e);
                    self.rollback_all(&checkpoints)?;
                    end_task_span(&task_id, false, start_time.elapsed(), &msg);
                    return Ok(SubAgentResult {
                        success: false,
                        output: msg,
                        tool_calls,
                        checkpoints,
                        cost: total_cost,
                        duration_ms: start_time.elapsed().as_millis() as u64,
                    });
                }
                Err(_) => {
                    let msg = format!("Timeout LLM ({}s)", self.config.timeout_secs);
                    self.rollback_all(&checkpoints)?;
                    end_task_span(&task_id, false, start_time.elapsed(), &msg);
                    return Ok(SubAgentResult {
                        success: false,
                        output: msg,
                        tool_calls,
                        checkpoints,
                        cost: total_cost,
                        duration_ms: start_time.elapsed().as_millis() as u64,
                    });
                }
            };

            // Acumular coste
            let step_cost = ModelCost {
                input_tokens: outcome
                    .usage
                    .get("prompt_tokens")
                    .and_then(|v| v.as_u64())
                    .unwrap_or(0) as u64,
                output_tokens: outcome
                    .usage
                    .get("completion_tokens")
                    .and_then(|v| v.as_u64())
                    .unwrap_or(0) as u64,
                cache_creation_tokens: outcome
                    .usage
                    .get("cache_creation_tokens")
                    .and_then(|v| v.as_u64())
                    .unwrap_or(0) as u64,
                cache_read_tokens: outcome
                    .usage
                    .get("cache_read_tokens")
                    .and_then(|v| v.as_u64())
                    .unwrap_or(0) as u64,
                total_cost_usd: 0.0,
            };
            total_cost.add(&step_cost);
            session_budget.commit_tokens(
                outcome
                    .usage
                    .get("prompt_tokens")
                    .and_then(|v| v.as_u64())
                    .unwrap_or(0)
                    .saturating_add(
                        outcome
                            .usage
                            .get("completion_tokens")
                            .and_then(|v| v.as_u64())
                            .unwrap_or(0),
                    ),
            );
            session_budget.commit_cost_cents(crate::session_budget::usd_to_cents(
                step_cost.total_cost_usd,
            ));
            llm_calls = llm_calls.saturating_add(1);
            total_prompt_tokens = total_prompt_tokens.saturating_add(
                outcome
                    .usage
                    .get("prompt_tokens")
                    .and_then(|v| v.as_u64())
                    .unwrap_or(0) as u32,
            );
            total_completion_tokens = total_completion_tokens.saturating_add(
                outcome
                    .usage
                    .get("completion_tokens")
                    .and_then(|v| v.as_u64())
                    .unwrap_or(0) as u32,
            );

            // Telemetría LLM
            record_llm_call(
                &task_id,
                self.llm_client.model(),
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

            // Verificar finish_reason
            if outcome.finish_reason.as_deref() == Some("length") {
                let msg =
                    "Respuesta truncada (finish_reason=length), abortando tool calls".to_string();
                self.rollback_all(&checkpoints)?;
                end_task_span(&task_id, false, start_time.elapsed(), &msg);
                return Ok(SubAgentResult {
                    success: false,
                    output: msg,
                    tool_calls,
                    checkpoints,
                    cost: total_cost,
                    duration_ms: start_time.elapsed().as_millis() as u64,
                });
            }

            // Procesar tool calls de la respuesta
            let tool_calls_in_response = outcome.message.tool_calls.clone().unwrap_or_default();
            if tool_calls_in_response.is_empty() {
                // Sin tool calls: respuesta final
                final_output = outcome.message.content.clone();
                break;
            }

            // Ejecutar cada tool call
            for tc in tool_calls_in_response {
                if tool_call_count >= self.config.max_tool_calls {
                    break;
                }

                let tool_start = Instant::now();
                let tool_name = tc.function.name.clone();
                let tool_args: HashMap<String, serde_json::Value> =
                    match serde_json::from_str(&tc.function.arguments) {
                        Ok(v) => v,
                        Err(e) => {
                            let err_result = ToolResponseType::Error {
                                content: format!("Args inválidos: {}", e),
                                metadata: None,
                                code: None,
                            };
                            let result_json =
                                serde_json::to_value(&err_result).unwrap_or(serde_json::json!({}));
                            tool_calls.push(ToolCallRecord {
                                tool: tool_name.clone(),
                                arguments: serde_json::json!({}),
                                result: result_json,
                                duration_ms: tool_start.elapsed().as_millis() as u64,
                                success: false,
                            });
                            record_tool_call(
                                &task_id,
                                &tool_name,
                                None,
                                false,
                                serde_json::json!({}),
                                None,
                                Duration::from_millis(tool_start.elapsed().as_millis() as u64),
                                false,
                                Some(format!("Args inválidos: {}", e)),
                            );
                            self.rollback_all(&checkpoints)?;
                            end_task_span(
                                &task_id,
                                false,
                                start_time.elapsed(),
                                &format!("Argumentos inválidos para {}: {}", tool_name, e),
                            );
                            return Ok(SubAgentResult {
                                success: false,
                                output: format!("Argumentos inválidos para {}: {}", tool_name, e),
                                tool_calls,
                                checkpoints,
                                cost: total_cost,
                                duration_ms: start_time.elapsed().as_millis() as u64,
                            });
                        }
                    };

                // Ejecutar tool
                let context = ToolContext {
                    task_id: Some(task_id.clone()),
                    message_id: None,
                    iteration: Some(tool_call_count),
                    working_dir: Some(
                        std::env::current_dir()
                            .unwrap_or_default()
                            .to_string_lossy()
                            .to_string(),
                    ),
                    session_id: Some(task_id.clone()),
                    require_sandbox: None,
                };

                // Extraer rutas modificadas ANTES de ejecutar el tool. El
                // checkpoint se toma antes del cambio y el rollback solo toca
                // estos paths; nunca el workspace completo.
                let modified_paths: Vec<PathBuf> = {
                    use std::collections::BTreeSet;
                    use std::path::{Component, Path};
                    let mut raw = Vec::new();
                    if matches!(
                        tool_name.as_str(),
                        "write_file" | "edit" | "replace_lines" | "apply_patch"
                    ) {
                        for key in ["path", "file_path", "target_file"] {
                            if let Some(p) = tool_args.get(key).and_then(|v| v.as_str()) {
                                raw.push(p.to_string());
                            }
                        }
                        if let Some(files) = tool_args.get("files").and_then(|v| v.as_array()) {
                            raw.extend(files.iter().filter_map(|v| v.as_str()).map(str::to_string));
                        }
                    }
                    let mut paths = BTreeSet::new();
                    for p in raw {
                        let path = Path::new(p.trim());
                        if path.as_os_str().is_empty()
                            || path.is_absolute()
                            || path.components().any(|c| matches!(c, Component::ParentDir))
                        {
                            continue;
                        }
                        paths.insert(path.to_path_buf());
                    }
                    paths.into_iter().collect()
                };

                if !modified_paths.is_empty() {
                    let cp = self
                        .change_engine
                        .create_checkpoint_from_disk(
                            &modified_paths,
                            &format!("Before tool call {}", tool_name),
                        )
                        .map_err(|e| format!("Error creando checkpoint previo: {}", e))?;
                    checkpoints.push(cp);
                }
                self.tool_registry
                    .set_write_scope(if modified_paths.is_empty() {
                        None
                    } else {
                        Some(
                            modified_paths
                                .iter()
                                .map(|p| p.to_string_lossy().replace('\\', "/"))
                                .collect(),
                        )
                    });
                self.tool_registry.set_protect_tests(true);

                let result = self
                    .tool_registry
                    .call_tool(&tool_name, tool_args.clone(), context)
                    .await;
                let tool_duration = tool_start.elapsed().as_millis() as u64;

                let (success, result_type) = match result {
                    Ok(r) => (true, r),
                    Err(e) => (
                        false,
                        ToolResponseType::Error {
                            content: e.to_string(),
                            metadata: None,
                            code: None,
                        },
                    ),
                };

                let result_json =
                    serde_json::to_value(&result_type).unwrap_or(serde_json::json!({}));
                let result_json_for_record = result_json.clone();
                tool_calls.push(ToolCallRecord {
                    tool: tool_name.clone(),
                    arguments: serde_json::to_value(&tool_args).unwrap_or(serde_json::json!({})),
                    result: result_json,
                    duration_ms: tool_duration,
                    success,
                });

                record_tool_call(
                    &task_id,
                    &tool_name,
                    None,
                    success,
                    serde_json::json!({}),
                    Some(result_json_for_record.clone()),
                    Duration::from_millis(tool_duration),
                    success,
                    if success {
                        None
                    } else {
                        Some(result_json_for_record.to_string())
                    },
                );

                // Si falló críticamente, rollback
                if !success {
                    let msg = format!("Tool call falló: {} -> {:?}", tool_name, result_type);
                    self.rollback_all(&checkpoints)?;
                    end_task_span(&task_id, false, start_time.elapsed(), &msg);
                    return Ok(SubAgentResult {
                        success: false,
                        output: msg,
                        tool_calls,
                        checkpoints,
                        cost: total_cost,
                        duration_ms: start_time.elapsed().as_millis() as u64,
                    });
                }

                // Verificación opcional por paso
                if self.config.verify_each_step {
                    let verification_result = self
                        .verification_engine
                        .verify(&task_id, None, node.verification.clone())
                        .await;

                    let passed = verification_result.is_ok();
                    let details = verification_result
                        .as_ref()
                        .map(|v| format!("{:?}", v))
                        .unwrap_or_default();
                    record_verification(&task_id, &tool_name, 1, passed, details, Vec::new());

                    if !passed {
                        let msg = format!(
                            "Verificación falló tras {}: {:?}",
                            tool_name,
                            verification_result.err()
                        );
                        self.rollback_all(&checkpoints)?;
                        end_task_span(&task_id, false, start_time.elapsed(), &msg);
                        return Ok(SubAgentResult {
                            success: false,
                            output: msg,
                            tool_calls,
                            checkpoints,
                            cost: total_cost,
                            duration_ms: start_time.elapsed().as_millis() as u64,
                        });
                    }
                }

                // El checkpoint previo ya se registró en `checkpoints`; no se
                // crea otro post-apply que obligaría a un rollback global.

                // Registrar métricas de este paso en MeasurementEngine (Regla 11/12)
                if let Some(engine) = &self.measurement_engine {
                    let step_prompt_tokens = step_cost.input_tokens as u32;
                    let step_completion_tokens = step_cost.output_tokens as u32;
                    let step_latency_ms = tool_duration;

                    // Crear un MeasurementRun para este paso
                    let run = crate::measurement::MeasurementRun {
                        run_id: format!("{}-step-{}", task_id, tool_call_count),
                        timestamp: chrono::Utc::now().to_rfc3339(),
                        prompt_tokens: step_prompt_tokens,
                        completion_tokens: step_completion_tokens,
                        latency_ms: step_latency_ms,
                        success: true,
                        error: None,
                    };

                    // Persistir individualmente (opcional, para debug)
                    let _ = engine.persist_result(&crate::measurement::MeasurementResult {
                        model_id: routing.selected.id.clone(),
                        task_class: node.task_class,
                        runs: vec![run.clone()],
                        latency_ms_avg: step_latency_ms,
                        latency_ms_p50: step_latency_ms,
                        latency_ms_p95: step_latency_ms,
                        prompt_tokens_avg: step_prompt_tokens,
                        completion_tokens_avg: step_completion_tokens,
                        success_rate: 1.0,
                        sample_size: 1,
                        timestamp: run.timestamp.clone(),
                        energy_wh_estimate: None,
                    });
                }

                tool_call_count += 1;
            }
        }

        // Al final de ejecución exitosa: actualizar perfil con métricas agregadas
        if let Some(engine) = &mut self.measurement_engine {
            if !tool_calls.is_empty() {
                let successful_calls = tool_calls.iter().filter(|tc| tc.success).count();
                let total_latency: u64 = tool_calls.iter().map(|tc| tc.duration_ms).sum();
                let avg_latency = total_latency / tool_calls.len() as u64;
                let calls = llm_calls.max(1);
                let avg_prompt = total_prompt_tokens / calls;
                let avg_completion = total_completion_tokens / calls;
                let success_rate = successful_calls as f32 / tool_calls.len() as f32;

                let result = crate::measurement::MeasurementResult {
                    model_id: routing.selected.id.clone(),
                    task_class: node.task_class,
                    runs: tool_calls
                        .iter()
                        .map(|tc| crate::measurement::MeasurementRun {
                            run_id: format!("{}-{}", task_id, tc.tool),
                            timestamp: chrono::Utc::now().to_rfc3339(),
                            prompt_tokens: avg_prompt,
                            completion_tokens: avg_completion,
                            latency_ms: tc.duration_ms,
                            success: tc.success,
                            error: if tc.success {
                                None
                            } else {
                                Some("tool call falló".to_string())
                            },
                        })
                        .collect(),
                    latency_ms_avg: avg_latency,
                    latency_ms_p50: avg_latency,
                    latency_ms_p95: avg_latency,
                    prompt_tokens_avg: avg_prompt,
                    completion_tokens_avg: avg_completion,
                    success_rate,
                    sample_size: tool_calls.len() as u32,
                    timestamp: chrono::Utc::now().to_rfc3339(),
                    energy_wh_estimate: None,
                };

                if let Err(e) = engine.update_profile_with_measurement(&result) {
                    eprintln!("No se pudo actualizar el perfil medido: {}", e);
                } else if let Err(e) = engine.save_registry("lai_models.json") {
                    eprintln!("No se pudo guardar lai_models.json: {}", e);
                }
            }
        }

        // Calcular coste USD/energía si el perfil tiene tarifas
        if let (Some(in_rate), Some(out_rate)) = (
            routing.selected.input_cost_usd_per_million,
            routing.selected.output_cost_usd_per_million,
        ) {
            total_cost.total_cost_usd = (total_cost.input_tokens as f64 / 1_000_000.0) * in_rate
                + (total_cost.output_tokens as f64 / 1_000_000.0) * out_rate;
        }

        end_task_span(
            &task_id,
            true,
            start_time.elapsed(),
            "Subagent execution completed",
        );
        Ok(SubAgentResult {
            success: true,
            output: final_output,
            tool_calls,
            checkpoints,
            cost: total_cost,
            duration_ms: start_time.elapsed().as_millis() as u64,
        })
    }

    fn build_agent_prompt(&self, node: &HierarchyNode) -> String {
        format!(
            r#"Eres un agente especializado ejecutando una tarea atómica.

TAREA: {}
DESCRIPCIÓN: {}
HERRAMIENTA ASIGNADA: {:?}
RIESGO: {}

INSTRUCCIONES:
1. Ejecuta la tarea usando SOLO las herramientas disponibles.
2. Si no necesitas herramientas, responde directamente con el resultado.
3. Si usas herramientas, llama a UNA a la vez y espera el resultado.
4. Sé conciso y preciso.
5. No inventes herramientas ni salidas."#,
            node.name,
            node.description,
            node.routing.as_ref().map(|r| r.selected.model.clone()),
            node.risk_level
        )
    }

    fn get_available_tools(&self, _node: &HierarchyNode) -> Vec<crate::llm::ToolSchema> {
        let mut schemas = Vec::new();
        let tool_names = vec!["read_file", "grep", "list_dir", "file_exists"];
        for name in tool_names {
            if let Some(schema) = self
                .tool_registry
                .get_tools_schema()
                .into_iter()
                .find(|s| s.name == name)
            {
                // Convert tools::ToolSchema to llm::ToolSchema
                schemas.push(crate::llm::ToolSchema {
                    schema_type: "function".to_string(),
                    function: crate::llm::FunctionSchema {
                        name: schema.name,
                        description: schema.description,
                        parameters: schema.parameters,
                    },
                });
            }
        }
        schemas
    }
}

/// Ejecuta un árbol jerárquico completo (nodos hoja en orden topológico).
/// REQ-010: integración en hierarchy.rs
pub async fn execute_tree(
    hierarchy: &mut crate::hierarchy::Hierarchy,
    registry: &crate::routing::ModelRegistry,
    routing_policy: &crate::routing::RoutingPolicy,
    max_iterations: u32,
    _plan_budget: Option<u32>,
    _repair_budget: Option<u32>,
) -> Result<crate::change_engine::ExecutionResult, String> {
    // Historial adaptativo opcional: si existe `routing_history.json`, sus
    // pesos aprendidos se usan para elegir modelo en las hojas. Sin historial
    // el comportamiento es exactamente el routing estático.
    let history_path = std::path::PathBuf::from(
        AdaptiveConfig::default()
            .history_path
            .unwrap_or_else(|| "routing_history.json".to_string()),
    );
    let mut adaptive = load_adaptive_registry(registry, routing_policy, &history_path)?;

    // 1. Descomponer todos los nodos Required/DepthLimit
    let policy = crate::decomposition::DecompositionPolicy::default();
    hierarchy
        .decompose_all(registry, routing_policy, policy)
        .await?;

    // 2. Recopilar nodos hoja en orden topológico
    let leaf_nodes = collect_leaf_nodes(&hierarchy.root);

    // Un árbol sin hojas ejecutables no es un éxito: `completed == 0` y
    // `leaf_nodes.len() == 0` haría `0 == 0` y se declararía Completed con cero
    // trabajo hecho (falso positivo, P1.19/P1.26). Puede ocurrir si los nodos
    // Required no llegaron a descomponerse.
    ensure_executable_leaves(&leaf_nodes)?;

    // 3. Ejecutar cada hoja
    let mut completed = 0;
    let mut failed_node = None;
    let mut total_tool_calls = 0;
    let mut budget_error: Option<String> = None;

    for node_id in &leaf_nodes {
        if total_tool_calls >= max_iterations {
            budget_error = Some(format!(
                "límite de iteraciones alcanzado: {total_tool_calls}/{max_iterations} llamadas,                  {} de {} nodos hoja completados",
                completed,
                leaf_nodes.len()
            ));
            break;
        }

        // Buscar nodo mutable
        if let Some(node) = hierarchy.find_node_mut(node_id) {
            let mut adaptive_decision_id = None;
            if let Some(adaptive_registry) = adaptive.as_mut() {
                // Re-evaluar la hoja con los pesos aprendidos. La selección
                // adaptativa mantiene las restricciones de capacidad/riesgo.
                let request = build_route_request(node);
                match adaptive_registry.route(&request, routing_policy) {
                    Ok(decision) => {
                        adaptive_decision_id = Some(decision.decision_id.clone());
                        node.routing = Some(decision.decision);
                    }
                    Err(e) => return Err(format!("Routing adaptativo falló: {}", e)),
                }
            } else if node.routing.is_none() {
                let request = build_route_request(node);
                match registry.route(&request, routing_policy) {
                    Ok(decision) => node.routing = Some(decision),
                    Err(_) => {
                        failed_node = Some(node_id.clone());
                        break;
                    }
                }
            }

            // Crear executor y ejecutar
            let config = SubAgentConfig::default();
            let llm_client = crate::llm::LlmClient::new(
                node.routing.as_ref().unwrap().selected.endpoint.clone(),
                node.routing.as_ref().unwrap().selected.model.clone(),
            );
            let tool_registry = ToolRegistry::new();
            let change_engine = crate::change_engine::ChangeEngine::new(
                std::env::current_dir().unwrap(),
                crate::change_engine::ChangeEngineConfig::default(),
            )
            .map_err(|e| format!("ChangeEngine creation failed: {}", e))?;
            let verification_engine = crate::verification_engine::VerificationEngine::new(
                std::env::current_dir().unwrap().as_path(),
            );

            let mut executor = SubAgentExecutor::new(
                config,
                llm_client,
                tool_registry,
                change_engine,
                verification_engine,
            );
            let result = executor.execute_leaf(node).await?;

            total_tool_calls += result.tool_calls.len() as u32;

            if let Some(decision_id) = adaptive_decision_id {
                if let Some(adaptive_registry) = adaptive.as_mut() {
                    let tokens_used = u32::try_from(
                        result
                            .cost
                            .input_tokens
                            .saturating_add(result.cost.output_tokens),
                    )
                    .unwrap_or(u32::MAX);
                    adaptive_registry.record_outcome(
                        decision_id,
                        result.success,
                        result.duration_ms,
                        tokens_used,
                        if result.success {
                            None
                        } else {
                            Some("subagent_failed".to_string())
                        },
                    );
                    adaptive_registry.save_history(&history_path)?;
                }
            }

            if !result.success {
                failed_node = Some(node_id.clone());
                node.decomposition = crate::hierarchy::DecompositionStatus::Leaf;
                break;
            }

            completed += 1;
        }
    }

    // Agregación semántica de resultados de hojas (Roadmap P1 #9 / ROMA).
    // Sintetiza los resultados de los nodos hoja en un resumen para el nodo padre.
    let mut aggregated_results: HashMap<String, String> = HashMap::new();
    for node_id in &leaf_nodes {
        if let Some(node) = hierarchy.find_node(node_id) {
            // Recopilar salidas de herramientas del nodo
            let outputs: Vec<String> = node
                .tool_outputs
                .iter()
                .map(|o| format!("{}: {}", o.tool_name, o.output))
                .collect();
            if !outputs.is_empty() {
                aggregated_results.insert(node.id.clone(), outputs.join("\n---\n"));
            }
        }
    }

    // Agregar resumen al nodo raíz si hay resultados
    if !aggregated_results.is_empty() {
        let mut aggregator = Aggregator::new(
            LlmClient::new(
                "http://127.0.0.1:8081/v1".to_string(),
                "qwen3-8b".to_string(),
            )
            .with_allow_remote(false),
            DeterministicAggregationValidator::new(),
        );

        let parent_task = hierarchy.root.description.clone();
        let children_outputs: Vec<String> = aggregated_results.values().cloned().collect();
        let request = AggregationRequest {
            parent_task,
            children_outputs,
            context_budget: 4096,
        };

        // Ejecutar agregación (best-effort, no falla la ejecución si falla)
        if let Ok(agg_result) = aggregator.aggregate(request).await {
            hierarchy.root.aggregated_summary = Some(agg_result.summary);
            hierarchy.root.key_findings = Some(agg_result.key_findings);
            hierarchy.root.aggregation_confidence = Some(agg_result.confidence);
        }
    }

    let success = failed_node.is_none() && budget_error.is_none() && completed == leaf_nodes.len();

    Ok(crate::change_engine::ExecutionResult {
        success,
        final_state: if success {
            crate::change_engine::ExecutionState::Completed
        } else {
            crate::change_engine::ExecutionState::Failed
        },
        completed_steps: Vec::new(),
        failed_step: failed_node,
        error: budget_error,
        duration: std::time::Duration::from_secs(0),
    })
}

/// Un árbol sin hojas ejecutables no puede completarse con éxito.
///
/// Estaba en línea dentro de `execute_tree`; se extrae para poder probarlo sin
/// LLM. El fallo que evita: `completed == 0` y `leaf_nodes.len() == 0` hacía
/// `0 == 0` y el árbol se declaraba `Completed` sin ejecutar nada.
fn ensure_executable_leaves(leaves: &[String]) -> Result<(), String> {
    if leaves.is_empty() {
        return Err(
            "la jerarquía no tiene nodos hoja ejecutables (¿falló la descomposición?)".to_string(),
        );
    }
    Ok(())
}

fn collect_leaf_nodes(root: &crate::hierarchy::HierarchyNode) -> Vec<String> {
    let mut leaves = Vec::new();
    collect_leaves_recursive(root, &mut leaves);
    leaves
}

fn collect_leaves_recursive(node: &crate::hierarchy::HierarchyNode, leaves: &mut Vec<String>) {
    if matches!(
        node.decomposition,
        crate::hierarchy::DecompositionStatus::Leaf
    ) {
        leaves.push(node.id.clone());
    } else {
        for child in &node.children {
            collect_leaves_recursive(child, leaves);
        }
    }
}

fn build_route_request(node: &crate::hierarchy::HierarchyNode) -> crate::routing::RouteRequest {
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

/// Carga el registro adaptativo si existe historial; si no, devuelve None
/// para que se use el routing estático.
fn load_adaptive_registry(
    registry: &crate::routing::ModelRegistry,
    routing_policy: &crate::routing::RoutingPolicy,
    history_path: &std::path::Path,
) -> Result<Option<AdaptiveModelRegistry>, String> {
    if !history_path.exists() {
        return Ok(None);
    }
    let config = AdaptiveConfig {
        enabled: true,
        history_path: Some(history_path.to_string_lossy().to_string()),
        ..AdaptiveConfig::default()
    };
    let router = AdaptiveRouter::new(config, routing_policy.clone());
    let mut adaptive = AdaptiveModelRegistry::new(registry.clone(), router);
    adaptive.load_history(history_path)?;
    Ok(Some(adaptive))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn subagent_config_defaults() {
        let config = SubAgentConfig::default();
        assert_eq!(config.max_tokens, 8192);
        assert_eq!(config.max_tool_calls, 10);
        assert_eq!(config.timeout_secs, 120);
        assert!(config.verify_each_step);
    }

    #[test]
    fn tool_call_record_serialization() {
        let record = ToolCallRecord {
            tool: "write_file".to_string(),
            arguments: serde_json::json!({"path": "test.rs", "content": "fn main() {}"}),
            result: serde_json::json!({"status": "ok"}),
            duration_ms: 100,
            success: true,
        };
        let json = serde_json::to_string(&record).unwrap();
        assert!(json.contains("write_file"));
        assert!(json.contains("ok"));
    }

    #[test]
    fn subagent_result_serialization() {
        let result = SubAgentResult {
            success: true,
            output: "Done".to_string(),
            tool_calls: vec![],
            checkpoints: vec!["cp1".to_string()],
            cost: ModelCost::default(),
            duration_ms: 500,
        };
        let json = serde_json::to_string(&result).unwrap();
        assert!(json.contains("Done"));
        assert!(json.contains("cp1"));
    }

    #[test]
    fn model_cost_add() {
        let c1 = ModelCost {
            input_tokens: 100,
            output_tokens: 50,
            cache_creation_tokens: 0,
            cache_read_tokens: 0,
            total_cost_usd: 0.0,
        };
        let c2 = ModelCost {
            input_tokens: 200,
            output_tokens: 100,
            cache_creation_tokens: 10,
            cache_read_tokens: 5,
            total_cost_usd: 0.0,
        };
        let mut sum = c1;
        sum.add(&c2);
        assert_eq!(sum.input_tokens, 300);
        assert_eq!(sum.output_tokens, 150);
        assert_eq!(sum.cache_creation_tokens, 10);
        assert_eq!(sum.cache_read_tokens, 5);
    }
}

#[cfg(test)]
mod leaf_guard_tests {
    use super::*;

    /// Regresión: un árbol sin hojas hacía `0 == 0` y se declaraba Completed.
    #[test]
    fn empty_tree_cannot_be_successful() {
        let err = ensure_executable_leaves(&[]).unwrap_err();
        assert!(err.contains("nodos hoja"), "{err}");
    }

    #[test]
    fn a_tree_with_leaves_passes_the_guard() {
        assert!(ensure_executable_leaves(&["step-1".to_string()]).is_ok());
    }

    /// Un nodo `Required` sin hijos no es hoja: no debe contarse como ejecutable.
    #[test]
    fn a_required_node_without_children_is_not_a_leaf() {
        use crate::hierarchy::{DecompositionStatus, HierarchyNode};
        use crate::routing::{RiskLevel, TaskClass};
        let node = HierarchyNode {
            id: "root".into(),
            parent_id: None,
            depth: 0,
            name: "root".into(),
            description: String::new(),
            task_class: TaskClass::CodeEdit,
            estimated_tokens: 10,
            risk_level: RiskLevel::Low,
            verification: Default::default(),
            routing: None,
            decomposition: DecompositionStatus::Required {
                suggested_children: 2,
                required_tokens: 10,
                capacity_tokens: 5,
                reason: "test".into(),
            },
            children: vec![],
            aggregated_summary: None,
            key_findings: None,
            aggregation_confidence: None,
            tool_outputs: Vec::new(),
        };
        assert!(collect_leaf_nodes(&node).is_empty());
    }
}
