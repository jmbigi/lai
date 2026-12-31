# Pre-registro — Especialista local de parches sintéticos (S4, 2026-12-23)

**Reglas:** 12, 15, 18, 21, 22, 24, 28. **Requisitos:** REQ-013, REQ-060, REQ-062.
**Categoría:** 14 (componente; la nota no sube solo con este test).

## Pregunta

¿Un adaptador QLoRA sobre **Qwen2.5-Coder-3B-Instruct**, entrenado con diffs
unified de bugs sintéticos ejecutables, produce más parches **aplicables y
correctos** que la base en tareas retenidas?

## Datos

- 6 familias (`off_by_one`, `wrong_operator`, `wrong_return`,
  `wrong_condition`, `missing_guard`, `wrong_index`).
- **240 train** (40/familia), **36 val** (6/familia), **60 test** (10/familia),
  12 dev.
- Cada tarea: archivo `module.py` con bug, issue, test que falla y diff de
  referencia. Los tests ocultos (3 casos) verifican la función, no el texto.
- El test se genera con semillas y nombres de función distintos de train; no se
  usa SWE-bench para entrenar.

## Receta

- Base `Qwen2.5-Coder-3B-Instruct` local, QLoRA NF4 r16/α32, dropout 0,05,
  lr 2e-5, 3 épocas, `max_seq_len` 512 o 768 según longitudes, seed 42,
  `eval_batch_size` 1, GPU.
- Evaluación: base 4-bit vs adaptador 4-bit; greedy; 400 tokens.

## Enmienda antes de entrenar (2026-12-23)

La descarga local de `Qwen2.5-Coder-3B-Instruct` quedó estancada en ~3,2/6,2 GB
(sin progreso durante minutos). Antes de entrenar se usa la base local ya
disponible **`Qwen2.5-3B-Instruct`** con la misma receta; Coder-3B queda como
base futura cuando la descarga se complete. `max_seq_len` se fija en **384**
(máximo real medido 233, 0 truncadas). No cambia la muestra, la métrica ni la
falsación.

## Hipótesis y falsación

- **H1:** adaptador > base en parches aplicables+correctos en 60 tareas
  retenidas, con Δ≥10 pp y **McNemar p<0,05**.
- **H0:** sin diferencia o peor.
- **Falsación:** si no se cumple, se publica el negativo y no se integra.
- **Alcance:** si H1 se cumple, el adaptador es un **componente** candidato; la
  nota 14 **no sube** hasta integrarlo en SWE real n≥30 con Δ≥10 pp,
  McNemar p<0,05 y oráculo íntegro.

## Límites

Datos sintéticos, un modelo y un seed; evalúa formato de diff + corrección en
funciones pequeñas, no SWE real. Sin cloud.

## Resultado (ejecutado)

Ver `DOCS/MEDICION_SWE_EDIT_2026-12-23.md`: base **8/60** → adaptador
**60/60** (+86,7 pp, McNemar p=4,44e-16), **componente sintético**; la nota 14
sigue en 45 hasta integrarlo en SWE real n=30.

Assisted-by: DeepSeek V4.1 Flash (opencode)
Revisado-por: pendiente de revisión humana
