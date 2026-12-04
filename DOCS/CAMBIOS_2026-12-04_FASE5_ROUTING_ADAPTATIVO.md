# Documento de cambio: Fase 5 — Routing adaptativo (REQ-014)

**Fecha:** 2026-12-04
**Autor:** agente lai
**Regla 10:** Cada cambio debe tener registro Antes/Después con evidencia.
**Assisted-by:** Nemotron 3 Ultra (NVIDIA)

---

## Resumen

Implementación real y completa de la Fase 5 (Routing adaptativo REQ-014). El commit anterior `af2271f` marcaba la fase como completada pero el código no era funcional. Esta entrega corrige todo: `AdaptiveRouter` aprende de evidencia real, `AdaptationEngine` ingiere mediciones/verificaciones, el CLI funciona con historial real, y el subagent executor integra los pesos aprendidos.

---

## Antes (commit af2271f - estado roto)

| Componente | Problema |
|------------|----------|
| `AdaptiveRouter::learn()` | Calculaba pesos pero `get_weight()` devolvía siempre `NEUTRAL_WEIGHT (0.5)` ignorando `model_weights` |
| `cmd_routing_adapt` | Fabricaba `success=true`/latencia ficticia en vez de ingerir `MeasurementResult` reales |
| `AdaptationEngine` | No existía (módulo `adaptation.rs` ausente) |
| `MeasurementRecord::from_result` | No existía; no había forma de convertir `MeasurementResult` en evidencia |
| Tests `adaptive_routing` | 11 tests pero validaban mocks, no integración real; `ucb_score_gives_exploration_bonus_to_unseen_model` fallaba |
| `DOCS/PLAN_2026-12-03_SLM_JERARQUICO.md` | Fase 5 marcada como "pendiente" |
| `.docs/requirements/REQ-014-adaptive-routing.md` | Checkboxes sin marcar |
| Artefactos versionados | `commit_msg*.txt`, `check_output.txt`, `test_output.txt`, `metarules_output.txt` en la raíz |
| `specialist.rs::validate_specialist_real` | Devolvía métricas fabricadas (passed=true, accuracy=0.9, latency=150, memory=1024) |
| Clippy | ~68 errores (unused imports, dead code, clone_on_copy, needless_borrow, cfg(otel) inválido, etc.) |

---

## Después (esta entrega)

### Código nuevo / reescrito

| Archivo | Cambio |
|---------|--------|
| `lai_rust/src/adaptive_routing.rs` | Reescrito completo: `KeyStats` agrega outcomes + evidence; `learn()` ajusta pesos con prior neutro + UCB; `score()` = weight + exploración; `record_evidence`/`record_outcome`/`record_escalation` persistidos; `load_history`/`save_history` compatibles con historiales antiguos; `AdaptiveModelRegistry::route` selecciona por score con fallback explícito y escalado registrado. 11 tests unitarios. |
| `lai_rust/src/adaptation.rs` | **Nuevo módulo**: `MeasurementRecord` (desde `MeasurementResult` con corridas individuales, valida trials>0, successes≤trials, id determinista); `VerificationRecord` (desde `VerificationReport` ejecutado); `AdaptationEngine` ingiere ambos, idempotente (re-ingerir no duplica), `ingest_measurements_from_dir` lee `measurements/*.json`. 7 tests unitarios. |
| `lai_rust/src/measurement.rs` | `load_all_measurements` ya existía; `MeasurementRecord::from_result` exige `runs` no vacío (no inventa a partir de `success_rate`). |
| `lai_rust/src/subagent_executor.rs` | `execute_tree` carga `routing_history.json` si existe → `AdaptiveModelRegistry`; cada hoja se routea con pesos aprendidos; `record_outcome` + `save_history` tras cada hoja para aprendizaje online. Sin historial = routing estático idéntico. |
| `lai_rust/src/commands.rs` | `cmd_routing_adapt` reescrito: usa `AdaptationEngine`, ingiere mediciones reales, `learn()`, persiste pesos/adaptaciones/escalados; salida informativa real. `cmd_measure` actualiza perfil + guarda registry. `cmd_calibrate` usa `results_path` y `n_runs`. `parse_task_class` eliminado (duplicado de `main.rs`). |
| `lai_rust/src/main.rs` | `RoutingCommands::Adapt` cambia a `--history`/`--measurements_dir`. |
| `lai_rust/src/specialist.rs` | `validate_specialist_real` ya NO fabrica métricas: devuelve `Err` explicando que falta benchmark real. `generate_calibration_data` ignora `data_path` no usado. Imports y variables muertas limpiadas. |
| `lai_rust/src/aggregation.rs` | Imports no usados removidos; `estimate_tokens`/`MockLlmClient`/`sample_parent` eliminados; `validate` se vuelve `fn` (privada); casts `as u64` innecesarios removidos; `attempt` no mutado → `_`. |
| `lai_rust/src/decomposition.rs` | `estimate_tokens`/`sample_parent` eliminados; imports `HierarchyNode`/`VerificationScope`/`RiskLevel`/`TaskClass`/`DecompositionStatus` no usados removidos. |
| `lai_rust/src/hierarchy.rs` | `build_route_request_static`/`build_route_request` (duplicados en tests) eliminados; `clone_on_copy` en `TaskClass`/`RiskLevel` removidos; usa `node.task_class` / `node.risk_level` directamente (Copy). |
| `lai_rust/src/change_engine.rs` | `walkdir::WalkDir` no usado removido; `PathBuf::from("")` → `path.as_os_str().is_empty()`. |
| `lai_rust/Cargo.toml` | Feature `otel = []` declarada (antes comentada → clippy error `unexpected cfg condition value: otel`). |
| `.gitignore` | Añadidos artefactos temporales: `commit_msg*.txt`, `check_output.txt`, `test_output.txt`, `metarules_output.txt`. |

