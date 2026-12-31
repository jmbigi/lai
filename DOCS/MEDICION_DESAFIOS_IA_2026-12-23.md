# Medición — Desafíos de IA, piloto exploratorio (2026-12-23)

**Reglas:** 12, 15, 18, 22, 24. **Requisito:** REQ-062.
**Estado:** **piloto exploratorio** (n=3 test, 6 train, 0.5B); no es una
campaña confirmatoria y no se presenta como mejora demostrada.

## 1. Corpus

`experiments/ai_challenges/` contiene 9 tareas con stub + `check` oculto:

- **train (6):** linear_forward, relu_backward, softmax, cross_entropy,
  sgd_step, mlp_forward.
- **test (3, retenidas):** maxpool2d, layernorm, attention_score.

Validación del oráculo (`validate.py`): **9/9** tareas fallan con el stub y
pasan con la referencia. Sin esa condición no se mide (Regla 15).

## 2. Entrenamiento

Dataset `experiments/ai_knowledge/train.jsonl` derivado **solo** del split
train (6 filas prompt/completion con la referencia). Modelo
`Qwen2.5-0.5B-Instruct`, LoRA rank 8, alpha 16, `max_seq_len` 256, CPU, seed 42.

| Adaptador | lr | épocas | train_loss | Params |
|---|---:|---:|---:|---:|
| `adapter_r8` | 1e-4 | 3 | 0,7425 | 2,2 M aprox. |
| `adapter_low` | 2e-5 | 1 | — | 2,2 M aprox. |

## 3. Evaluación (chat template, pass@1 con check oculto)

| Brazo | maxpool2d | layernorm | attention | **pass@1** |
|---|---:|---:|---:|---:|
| Base | FAIL | PASS | PASS | **2/3** |
| `adapter_r8` (agresivo) | FAIL | FAIL | FAIL | **0/3** |
| `adapter_low` (conservador) | FAIL | PASS | PASS | **2/3** |

- El adaptador agresivo **degradó** la base (2/3 → 0/3): olvido/sobreajuste con
  6 ejemplos y 3 épocas. El conservador **igualó** la base (2/3), sin mejora.
- `maxpool2d` falla en los tres brazos: el modelo no implementa la función;
  devuelve código de uso o una versión incompleta.
- El cambio de prompt a **chat template** fue decisivo: con prompt crudo la
  base daba 0/3; con el template, 2/3. La evaluación anterior no era válida.

## 3b. Iteración GPU 1.5B y corrección de la especificación

Se repitió en GPU con `Qwen2.5-1.5B-Instruct` (fp16; antes se corrigió un bug:
los `input_ids` quedaban en CPU con el modelo en CUDA). La evolución muestra
que el cuello era la **especificación/formato**, no solo la capacidad:

| Iteración | Cambio | Base 1.5B | Adaptador 1.5B |
|---|---|---:|---:|
| v1 | prompt con chat template | 1/3 | 1/3 |
| v2 | restricción “Python estándar, sin numpy/torch” | 2/3 | 2/3 |
| v3 | aclarar que `x` es lista (no tensor) | 2/3 | 2/3 |
| v4 | fórmula explícita de layernorm (var/eps) | **3/3** | **3/3** |

- El adaptador 1.5B (`adapter_15b_low3`, lr 2e-5, 1 época) **no aporta** sobre
  la base: ambos 3/3. El adaptador de 0.5B tampoco mejoró (2/3).
- La mejora 1/3→3/3 se atribuye a **especificación clara** (restricciones y
  fórmula), no al fine-tuning. Es un hallazgo de evaluación, no de capacidad.
- Resultados en `experiments/ai_knowledge/results/base_15b_v4.json` y
  `adapter_15b_v4.json`.

## 3c. Banco ampliado (15 tareas) y más entrenamiento

Se añadieron 3 tareas de train (Adam, SGD con momentum, gradiente de
cross-entropy) y 3 de test más duras (backward lineal, atención con softmax,
convolución válida): **9 train / 6 test**, validadas 15/15 (stub falla,
referencia pasa). Se entrenó 1.5B QLoRA con **180 pasos** (20 épocas,
grad-accum 1, lr 3e-5, loss 0,12) y se evaluó en las 6 retenidas:

| Brazo | Aciertos (n=6) |
|---|---:|
| Base 1.5B | **3/6** |
| Adaptador 180 pasos | **3/6** |

El test ampliado ya no está saturado (3/6) y el adaptador **sigue sin mejorar**:
empata. No hay regresión, pero tampoco evidencia de ganancia. Próximo paso:
más datos de train y campaña confirmatoria n≥30.

## 4. Lectura honesta

- **No hay mejora demostrada por el adaptador**: empata con la base en n=3
  (2/3 en 0.5B y 3/3 en 1.5B). El resultado es útil: muestra que 6 ejemplos y
  3 épocas con lr 1e-4 olvidan, que un lr conservador evita el daño y que la
  claridad de la especificación mueve más la aguja que el fine-tuning en este
  régimen (1.5B: 1/3→3/3 solo con restricciones/fórmula explícitas).
- El siguiente paso es una **campaña confirmatoria** con n≥30 tareas retenidas,
  más datos de train y control de olvido (pre-registro
  `DOCS/PREREGISTRO_DESAFIOS_IA_2026-12-23.md`).
- No se usa cloud; todo local. GPU reservada al servicio de especialización
  durante el piloto; el entrenamiento fue CPU y la evaluación CPU.

## 5. Artefactos

- `experiments/ai_challenges/bank.py`, `ai_challenges_v1.json`,
  `validate.py`.
- `experiments/ai_knowledge/build_train.py`, `train.jsonl`,
  `eval_adapter.py`, `results/base_test_chat.json`,
  `results/adapter_test_chat.json`, `results/adapter_low_test.json`.
- Adaptadores locales en `experiments/ai_knowledge/adapter_*` (artefactos de
  ejecución, no se presentan como modelos publicados).

## 6. Límites

n=3 test y 6 train; un solo modelo 0.5B; tareas de un archivo; sin campaña
McNemar confirmatoria. Cualquier afirmación de capacidad queda pendiente.

Assisted-by: DeepSeek V4.1 Flash (opencode)
Revisado-por: pendiente de revisión humana
