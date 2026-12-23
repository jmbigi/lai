# Pre-registro — Test OOD y transferencia del currículo IA (2026-12-23)

**Reglas:** 12, 15, 18, 22, 24. **Requisito:** REQ-062.
**Estado:** fijado antes de ejecutar la evaluación OOD. No se reajusta la
receta mirando este test.

## Contexto

El adaptador del currículo (160 ejemplos de 4 familias) dio **base 14/40 →
adaptador 40/40** en el test retenido original, evaluado en **4-bit NF4**
(misma precisión que el entrenamiento). Ese test quedó saturado y usa formas
similares a train. Falta medir si la capacidad generaliza fuera de esa
distribución y a funciones nuevas.

## Hipótesis

- **H_ood:** el adaptador supera a la base en **40 tareas OOD** de las 4
  familias entrenadas (10/familia), con semillas nuevas y formas/valores fuera
  de train:
  - `linear_forward`: `n_in` 5–7, `n_out` 3–5 (train 2–4 / 1–3).
  - `relu_backward`: `n` 8–12 (train 3–5).
  - `sgd_step`: `n` 6–10, gradientes con signo, `lr` en {0, 0.001, 0.03, 0.25, 1.0}.
  - `mlp_forward`: `n_in` 3–5, `n_hid` 3–5, `n_out` 1–3 (train solo 2–2–1).
- **H_transfer (exploratoria):** el adaptador no empeora y supera a la base en
  **20 tareas de 2 familias nunca vistas** (`softmax`, `layernorm_forward`,
  10/familia) con el mismo formato de prompt (especificación + un ejemplo).

## Evaluación

- Brazos: base `Qwen2.5-1.5B-Instruct` 4-bit NF4 vs adaptador existente sobre
  base 4-bit NF4; greedy, 220 tokens, chat template, mismo evaluador.
- Checks ocultos (3 por tarea) con `isinstance(list)`, longitud exacta y
  tolerancia 1e-9 (familias entrenadas) / 1e-6 (familias nuevas).
- Métrica principal: pass@1; McNemar exacto bilateral; por familia y grupo.
- **Falsación:** si adaptador ≤ base en H_ood, o McNemar p≥0,05, se rechaza
  H_ood y se publica el negativo. H_transfer se reporta como exploratoria.

## Regla de no ajuste

Si H_ood falla por una limitación concreta (p. ej. MLP de formas fijas), se
documenta y se diseña un **nuevo** entrenamiento con esa mejora, que se medirá
en un **OOD-B con semilla nueva**, no en este OOD-A.

## Fuentes

LoRA (arXiv:2106.09685), QLoRA (arXiv:2305.18403); Reglas 12/18/22/24.

## Resultado (ejecutado)

Ver `DOCS/MEDICION_CURRICULUM_OOD_2026-12-23.md`: H_ood confirmada
(base 16/40 → adaptador 40/40, p=1,19e-7); H_transfer falsada
(base 8/20 → adaptador 0/20, p=0,0078). Se documenta el negativo y se diseña
un currículo más amplio para OOD-B.

Assisted-by: DeepSeek V4.1 Flash (opencode)
Revisado-por: pendiente de revisión humana
