# Resultados medidos — LoRA r=16 en CPU

Evidencia versionada del experimento de especialización del 2026-12-10. Los
pesos del adaptador **no** se versionan (35 MB); se regeneran con
`train_lora.py` y se identifican por SHA-256.

| Archivo | Contenido |
|---|---|
| `training-lora-r16.json` | Métricas de entrenamiento: configuración, pérdida, runtime, RSS, hashes |
| `lora-base.json` | Evaluación del modelo base: 12 tareas heldout + control de olvido |
| `lora-r16.json` | Evaluación del adaptador y comparación McNemar contra la base |
| `training-lora-v13-flywheel.json` | v13 (2027-01-01): métricas de entrenamiento sobre `flywheel_v10_train.jsonl` (174 filas, lr 1e-4, 3 épocas) |
| `lora-base-20261231.json` | v13: evaluación base del mismo día (11/12 heldout, control 27/100) |
| `lora-v13-flywheel.json` | v13: evaluación del adaptador y comparación McNemar vs base (11/12 = 11/12, gained 1/lost 1, p=1,0) |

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

## Regla 39 — suite held-out de generalización (2027-01-02)

`regla39-generalizacion-v15.json` versiona la ejecución preregistrada
(`DOCS/PREREGISTRO_REGLA39_GENERALIZACION_2027-01-02.md`) de la suite de 4
pares/8 pasos (`experiments/especializacion/regla39_suite_generalizacion.json`)
con `adapter-v15-stop` (sha256 `1d693a34…`) sobre base
`qwen2.5-coder-0.5b-instruct`, arnés `lai auto --no-native-tools`, loopback y
CPU. Resultado honesto: **NO_CUMPLE** — 3/4 pares (Wilson 95 % [0.3006,
0.9544]) y 7/8 pasos ([0.5291, 0.9776]), PRELIMINAR n<30; fallo en `suma` edit
(el `edit` dejó `print('3 + 3')` en vez de `3 + 3 = 6`). Script:
`scripts/check_regla39_suite.py`; los logs/workspaces viven en
`regla39_tmp_20270102T185231Z/` (gitignored). Los `iterations` quedaron `null`
por limitación del parser de logs, sin efecto en el veredicto.

**Fix de arnés (2027-01-02, Regla 38)**: el fallo `suma` también expuso que
`edit` aceptaba un `old_string` recortado (`print('2 + 2')` vs
`print('2 + 2 = 4')`) por fuzzy fallback con umbral 0.92 (JW 0.9556). Se subió
`FUZZY_EDIT_THRESHOLD` a 0.97 en `lai_rust/src/tools.rs`, con test
`edit_rejects_truncated_literal_fuzzy_match_regression_suma` demostrado
falla-antes/pasa-después. La reevaluación de la suite v15 con el binario
corregido (`20270102T195241Z`) se versiona como
`regla39-generalizacion-v15-postfix.json`: **NO_CUMPLE** — 3/4 pares
(Wilson 95 % [0.3006, 0.9544]) y 7/8 pasos ([0.5291, 0.9776]), PRELIMINAR.
El score no cambia, pero `suma` edit ya no corrompe el archivo: el `edit`
recortado es rechazado 4 veces con pista exacta (similitud 96 %), el archivo
queda con `print('2 + 2 = 4')` y `auto` sale exit 1; el modelo no se recupera
del error. El resultado negativo original se conserva.
