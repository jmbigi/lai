# Pre-registro — Currículo v2 (6 familias) y OOD-B (2026-12-23)

**Reglas:** 12, 15, 18, 22, 24. **Requisito:** REQ-062.
**Estado:** fijado antes de entrenar v2 y antes de evaluar OOD-B.

## Motivación

El currículo v1 (4 familias, 160 train) confirmó capacidad OOD dentro de las
familias entrenadas (16/40 → 40/40) pero **degradó** familias nuevas
(`softmax` 8/10 → 0/10; transferencia 8/20 → 0/20). La hipótesis v2 es que
**ampliar el currículo** a las funciones que se quieren conservar y a formas
más amplias corrige el olvido sin perder lo aprendido.

## Hipótesis

- **H_v2 (principal):** el adaptador v2 supera al adaptador v1 en el **OOD-B**
  (60 tareas retenidas de 6 familias, 10/familia, semillas nuevas), con
  McNemar exacto bilateral p<0,05 y diferencia positiva.
- **H_v2_secundaria:** v2 ≥ v1 en cada una de las 4 familias originales del
  OOD-B (sin regresión) y v2 > 0 en `softmax` y `layernorm_forward`.
- **Falsación:** si v2 ≤ v1 en total o McNemar p≥0,05, se rechaza H_v2 y se
  publica. Si hay regresión en familias originales, se reporta aunque gane el
  total. No se reajusta la receta mirando OOD-B.

## Currículo v2

- 6 familias: `linear_forward`, `relu_backward`, `sgd_step`, `mlp_forward`,
  `softmax`, `layernorm_forward`.
- **240 train** (40/familia) y **12 val** (2/familia) con semillas disjuntas;
  formas amplias: linear `n_in` 2–7/`n_out` 1–5; relu `n` 3–12; sgd `n` 2–10
  con gradientes con signo y lr 0–1; mlp `n_in` 2–5, `n_hid` 2–5, `n_out` 1–3;
  softmax/layernorm `n` 4–8. Completion = implementación de referencia.
- Prompt igual que v1 (especificación + un ejemplo, Python estándar).
- **OOD-B:** `ood_b_tasks.json`, 60 tareas (10/familia), semillas con etiqueta
  `oodb`, nunca usadas en train/val/OOD-A; 3 checks ocultos por tarea con
  tipo lista, longitud exacta y tolerancia 1e-9/1e-6.

## Receta

- Qwen2.5-1.5B-Instruct, QLoRA NF4 r16/α32, dropout 0,05, lr 2e-5, 3 épocas,
  `max_seq_len` 384, grad-accum 1, seed 42, GPU; validación 12 filas y early
  stop patience 1; checkpoint final = mejor eval_loss.
- Evaluación: 4-bit NF4 emparejado para base, adaptador v1 y adaptador v2;
  greedy 220 tokens; mismo evaluador.

## Enmienda antes de evaluar OOD-B (protocolo, no resultado)

Al revisar `metrics.json` de v2 con `max_seq_len=384` se observó que
`layernorm_forward` tiene prompts de hasta 411 tokens: 9 filas se omitieron
por truncamiento total y 31 quedaron parcialmente truncadas. Para dar
oportunidad justa a las 6 familias **antes de ver ningún resultado OOD-B**, se
amplía `max_seq_len` a **512** (máximo real 508) y se re-entrena v2 con la
misma receta; 0 filas truncadas esperadas. No cambia ninguna otra variable ni
el test OOD-B.

## Métricas

pass@1 total y por familia; McNemar exacto bilateral; IC Wilson 95 %.
Sin cloud. Un modelo y un seed; si H_v2 se confirma, siguiente paso:
3 semillas y n≥30/familia.

## Fuentes

LoRA (arXiv:2106.09685), QLoRA (arXiv:2305.18403), LIMA (arXiv:2305.11206);
Reglas 12/18/22/24.

## Resultado (ejecutado)

Ver `DOCS/MEDICION_CURRICULUM_V2_2026-12-23.md`: H_v2 confirmada.
OOD-B 60 tareas: base **24/60**, v1 **40/60**, v2 **60/60**; v2 vs v1
McNemar p=1,91e-6; v2 vs base p=2,91e-11. Sin regresión en las 4 familias
originales y corrige `softmax` (0→10) y `layernorm` (0→10). OOD-B saturado:
siguiente, OOD-C más difícil y 3 semillas.

Assisted-by: DeepSeek V4.1 Flash (opencode)
Revisado-por: pendiente de revisión humana
