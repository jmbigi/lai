# Registro de Cambios — Fase 2: Descomposición Semántica y Subagentes

**Fecha:** 2026-12-03
**Estado:** En ejecución
**Regla 10:** Este documento registra el estado ANTES y DESPUÉS de la Fase 2.

---

## Motivación

La Fase 1 implementó routing local por especificidad y planificación jerárquica determinista (árbol raíz → fases → pasos). Quedó pendiente:

1. **Descomposición semántica automática** de nodos marcados `Required`/`DepthLimit` — hoy son solo señales, no generan hijos ejecutables.
2. **Ejecución de subagentes LLM por nodo** — cada hoja del árbol debe poder ejecutarse con un modelo local acotado (prompt, budget, validador, checkpoint/rollback).
3. **Integración completa** del ciclo: plan → descomposición → ejecución por subagentes → agregación → verificación.

Este trabajo implementa **REQ-009** (descomposición semántica) y **REQ-010** (ejecución de subagentes), con **ADR-0004** documentando la decisión de arquitectura.

---

## Estado ANTES (Fase 1 completada)

### Arquitectura actual

| Módulo | Responsabilidad | Estado |
|--------|-----------------|--------|
| `routing.rs` | Registro de modelos, selección por TaskClass/capacidad, coste/energía `None` sin datos | ✅ Implementado, tests pasan |
| `hierarchy.rs` | Árbol determinista raíz→fases→pasos, `DecompositionStatus` (Leaf/Required/DepthLimit/RoutingUnavailable), `PLAN_TREE.json`, `CostSummary` | ✅ Implementado, tests pasan |
| `planner.rs` | `create_plan_from_task` usa routing para SPEC y PLAN, guarda `PLAN_TREE.json`, devuelve `(Spec, Plan, Hierarchy)` | ✅ Implementado |
| `commands.rs` | `cmd_plan generate/show/execute` reales, `execute_plan_steps` ejecuta pasos con herramientas | ✅ Implementado |

### Limitaciones conocidas (Fase 1)

- `HierarchyNode::decomposition == Required` **no genera hijos**; es solo marca.
- `cmd_plan execute` ejecuta pasos del plano original (`PlanStep`), **no recorre el árbol jerárquico**.
- No hay `Decomposer` ni `SubAgentExecutor`.
- No hay validador determinista por nodo.
- No hay checkpoint/rollback por subagente.

### Archivos existentes relevantes

```
lai_rust/src/
├── routing.rs           # 900 líneas, 14 tests
├── hierarchy.rs         # 1000 líneas, 11 tests
├── planner.rs           # 739 líneas, modificado en Fase 1
├── commands.rs          # 207 KB, modificado en Fase 1
├── llm.rs               # 839 líneas, LlmClient con tool calling nativo
├── tools.rs             # ToolRegistry (17 herramientas)
├── change_engine.rs     # Checkpoints, diff/patch, rollback
├── verification_engine.rs # Verificación multinivel
├── telemetry.rs         # Eventos LlmCall, ToolCall, Checkpoint, etc.
└── lib.rs               # Registra routing, hierarchy
```

---

## Estado DESPUÉS (Planificado)

### Nuevos módulos

| Archivo | Responsabilidad | REQ | Tests estimados |
|---------|-----------------|-----|-----------------|
| `decomposition.rs` | `Decomposer`: toma nodo `Required`/`DepthLimit`, pide JSON al LLM local con schema, valida determinísticamente, genera hijos `HierarchyNode` | REQ-009 | 12 |
| `subagent_executor.rs` | `SubAgentExecutor`: ejecuta hoja con `LlmClient` acotado (budget tokens, timeout, tool calls, validador, checkpoint/rollback via `ChangeEngine`) | REQ-010 | 10 |

### Módulos modificados

| Archivo | Cambios |
|---------|---------|
| `hierarchy.rs` | `decompose_node(node_id, registry, policy) -> Result<(), String>`, `execute_tree(root_id, registry, policy, max_iterations) -> Result<ExecutionResult, String>`, integración con `Decomposer` y `SubAgentExecutor` |
| `planner.rs` | `create_plan_from_task` opcionalmente llama `hierarchy.decompose_all()` y `hierarchy.execute_tree()` si `auto_decompose: true` |
| `commands.rs` | `cmd_plan execute --decompose` flag; nuevo subcomando `cmd_decompose` opcional |
| `lib.rs` | Registra `decomposition`, `subagent_executor` |

### Nuevos tipos de datos (previstos)

```rust
// decomposition.rs
pub struct DecompositionRequest {
    pub parent_node: HierarchyNode,
    pub available_tools: Vec<String>,
    pub context_budget: u32,
    pub max_children: u32,
}

pub struct DecompositionResult {
    pub children: Vec<HierarchyNode>,
    pub warnings: Vec<String>,
}

pub struct Decomposer {
    pub llm_client: LlmClient,
    pub validator: DeterministicValidator,
}

// subagent_executor.rs
pub struct SubAgentConfig {
    pub max_tokens: u32,
    pub max_tool_calls: u32,
    pub timeout_secs: u64,
    pub verify_each_step: bool,
}

pub struct SubAgentExecutor {
    pub config: SubAgentConfig,
    pub llm_client: LlmClient,
    pub tool_registry: ToolRegistry,
    pub change_engine: ChangeEngine,
    pub verification_engine: VerificationEngine,
}

pub struct SubAgentResult {
    pub success: bool,
    pub output: String,
    pub tool_calls: Vec<ToolCallRecord>,
    pub checkpoints: Vec<String>,
    pub cost: ModelCost,
    pub duration_ms: u64,
}
```

