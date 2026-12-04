---
id: REQ-012
titulo: Medición real de tiempo, tokens y energía por modelo y clase
estado: Aprobado
prioridad: P1
version: 1.0
fecha_creacion: 2026-12-03
---

## Descripción

Implementar medición real de tiempo, tokens y energía por modelo y clase de tarea en el hardware real del operador. Separar medición de estimación; no presentar fórmulas como mediciones.

## Criterios de aceptación

1. **Módulo `measurement.rs` extendido**:
   - `MeasurementEngine` con medición real (no estimación)
   - `measure_model_task(model, task_class, prompt) -> MeasurementResult`
   - Medición real de: tiempo (ms), tokens (prompt/completion), energía (Wh si disponible)
   - Cache de mediciones por (model, task_class) con TTL

2. **Calibración de parámetros**:
   - `calibrate_split_utilization(model) -> f64` basado en throughput real
   - `calibrate_max_parameters_b(model) -> u64` basado en VRAM/RAM real
   - Benchmark automatizado con prompts representativos por task_class

3. **Registro de corridas (Regla 13)**:
   - `swebench/data/registry.jsonl` append-only con schema fijo
   - `DOCS/MODELOS_LOCALES.md` generado desde registry
   - Campos: run_id, timestamp, model, task_class, prompt_tokens, completion_tokens, time_ms, energy_wh, success, error

4. **CLI**: `lai measure <model> --class <task_class> --runs <n> --output <path>`

5. **Tests unitarios** (mín 10):
   - Medición real vs estimación (no confundir)
   - Calibración split_utilization converge
   - Calibración max_parameters_b respeta límite hardware
   - Registry append-only inmutable
   - DOCS/MODELOS_LOCALES.md generado correctamente
   - Cache TTL funciona
   - Energía None si no disponible (no 0)
   - Métricas separadas por task_class
   - Cache TTL expiración
   - Serialización MeasurementResult

## Trazabilidad

- **Arquitectura**: `DOCS/ARQUITECTURA_SLM_JERARQUICA.md` (sección Medición)
- **Plan**: `DOCS/PLAN_2026-12-03_SLM_JERARQUICO.md` (Fase 3)
- **ADR**: `DOCS/decisions/ADR-0008-measurement-calibration.md` (a crear)
- **Código**: `lai_rust/src/measurement.rs`, `lai_rust/src/commands.rs`, `lai_rust/src/routing.rs`

## Evidencia de cumplimiento

- [x] Módulo measurement.rs extendido y compila
- [x] Tests pasan (`cargo test measurement::`)
- [x] CLI `lai measure` funcional
- [x] Registry append-only funciona
- [x] DOCS/MODELOS_LOCALES.md generado
- [x] `cargo fmt --check` OK
- [x] `cargo clippy --all-targets -- -D warnings` OK
- [x] `python scripts/check_metarules.py` OK