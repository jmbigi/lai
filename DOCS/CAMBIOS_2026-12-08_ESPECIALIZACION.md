# Cambios 2026-12-08 — Experimento de especialización listo para ejecutar

**Estado:** preparado y verificado sin GPU; ejecución pendiente de que termine la
medición del jerárquico.
**Regla 10:** antes/después con evidencia ejecutada.
**Regla 18:** pre-registro escrito antes de sintetizar o entrenar.

## Motivación

El operador pidió avanzar también la línea de entrenamiento. El plan maestro
declara pendiente el experimento «especializado 0,5B vs 8B generalista». Antes de
gastar GPU se auditó el diseño y se encontró un defecto que invalidaba cualquier
resultado.

## Estado ANTES

- `experiments/especializacion/README.md` sintetizaba los datos desde
  `tasks.jsonl` **y evaluaba sobre el mismo `tasks.jsonl`**: fuga de datos. El
  modelo de 1,9 GB ya entrenado no podía evaluarse sobre esas 12 tareas y
  presentarse como generalización.
- `evaluate.py` leía siempre `target/debug/lai` (no el release), no permitía un
  endpoint por modelo (el especialista vive en `llama-server`, no en Ollama), no
  tenía repeticiones ni McNemar, y los casos ocultos se **regeneraban** con los
  ocultos como contrato: eso es otra tarea, no una prueba de memorización.
- No había conjunto held-out, ni validador de contratos, ni runner con guardas.
- No había pre-registro de la predicción ni criterio de falsación para esta
  línea.

## Estado DESPUÉS

| Pieza | Cambio |
|---|---|
| Conjunto A/B | `tasks.jsonl` solo entrena; `heldout/tasks.jsonl` (12 tareas nuevas) solo evalúa |
| Validador | `validate_tasks.py`: 12/12 tareas válidas en A y 12/12 en B con soluciones de referencia, sin invocar modelos |
| Evaluador | `evaluate.py`: `--binary`, `--model-base-url`, `--repeat`, `--temperature`, Wilson, McNemar exacto, mediana/IQR, contexto con SHA-256 del binario y de las tareas |
| Casos ocultos | se ejecutan sobre la solución **ya generada**; un fallo de carga o excepción cuenta como fallo |
| Runner | `run_after_measurement.sh`: síntesis → entrenamiento CPU → cuantización → servicio → evaluación; aborta si hay una medición en curso |
| Pre-registro | `DOCS/PREREGISTRO_ESPECIALIZACION_2026-12-08.md` con predicción y falsación |
| Tests | `test_evaluate.py`: 12 tests de estadística, emparejamiento y juez de ocultos |

## Evidencia

| Comprobación | Resultado |
|---|---|
| `python3 experiments/especializacion/validate_tasks.py .../tasks.jsonl` | 12/12 válidas |
| `python3 experiments/especializacion/validate_tasks.py .../heldout/tasks.jsonl` | 12/12 válidas |
| `python3 -m pytest experiments/especializacion/ experiments/varianza/` | 24 passed |
| `bash -n run_after_measurement.sh` | OK |
| Guarda del runner con medición en curso | aborta: «hay una medición en curso» |
| Errata detectada por el validador | `caesar('Ab!', 2)` era `'Cd!'`; el correcto es `'Ad!'` (la mayúscula no se desplaza) |

## Por qué no se entrenó todavía

La síntesis de datos usa `qwen3:8b` en la GPU y la medición del jerárquico está
en curso con un binario congelado. Lanzar entrenamiento ahora violaría la Regla
18.2 (recursos equitativos) y podría provocar timeouts que contaminen la
medición. El runner implementa la guarda de forma determinista y se ha verificado
que aborta.

## Límites

- El conjunto B tiene 12 tareas: el experimento será **PRELIMINAR** por diseño
  (Regla 12), salvo que el piloto derive más repeticiones.
- El especialista se evalúa cuantizado (Q4_K_M); se declara en el informe.
- La comparación solo es válida si el modelo se entrena desde cero con A y se
  evalúa únicamente sobre B.

Assisted-by: DeepSeek V4.1 Flash (opencode)

## Enmienda antes de ejecutar — timeouts y binario congelado

- `evaluate.py` distingue `ok`, `fail` y `timeout`. Un timeout es un límite de
  recursos: se reporta aparte y se excluye de la tasa primaria y de McNemar. Los
  casos ocultos de una corrida agotada quedan como no aplicables (`null`).
- El SHA-256 del binario se verifica **antes de cada corrida**; si cambia, la
  evaluación aborta con código 4 (Regla 18.3). Evita repetir la contaminación
  que ya ocurrió en la medición del jerárquico.
- Ambas reglas se fijaron en el pre-registro (§8) antes de ver ningún dato.
- Evidencia: 26 tests en `experiments/` (14 del evaluador + 12 de varianza).
