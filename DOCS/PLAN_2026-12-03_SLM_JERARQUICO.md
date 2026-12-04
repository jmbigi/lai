# Plan de incorporación SLM jerárquica (2026-12-03)

**Objetivo:** incorporar a lai la selección de modelos por capacidad, la
sostenibilidad como restricción y la planificación jerárquica determinista, con
evidencia verificable y sin dependencias cloud (Regla 0).

**Documento de arquitectura:** [`ARQUITECTURA_SLM_JERARQUICA.md`](ARQUITECTURA_SLM_JERARQUICA.md).
**Registro de cambios:** [`CAMBIOS_2026-12-03_SLM_JERARQUICO.md`](CAMBIOS_2026-12-03_SLM_JERARQUICO.md).
**Requisitos:** `REQ-007`, `REQ-008`.

## Fase 0 — Evidencia y límites

**Estado:** completada.

- Verificar referencias externas y separar cifras confirmadas de no
  confirmadas.
- Documentar que las cifras externas no son resultados de lai.
- Declarar que hoy solo Qwen3-8B tiene una medición SWE registrada.
- No usar las cifras no verificadas del documento de origen.

**Criterio de aceptación:** `ARQUITECTURA_SLM_JERARQUICA.md` cita las fuentes y
marca explícitamente lo no verificado.

## Fase 1 — Routing y jerarquía determinista

**Estado:** implementada en esta entrega.

### Entregables

- `lai_rust/src/routing.rs` con registro, política, decisión, coste y
  escalado.
- `lai_rust/src/hierarchy.rs` con árbol raíz → fases → pasos, estados de
  descomposición y resumen de coste.
- `lai_rust/src/planner.rs` usa routing para SPEC y PLAN, y guarda
  `PLAN_TREE.json`.
- `lai_rust/src/commands.rs` implementa `plan generate`, `plan show` y
  `plan execute`.
- Tests unitarios de routing y jerarquía.
- Documentación, REQ, ADR y lección.

### Criterios de aceptación

- [x] El routing filtra endpoints no locales salvo autorización explícita.
- [x] El routing selecciona el menor perfil capaz para tareas acotadas y el
      mayor para tareas abiertas/riesgo alto.
- [x] El routing devuelve error explícito si no hay candidatos.
- [x] El coste USD/energía es `None` si faltan datos; nunca `0.0` inventado.
- [x] El árbol es determinista y no crea hijos semánticos.
- [x] Los nodos que exceden capacidad se marcan `Required` o `DepthLimit`.
- [x] `plan generate` escribe `SPEC.md`, `PLAN.json` y `PLAN_TREE.json`.
- [x] `plan show` valida el id y muestra el árbol.
- [x] `plan execute` actualiza el estado del plan y guarda `PLAN.json`.
- [x] `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings`,
      `cargo test` y `python scripts/check_metarules.py` pasan (evidencia en
      `CAMBIOS_2026-12-03_SLM_JERARQUICO.md`).

### Riesgos y mitigaciones

| Riesgo | Mitigación |
|---|---|
| El registro declara modelos no medidos | `measured: false` + warning; `require_measured` opcional |
| El routing elige un modelo demasiado pequeño | Fallback explícito; `Required` si excede capacidad; tests |
| El coste se presenta como completo sin serlo | `None` si falta cualquier dato; contadores de nodos sin estimación |
| El árbol se vuelve no determinista | `BTreeMap`/`BTreeSet` y orden por id; test de determinismo |
| La jerarquía se confunde con ejecución | Documentar que `Required` no crea hijos; Fase 2 separada |
| Un endpoint remoto se cuela | Filtro local-only por defecto; `allow_remote` explícito |

## Fase 2 — Descomposición semántica y subagentes por nodo

**Estado:** implementada (2026-12-03).

### Entregables

- Expansión de nodos `Required` en hijos semánticos propuestos por un modelo
  local, con esquema JSON y validación determinista.
- Límite de profundidad, número de hijos y número total de nodos.
- Ejecución de pasos sin herramienta mediante un subagente LLM con:
  - prompt acotado,
  - `RouteRequest` propio,
  - verificador determinista,
  - presupuesto de tokens/tiempo,
  - registro de intentos y escalado.