### Algoritmo de descomposición (resumen)

1. **Input**: nodo `Required`/`DepthLimit` con `task_class`, `estimated_tokens`, `risk_level`, herramientas disponibles.
2. **Prompt estructurado** al LLM local (modelo seleccionado por `routing` para `TaskClass::Decomposition`):
   - Schema JSON estricto: `children: [{id, name, description, tool, arguments, depends_on, estimated_tokens, risk_level}]`
   - Instrucciones: descomponer en pasos atómicos ejecutables por SLM, respetar `max_children`, `context_budget`.
3. **Validador determinista**:
   - IDs únicos, dependencias acíclicas, `tool` existe en `ToolRegistry`, `estimated_tokens <= context_budget`, `risk_level` válido.
   - Si falla → reintento con feedback (máx 3) → error explícito.
4. **Output**: `Vec<HierarchyNode>` hijos con `depth = parent.depth + 1`, `routing` asignado por `routing.rs`.

### Algoritmo de ejecución de subagente (resumen)

1. **Input**: nodo hoja (`Leaf`) con `tool`, `arguments`, `routing` (modelo/endpoint), `verification_scope`.
2. **Setup**: `LlmClient` con endpoint/modelo del `routing.selected`; `ToolRegistry` filtrado a herramientas permitidas; `ChangeEngine` nuevo checkpoint.
3. **Bucle** (máx `max_tool_calls`):
   - Llamada `chat_with_native_tools` con prompt acotado (`max_tokens`).
   - Si `finish_reason == "length"` → abortar (no ejecutar tool calls truncados).
   - Ejecutar tool calls via `ToolRegistry`; registrar en telemetría.
   - Si `verify_each_step` y tool OK → `VerificationEngine` con `verification_scope`.
   - Checkpoint tras cada paso OK.
4. **Rollback** automático si falla verificación o tool call crítico.
5. **Output**: `SubAgentResult` con éxito/fallo, coste, duración, checkpoints.

---

## Archivos afectados (planificado)

| Archivo | Tipo | Descripción |
|---------|------|-------------|
| `lai_rust/src/decomposition.rs` | Nuevo | Decomposer + validador determinista |
| `lai_rust/src/subagent_executor.rs` | Nuevo | SubAgentExecutor con budget/checkpoint/rollback |
| `lai_rust/src/hierarchy.rs` | Modificar | `decompose_node`, `execute_tree`, integración |
| `lai_rust/src/planner.rs` | Modificar | `auto_decompose` flag, llamada opcional |
| `lai_rust/src/commands.rs` | Modificar | `execute --decompose`, `cmd_decompose` |
| `lai_rust/src/lib.rs` | Modificar | Registrar módulos nuevos |
| `lai_rust/Cargo.toml` | Sin cambios | Deps existentes cubren necesidad |

---

## Decisiones y límites (no claims)

| Tema | Decisión |
|------|----------|
| **Modelo para descomposición** | Usa `routing` con `TaskClass::Decomposition`, `SchemaBound` — SLM por defecto, fallback a mayor si `requires_reasoning` |
| **Validador** | 100% determinista (sin LLM); rechaza esquemas inválidos, ciclos, tokens excedidos |
| **Reintentos descomposición** | Máx 3 con feedback del validador; luego error explícito (fail-fast) |
| **Subagente por nodo** | Uno por hoja `Leaf`; no hay subagentes para nodos internos (agregación futura) |
| **Budget tokens** | Por defecto `context_window * 0.5` del modelo asignado; configurable |
| **Checkpoint/rollback** | Usa `ChangeEngine` existente; un checkpoint por tool call exitoso |
| **Verificación por paso** | Opcional (`verify_each_step`), usa `VerificationEngine` con scope del nodo |
| **Agregación de resultados** | Fase 2: solo concatena outputs; agregación semántica → Fase 3 |
| **Energía/coste real** | Solo si perfil declara coeficientes; si no → `None` (honestidad Regla 6) |
| **Regla 0/4** | Todo local-only; `--allow-remote` solo si operador lo autoriza explícitamente |
| **Regla 11/12** | No publicar cifras SWE sin medición real con Wilson 95 % y denominador |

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

- REQ-009: `.docs/requirements/REQ-009-descomposicion-semantica.md`
- REQ-010: `.docs/requirements/REQ-010-subagentes-ejecucion.md`
- ADR-0004: `DOCS/decisions/ADR-0004-descomposicion-subagentes.md`
- Fase 1: `DOCS/CAMBIOS_2026-12-03_SLM_JERARQUICO.md`
- Arquitectura: `DOCS/ARQUITECTURA_SLM_JERARQUICA.md`