# Currículo inicial de conocimiento avanzado de IA

**Regla Primera / Reglas 19 y 28.** El entrenamiento inicial de los modelos
locales de LAI se dedica a conocimiento de IA/Deep Learning, no a reparación
genérica.

## Familias (12)

`linear_forward`, `relu_backward`, `sgd_step`, `mlp_forward`, `softmax`,
`layernorm_forward`, `attention_scores`, `cross_entropy`, `conv2d_valid`,
`max_pool2d`, `precision_recall_f1`, `positional_encoding`.

## Datos

| Split | Filas |
|---|---:|
| train | 480 (40/familia) |
| val | 48 (4/familia) |
| test retenido | 96 (8/familia) |
| dev (calibración) | 24 (2/familia) |

Cada tarea incluye especificación + un ejemplo; la completion es la
implementación de referencia. Los checks ocultos comprueban estructura y
valores con tolerancia numérica. 96/96 referencias pasan y 96/96 stubs fallan.

## Reproducir

```bash
python3 experiments/ai_advanced/generate_advanced.py
python3 experiments/repair_curriculum/eval_repair.py \
  --model /home/kubuntu/models/hf/Qwen2.5-1.5B-Instruct \
  --device cuda --load-in-4bit \
  --tasks /home/kubuntu/lai/experiments/ai_advanced/test_tasks.json \
  --json-out experiments/ai_advanced/results/base_test.json
```

Entrenamiento:

```bash
python3 experiments/especializacion/train_lora.py \
  --model /home/kubuntu/models/hf/Qwen2.5-1.5B-Instruct \
  --train experiments/ai_advanced/train.jsonl \
  --val experiments/ai_advanced/val.jsonl \
  --out experiments/ai_advanced/adapter \
  --epochs 3 --rank 16 --alpha 32 --dropout 0.05 \
  --max-seq-len 512 --device cuda --load-in-4bit \
  --grad-accum 1 --lr 2e-5 --seed 42
```

Pre-registro: `DOCS/PREREGISTRO_IA_AVANZADA_2026-12-23.md`.

Assisted-by: DeepSeek V4.1 Flash (opencode)
