# Cambio 2026-12-23 — Entrenamiento inicial de IA avanzada y subida de la nota 13

**Reglas:** Primera, 0, 10, 12, 15, 18, 19, 21, 22, 24, 28.
**Requisitos:** REQ-013, REQ-060, REQ-062.
**Categoría:** 13 — Especialización con modelos pequeños (**60 → 65**).

## Antes

- El entrenamiento inicial disponible era un borrador de **reparación genérica**
  (`experiments/repair_curriculum/`), no conocimiento de IA avanzada.
- La nota 13 seguía en **60**: había evidencia de transferencia OOD (v10/v2),
  pero el cierre en tareas nuevas era el bloqueo declarado.
- El trainer QLoRA fallaba por OOM en GPUs de 8 GB: el batch de evaluación por
  defecto (8) pedía ~2,2 GB extra al final de época.

## Después

- **Currículo inicial de IA avanzada** con 12 familias:
  `linear_forward`, `relu_backward`, `sgd_step`, `mlp_forward`, `softmax`,
  `layernorm_forward`, `attention_scores`, `cross_entropy`, `conv2d_valid`,
  `max_pool2d`, `precision_recall_f1`, `positional_encoding`.
- **480 train / 48 val / 96 test / 24 dev**; 96/96 referencias pasan y 96/96
  stubs fallan.
- **1.5B QLoRA** (NF4 r16/α32, lr 2e-5, 3 épocas, 512 tokens, seed 42).
- **Resultado:** base 4-bit **30/96** → adaptador **96/96**, Δ **+68,8 pp**,
  McNemar **p=2,71e-20**, Wilson [0,962–1,000], sin regresión en
  `softmax`/`sgd_step`.
- **Nota 13: 60 → 65** por criterio nuevo pre-registrado. Categoría 14 (SWE)
  sigue en **45**.
- **Fix del trainer:** `--eval-batch-size` con default 1 y tests de parseo; la
  validación ya cabe en 7,66 GB.
- **Registro de investigación:** RP-2026-001 confirmado, con evidencia
  `DOCS/MEDICION_IA_AVANZADA_2026-12-23.md` y `score_change` 13: 60→65.

## Evidencia ejecutada

| Comando | Resultado |
|---|---|
| `python3 experiments/ai_advanced/generate_advanced.py` | 480/48/96/24; 96/96 refs y 96/96 stubs OK |
| Entrenamiento QLoRA | 480/480, 0 truncadas; eval_loss 1,25e-4→6,39e-5 |
| `eval_repair.py` base | **30/96 = 31,3 %** |
| `eval_repair.py` adaptador | **96/96 = 100 %** |
| `experiments/ai_advanced/stats.py` | Δ+68,8 pp; McNemar p=2,71e-20 |
| `pytest tests/test_train_lora_layers.py` | 7 passed |
| `pytest tests/test_research_program.py` | 8 passed |
| `check_autonomy_scores.py` | OK (20 categorías, nota 13=65) |
| `research_program.py --check` | OK (RP-2026-001 confirmed) |

## Límites

- Test **saturado** (96/96): capacidad sintética de 12 familias, un modelo 1.5B
  y un seed. No es SWE ni conocimiento factual abierto.
- La subida a 65 es por el criterio nuevo (cierre ≥10 pp, p<0,05, sin
  regresión); 70 exige OOD-C más difícil, 3 semillas y n≥30/familia.
- Sin cloud obligatorio, API keys ni datos personales (Regla 0).

## Fuentes

LoRA (arXiv:2106.09685), QLoRA (arXiv:2305.18403), LIMA (arXiv:2305.11206),
McNemar (1947) DOI:10.1007/BF02295996; Reglas 18/21/22/24/28.

Assisted-by: DeepSeek V4.1 Flash (opencode)
Revisado-por: pendiente de revisión humana
