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
        // En CPU un modelo de 7-8B puede tardar más de dos minutos en la primera
        // respuesta (carga + prefill). Un timeout de 120 s convertía cualquier
        // hoja en `failed_step=step-1` sin explicar el motivo. El valor se puede
        // ajustar sin recompilar con LAI_SUBAGENT_TIMEOUT_SECS.
        let timeout_secs = std::env::var("LAI_SUBAGENT_TIMEOUT_SECS")
            .ok()
            .and_then(|value| value.trim().parse::<u64>().ok())
            .filter(|value| *value >= 10)
            .unwrap_or(300);
        Self {
            max_tokens: 8192,
            max_tool_calls: 10,
            timeout_secs,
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

        // Construir prompt para el subagente. Memoria episódica (REQ-040,
        // Tema 15): recuerdos de sesiones previas del proyecto relevantes a
        // esta hoja, inyectados como bloque marcado como dato no confiable.
        // Opt-out: LAI_MEMORY_INJECT=0.
        let mut prompt = self.build_agent_prompt(node);
        if let Some(block) = subagent_memory_block(node, &task_id) {
            prompt.push_str("\n\n");
            prompt.push_str(&block);
            println!(
                "🧠 Memoria episódica (hoja {}): se inyectan recuerdos previos relevantes.",
                node.id
            );
        }
        let available_tools = self.get_available_tools(node);

        let mut total_cost = ModelCost::default();
        let mut total_prompt_tokens: u32 = 0;
        let mut total_completion_tokens: u32 = 0;
        let mut tool_calls = Vec::new();
        let mut final_output: String;
        let mut tool_call_count = 0;
        let mut llm_calls: u32 = 0;
        let mut session_budget = crate::session_budget::SessionBudget::from_env();
        let mut nudges: u32 = 0;
        // Un modelo pequeño en CPU puede tardar minutos si se le dejan 4096
        // tokens de salida. Las hojas de análisis no necesitan ensayos largos:
        // se limita su respuesta y su número de lecturas. Las de acción sí
        // necesitan espacio para parchear código.
        let response_max_tokens: u32 = match node.task_class {
            crate::routing::TaskClass::Extraction
            | crate::routing::TaskClass::Summarization
            | crate::routing::TaskClass::Classification => 512,
            crate::routing::TaskClass::Verification | crate::routing::TaskClass::CodeReview => 1024,
            _ => 2048,
        };
        let max_tool_calls: u32 = match node.task_class {
            crate::routing::TaskClass::Extraction
            | crate::routing::TaskClass::Summarization
            | crate::routing::TaskClass::Classification => 3,
            _ => self.config.max_tool_calls,
        };
        // Historial real de la conversación: sin él, el modelo ejecutaba un tool
        // y en la siguiente iteración volvía a ver solo el prompt inicial, sin
        // el resultado. Eso impedía corregir y hacía que las hojas de acción
        // respondieran en prosa o repitieran la misma llamada.
        let mut messages = vec![Message {
            role: "user".to_string(),
            content: prompt.clone(),
            tool_calls: None,
            tool_call_id: None,
            name: None,
        }];

        // Bucle de tool calls (máx max_tool_calls)
        loop {
            if tool_call_count >= max_tool_calls {
                // Una hoja de análisis no debe tumbar el árbol por agotar sus
                // lecturas (p. ej. el modelo inventa rutas en un proyecto
                // greenfield). Se cierra con un hallazgo explícito; las hojas
                // que modifican código sí siguen fallando de forma dura.
                if !leaf_requires_tool_call(node) {
                    let output = format!(
                        "Análisis limitado a {} llamadas de herramienta; sin más hallazgos",
                        max_tool_calls
                    );
                    end_task_span(&task_id, true, start_time.elapsed(), &output);
                    return Ok(SubAgentResult {
                        success: true,
                        output,
                        tool_calls,
                        checkpoints,
                        cost: total_cost,
                        duration_ms: start_time.elapsed().as_millis() as u64,
                    });
                }
                let msg = format!("Límite de tool calls alcanzado ({})", max_tool_calls);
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

            // Nudge de presupuesto: avisar al modelo cuando queda ~20% del presupuesto.
            // Esto evita que el modelo agote llamadas en bucles sin progreso.
            if tool_call_count > 0 && max_tool_calls > 3 {
                let remaining = max_tool_calls.saturating_sub(tool_call_count);
                if remaining <= (max_tool_calls / 5).max(1) {
                    // Inyectar recordatorio de presupuesto en el historial
                    messages.push(Message {
                        role: "user".to_string(),
                        content: format!(
                            "⚠ PRESUPUESTO: Quedan ~{} de {} tool calls. Prioriza completar el parche y verificar. No leas más archivos.",
                            remaining, max_tool_calls
                        ),
                        tool_calls: None,
                        tool_call_id: None,
                        name: None,
                    });
                }
            }

            let reserve_tokens =
                crate::session_budget::estimate_prompt_tokens(&messages, &available_tools)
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
                self.llm_client.chat_with_native_tools_max_tokens(
                    messages.clone(),
                    Some(available_tools.clone()),
                    None,
                    response_max_tokens,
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

            // Procesar tool calls de la respuesta (nativas o texto JSON).
            let tool_calls_in_response = tool_calls_from_message(&outcome.message);
            // El mensaje del asistente (aunque no traiga texto) forma parte del
            // historial: los mensajes `tool` que vienen después deben responder
            // a tool_call_id concretos.
            messages.push(Message {
                role: "assistant".to_string(),
                content: outcome.message.content.clone(),
                tool_calls: if tool_calls_in_response.is_empty() {
                    None
                } else {
                    Some(tool_calls_in_response.clone())
                },
                tool_call_id: None,
                name: None,
            });
            if tool_calls_in_response.is_empty() {
                // Sin tool calls: respuesta final. Para una hoja de análisis eso
                // es legítimo, pero para una hoja que debe MODIFICAR el proyecto
                // (code_edit/general/verification) una respuesta en prosa no es
                // trabajo hecho. Antes se marcaba success=true y el árbol se
                // declaraba Completed sin haber tocado un solo archivo (falso
                // positivo medido en el smoke test del 2026-12-15).
                final_output = outcome.message.content.clone();
                if final_output.trim().is_empty() {
                    let msg = "El subagente devolvió una respuesta vacía".to_string();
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
                if tool_calls.is_empty() && leaf_requires_tool_call(node) {
                    // Un modelo pequeño a veces contesta en prosa la primera
                    // vez. Se le da una oportunidad acotada con el historial
                    // presente, en vez de aceptar el falso positivo o abortar
                    // inmediatamente.
                    if nudges < 2 {
                        nudges += 1;
                        messages.push(Message {
                            role: "user".to_string(),
                            content: "No ejecutaste ninguna herramienta. Esta hoja debe \
                                      crear/modificar/verificar el proyecto: llama ahora a \
                                      write_file, edit, replace_lines, apply_patch, \
                                      run_command o run_python. Responder en prosa no cuenta \
                                      como trabajo hecho."
                                .to_string(),
                            tool_calls: None,
                            tool_call_id: None,
                            name: None,
                        });
                        continue;
                    }
                    let msg = format!(
                        "El subagente no ejecutó ninguna herramienta para una hoja {:?}; \
                         responder en prosa no modifica el proyecto",
                        node.task_class
                    );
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
                break;
            }

            // Ejecutar cada tool call
            for tc in tool_calls_in_response {
                if tool_call_count >= max_tool_calls {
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
                                None,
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
                    None,
                );

                // Devolver el resultado al modelo en el historial. Sin esto el
                // siguiente turno era ciego y el agente repetía la llamada.
                let tool_message_content = serde_json::to_string(&result_type)
                    .unwrap_or_else(|_| "resultado no serializable".to_string());
                messages.push(Message {
                    role: "tool".to_string(),
                    content: tool_message_content,
                    tool_calls: None,
                    tool_call_id: Some(tc.id.clone()),
                    name: Some(tool_name.clone()),
                });

                // Cualquier fallo de herramienta se devuelve al modelo y se le
                // da la oportunidad de corregir (leer otra ruta, usar list_dir,
                // etc.). Un hoja de análisis no debe tumbar el árbol, y una de
                // acción debe poder recuperarse de un read_file sobre un archivo
                // que aún no existe. Si se agotan las llamadas, el check del
                // inicio del bucle decide: análisis=cierre explícito, acción=fallo.
                if !success {
                    tool_call_count = tool_call_count.saturating_add(1);
                    let guidance = if leaf_requires_tool_call(node) {
                        "Corrige los argumentos o usa otra herramienta; no inventes rutas."
                    } else {
                        "No inventes rutas. Usa list_dir o grep para descubrir archivos; \
                         si el proyecto está vacío, responde que no hay código relevante."
                    };
                    messages.push(Message {
                        role: "user".to_string(),
                        content: format!(
                            "La herramienta {} falló: {}. {}",
                            tool_name,
                            serde_json::to_string(&result_type).unwrap_or_default(),
                            guidance
                        ),
                        tool_calls: None,
                        tool_call_id: None,
                        name: None,
                    });
                    continue;
                }

                // Verificación opcional por paso
                if self.config.verify_each_step {
                    let verification_result = self
                        .verification_engine
                        .verify(&task_id, None, node.verification.clone())
                        .await;

                    // VerificationEngine::verify devuelve Ok(report) incluso
                    // cuando el veredicto es Blocked/Failed; mirar solo is_ok()
                    // convertía cualquier fallo de verificación en éxito.
                    let passed = match &verification_result {
                        Ok(report) => matches!(
                            report.overall_verdict,
                            crate::verification_engine::VerificationVerdict::Success
                                | crate::verification_engine::VerificationVerdict::SuccessWithDeclaredGaps
                        ),
                        Err(_) => false,
                    };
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
        let max_calls = match node.task_class {
            crate::routing::TaskClass::Extraction
            | crate::routing::TaskClass::Summarization
            | crate::routing::TaskClass::Classification => 3,
            _ => self.config.max_tool_calls,
        };
        let edit_guidance = if matches!(
            node.task_class,
            crate::routing::TaskClass::CodeEdit
                | crate::routing::TaskClass::General
                | crate::routing::TaskClass::ToolCalling
        ) {
            format!(
                r#"
ESTRATEGIA DE EDICIÓN RECOMENDADA (modelos pequeños):
• PREFERIDO: `write_file` con contenido COMPLETO del archivo (reescribe todo).
  - Lee el archivo con `read_file(numbered: true)` ANTES de escribir.
  - Copia TODO el contenido, haz tu cambio, y escribe el archivo entero.
  - `write_file` valida sintaxis y símbolos ANTES de escribir (tree-sitter).
  - Es la vía más fiable: Aider benchmark muestra que whole-file supera a diffs/edit.
• ALTERNATIVA: `edit` con `old_string` EXACTO (copia literal del read_file).
  - Si `old_string` no coincide, el sistema intenta fallback de indentación y similitud.
  - Incluye indentación EXACTA. Usa `replace_all: true` si el fragmento se repite.
• EVITA: `replace_lines` (requiere números de línea precisos) y `apply_patch` (formato complejo).
  - Solo úsalos si `write_file`/`edit` no aplican.

PRESUPUESTO DE TOOL CALLS: {} llamadas máximas para esta hoja.
• Gasta llamadas en: leer (1-2) → escribir (1) → verificar (1-2).
• NO gastes en bucles de lectura/edición sin progreso.
• Si te acercas al límite, prioriza completar el parche y verificar."#,
                max_calls
            )
        } else {
            String::new()
        };

        format!(
            r#"Eres un agente especializado ejecutando una tarea atómica.

TAREA: {}
DESCRIPCIÓN: {}
HERRAMIENTA ASIGNADA: {:?}
RIESGO: {}{}

INSTRUCCIONES:
1. Ejecuta la tarea usando SOLO las herramientas disponibles.
2. Las hojas de análisis pueden responder directamente; si la tarea requiere crear, modificar o verificar archivos, DEBES usar herramientas (responder en prosa no cuenta como trabajo hecho).
3. Si usas herramientas, llama a UNA a la vez y espera el resultado.
4. Sé conciso y preciso.
5. No inventes herramientas ni salidas."#,
            node.name,
            node.description,
            node.routing.as_ref().map(|r| r.selected.model.clone()),
            node.risk_level,
            edit_guidance
        )
    }

    fn get_available_tools(&self, node: &HierarchyNode) -> Vec<crate::llm::ToolSchema> {
        let mut schemas = Vec::new();
        for name in tool_names_for_task_class(node.task_class) {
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

/// Herramientas que puede usar una hoja según su clase.
///
/// Antes TODAS las hojas recibían solo read_file/grep/list_dir/file_exists,
/// incluidas las de implementación. Un subagente de `CodeEdit` no podía escribir
/// ni ejecutar nada: respondía en prosa y el árbol fallaba o, peor, se declaraba
/// completado sin cambios. Las hojas de análisis siguen siendo de solo lectura.
fn tool_names_for_task_class(task_class: crate::routing::TaskClass) -> Vec<&'static str> {
    use crate::routing::TaskClass;
    match task_class {
        TaskClass::CodeEdit | TaskClass::General | TaskClass::ToolCalling => vec![
            "read_file",
            "write_file",
            "edit",
            "replace_lines",
            "apply_patch",
            "list_dir",
            "grep",
            "file_exists",
            "run_command",
            "run_python",
        ],
        TaskClass::Verification | TaskClass::CodeReview => vec![
            "read_file",
            "grep",
            "list_dir",
            "file_exists",
            "run_command",
            "run_python",
        ],
        TaskClass::Extraction | TaskClass::Summarization | TaskClass::Classification => {
            vec!["read_file", "grep", "list_dir", "file_exists", "repo_map"]
        }
        TaskClass::Planning | TaskClass::Decomposition => vec!["read_file", "grep", "list_dir"],
    }
}

/// Ejecuta un árbol jerárquico completo (nodos hoja en orden topológico).
/// REQ-010: integración en hierarchy.rs
/// Presupuesto total de llamadas de herramienta del árbol.
///
/// `max_iterations` se interpreta por hoja. Un árbol con N hojas recibe N veces
/// ese presupuesto, nunca menos de una llamada por hoja. Así una hoja de
/// análisis no consume el turno de la hoja que implementa.
fn tree_tool_budget(max_iterations: u32, leaf_count: usize) -> u32 {
    max_iterations
        .max(1)
        .saturating_mul(u32::try_from(leaf_count.max(1)).unwrap_or(u32::MAX))
}

/// Consulta la memoria episódica del proyecto para una hoja (`node.name` +
/// `node.description`) y devuelve el bloque `<memoria_previa>` listo para
/// añadir al prompt, o `None` sin store/hits/opt-out. Comparte la misma vía
/// que `auto` y `plan execute` (`commands::query_episodic_memory_for_prompt`),
/// de modo que la consulta también cuenta en la métrica hit-rate (REQ-040) y
/// el contenido recuperado se marca como dato no confiable (P0.13).
fn subagent_memory_block(node: &HierarchyNode, task_id: &str) -> Option<String> {
    let inject = std::env::var("LAI_MEMORY_INJECT")
        .map(|v| v.trim() != "0")
        .unwrap_or(true);
    if !inject {
        return None;
    }
    let cwd = std::env::current_dir().ok()?;
    let store = crate::memory_store::MemoryStore::new(&cwd).ok()?;
    let query = format!("{} {}", node.name, node.description);
    crate::commands::query_episodic_memory_for_prompt(&store, &query, task_id, 3).1
}

/// Rutas que una hoja tocó, extraídas de sus tool calls exitosos de escritura.
/// Misma extracción que `commands::plan_step_snapshot_paths` (claves `path`,
/// `file_path`, `target_file` y array `files`, normalizadas `\`→`/` y sin
/// prefijo `./`), pero a partir del JSON de argumentos de los ToolCallRecord.
/// Solo tools de escritura (`write_file|edit|replace_lines|apply_patch`) y
/// solo llamadas con `success = true`; devuelve rutas únicas en orden.
fn extract_edited_paths_from_tool_calls(tool_calls: &[ToolCallRecord]) -> Vec<String> {
    const EDIT_TOOLS: [&str; 4] = ["write_file", "edit", "replace_lines", "apply_patch"];
    let mut paths: Vec<String> = Vec::new();
    for call in tool_calls {
        if !call.success || !EDIT_TOOLS.contains(&call.tool.as_str()) {
            continue;
        }
        let mut candidates: Vec<String> = Vec::new();
        for key in ["path", "file_path", "target_file"] {
            if let Some(s) = call.arguments.get(key).and_then(|v| v.as_str()) {
                candidates.push(s.to_string());
            }
        }
        if let Some(files) = call.arguments.get("files").and_then(|v| v.as_array()) {
            for f in files {
                if let Some(s) = f.as_str() {
                    candidates.push(s.to_string());
                }
            }
        }
        for candidate in candidates {
            let normalized = candidate.trim().replace('\\', "/");
            let normalized = normalized
                .strip_prefix("./")
                .unwrap_or(&normalized)
                .to_string();
            if normalized.is_empty() {
                continue;
            }
            if !paths.contains(&normalized) {
                paths.push(normalized);
            }
        }
    }
    paths
}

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
    let mut completed_steps: Vec<String> = Vec::new();
    let mut failed_node = None;
    let mut total_tool_calls = 0;
    let mut budget_error: Option<String> = None;
    // Tema 15: archivos tocados por las hojas (tool calls de escritura
    // exitosos), para invalidar memorias obsoletas al terminar el árbol.
    let mut edited_files: Vec<String> = Vec::new();
    // `max_iterations` es el presupuesto POR HOJA; el total del árbol es la
    // suma de presupuestos de sus hojas. Antes se usaba como total global y dos
    // hojas de análisis (3 lecturas cada una) agotaban las 6 iteraciones antes
    // de llegar a la hoja que escribe código (medido en hier_smoke11).
    let total_budget = tree_tool_budget(max_iterations, leaf_nodes.len());

    for node_id in &leaf_nodes {
        if total_tool_calls >= total_budget {
            budget_error = Some(format!(
                "límite de iteraciones alcanzado: {total_tool_calls}/{total_budget} llamadas,                  {} de {} nodos hoja completados",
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
            let mut config = SubAgentConfig::default();
            config.max_tool_calls = config.max_tool_calls.min(max_iterations.max(1));
            // La verificación por paso usa el scope por defecto (incluye tests)
            // y se ejecutaría tras el primer write_file de una hoja que aún no
            // ha escrito el resto de archivos. En el árbol se verifica al final
            // con la puerta de tests de execute_structured_plan.
            config.verify_each_step = false;
            let llm_client = crate::llm::LlmClient::new(
                node.routing.as_ref().unwrap().selected.endpoint.clone(),
                node.routing.as_ref().unwrap().selected.model.clone(),
            )
            .with_allow_remote(routing_policy.allow_remote);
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

            for path in extract_edited_paths_from_tool_calls(&result.tool_calls) {
                if !edited_files.contains(&path) {
                    edited_files.push(path);
                }
            }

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
                eprintln!(
                    "❌ Hoja {node_id} falló: {} (modelo: {}). Se detiene el árbol; \
                     el llamador puede reintentar con el ejecutor secuencial.",
                    result.output,
                    node.routing
                        .as_ref()
                        .map(|r| r.selected.model.as_str())
                        .unwrap_or("desconocido")
                );
                failed_node = Some(node_id.clone());
                node.decomposition = crate::hierarchy::DecompositionStatus::Leaf;
                break;
            }

            completed += 1;
            completed_steps.push(node_id.clone());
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

    // Memoria episódica (REQ-040, Tema 15): las ediciones de las hojas vuelven
    // obsoletos los recuerdos que referencian esos archivos. Se invalida una
    // sola vez por ruta (idempotente) al final del árbol; cubre también el
    // auto con plan estructurado, donde `session_edited` no ve ediciones de
    // subagentes. Opt-out: LAI_MEMORY_INJECT=0.
    if !edited_files.is_empty() {
        let inject = std::env::var("LAI_MEMORY_INJECT")
            .map(|v| v.trim() != "0")
            .unwrap_or(true);
        if inject {
            if let Ok(cwd) = std::env::current_dir() {
                if let Ok(store) = crate::memory_store::MemoryStore::new(&cwd) {
                    let invalidated =
                        crate::commands::invalidate_memories_for_edited(&store, &edited_files);
                    if invalidated > 0 {
                        println!(
                            "🧠 Memoria: {invalidated} recuerdo(s) invalidado(s) por archivos editados."
                        );
                    }
                }
            }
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
        completed_steps,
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

/// Una hoja de análisis puede terminar sin tool calls; una hoja que debe
/// implementar, corregir o verificar el proyecto no. Sin esta distinción, un
/// modelo pequeño respondía en prosa y el árbol se declaraba Completed con cero
/// archivos modificados.
fn leaf_requires_tool_call(node: &crate::hierarchy::HierarchyNode) -> bool {
    !matches!(
        node.task_class,
        crate::routing::TaskClass::Extraction
            | crate::routing::TaskClass::Summarization
            | crate::routing::TaskClass::Classification
    )
}

/// Normaliza tool calls nativas y las que el modelo escribe como texto.
///
/// Ollama/qwen2.5-coder suele devolver el JSON desnudo
/// (`{"name":"write_file","arguments":{...}}`) en `content`, no en
/// `tool_calls`. Usar solo el canal nativo hacía que el subagente viera "cero
/// herramientas" y fallara aunque hubiera pedido la acción correcta.
fn tool_calls_from_message(msg: &Message) -> Vec<crate::llm::ToolCall> {
    let mut calls = msg.tool_calls.clone().unwrap_or_default();
    if calls.is_empty() {
        for (i, call) in crate::commands::extract_tool_calls(msg).iter().enumerate() {
            let name = call
                .get("tool")
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .to_string();
            if name.is_empty() {
                continue;
            }
            let arguments = call
                .get("arguments")
                .cloned()
                .unwrap_or_else(|| serde_json::json!({}))
                .to_string();
            calls.push(crate::llm::ToolCall {
                id: format!("call_{i}"),
                call_type: "function".to_string(),
                function: crate::llm::ToolFunction { name, arguments },
            });
        }
    }
    calls
}

fn collect_leaves_recursive(node: &crate::hierarchy::HierarchyNode, leaves: &mut Vec<String>) {
    // Un nodo con hijos nunca es una hoja ejecutable, aunque su estado inicial
    // sea `Leaf`: `Hierarchy::from_plan` marca fases y raíz como `Leaf` porque
    // son contenedores. Antes se ejecutaba la raíz como subagente y el árbol
    // fallaba siempre con `failed_step = root`.
    if !node.children.is_empty() {
        for child in &node.children {
            collect_leaves_recursive(child, leaves);
        }
        return;
    }
    if matches!(
        node.decomposition,
        crate::hierarchy::DecompositionStatus::Leaf
    ) {
        leaves.push(node.id.clone());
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
        assert_eq!(config.timeout_secs, 300);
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
            stage: None,
            owner_model: None,
            owner_profile: None,
            artifact_contract: None,
            success_criterion: None,
            fallback_policy: None,
            tool_outputs: Vec::new(),
        };
        assert!(collect_leaf_nodes(&node).is_empty());
    }

    #[test]
    fn container_marked_leaf_with_children_recurses_to_real_leaves() {
        use crate::hierarchy::{DecompositionStatus, HierarchyNode};
        use crate::routing::{RiskLevel, TaskClass};
        fn node(id: &str, children: Vec<HierarchyNode>) -> HierarchyNode {
            HierarchyNode {
                id: id.into(),
                parent_id: None,
                depth: 0,
                name: id.into(),
                description: String::new(),
                task_class: TaskClass::CodeEdit,
                estimated_tokens: 10,
                risk_level: RiskLevel::Low,
                verification: Default::default(),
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
            }
        }
        let root = node(
            "root",
            vec![node(
                "phase-1",
                vec![node("step-1", vec![]), node("step-2", vec![])],
            )],
        );
        assert_eq!(
            collect_leaf_nodes(&root),
            vec!["step-1".to_string(), "step-2".to_string()]
        );
    }

    #[test]
    fn analysis_leaves_may_answer_in_prose_but_action_leaves_must_use_tools() {
        use crate::hierarchy::{DecompositionStatus, HierarchyNode};
        use crate::routing::{RiskLevel, TaskClass};
        let make = |task_class| HierarchyNode {
            id: "leaf".into(),
            parent_id: None,
            depth: 1,
            name: "leaf".into(),
            description: String::new(),
            task_class,
            estimated_tokens: 10,
            risk_level: RiskLevel::Low,
            verification: Default::default(),
            routing: None,
            decomposition: DecompositionStatus::Leaf,
            children: vec![],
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
        assert!(!leaf_requires_tool_call(&make(TaskClass::Extraction)));
        assert!(!leaf_requires_tool_call(&make(TaskClass::Summarization)));
        assert!(leaf_requires_tool_call(&make(TaskClass::CodeEdit)));
        assert!(leaf_requires_tool_call(&make(TaskClass::Verification)));
    }

    #[test]
    fn implementation_leaves_receive_write_and_exec_tools_analysis_leaves_do_not() {
        use crate::routing::TaskClass;
        let edit_tools = tool_names_for_task_class(TaskClass::CodeEdit);
        for required in ["read_file", "write_file", "edit", "run_command"] {
            assert!(edit_tools.contains(&required), "falta {required}");
        }
        let analysis_tools = tool_names_for_task_class(TaskClass::Extraction);
        assert!(analysis_tools.contains(&"read_file"));
        assert!(!analysis_tools.contains(&"write_file"));
        assert!(!analysis_tools.contains(&"run_command"));
    }

    #[test]
    fn tree_budget_scales_with_leaves_so_analysis_does_not_starve_code_edits() {
        assert_eq!(tree_tool_budget(6, 1), 6);
        assert_eq!(tree_tool_budget(6, 6), 36);
        assert_eq!(tree_tool_budget(0, 3), 3);
        assert_eq!(tree_tool_budget(6, 0), 6);
    }

    #[test]
    fn bare_json_text_tool_calls_are_normalized_for_subagents() {
        let msg = Message {
            role: "assistant".to_string(),
            content:
                "{\"name\":\"write_file\",\"arguments\":{\"path\":\"a.py\",\"content\":\"x=1\\n\"}}"
                    .to_string(),
            tool_calls: None,
            tool_call_id: None,
            name: None,
        };
        let calls = tool_calls_from_message(&msg);
        assert_eq!(calls.len(), 1);
        assert_eq!(calls[0].function.name, "write_file");
        assert_eq!(calls[0].id, "call_0");
        assert!(calls[0].function.arguments.contains("a.py"));

        let native = Message {
            tool_calls: Some(vec![crate::llm::ToolCall {
                id: "native-1".into(),
                call_type: "function".into(),
                function: crate::llm::ToolFunction {
                    name: "read_file".into(),
                    arguments: "{\"path\":\"a.py\"}".into(),
                },
            }]),
            ..Default::default()
        };
        let calls = tool_calls_from_message(&native);
        assert_eq!(calls.len(), 1);
        assert_eq!(calls[0].id, "native-1");
    }
}

#[cfg(test)]
mod memory_edit_tests {
    use super::{extract_edited_paths_from_tool_calls, ToolCallRecord};

    fn call(tool: &str, arguments: serde_json::Value, success: bool) -> ToolCallRecord {
        ToolCallRecord {
            tool: tool.to_string(),
            arguments,
            result: serde_json::Value::Null,
            duration_ms: 1,
            success,
        }
    }

    #[test]
    fn edited_paths_extracted_from_successful_write_tools_only() {
        let calls = vec![
            call("write_file", serde_json::json!({"path": "src\\a.rs"}), true),
            call("edit", serde_json::json!({"file_path": "./b/c.rs"}), true),
            call(
                "replace_lines",
                serde_json::json!({"target_file": "d.rs"}),
                true,
            ),
            call(
                "apply_patch",
                serde_json::json!({"files": ["e.rs", "f.rs", "e.rs"]}),
                true,
            ),
            call(
                "run_command",
                serde_json::json!({"path": "ignored.rs"}),
                true,
            ),
            call(
                "write_file",
                serde_json::json!({"path": "failed.rs"}),
                false,
            ),
            call("read_file", serde_json::json!({"path": "leido.rs"}), true),
        ];
        let paths = extract_edited_paths_from_tool_calls(&calls);
        assert_eq!(
            paths,
            vec![
                "src/a.rs".to_string(),
                "b/c.rs".to_string(),
                "d.rs".to_string(),
                "e.rs".to_string(),
                "f.rs".to_string()
            ]
        );
        assert!(extract_edited_paths_from_tool_calls(&[]).is_empty());
    }
}
