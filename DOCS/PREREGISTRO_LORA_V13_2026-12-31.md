# Pre-registro — especialización LoRA v13 (flywheel_v10, CPU, 2026-12-31)

**Reglas aplicables:** 18 (equidad de hipótesis), 19 (pipeline reproducible
local), 22 (evidencia antes/después), 34 (ejecución gradual opcional).

## Hipótesis

**H1:** un adaptador LoRA r=16 entrenado sobre el corpus curado completo
`flywheel_v10_train.jsonl` (174 filas, 8,7× el `train.jsonl` de 20 filas
usado en v1–v12) con lr reducida (1e-4) y early stopping sobre
`flywheel_v10_val.jsonl` (20 filas) **no regresa** frente al modelo base en
las 12 tareas heldout idénticas, y reduce la pérdida de las corridas
previas (v1–v3/local perdían 2–3 tareas vs base 11/12).

- Mecanismo aplicable: régimen de especialización con datos curados
  verificados (`gen_*`/`flywheel`), recurso equitativo (mismo modelo base,
  mismas 12 tareas, misma semilla 42, mismo host), mecanismo verificado
  (sin fallback: `train_lora.py` falla si faltan datos/modelo).
- Predicción preregistrada: `current_passed ≥ base_passed − 1` y
  `gained ≥ lost` en McNemar exacto pareado (id y oculto).

## Criterio de aceptación (antes de ejecutar)

| # | Criterio | Umbral |
|---|---|---|
| A1 | Tareas id no pierden más de las que ganan | `gained ≥ lost` (McNemar p ≥ 0.05) |
| A2 | Ocultos (control de olvido) | `hidden_gained ≥ hidden_lost` |
| A3 | Entrenamiento completo sin error | `metrics.json` presente, `train_loss` finito |
| A4 | Registro | `results/training-lora-v13-*.json` + `results/lora-v13-*.json` |

**Falsación honesta:** si A1 o A2 fallan, H1 se rechaza y el adaptador NO se
promociona (Regla 18: se declara el resultado negativo, no se re-entrena
sobre el mismo criterio).

## Configuración (fijada antes de lanzar)

- Modelo: `models/qwen2.5-coder-0.5b-instruct` (SHA-256 `model.safetensors`
  `f9523886…`, igual que v1–v12).
- Datos: `data/flywheel_v10_train.jsonl` (174) + `data/flywheel_v10_val.jsonl` (20).
- LoRA: r=16, α=32, dropout 0.05, todas las lineales, todas las capas.
- lr 1e-4, warmup 10, épocas 3, grad-accum 8, seq 512, batch 1, seed 42,
  early stopping paciencia 1 sobre eval_loss.
- Host: LAPTOP-VN949MV1, Windows 11, torch 2.15.0+cpu, 8 threads.
- Coste estimado: ~90–120 min CPU (v1–v12: 20 filas ≈ 640 s).

## Reproducción

```powershell
venv\Scripts\python.exe experiments/especializacion/train_lora.py `
  --train experiments/especializacion/data/flywheel_v10_train.jsonl `
  --val experiments/especializacion/data/flywheel_v10_val.jsonl `
  --epochs 3 --lr 1e-4 --warmup-steps 10 --grad-accum 8 --rank 16 --alpha 32 `
  --out experiments/especializacion/adapter-v13-flywheel
venv\Scripts\python.exe experiments/especializacion/eval_lora.py `
  --label v13-flywheel --adapter experiments/especializacion/adapter-v13-flywheel `
  --compare-to experiments/especializacion/results/lora-base.json `
  --out experiments/especializacion/results/lora-v13-flywheel.json
```
