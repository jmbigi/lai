# Resultados medidos — LoRA r=16 en CPU

Evidencia versionada del experimento de especialización del 2026-12-10. Los
pesos del adaptador **no** se versionan (35 MB); se regeneran con
`train_lora.py` y se identifican por SHA-256.

| Archivo | Contenido |
|---|---|
| `training-lora-r16.json` | Métricas de entrenamiento: configuración, pérdida, runtime, RSS, hashes |
| `lora-base.json` | Evaluación del modelo base: 12 tareas heldout + control de olvido |
| `lora-r16.json` | Evaluación del adaptador y comparación McNemar contra la base |

Procedencia:

- Modelo base: `Qwen/Qwen2.5-Coder-0.5B-Instruct`.
- SHA-256 del `model.safetensors`:
  `f9523886352217ded3aeeef552b381af79d568c6d49a4b9e423288cea56b0a44`.
- Dataset: `experiments/especializacion/data/train.jsonl` (20 ejemplos),
  SHA-256 `5d0a802eaa97f47a5e480634500ad53792b270f5d45f2870cca19f724dd6637c`.
- Adaptador: `adapter_model.safetensors`, SHA-256
  `e831ad4a6c5d5f44d53cecd8ad1673bac94def5c1b9201d1875717cb7c1fe190`.
- Pre-registro: `DOCS/PREREGISTRO_LORA_2026-12-10.md`.
- Registro de cambios: `DOCS/CAMBIOS_2026-12-10_LOWEND.md`.

Reproducción:

```powershell
py -3.12 -m venv venv
.\venv\Scripts\python.exe -m pip install `
  --extra-index-url https://download.pytorch.org/whl/cpu `
  -r experiments/especializacion/requirements-train.txt
hf.exe download Qwen/Qwen2.5-Coder-0.5B-Instruct `
  --local-dir models/qwen2.5-coder-0.5b-instruct
.\venv\Scripts\python.exe experiments/especializacion/train_lora.py `
  --epochs 3 --out experiments/especializacion/adapter-lora-r16
.\venv\Scripts\python.exe experiments/especializacion/eval_lora.py `
  --label base --out experiments/especializacion/results/lora-base.json
.\venv\Scripts\python.exe experiments/especializacion/eval_lora.py `
  --label lora-r16 --adapter experiments/especializacion/adapter-lora-r16 `
  --compare-to experiments/especializacion/results/lora-base.json `
  --out experiments/especializacion/results/lora-r16.json
```

Los resultados son **PRELIMINARES** (`n=12`); no se extrapolan a capacidad
general ni a SWE-bench.
