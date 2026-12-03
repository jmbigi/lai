---
id: REQ-010
titulo: Ejecución de subagentes LLM por nodo hoja con budget, checkpoint y rollback
estado: Aprobado
prioridad: P1
version: 1.0
fecha_creacion: 2026-12-03
---

## Descripción

Implementar `SubAgentExecutor` que ejecute cada nodo hoja (`Leaf`) del árbol jerárquico con un modelo local acotado (tokens, tool calls, timeout), validador por paso, checkpoint/rollback automático vía `ChangeEngine`, y reporte de coste/duración.

## Criterios de aceptación

1. **Módulo `subagent_executor.rs`** con:
   - `SubAgentConfig { max_tokens, max_tool_calls, timeout_secs, verify_each_step }`
   - `SubAgentExecutor { config, llm_client, tool_registry, change_engine, verification_engine }`
   - `SubAgentResult { success, output, tool_calls, checkpoints, cost, duration_ms }`
   - Método `execute_leaf(node: &HierarchyNode) -> Result<SubAgentResult, String>`

2. **Ejecución acotada**:
   - `LlmClient` con endpoint/modelo del `node.routing.selected`
   - Prompt acotado a `max_tokens` (default: `context_window * 0.5` del modelo)
   - Llamada `chat_with_native_tools` con tool schemas filtrados a `available_tools` del nodo
   - Si `finish_reason == "length"` → **abortar**, no ejecutar tool calls truncados
   - Timeout por request (`timeout_secs`, default 120s)

3. **Bucle de tool calls** (máx `max_tool_calls`, default 10):
   - Ejecuta cada tool call vía `ToolRegistry.call_tool`
   - Registra en telemetría (`ToolCall`, `LlmCall`, `CostUpdate`)
   - Si `verify_each_step` y tool OK → `VerificationEngine.verify(scope)` con `node.verification`
   - Checkpoint en `ChangeEngine` tras cada tool call exitoso + verificación OK

4. **Rollback automático**:
   - Si tool call falla críticamente (`error` no recuperable) → `change_engine.rollback_last_checkpoint()`
   - Si verificación falla → rollback + marca nodo `Failed`
   - Si timeout → rollback + marca nodo `Timeout`

5. **Coste y métricas**:
   - Acumula `ModelCost` (tokens prompt/completion/cache, USD si perfil tiene tarifas, energía si tiene coeficiente)
   - `duration_ms` total
   - `tool_calls: Vec<ToolCallRecord> { tool, arguments, result, duration_ms, success }`
   - `checkpoints: Vec<String>` (IDs de checkpoint)

6. **Integración en `hierarchy.rs`**:
   - `fn execute_tree(&mut self, registry: &ModelRegistry, routing_policy: &RoutingPolicy, max_iterations: u32) -> Result<ExecutionResult, String>`
   - Recorre árbol en orden topológico (hijos antes que padres para agregación futura)
   - Para cada `Leaf`: crea `SubAgentExecutor`, ejecuta, almacena resultado en nodo
   - Para nodos internos: **Fase 2 solo concatena outputs de hijos**; agregación semántica → Fase 3
   - Respeta `max_iterations` global (cuenta tool calls totales)

7. **Tests unitarios** (mín 10):
   - Ejecución exitosa de hoja con tool call
   - Abort por `finish_reason == "length"`
   - Timeout aborta y rollback
   - Tool call falla → rollback
   - Verificación falla → rollback
   - Checkpoint creado tras paso OK
   - Coste acumulado correcto (tokens, USD None sin tarifas)
   - Telemetría registra LlmCall, ToolCall, Checkpoint
   - `max_tool_calls` límite respetado
   - Determinismo: misma configuración → mismo comportamiento (sin LLM real, mock)

## Trazabilidad

- **Arquitectura**: `DOCS/ARQUITECTURA_SLM_JERARQUICA.md` (sección Subagentes por nodo)
- **Plan**: `DOCS/PLAN_2026-12-03_SLM_JERARQUICO.md` (Fase 2)
- **Cambios**: `DOCS/CAMBIOS_2026-12-03_FASE2.md`
- **ADR**: `DOCS/decisions/ADR-0004-descomposicion-subagentes.md`
- **Código**: `lai_rust/src/subagent_executor.rs`, `lai_rust/src/hierarchy.rs`

## Evidencia de cumplimiento

- [ ] Módulo creado y compila
- [ ] Tests pasan (`cargo test subagent_executor::`)
- [ ] Integración en hierarchy.rs compila
- [ ] `cargo fmt --check` OK
- [ ] `cargo clippy --all-targets -- -D warnings` OK
- [ ] `python scripts/check_metarules.py` OK (REQ referenciado fuera de .docs/requirements)