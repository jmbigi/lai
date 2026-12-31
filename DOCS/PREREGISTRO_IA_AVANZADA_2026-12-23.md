# Pre-registro — Currículo inicial de conocimiento avanzado de IA (2026-12-23)

**Reglas:** Primera, 0, 12, 15, 18, 19, 21, 22, 24, 28.
**Requisitos:** REQ-013, REQ-060, REQ-062.
**Categoría objetivo:** 13 — Especialización con modelos pequeños (nota 60).
**Estado:** criterio congelado antes de entrenar y antes de evaluar el test.

## 1. Decisión de alcance

El entrenamiento inicial de los modelos locales debe ser **conocimiento de IA
avanzada** (Regla Primera / Regla 19 / Regla 28). Por eso se descarta como
entrenamiento inicial el borrador de reparación genérica
(`experiments/repair_curriculum/`) y se usa este currículo de 12 familias de
funciones reales de IA/Deep Learning.

## 2. Datos

- **12 familias**: `linear_forward`, `relu_backward`, `sgd_step`, `mlp_forward`,
  `softmax`, `layernorm_forward`, `attention_scores`, `cross_entropy`,
  `conv2d_valid`, `max_pool2d`, `precision_recall_f1`, `positional_encoding`.
- **480 train** (40/familia) + **48 val** (4/familia), semillas disjuntas.
- **96 test** retenidas (8/familia), semillas nuevas, nunca usadas en train/val.
- **24 dev** (2/familia) solo para calibrar dificultad antes de congelar este
  criterio; no se usan para elegir checkpoint ni para el resultado primario.
- Cada tarea: especificación + un ejemplo; completion = implementación de
  referencia; 3 checks ocultos con tipo/estructura/valores. 96/96 referencias
  pasan y 96/96 stubs fallan. Python estándar, sin numpy/torch.
- Calibración dev (base 1.5B 4-bit): **5/24 = 20,8 %**; el test no está
  saturado.

## 3. Entrenamiento

- Qwen2.5-1.5B-Instruct, QLoRA NF4 r16/α32, dropout 0,05, lr 2e-5, 3 épocas,
  `max_seq_len` 512 (máximo real 512), grad-accum 1, seed 42, GPU, early stop
  patience 1 sobre val (48 filas).
- Evaluación: base 4-bit NF4 vs adaptador sobre base 4-bit NF4; greedy,
  300 tokens; mismo evaluador y checks.

## 4. Hipótesis y criterio para subir 13 de 60 a 65

- **H1 (principal):** el adaptador supera a la base en **pass@1 sobre 96 tareas
  retenidas** de conocimiento avanzado de IA, con **Δ ≥ 10 pp** y **McNemar
  exacto bilateral p < 0,05**.
- **H2 (secundaria):** no hay regresión grave en las familias donde la base ya
  acierta (`softmax`, `sgd_step`): el adaptador no baja más de 2 tareas en
  ninguna de ellas.
- **Regla de subida:** si H1 y H2 se cumplen, la nota 13 sube **60 → 65** y se
  documenta el alcance (funciones sintéticas de IA, un modelo 1.5B, un seed; no
  SWE). Si H1 falla o hay regresión grave, la nota **se mantiene en 60** y se
  publica el negativo.
- **No ajuste:** no se cambia la receta ni el test tras ver los resultados. Si
  falla, el siguiente paso exigirá un OOD-C/test nuevo, no reutilizar este.

## 5. Límites

Capacidad de implementar funciones de IA dentro del currículo; no es
conocimiento factual abierto, no es SWE (categoría 14) y no autoriza a declarar
capacidad general. Un modelo y un seed; n=96 da potencia razonable para 10 pp.

## 6. Fuentes

LoRA (arXiv:2106.09685), QLoRA (arXiv:2305.18403), LIMA (arXiv:2305.11206),
Distilling Step-by-Step (arXiv:2305.02301); Reglas 18/22/24/28.

Assisted-by: DeepSeek V4.1 Flash (opencode)
Revisado-por: pendiente de revisión humana
