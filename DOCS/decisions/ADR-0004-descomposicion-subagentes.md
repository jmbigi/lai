# ADR-0004: Descomposición semántica y subagentes por nodo

**Estado:** Aceptado
**Fecha:** 2026-12-03
**Relacionado:** REQ-009, REQ-010, ADR-0003 (routing jerárquico)

---

## Contexto

La Fase 1 implementó:
- **Routing local** (`routing.rs`): selección de modelo por `TaskClass` y capacidad, filtro local-only, coste/energía honesto.
- **Jerarquía determinista** (`hierarchy.rs`): árbol raíz → fases topológicas → pasos, nodos `Required`/`DepthLimit`/`RoutingUnavailable` como señales, `PLAN_TREE.json`.

Quedó pendiente la **ejecución real** del árbol: los nodos `Required` no generan hijos, y `cmd_plan execute` recorre el `Plan` plano, no el árbol jerárquico.

Necesitamos:
1. **Descomposición semántica**: convertir nodos `Required`/`DepthLimit` en subárboles ejecutables.
2. **Subagentes por hoja**: ejecutar cada `Leaf` con LLM local acotado, tool calls, verificación, checkpoint/rollback.

---

## Opciones consideradas

### Opción A: Descomposición y ejecución en un solo paso (monolítico)
- Un único `execute_tree` que pide al LLM la descomposición y ejecuta inmediatamente.
- **Ventaja**: Simple, menos archivos.
- **Desventaja**: Mezcla planificación y ejecución; difícil testear, validar, reintentar; no permite inspección humana del árbol descompuesto.

### Opción B: Descomposición explícita (fase separada), ejecución posterior
- `decompose_node`/`decompose_all` generan hijos y guardan `PLAN_TREE.json` actualizado.
- `execute_tree` recorre el árbol ya descompuesto.
- **Ventaja**: Separación de responsabilidades; inspección humana; testabilidad; reintentos de descomposición independientes; checkpoint entre fases.
- **Desventaja**: Más código, dos pasos CLI.

### Opción C: Subagentes como procesos aislados (sandbox por nodo)
- Cada subagente corre en bubblewrap independiente.
- **Ventaja**: Aislamiento fuerte.
- **Desventaja**: Overhead alto; complejidad de IPC; `ChangeEngine` ya provee checkpoint/rollback a nivel archivo; sandbox opcional por tool call (ya implementado en `tools.rs`).

### Opción D: Subagente en proceso único con `ChangeEngine` por nodo
- `SubAgentExecutor` usa `ChangeEngine` local (workspace compartido, checkpoints por tool call).
- Sandbox opcional a nivel tool call (`"sandbox": true` en `run_command`/`run_python`).
- **Ventaja**: Reutiliza infraestructura existente; bajo overhead; rollback granular.
- **Desventaja**: Menor aislamiento que proceso separado (mitigado por sandbox por tool).

---

## Decisión

**Opción B + D**: Descomposición explícita en módulo `decomposition.rs` + ejecución por subagentes en `subagent_executor.rs` usando `ChangeEngine` y sandbox opcional por tool call.

### Detalles de implementación

| Componente | Responsabilidad |
|------------|-----------------|
| `Decomposer` | Genera hijos JSON vía LLM local (routing `Decomposition/SchemaBound`); validador determinista; reintentos con feedback. |
| `DeterministicValidator` | Reglas puras Rust: IDs únicos, DAG, tools existen, tokens ≤ budget, risk_level válido. Sin LLM. |
| `SubAgentExecutor` | Ejecuta `Leaf` con `LlmClient` acotado (tokens, tool calls, timeout); bucle tool calls + verificación opcional + checkpoint; rollback en fallo. |
| `hierarchy.rs` | `decompose_node`, `decompose_all`, `execute_tree`; integra ambos; guarda `PLAN_TREE.json` actualizado. |
| `planner.rs` | Flag `auto_decompose: bool` en `create_plan_from_task`; si true, llama `decompose_all` y `execute_tree`. |
| `commands.rs` | `plan execute --decompose` flag; opcional `lai decompose <plan_id>`. |

### Restricciones de diseño (hard limits)

1. **Regla 0/4**: Todo local-only. `Decomposer` y `SubAgentExecutor` usan `routing.rs` → `LlmClient` con `check_endpoint()`; `--allow-remote` solo si operador lo pasa explícitamente.
2. **Validador 100% determinista**: Sin LLM en validación. Rechaza inválidos; reintenta con feedback textual del validador (máx 3).
3. **Fail-fast**: `finish_reason == "length"` → aborta tool calls (pueden estar truncados). Timeout → rollback. Tool call crítico falla → rollback.
4. **Coste/energía honesto**: `ModelCost` acumula tokens; USD solo si perfil tiene `input_cost_usd_per_million` y `output_cost_usd_per_million`; energía solo si `energy_wh_per_1k_tokens`. Sin datos → `None`.
5. **No agregación semántica en Fase 2**: `execute_tree` concatena outputs de hijos en padre; agregación con LLM → Fase 3.
6. **Determinismo testeable**: `Decomposer` acepta `seed` para temperatura 0; `SubAgentExecutor` testeable con mock `LlmClient`.

---

## Consecuencias

### Positivas
- Separación clara: planificación (descomposición) vs ejecución (subagentes).
- Inspección humana: `lai plan show <id>` muestra árbol descompuesto antes de ejecutar.
- Testabilidad: validador y ejecutor testeables sin LLM real.
- Reutiliza `ChangeEngine`, `VerificationEngine`, `ToolRegistry`, `telemetry`, `routing`.
- Checkpoint/rollback granular por tool call.
- Sandbox opcional por tool call (ya en `tools.rs`).

### Negativas / Costes
- Dos módulos nuevos (~1500 líneas totales con tests).
- Dos pasos CLI para flujo completo (`plan generate --decompose` o `plan generate` + `plan execute --decompose`).
- Overhead de serialización `PLAN_TREE.json` entre fases (mitigado: archivo local, < 1 MB).
- Agregación semántica postergada a Fase 3.

### Riesgos
- LLM local puede generar descomposición inválida repetidamente → validador rechaza → 3 reintentos → error. Mitigación: prompt con few-shots, schema estricto, temperatura 0.
- Subagente excede `max_tokens` → `finish_reason == "length"` → aborta. Mitigación: `max_tokens` conservador (`context_window * 0.5`), budget por nodo.
- Acoplamiento `hierarchy.rs` ↔ `decomposition.rs` ↔ `subagent_executor.rs` → interfaces claras, tests de integración.

---

## Referencias

- `DOCS/ARQUITECTURA_SLM_JERARQUICA.md` (secciones Descomposición semántica, Subagentes por nodo)
- `DOCS/PLAN_2026-12-03_SLM_JERARQUICO.md` (Fase 2)
- `DOCS/CAMBIOS_2026-12-03_FASE2.md`
- REQ-009, REQ-010
- ADR-0003 (routing jerárquico previo)