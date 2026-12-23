# Medición — Currículo inicial de conocimiento avanzado de IA (2026-12-23)

**Reglas:** Primera, 0, 12, 15, 18, 19, 21, 22, 24, 28.
**Pre-registro:** `DOCS/PREREGISTRO_IA_AVANZADA_2026-12-23.md`.
**Requisitos:** REQ-013, REQ-060, REQ-062.
**Categoría:** 13 — Especialización con modelos pequeños.
**Estado:** ejecutado; **H1 y H2 cumplidas**; nota 13 sube de **60 a 65**.

## 1. Diseño

- 12 familias de IA/Deep Learning: `linear_forward`, `relu_backward`, `sgd_step`,
  `mlp_forward`, `softmax`, `layernorm_forward`, `attention_scores`,
  `cross_entropy`, `conv2d_valid`, `max_pool2d`, `precision_recall_f1`,
  `positional_encoding`.
- **480 train** (40/familia) + **48 val** (4/familia); **96 test** retenidas
  (8/familia) con semillas nuevas; **24 dev** solo para calibrar dificultad.
- Cada tarea: especificación + un ejemplo; completion = referencia; 3 checks
  ocultos con tipo/estructura/valores.
- Validación del banco: **96/96 referencias pasan** y **96/96 stubs fallan**.
- Base en dev: **5/24 = 20,8 %** (test no saturado antes de congelar).
- Entrenamiento: Qwen2.5-1.5B-Instruct, QLoRA NF4 r16/α32, lr 2e-5, 3 épocas,
  `max_seq_len` 512, seed 42, `eval_batch_size` 1, GPU.
- Evaluación: base 4-bit NF4 vs adaptador sobre base 4-bit NF4; greedy,
  300 tokens; mismo evaluador.

## 2. Entrenamiento

| Métrica | Valor |
|---|---:|
| Muestras usadas | 480/480 |
| Truncadas | 0 |
| train_loss | 0,01474 |
| eval_loss época 1 | 1,253e-4 |
| eval_loss época 2 | 7,021e-5 |
| eval_loss época 3 | **6,385e-5** |
| Runtime | 2250 s |
| Parámetros entrenables | 18 464 768 |

El primer intento falló por OOM: Ollama cargó un 7B y, además, el batch de
evaluación por defecto (8) pedía ~2,2 GB extra al final de época. Se liberó la
GPU y se añadió `--eval-batch-size` con default 1; el reintento terminó con
480/480 y eval_loss decreciente (lecciones L-2026-224/L-2026-225).

## 3. Resultado primario

| Brazo | Pass@1 | Tasa | IC 95 % Wilson |
|---|---:|---:|---|
| Base 1.5B 4-bit | **30/96** | 31,3 % | — |
| Adaptador 4-bit | **96/96** | **100 %** | [0,962, 1,000] |

- **Δ = +68,8 pp**.
- McNemar exacto: base-only **0**, adaptador-only **66**,
  **p = 2,71e-20**.
- **H1 cumplida** (Δ≥10 pp y p<0,05).
- **H2 cumplida**: `softmax` 7/8→8/8 y `sgd_step` 8/8→8/8; sin regresión grave.

## 4. Por familia

| Familia | Base | Adaptador | Δ |
|---|---:|---:|---:|
| attention_scores | 0/8 | **8/8** | +100 pp |
| conv2d_valid | 0/8 | **8/8** | +100 pp |
| cross_entropy | 0/8 | **8/8** | +100 pp |
| linear_forward | 0/8 | **8/8** | +100 pp |
| positional_encoding | 0/8 | **8/8** | +100 pp |
| mlp_forward | 1/8 | **8/8** | +87,5 pp |
| max_pool2d | 2/8 | **8/8** | +75 pp |
| layernorm_forward | 4/8 | **8/8** | +50 pp |
| precision_recall_f1 | 4/8 | **8/8** | +50 pp |
| relu_backward | 4/8 | **8/8** | +50 pp |
| softmax | 7/8 | **8/8** | +12,5 pp |
| sgd_step | 8/8 | **8/8** | 0 pp |

## 5. Lectura

- Un adaptador pequeño (1.5B, QLoRA) **aprende a implementar funciones reales de
  IA** —atención, cross-entropy, convolución, pooling, métricas y positional
  encoding— que la base no resolvía; no es solo formato.
- El currículo por familias + ejemplos + checks ocultos + validación funciona
  como entrenamiento inicial de conocimiento avanzado de IA.
- **Límite:** el test queda saturado (96/96); es capacidad sintética de estas 12
  familias, un modelo y un seed. **No** es SWE (categoría 14) ni conocimiento
  factual abierto. La siguiente medición exigirá **OOD-C más difícil, 3 semillas
  y n≥30/familia**, sin reutilizar este test para confirmar.

## 6. Decisión de nota

Criterio pre-registrado: subir 13 de 60 a 65 si Δ≥10 pp, McNemar p<0,05 y sin
regresión grave en `softmax`/`sgd_step`. **Se cumple**:

- Δ +68,8 pp; p=2,71e-20; sin regresión.
- **Nota 13: 60 → 65.**
- La categoría 14 (SWE) **no cambia** (45).

## 7. Artefactos

`experiments/ai_advanced/{generate_advanced.py,train.jsonl,val.jsonl,test_tasks.json,dev_tasks.json,stats.py,adapter/,results/{base_dev,base_test,adapter_test}.json}`,
`experiments/repair_curriculum/eval_repair.py`,
`DOCS/PREREGISTRO_IA_AVANZADA_2026-12-23.md`.

Assisted-by: DeepSeek V4.1 Flash (opencode)
Revisado-por: pendiente de revisión humana