### Documentación actualizada

| Archivo | Cambio |
|---------|--------|
| `DOCS/PLAN_2026-12-03_SLM_JERARQUICO.md` | Fase 5 → ✅ completada con entregables y criterios marcados. |
| `.docs/requirements/REQ-014-adaptive-routing.md` | 9/9 checkboxes marcados. |
| `.docs/lessons/2026.yaml` | L-2026-011 → `estado: implementada`; añadida L-2026-012 (lección de higiene/fake Phase 5). |

### Verificación completa

```bash
# Ejecutado y verificado:
cd lai_rust
cargo fmt --check              # OK
cargo clippy --all-targets -- -D warnings   # OK (0 errores)
cargo test                     # OK (332 tests pasan)
cd ..
python3 scripts/check_metarules.py         # OK (91 checks)
```

---

## Evidencia de cumplimiento REQ-014

| Criterio | Evidencia |
|----------|-----------|
| `AdaptiveRouter` ajusta pesos por (modelo, task_class) | `adaptive_routing.rs:520-560` `learn()` + tests `learn_increases_weight_with_successes`, `learn_decreases_weight_with_failures` |
| Escalados/fallos registrados con timestamp/contexto | `AdaptationRecord` / `EscalationRecord` en `adaptive_routing.rs:150-180` + test `escalation_registered_when_all_below_threshold` |
| Fallback explícito a modelo mayor si pesos < umbral | `AdaptiveModelRegistry::route` lines 780-820; `escalation_threshold` en config; test `escalation_registered_when_all_below_threshold` |
| Trazabilidad completa: decisión → medición/verificación | `RoutingDecisionRecord.evidence_ids`, `AdaptationRecord.source_ids`, `EvidenceSample.source` (Measurement/Verification/Manual) |
| Tests unitarios ≥10 | `adaptive_routing::tests` (11) + `adaptation::tests` (7) = 18 |

---

## Archivos modificados (git diff --name-only)

```
lai_rust/src/adaptive_routing.rs
lai_rust/src/adaptation.rs
lai_rust/src/aggregation.rs
lai_rust/src/change_engine.rs
lai_rust/src/commands.rs
lai_rust/src/decomposition.rs
lai_rust/src/hierarchy.rs
lai_rust/src/lib.rs
lai_rust/src/main.rs
lai_rust/src/measurement.rs
lai_rust/src/specialist.rs
lai_rust/src/subagent_executor.rs
lai_rust/Cargo.toml
DOCS/PLAN_2026-12-03_SLM_JERARQUICO.md
.docs/requirements/REQ-014-adaptive-routing.md
.docs/lessons/2026.yaml
.gitignore
DOCS/CAMBIOS_2026-12-04_FASE5_ROUTING_ADAPTATIVO.md
CHANGELOG.md
```

---

## Riesgos conocidos / fuera de alcance

| Item | Estado |
|------|--------|
| `specialist.rs::validate_specialist_real` | Devuelve `Err` explícito (no fabrica métricas). Flaggeado en L-2026-012; fix real requiere benchmark ejecutado. |
| `cmd_specialist` (Train/Quantize/Validate) | Esquema CLI + stubs de salida; implementación real LoRA/QLoRA requiere feature `ml` (candle-rs) y GPU/CPU tiempo. |
| Medición de energía real (RAPL) | `energy_wh_estimate` usa coeficiente del perfil si existe; `measured: false` si no hay coeficiente. Honesto. |
| `AdaptiveRouter::score()` O(n²) sobre historial | Ventana `window_size=1000` por defecto; aceptable. Optimizable si ventana crece. |
| `RoutingPolicy` no incluye pesos dinámicos directamente | Pesos viven en `AdaptiveRouter.model_weights`; `RoutingPolicy` solo tiene `allow_remote` y budgets. Arquitectura deliberada: routing estático en `routing.rs`, adaptativo en `adaptive_routing.rs`. |

---

## Decisiones de diseño destacadas

1. **Evidencia real obligatoria**: `MeasurementRecord::from_result` falla si `runs.is_empty()`. No se inventan trials a partir de `success_rate`.
2. **Idempotencia**: `AdaptationEngine.ingest_measurements_from_dir` usa id determinista (`measurement:{model}:{task}:{timestamp}`) → re-ejecutar `lai routing adapt` no duplica evidencia.
3. **Cold start conservador**: Sin historial → pesos neutrales (0.5) → routing estático por capacidad (igual que antes). UCB `c=0.1` pequeño evita exploración agresiva.
4. **Escalado explícito y registrado**: Si todos los pesos del conjunto capaz `< escalation_threshold (0.1)` → selecciona mayor perfil, registra `EscalationRecord` con razón, añade warning a decisión.
5. **Sin dependencias cloud**: Todo local; `--allow-remote` solo en CLI si operador lo pasa (Regla 4).
6. **Separación de responsabilidades**: `routing.rs` = estático (capacidad/declarado); `adaptive_routing.rs` = dinámico (aprendido). Se comparten `ModelProfile`, `RouteRequest`, `RoutingDecision`, `build_decision`.