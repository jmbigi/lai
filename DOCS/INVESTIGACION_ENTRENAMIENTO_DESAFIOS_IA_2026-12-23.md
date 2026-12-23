# Investigación — ¿Por qué el adaptador de desafíos de IA no mejora? (2026-12-23)

**Reglas:** 12, 15, 16, 17, 22, 24. **Requisito:** REQ-062.
**Estado:** investigación de causa raíz; no es una campaña de capacidad.

## 1. Pregunta

El adaptador 1.5B empató con la base (3/3) y el 0.5B no mejoró (2/3). ¿Es
falta de capacidad, de datos, de entrenamiento o del test?

## 2. Evidencia

| Adaptador | Modelo | Épocas | Pasos efectivos | train_loss | ‖lora_B‖ medio | pass@1 |
|---|---|---:|---:|---:|---:|---:|
| `adapter_r8` | 0.5B | 3 | 9 | 0,7425 | **0,0282** | 0/3 (olvido) |
| `adapter_low` | 0.5B | 1 | 3 | 1,1114 | — | 2/3 (empata) |
| `adapter_15b_low3` | 1.5B | 1 | **3** | 0,9904 | **0,0031** | 3/3 (empata) |
| Base 1.5B | 1.5B | — | — | — | — | 3/3 |

Pasos efectivos = `ceil(6 ejemplos / grad_accum 2) × épocas` = **3**. Con lr
2e-5 y 3 pasos, la matriz `lora_B` (inicializada a cero) permanece casi nula:
el adaptador es prácticamente la base. El agresivo (9 pasos, lr 1e-4) sí
cambió (`lora_B` 0,0282) y degradó la base: sobreajuste/olvido con 6 ejemplos.

Además, el split de test (3 tareas) está **saturado** para 1.5B: 3/3. Aunque el
adaptador mejorara, el test no puede detectarlo.

## 3. Diagnóstico

1. **Entrenamiento insuficiente:** 3 pasos no son un fine-tune; son un smoke
   test. La pérdida baja de 1,26 a 0,73, pero `lora_B` queda en 0,003.
2. **Test saturado:** 1.5B resuelve las 3 tareas retenidas; falta dificultad.
3. **Datos mínimos:** 6 ejemplos de train; no hay validación ni early stopping.
4. **Formato/especificación:** ya corregido (chat template, Python estándar,
   fórmula explícita); fue un factor real en la evaluación anterior.

## 4. Estrategia para mejorar (antes de volver a medir)

1. **Endurecer el test** con tareas de backprop, Adam, convolución y atención
   con softmax; evitar el techo 3/3.
2. **Más pasos reales:** 10–20 épocas o ≥30 ejemplos de train con
   `grad_accum=1`; lr bajo (2e-5–5e-5) y validación para early stopping.
3. **Instrumentar el adaptador:** reportar pasos, `train_loss`, ‖lora_B‖ y
   delta respecto de la base; sin cambio medible no se atribuye a capacidad.
4. **Campaña confirmatoria** n≥30 tareas retenidas, McNemar y control de
   olvido (pre-registro `DOCS/PREREGISTRO_DESAFIOS_IA_2026-12-23.md`).
5. **Publicar negativos:** si tras ≥30 pasos el adaptador sigue empatando en un
   test no saturado, se declara que el fine-tune no aporta en este régimen.

## 5. Falsación

- H1: un adaptador con ≥30 pasos y lr bajo supera a la base en tareas de IA
  retenidas no saturadas.
- Se rechaza si `adapted_only ≤ base_only` con p≥0,05 o si el control de olvido
  empeora >1 pp.

## 6. Límites

- n=3, un modelo por tamaño, tareas de un archivo; todo PRELIMINAR.
- La norma de `lora_B` es un indicador de cambio, no de calidad.
- No se afirma que más pasos garanticen mejora; se afirma que con 3 pasos el
  adaptador no podía mejorar de forma medible.

## 7. Referencias

- LoRA (arXiv:2106.09685), QLoRA (arXiv:2305.18403), LIMA (arXiv:2305.11206),
  Deduplicating Training Data (arXiv:2107.06499), Qwen2.5
  (arXiv:2412.15115).
- Evidencia local: `experiments/ai_knowledge/results/*.json`,
  `experiments/ai_knowledge/adapter_*/metrics.json`.

Assisted-by: DeepSeek V4.1 Flash (opencode)
Revisado-por: pendiente de revisión humana
