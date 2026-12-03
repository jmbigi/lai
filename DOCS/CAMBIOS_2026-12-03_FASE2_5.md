# Registro de Cambios — Fase 2.5: SubAgentExecutor Real

**Fecha:** 2026-12-03
**Estado:** En ejecución
**Regla 10:** Este documento registra el estado ANTES y DESPUÉS de la Fase 2.5.

---

## Motivación

La Fase 2 implementó:
- `Decomposer`: descomposición semántica con LLM local + validador determinista ✅
- `SubAgentExecutor` **stub**: solo estructura, sin ejecución real ⚠️

La Fase 2.5 implementa la **ejecución real de subagentes** por nodo hoja:
- `LlmClient` con modelo/endpoint del routing asignado
- `ToolRegistry` filtrado a herramientas permitidas
- `ChangeEngine` para checkpoints/rollback por tool call
- `VerificationEngine` para verificación opcional por paso
- Telemetría completa (`LlmCall`, `ToolCall`, `Checkpoint`, `CostUpdate`)

Esto completa REQ-010 y habilita `plan execute --decompose` funcional.

---

## Estado ANTES (Fase 2 completada)

### Arquitectura actual

| Módulo | Responsabilidad | Estado |
|--------|-----------------|--------|
| `decomposition.rs` | `Decomposer` + `DeterministicValidator` (12 tests) | ✅ Completo |
| `hierarchy.rs` | Árbol + `decompose_node`/`decompose_all`/`execute_tree` | ✅ Completo |
| `subagent_executor.rs` | **Stub** - `execute_leaf` devuelve éxito simulado | ⚠️ Stub |
| `planner.rs` | `auto_decompose` flag | ✅ Completo |
| `commands.rs` | `plan execute --decompose` llama `hierarchy.execute_tree` | ✅ Completo |

### Limitaciones del stub

```rust
// subagent_executor.rs (actual - stub)
pub async fn execute_leaf(&mut self, _node: &HierarchyNode) -> Result<SubAgentResult, String> {
    Ok(SubAgentResult { success: true, output: "Stub execution completed".to_string(), ... })
}
```

- No usa `LlmClient` real
- No ejecuta tool calls
- No hace checkpoints/rollback
- No verifica pasos
- No acumula coste real

---

## Estado DESPUÉS (Planificado)

### `subagent_executor.rs` — Implementación real

| Componente | Detalle |
|------------|---------|
| `SubAgentExecutor::new(config, llm_client, tool_registry, change_engine, verification_engine)` | Constructor con todas las dependencias |
| `execute_leaf(node)` | Bucle real: prompt → LLM → tool calls → verificación → checkpoint |
| `LlmClient` | Configurado con `node.routing.selected.endpoint/model` |
| Tool calls | `chat_with_native_tools` + `ToolRegistry.call_tool` |
| Verificación | `VerificationEngine.verify(scope)` opcional por paso |
| Checkpoints | `ChangeEngine.create_checkpoint` / `rollback_to_checkpoint` |
| Coste | `ModelCost` acumulado (tokens, USD si perfil tiene tarifas) |
| Telemetría | `record_llm_call`, `record_tool_call`, `record_verification`, `record_checkpoint` |
| Timeout | Por request (`config.timeout_secs`) |
| `finish_reason == "length"` | Aborta tool calls (truncados) |
| Rollback | En fallo tool call / verificación / timeout |

### Algoritmo `execute_leaf` (resumen)

```
1. Validar nodo es Leaf y tiene routing
2. Configurar LlmClient con endpoint/modelo del routing
3. Checkpoint inicial
4. Construir prompt del agente (tarea, herramienta asignada, riesgo)
5. Bucle (máx max_tool_calls):
   a. Llamar LlmClient.chat_with_native_tools(prompt, tools_filtrados) con timeout
   b. Si finish_reason == "length" → rollback + error
   c. Acumular coste (ModelCost)
   d. Para cada tool_call en respuesta:
      i. Ejecutar via ToolRegistry.call_tool
      ii. Registrar telemetría ToolCall
      iii. Si falla críticamente → rollback + error
      iv. Si verify_each_step → VerificationEngine.verify(scope)
          - Si falla → rollback + error
      v. Checkpoint tras paso OK
   e. Si sin tool_calls → respuesta final, break
6. Calcular USD/energía si perfil tiene coeficientes
7. Devolver SubAgentResult (success, output, tool_calls, checkpoints, cost, duration)
```

### Archivos afectados

| Archivo | Tipo | Descripción |
|---------|------|-------------|
| `lai_rust/src/subagent_executor.rs` | Reescribir | Implementación real completa |
| `lai_rust/src/hierarchy.rs` | Modificar | `execute_tree` usa `SubAgentExecutor` real |
| `lai_rust/src/commands.rs` | Sin cambios | Ya llama `hierarchy.execute_tree` |
| `lai_rust/src/change_engine.rs` | Verificar | `rollback_to_checkpoint` existe |
| `lai_rust/src/verification_engine.rs` | Verificar | `verify` API compatible |

---

## Decisiones y límites

| Tema | Decisión |
|------|----------|
| **Modelo por nodo** | Usa `node.routing.selected` (asignado en `hierarchy.rs` vía `routing.rs`) |
| **Tools disponibles** | Filtradas: herramienta principal del nodo + lectura básica (`read_file`, `grep`, `list_dir`, `file_exists`) |
| **Prompt del agente** | Incluye tarea, descripción, herramienta asignada, riesgo; instrucciones concisas |
| **Verificación** | Opcional (`config.verify_each_step`), usa `node.verification` scope |
| **Rollback granularidad** | Por tool call (un checkpoint tras cada paso exitoso) |
| **Coste USD/energía** | Solo si perfil declara `input_cost_usd_per_million`, `output_cost_usd_per_million`, `energy_wh_per_1k_tokens`; si no → `None` |
| **Regla 0/4** | Local-only por defecto; `allow_remote` solo si `routing_policy.allow_remote` |
| **Determinismo testeable** | Tests con mock `LlmClient` (no requieren modelo real) |
| **Regla 11/12** | No publicar cifras SWE sin medición real con Wilson 95% |

---

## Evidencia de verificación (pendiente - actualizar al finalizar)

| Check | Comando | Resultado |
|-------|---------|-----------|
| Formato | `cargo fmt --check` | Pendiente |
| Lint | `cargo clippy --all-targets -- -D warnings` | Pendiente |
| Tests | `cargo test` | Pendiente |
| Metarreglas | `python scripts/check_metarules.py` | Pendiente |
| Integración manual | `cargo run -- plan generate "task" --decompose` | Pendiente |

---

## Referencias

- REQ-010: `.docs/requirements/REQ-010-subagentes-ejecucion.md` (ya existe)
- ADR-0004: `DOCS/decisions/ADR-0004-descomposicion-subagentes.md` (ya existe)
- Fase 2: `DOCS/CAMBIOS_2026-12-03_FASE2.md`
- Arquitectura: `DOCS/ARQUITECTURA_SLM_JERARQUICA.md`