- Agregación de resultados hijos en el nodo padre.

### Criterios de aceptación

- [x] Un nodo `Required` se expande solo si el modelo produce un JSON válido y
      el validador lo acepta.
- [x] Los hijos no pueden introducir dependencias inexistentes ni ciclos.
- [x] La profundidad y el número de nodos respetan la política.
- [x] Cada hijo tiene modelo, verificación y presupuesto.
- [x] Un fallo de hijo no se oculta: se propaga al padre con diagnóstico.
- [x] Se mide el coste agregado del árbol, incluidos reintentos.

### Riesgos

- **Explosión combinatoria:** límites duros y presupuesto por árbol.
- **Hijos irrelevantes:** validación contra el SPEC y el objetivo del padre.
- **Bucles de delegación:** detección de repetición y profundidad máxima.
- **Coste oculto:** contabilizar inferencia, validación, reintentos y
  agregación.

## Fase 3 — Medición y calibración

**Estado:** implementada (2026-12-03).

- Medir tiempo, tokens y energía por modelo y por clase de tarea en el hardware
  real del operador.
- Separar medición de estimación; no presentar fórmulas como mediciones.
- Calibrar `default_max_parameters_b` y `split_utilization` con datos.
- Registrar las corridas en `DOCS/MODELOS_LOCALES.md` y, si son SWE, en
  `swebench/data/registry.jsonl` (Regla 13).

### Entregables implementados

- `lai_rust/src/measurement.rs`: `MeasurementEngine`, `MeasurementConfig`, `CalibrationConfig`, `MeasurementResult`, `CalibrationResult`, `MeasurementRecord`, registry append-only (Regla 13).
- `lai_rust/src/commands.rs`: `cmd_measure`, `cmd_calibrate`, `cmd_modelos_locales`.
- `lai_rust/src/main.rs`: CLI commands `Measure`, `Calibrate`, `ModelosLocales` con parsing de TaskClass desde string.
- Tests: 19 tests en `measurement::tests` (config, calibración, serialización, registry).
- CLI: `lai measure <model> --class <class> --n <n>`, `lai calibrate <model> --class <class> --n <n>`, `lai modelos-locales`.

### Criterios de aceptación

- [x] Medición real de tiempo/tokens/energía por modelo/clase.
- [x] Calibración de `split_utilization` con datos reales de throughput.
- [x] Registro append-only en `swebench/data/registry.jsonl` (Regla 13).
- [x] Generación `DOCS/MODELOS_LOCALES.md` desde registry.
- [x] Tests unitarios (mín 10) en `measurement::tests`.
- [x] `cargo fmt --check`, `cargo clippy`, `cargo test`, `python scripts/check_metarules.py` pasan.

## Fase 4 — Especialistas locales (LoRA/QLoRA, cuantización, validadores)

**Estado:** implementada (2026-12-03).

- Registrar uso de LLM por tarea (sin datos personales).
- Agrupar tareas y evaluar LoRA/QLoRA.
- Cuantizar (AWQ/GPTQ) y validar por clase.
- Añadir validadores deterministas y fallback.
- No declarar un especialista como superior sin evaluación pareada.

### Entregables implementados

- `lai_rust/src/training.rs`: `LoRAConfig`, `TrainingConfig`, `TrainingResult`, `LoRATrainer`. El entrenamiento real se delega a `llama-finetune` (llama.cpp) en CPU; convierte el dataset JSONL a texto plano y reporta solo pérdidas que el binario imprime (nunca inventadas). Falla explícitamente si el binario o el modelo no existen.
- `lai_rust/src/quantization.rs`: `QuantMethod::AWQ|GPTQ`, `QuantizationConfig`, `Quantizer` vía `llama-quantize` subprocess (real, sin dependencia `ml`).
- `lai_rust/src/specialist.rs`: `SpecialistRegistry::train_specialist()`, `quantize_specialist()`, `validate_specialist_real()` (medición real con `MeasurementEngine` contra `llama-server --lora`), `full_pipeline()`; registro de perfiles con métricas reales.
- CLI: `lai specialist list/register/validate/quantize/train/pipeline`.
- Tests: 8 en `training::tests` + 4 en `quantization::tests` + 19 en `specialist::tests`.

