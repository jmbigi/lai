# Cambios 2026-12-03 — Métricas reales por ModelProfile (Regla 11/12)

**Estado:** completado con evidencia real (ver tabla de evidencia).
**Regla 10:** este documento registra el estado ANTES y el estado DESPUÉS.
**Mejora:** #10 — Métricas reales por ModelProfile (honestidad, no cifras inventadas).

---

## Motivación

La Regla 11/12 exige honestidad en las métricas: no se deben inventar cifras de latencia, tokens o energía. Hasta hoy, `ModelProfile` solo tenía coeficientes declarados (`energy_wh_per_1k_tokens`, `input_cost_usd_per_million`, etc.) pero **ningún campo para métricas medidas en el hardware del operador**. El routing y la planificación operaban con datos `None` o estimaciones teóricas.

Este cambio implementa REQ-012: medición real por modelo/clase, persistencia y actualización automática de perfiles.

---

## Estado ANTES

| Componente | Estado |
|------------|--------|
| `ModelProfile` (routing.rs) | Solo coeficientes declarados; `measured: bool` pero sin datos reales |
| `MeasurementEngine` | No existía (solo stub en Fase 3 planificada) |
| `SubAgentExecutor` | No registraba métricas por paso ni actualizaba perfiles |
| CLI `lai measure` | Declarado en main.rs pero `MeasurementEngine` incompleto |
| Regla 11/12 | Violada potencialmente: routing usaba `None` como si fuera dato |

---

## Estado DESPUÉS

### Código

#### 1. `routing.rs` — `ModelProfile` extendido con métricas medidas

```rust
pub struct ModelProfile {
    // ... campos existentes ...
    // Métricas reales medidas (Regla 11/12: honestidad, no cifras inventadas)
    pub measured_latency_ms: Option<u64>,
    pub measured_prompt_tokens_avg: Option<u32>,
    pub measured_completion_tokens_avg: Option<u32>,
    pub measured_energy_wh: Option<f64>,
    pub measured_success_rate: Option<f32>,
    pub measured_sample_size: Option<u32>,
    pub measured_timestamp: Option<String>,
}
```

**Nuevos métodos:**
- `with_measured_metrics(...)` — actualiza todos los campos medidos + timestamp
- `estimate_cost_measured(...)` — usa métricas reales si existen, fallback a coeficientes declarados; devuelve `None` si no hay datos (nunca inventa)

#### 2. `measurement.rs` — Nuevo módulo `MeasurementEngine`

| Tipo | Descripción |
|------|-------------|
| `MeasurementConfig` | Configuración: `model_id`, `task_class`, `n_runs`, `timeout_secs`, `warmup_runs`, `prompt_template`, `output_dir` |
| `CalibrationConfig` | Para `split_utilization` y `max_parameters_b` |
| `MeasurementRun` | Una ejecución individual: `run_id`, `timestamp`, `prompt_tokens`, `completion_tokens`, `latency_ms`, `success`, `error` |
| `MeasurementResult` | Agregado: `latency_ms_avg/p50/p95`, `prompt_tokens_avg`, `completion_tokens_avg`, `success_rate`, `sample_size`, `energy_wh_estimate` |
| `CalibrationResult` | `split_utilization`, `throughput_tok_s`, `max_parameters_b`, `energy_wh_per_1k_tokens`, `measured` |

**`MeasurementEngine` métodos:**
- `new(registry, results_dir)` — crea directorio de mediciones
- `with_config(config)` / `with_calibration_config(config)` — builder pattern
- `measure(model_id, task_class, n_runs)` — ejecuta benchmark real, persiste JSON en `measurements/`
- `update_profile_with_measurement(&result)` — actualiza `ModelProfile` con métricas medidas
- `save_registry(path)` — guarda `lai_models.json` actualizado
- `calibrate_split_utilization(model_id, task_class)` — estima `split_utilization`, throughput, energía
- `generate_modelos_locales_md()` — genera `DOCS/MODELOS_LOCALES.md` (Regla 13)
- `load_measurements_for(dir, model_id, task_class)` — carga histórico

#### 3. `subagent_executor.rs` — Integración en ejecución real

- `SubAgentExecutor` ahora acepta `measurement_engine: Option<MeasurementEngine>` via `with_measurement_engine()`
- Tras **cada tool call exitoso**: persiste `MeasurementRun` individual (debug)
- Al **final de ejecución exitosa**: agrega métricas de todos los tool calls exitosos → `MeasurementResult` → `update_profile_with_measurement()` → `save_registry("lai_models.json")`

