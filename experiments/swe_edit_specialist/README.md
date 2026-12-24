# Especialista local de edición/parche (S4, categoría 14)

Currículo sintético de **parches unified diff** con ejecución real:

- 6 familias de bugs × 40 train = **240 train**, 36 val, 60 test, 12 dev.
- Prompt: issue + `module.py` con bug + test que falla.
- Completion: diff unified (`--- a/module.py` / `+++ b/module.py`).
- Evaluación: `patch -p1` + tests ocultos (3 casos); no se puntúa texto
  parecido, se puntúa que el parche aplique y pase.
- 60/60 diffs de referencia aplican y pasan.
- Baseline local `Qwen2.5-3B-Instruct` 4-bit: dev **1/12**, test **8/60
  (13,3 %)**; entrenamiento QLoRA en curso.

## Base y receta

- **Base:** `Qwen2.5-3B-Instruct` local (enmienda: la descarga de
  `Qwen2.5-Coder-3B-Instruct` quedó estancada; Coder queda como base futura).
  QLoRA NF4 r16/α32, lr 2e-5, 3 épocas, seed 42, `max_seq_len` 384,
  `eval_batch_size` 1.
- Pre-registro: `DOCS/PREREGISTRO_SWE_EDIT_2026-12-23.md`.
- **Componente:** si el adaptador gana, no sube la nota 14; primero debe
  integrarse en SWE real n=30 con Δ≥10 pp y McNemar p<0,05.

## Comandos

```bash
python3 experiments/swe_edit_specialist/generate.py
python3 experiments/swe_edit_specialist/eval_patch.py \
  --model /home/kubuntu/models/hf/Qwen2.5-Coder-3B-Instruct \
  --load-in-4bit --tasks test_tasks.jsonl \
  --json-out results/base_test.json
```

Assisted-by: DeepSeek V4.1 Flash (opencode)
