# S5a — parches con contexto realista

Extiende S4 con **contexto realista**: `module.py` incluye docstring, imports y
3 funciones distractoras; el parche sigue siendo pequeño, pero el modelo debe
localizarlo dentro de un archivo más largo.

## Datos

- 6 familias de bugs × 40 = **240 train**, **24 val**, **60 test**, **12 dev**.
- Cada tarea: issue + módulo con bug + test que falla; completion = diff unified.
- Split por instancia; **60/60 diffs de referencia aplican y pasan tests**.
- Longitud máxima real: 358 tokens (sin truncar con `max_seq_len` 384).

## Entrenamiento

- Base local `Qwen2.5-3B-Instruct` (Coder-3B sigue pendiente por descarga
  estancada).
- QLoRA NF4 r16/α32, lr 2e-5, 3 épocas, seed 42, eval batch 1.
- 240/240 muestras, 0 truncadas; `eval_loss` 1,57e-2 → 1,82e-4 → **1,54e-4**.

## Evaluación

```bash
python3 experiments/swe_edit_specialist/eval_patch.py \
  --model /home/kubuntu/models/hf/Qwen2.5-3B-Instruct \
  --adapter experiments/swe_train_s5/adapter \
  --load-in-4bit --tasks experiments/swe_train_s5/test_tasks.jsonl \
  --json-out experiments/swe_train_s5/results/adapter_test.json
```

- Base de referencia: `results/base_test.json`.
- Es un **componente sintético realista**; no sube la nota 14 hasta SWE real
  n=30 con Δ≥10 pp y McNemar p<0,05.

## Comandos

```bash
python3 experiments/swe_train_s5/generate.py
```

Assisted-by: DeepSeek V4.1 Flash (opencode)
