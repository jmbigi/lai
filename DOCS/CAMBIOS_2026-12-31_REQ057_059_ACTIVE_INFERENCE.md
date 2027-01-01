# Cambio 2026-12-31 — REQ-057 (reducción bayesiana) + REQ-059 (telemetría VFE/EIG)

**Reglas:** 10 (antes/después), 12 (n<30=PRELIMINAR), 17 (fuentes), 18
(pre-registro del criterio), 20 (inferencia activa), 22 (avance verificable).

## Antes

- `active_inference.rs`: existían `vfe_step`, `learn_parameters`,
  `information_gain`, `one_step_efe`, pero **no** había función que compare
  ≥2 `GenerativeMatrices` y descarte hipótesis por evidencia (REQ-057
  pendiente; dependiente de REQ-056 para el llamador LLM).
- `telemetry.rs`: `record_free_energy_step` y `append_free_energy_trace`
  implementados y con tests, pero **sin llamador en el bucle real** de `auto`
  (REQ-059 pendiente).
- `estimate.rs`: Wilson/`pct`/`MIN_N_FOR_CLAIM` existentes; **no** había
  agregador con/sin FEP ni lector de `free_energy_trace.jsonl`.
- `tool_rag.rs`: `ToolSelection` no exponía EFE por herramienta.

## Después

### REQ-057 — `reduce_hypotheses` + `HypothesisReduction`

- Función determinista en `lai_rust/src/active_inference.rs` (feature
  `active-inference`): para cada hipótesis crea un motor, aplica `vfe_step`
  sobre la secuencia de observaciones y acumula la VFE.
- Orden por VFE ascendente con empate por índice (determinista).
- **Criterio de descarte pre-registrado (Regla 18):** se descarta si la VFE
  supera a la mejor en >10 % relativo (o +1.0 absoluto si la mejor está cerca
  de cero). Hipótesis equivalentes **no** se descartan (sin poda arbitraria).
- El resultado declara `n_observations`, `vfe_scores`, `ordered`, `discarded`
  y `survivor`; entradas inválidas (<2 hipótesis o 0 observaciones) devuelven
  `Err`, no un resultado inventado.
- **No está integrada** en el bucle real `auto`/`plan` (falta REQ-056).

### REQ-059 — llamador real + agregador

- `commands.rs::cmd_auto`: si Tool RAG con Active Inference seleccionó
  herramientas, **cada iteración** del bucle llama a
  `record_free_energy_step` + `append_free_energy_trace` con
  `step=iteration`, VFE media de las EFE de las herramientas seleccionadas,
  EIG/EFE por herramienta e `action` = índice de mayor EIG. Sin `log_dir` el
  append devuelve `false` visible (no-op honesto).
- `tool_rag.rs`: `ToolSelection.efe_values` (nuevo campo, `#[serde(default)]`)
  expone el EFE calculado en `select_tools` para alimentar la traza.
- `telemetry.rs`: `current_log_dir()` expone el `log_dir` configurado.
- `estimate.rs`: `FepRunSample`, `FreeEnergyAggregate`, `FepComparison` y
  `aggregate_free_energy_trace`. Tokens/tarea y resueltas/intentadas con
  **IC Wilson 95 %** reutilizando `wilson_interval`/`pct`; **PRELIMINAR si
  n<30** por brazo (`MIN_N_FOR_CLAIM`). La comparación con/sin FEP **no**
  está completa hasta n≥30 por brazo (se documenta en `FepComparison` y en
  el REQ).

## Metodología (antes/después)

| Verificación | Antes | Después |
|---|---|---|
| `cargo test --lib --features active-inference reduction_` | 0 tests (función inexistente) | 4 tests OK |
| `cargo test --lib fep_aggregate` / `fep_comparison` / `aggregate_free_energy_trace` | 0 tests | 3 tests OK |
| `cargo test --lib free_energy_trace` / `tool_rag::` / `estimate::` / `telemetry::` | OK (preexistentes) | OK (14 tests en total en estos módulos) |
| `cargo fmt --check` | diffs preexistentes | EXIT:0 |
| `cargo clippy --lib -- -D warnings` | — | EXIT:0 |
| `python scripts/check_docs_index.py` | FALLÓ (9 docs sin indexar) | OK (4 comprobaciones) |
| `python scripts/check_autonomy_scores.py` | OK | OK |
| `python scripts/progress_review.py --check` | CUMPLE | CUMPLE |
| `python scripts/check_metarules.py` | — | OK (130 comprobaciones) |

## Investigación externa (Regla 17)

- Da Costa et al. (2020) "Active inference on discrete state-spaces",
  J. Math. Psych. 99, DOI 10.1016/j.jmp.2020.102447 — base del POMDP
  discreto y la actualización Dirichlet (cita ya en el módulo).
- Friston et al. (2017) "Active Inference: A Process Theory", Neural
  Computation 29(1), DOI 10.1162/NECO_a_00912 — VFE/EFE.
- Wilson (1927) — intervalo de confianza ya implementado en `estimate.rs`
  (mismo procedimiento que `swebench/test_estimate.py`).
- Regla 12/18 del proyecto: n<30 = PRELIMINAR; criterio de descarte
  pre-registrado antes de medir.

## Alcance y límites honestos

- REQ-057 **no** está en el bucle `auto`/`plan` (depende de REQ-056).
- REQ-059: el llamador está en `auto` con Tool RAG+AI; la comparación
  con/sin FEP **no** tiene todavía n≥30 por brazo → ninguna cifra de mejora
  se declara.
- REQ-056 y REQ-058 siguen documentados como pendientes (no se implementan
  en esta tarea).

## Evidencia de la entrega

| Comando | Resultado | Fecha |
|---|---|---|
| `cargo fmt --check` | EXIT:0 | 2026-12-31 |
| `cargo clippy --lib -- -D warnings` | EXIT:0 | 2026-12-31 |
| `cargo test --lib --features active-inference reduction_` | 5 passed (4 REQ-057) | 2026-12-31 |
| `cargo test --lib fep_aggregate` / `fep_comparison` / `aggregate_free_energy_trace` | 3 passed | 2026-12-31 |
| `cargo test --lib free_energy_trace` | 3 passed | 2026-12-31 |
| `cargo test --lib tool_rag::` | 5 passed | 2026-12-31 |
| `cargo test --lib telemetry::` | 5 passed | 2026-12-31 |
| `cargo test --lib estimate::` | 21 passed | 2026-12-31 |
| `python scripts/check_docs_index.py` | OK (4 comprobaciones) | 2026-12-31 |
| `python scripts/check_autonomy_scores.py` | OK | 2026-12-31 |
| `python scripts/progress_review.py --check` | CUMPLE | 2026-12-31 |
| `python scripts/check_metarules.py` | OK (130 comprobaciones) | 2026-12-31 |

Assisted-by: mimo-v2.6-flash (token-plan-sgp)