### Criterios de aceptación

- [x] Pipeline `lai specialist train/quantize/validate/list/pipeline` funcional y sin resultados simulados.
- [x] Entrenamiento en CPU delegado a `llama-finetune` (falla explícita si falta el binario).
- [x] Cuantización AWQ/GPTQ vía `llama-quantize` subprocess.
- [x] Validación real con `MeasurementEngine` contra servidor llama.cpp con adaptador.
- [x] Tests unitarios (31 tests entre training/quantization/specialist).
- [x] `cargo fmt --check`, `cargo clippy`, `cargo test`, `python scripts/check_metarules.py` pasan.

## Fase 5 — Routing adaptativo

**Estado:** ✅ completada (2026-12-04).

- Usar fallos observados y verificación por nodo para ajustar el routing.
- Mantener el fallback explícito y la trazabilidad.
- Evitar que el sistema aprenda a ocultar fallos: cada escalado debe quedar
  registrado.

### Entregables completados

- `adaptive_routing.rs` extendido: `AdaptiveRouter` aprende de `MeasurementEngine` y `VerificationEngine` mediante evidencia real (`EvidenceSample` con trials/successes/latency). Pesos dinámicos con prior neutro (0.5) + UCB score para exploración controlada.
- `RoutingPolicy` extendido: `escalation_threshold` y parámetros UCB en `AdaptiveConfig`.
- `AdaptationEngine` (nuevo módulo `adaptation.rs`): procesa `MeasurementRecord` (desde `MeasurementResult` con corridas individuales) y `VerificationRecord` (desde `VerificationReport` ejecutado) para ajustar pesos. Ingesta idempotente desde `measurements/`.
- CLI: `lai routing adapt --history <path> --measurements-dir <path>` ejecuta ciclo de adaptación manual. `lai routing weights <class>` muestra pesos y scores. `lai routing save-history/load-history` para persistencia.
- Subagent executor integra routing adaptativo: si existe `routing_history.json`, los pesos aprendidos influyen en la selección de modelo en hojas; sin historial, comportamiento idéntico al routing estático.

### Criterios de aceptación (cumplidos)

- [x] `AdaptiveRouter` ajusta pesos basándose en historial de éxito/fallo por (modelo, task_class).
- [x] Cada escalado/fallo queda registrado con timestamp y contexto (`AdaptationRecord`, `EscalationRecord`).
- [x] Fallback explícito a modelo mayor si todos los pesos caen por debajo de umbral (`escalation_threshold`).
- [x] Trazabilidad completa: cada decisión de routing trazable a mediciones/verificaciones (`evidence_ids`, `source_ids`).
- [x] Tests unitarios en `adaptive_routing::tests` (11 tests) + `adaptation::tests` (7 tests).
- [x] `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings`, `cargo test`, `python scripts/check_metarules.py` pasan.

## Orden de ejecución y dependencias

```text
Fase 0 (evidencia) ✅
  └── Fase 1 (routing + jerarquía + CLI) ✅
        ├── Fase 2 (descomposición + subagentes) ✅
        │     └── Fase 5 (routing adaptativo) ⏳ (siguiente, depende de Fase 3 ✅)
        ├── Fase 3 (medición) ✅
        └── Fase 4 (especialistas) ✅
```

## No objetivos de esta entrega

- No se añaden Reglas 14/15.
- No se modifica la Regla 4.
- No se introduce ninguna dependencia cloud obligatoria.
- No se afirma una flota de modelos.
- No se mide energía en tiempo real.
- No se ejecutan subagentes LLM por nodo.

## Verificación

```bash
cd lai_rust
cargo fmt --check
cargo clippy --all-targets -- -D warnings
cargo test
cd ..
python scripts/check_metarules.py
```

La evidencia real se registra en
[`CAMBIOS_2026-12-03_SLM_JERARQUICO.md`](CAMBIOS_2026-12-03_SLM_JERARQUICO.md).