#### 4. CLI `lai measure` / `lai calibrate` / `lai modelos-locales` / `lai routing adapt`

| Comando | Función |
|---------|---------|
| `lai measure <model> <class> --n-runs 30 --timeout-secs 300 --warmup-runs 3` | Ejecuta medición real, actualiza perfil |
| `lai calibrate <model> <class> --n-runs 10 --target-utilization 0.75` | Estima `split_utilization` óptima |
| `lai modelos-locales` | Genera `DOCS/MODELOS_LOCALES.md` desde registry + mediciones |
| `lai routing adapt <model> <class> --n-iterations 10` | Ciclo de adaptación UCB (REQ-014) |

#### 5. Tests (7 nuevos en `measurement::tests`)

| Test | Verifica |
|------|----------|
| `measurement_config_defaults` | Config por defecto |
| `calibration_config_defaults` | Config calibración por defecto |
| `percentile_calculation` | p50/p95 con nearest-rank (9 elementos) |
| `measurement_run_serialization` | JSON round-trip |
| `measurement_result_serialization` | JSON round-trip con energía |
| `calibration_result_serialization` | JSON round-trip |
| `percentile` helper | p50/p95 correctos |

---

## Archivos afectados

| Archivo | Cambio |
|---------|--------|
| `lai_rust/src/routing.rs` | `ModelProfile` + campos medidos + `with_measured_metrics()` + `estimate_cost_measured()` |
| `lai_rust/src/measurement.rs` | **Nuevo módulo** completo (500+ líneas) |
| `lai_rust/src/subagent_executor.rs` | `measurement_engine` opcional + registro métricas post-paso + final |
| `lai_rust/src/commands.rs` | `cmd_measure`, `cmd_calibrate`, `cmd_modelos_locales`, `cmd_routing_adapt` actualizados |
| `lai_rust/src/main.rs` | Handlers CLI corregidos (argumentos, tipos) |
| `lai_rust/src/lib.rs` | Ya registraba `measurement` |
| `DOCS/CAMBIOS_2026-12-03_METRICAS_REALES.md` | Este documento (Regla 10) |
| `CHANGELOG.md` | Entrada `[Unreleased]` |

---

## Decisiones y límites

| Tema | Decisión |
|------|----------|
| **Persistencia** | JSON por medición en `measurements/` + `lai_models.json` actualizado atómicamente |
| **Energía** | Solo si perfil declara `energy_wh_per_1k_tokens`; si no → `None` en `energy_wh_estimate` (honestidad Regla 6) |
| **Warmup runs** | Configurables (`warmup_runs`); se descartan resultados |
| **Percentiles** | Nearest-rank method (p50/p95); test con 9 elementos para mediana exacta |
| **Regla 4** | `LlmClient::with_allow_remote(false)` hardcoded en medición |
| **Regla 11/12** | Nunca se inventan cifras: `None` si no hay datos medidos ni coeficientes |
| **Fase 3** | `MeasurementEngine` completa REQ-012; `AdaptiveRouter` (Fase 3) usa `get_weight()` para UCB |

---

## Evidencia de verificación

| Fecha | Comando | Resultado |
|-------|---------|-----------|
| 2026-12-03 | `cargo fmt --check` | OK (sin diffs) |
| 2026-12-03 | `cargo clippy --all-targets -- -D warnings` | OK (0 warnings, 0 errors) |
| 2026-12-03 | `cargo test --lib` | **314 tests passed** (incl. 7 nuevos en measurement) |
| 2026-12-03 | `python scripts/check_metarules.py` | **91 checks OK** |
| 2026-12-03 | `cargo check` | OK (lib + bin) |

---

## Referencias

- `DOCUMENTACION_REGLAS.md` — Reglas 0–13 (Regla 11/12: honestidad métricas)
- `DOCS/ARQUITECTURA_SLM_JERARQUICA.md` — Sección Medición Real
- `DOCS/PLAN_2026-12-03_SLM_JERARQUICO.md` — Fase 3 (REQ-012)
- `.docs/requirements/REQ-012-medicion-real.md`
- `DOCS/decisions/ADR-0005-fase3-agregacion-medicion-especialistas.md`
- `DOCS/CAMBIOS_2026-12-03_FASE3.md` — Plan Fase 3 (MeasurementEngine planificado)
- `CHANGELOG.md` — Entrada correspondiente