# Medición LoRA v13 (flywheel_v10, CPU) — 2027-01-01

**Pre-registro congelado:** `DOCS/PREREGISTRO_LORA_V13_2026-12-31.md`
**Reglas aplicables:** 10 (registro antes/después), 12 (estimación
PRELIMINAR), 17/25 (fuentes), 18 (equidad de hipótesis), 19 (pipeline local
≤3B), 22 (evidencia verificable), 34 (ejecución gradual opcional).
**Estado:** completado — criterios A1–A4 **cumplidos**; resultado honesto:
**empate 11/12 = 11/12** con canje de una tarea, sin mejora neta de
capacidad pero sin regresión neta (y pérdida reducida frente a v1–v3).

---

## Resumen ejecutivo

Adaptador LoRA r=16 entrenado en CPU local (Windows 11, torch 2.15.0+cpu,
8 threads) sobre `flywheel_v10_train.jsonl` (174 filas, 8,7× el `train.jsonl`
de 20 filas de v1–v12), lr 1e-4, 3 épocas, warmup 10, grad-accum 8, seed 42.

| Medición | Base (sin adaptador) | v13-flywheel | Delta |
|---|---|---|---|
| Tareas heldout (id) | 11/12 (Wilson 95 % 64,6–98,5 %) | 11/12 (64,6–98,5 %) | 0 |
| Ocultos (control de olvido) | 11/12 | 11/12 | 0 |
| Control de olvido n=100 | 27/100 = 27,0 % | 27/100 = 27,0 % | 0 pp |
| McNemar pareado (id) | — | gained 1 / lost 1, p = 1,0 | sin significancia |

Canje observado: gana `transpose` (base fallaba), pierde `caesar` (base
acertaba). Tras v1–v3/local (adaptador 8–9/12, gained 0, lost 2–3), v13
recupera la paridad con el base: **lost 1 vs lost 2–3**. `train_loss` final
0,1645; `eval_loss` desciende en las 3 épocas (0,0861 → 0,0792 → 0,0730).

---

## Datos y configuración (fijada antes de ejecutar)

- Modelo: `models/qwen2.5-coder-0.5b-instruct`, `model.safetensors`
  SHA-256 `f9523886352217ded3aeeef552b381af79d568c6d49a4b9e423288cea56b0a44`
  (idéntico a v1–v12).
- Train: `experiments/especializacion/data/flywheel_v10_train.jsonl` (174
  filas, SHA-256 `740ae86a39a184d645cd428afa12b83419a4d3b4ebe6f07393e64b83d19fd64f`).
- Val: `experiments/especializacion/data/flywheel_v10_val.jsonl` (20 filas).
- LoRA: r=16, α=32, dropout 0,05, todas las lineales (q/k/v/o/gate/up/down),
  todas las capas; 8 798 208 / 502 830 976 parámetros entrenables (1,75 %).
- Entrenamiento: lr 1e-4, warmup 10, épocas 3, grad-accum 8, batch 1,
  max_seq_len 512, seed 42, threads 8, gradient checkpointing ON.
- Adaptador resultante: `experiments/especializacion/adapter-v13-flywheel`
  (gitignored), `adapter_sha256` = `494ed50ddd32de284c673b62ba80badccdc5205cb237e7e6bd7596a76adb33c2`.
- Decodificación eval: greedy (`do_sample=false`), `max_new_tokens=256`,
  float32, 8 threads.

### Nota de ejecución (Regla 18)

El primer lanzamiento en background murió interrumpido (~59/66 pasos) sin
escribir `metrics.json`; sus checkpoints parciales se renombraron y **no se
usaron como evidencia** (Regla 34: un checkpoint parcial no es evidencia de
capacidad). El pipeline completo se re-ejecutó desde cero con la **misma
configuración congelada** del pre-registro (sin resume, sin cambios de
criterio ni de hiperparámetros). Early stopping (paciencia 1) no se disparó:
`eval_loss` mejoró en cada época; el entrenamiento completó las 3 épocas.

---

## Criterios A1–A4 del pre-registro (veredicto)

| # | Criterio | Umbral | Observado | Veredicto |
|---|---|---|---|---|
| A1 | Tareas id no pierden más de las que ganan | `gained ≥ lost` (McNemar p ≥ 0,05) | gained 1 (`transpose`), lost 1 (`caesar`), McNemar p = 1,0 | **CUMPLE** |
| A2 | Ocultos (control de olvido) | `hidden_gained ≥ hidden_lost` | 1 ≥ 1 (hidden_mcnemar_p = 1,0) | **CUMPLE** |
| A3 | Entrenamiento completo sin error | `metrics.json` presente, `train_loss` finito | `training-lora-v13-flywheel.json` presente; `train_loss` = 0,164527 | **CUMPLE** |
| A4 | Registro | `results/training-lora-v13-*.json` + `results/lora-v13-*.json` | `results/training-lora-v13-flywheel.json` + `results/lora-v13-flywheel.json` (y `lora-base-20261231.json`) | **CUMPLE** |

**Predicción pre-registrada:** `current_passed ≥ base_passed − 1` y
`gained ≥ lost` → 11 ≥ 10 y 1 ≥ 1: **CUMPLE**.

**Falsación:** A1/A2 no fallaron → H1 **no se rechaza**. El adaptador no se
declara mejora neta de capacidad (empate 11 = 11, control sin cambio): se
declara **no-regresión validada** y reducción de pérdida frente a v1–v3.

---

## Resultados detallados

### Heldout id (12 tareas, mismas que v1–v12)

- Base `base-20261231`: 11/12, Wilson 95 % [0,6461, 0,9851], hidden 11/12.
- v13-flywheel: 11/12, Wilson 95 % [0,6461, 0,9851], hidden 11/12.
- Pares discordantes: `transpose` base=false → current=true;
  `caesar` base=true → current=false. McNemar exacto bilateral p = 1,0
  (id y oculto).
- Tareas: binary_search, caesar, count_vowels, fib, gcd, is_anagram,
  rotate, safe_div, sum_even, title_case, transpose, unique_sorted.

### Control de olvido (n=100, opción múltiple 4 opciones)

- Base: 27/100 = 27,0 %, Wilson 95 % [19,3 %, 36,4 %].
- v13: 27/100 = 27,0 %, Wilson 95 % [19,3 %, 36,4 %]; delta 0,0 pp;
  McNemar p = 1,0 (0 discordantes a favor de current).

### Entrenamiento

- `train_runtime_s`: 5434,2 s (1 h 30 min 34 s); 66/66 pasos (102,2 s/it
  medio); `train_loss`: 0,1645275; `eval_loss`: 0,08606 (ép. 1), 0,07923
  (ép. 2), 0,07304 (ép. 3).
- Pico RSS: 2850,2 MB. `log_history` completo en el JSON de entrenamiento.

---

## Archivos de evidencia (versionados)

- `experiments/especializacion/results/training-lora-v13-flywheel.json`
- `experiments/especializacion/results/lora-base-20261231.json`
- `experiments/especializacion/results/lora-v13-flywheel.json`
- Pre-registro: `DOCS/PREREGISTRO_LORA_V13_2026-12-31.md`

Reproducción (mismos comandos del pre-registro; adaptador gitignored, se
regenera):

```powershell
venv\Scripts\python.exe experiments/especializacion/train_lora.py `
  --train experiments/especializacion/data/flywheel_v10_train.jsonl `
  --val experiments/especializacion/data/flywheel_v10_val.jsonl `
  --epochs 3 --lr 1e-4 --warmup-steps 10 --grad-accum 8 --rank 16 --alpha 32 `
  --out experiments/especializacion/adapter-v13-flywheel
venv\Scripts\python.exe experiments/especializacion/eval_lora.py `
  --label base-20261231 --out experiments/especializacion/results/lora-base-20261231.json
venv\Scripts\python.exe experiments/especializacion/eval_lora.py `
  --label v13-flywheel --adapter experiments/especializacion/adapter-v13-flywheel `
  --compare-to experiments/especializacion/results/lora-base-20261231.json `
  --out experiments/especializacion/results/lora-v13-flywheel.json
```

---

## Antes / después (Regla 10/22)

| Antes (v1–v3 / local-20261229) | Después (v13-flywheel) |
|---|---|
| Corpus 20 filas, lr variable, 8–9/12 heldout | Corpus 174 filas, lr 1e-4, 11/12 heldout |
| gained 0, lost 2–3 vs base 11/12 | gained 1, lost 1 vs base 11/12 |
| `train_loss` no registrado de forma comparable | `train_loss` 0,1645 finito; eval_loss ↓ en 3 épocas |
| Sin criterios congelados | A1–A4 congelados y cumplidos, con falsación declarada |

---

## Limitaciones (Regla 12/24)

- **PRELIMINAR**: n=12 tareas heldout (Wilson 95 % 64,6–98,5 %); n=100 en
  control; un solo seed, un solo host (LAPTOP-VN949MV1, CPU), un solo
  evaluador (`eval_lora.py`, greedy).
- **No es mejora neta de capacidad**: empate 11/12; el canje
  `transpose`↔`caesar` no es significativo (McNemar p = 1,0). No se
  extrapola a SWE-bench ni a capacidad general (Regla 12).
- **Sin GPU / sin cloud**: CPU fp32, torch 2.15.0+cpu, sin API keys
  (Regla 0).
- Adaptador no versionado (35 MB, gitignored); reproducible con los
  comandos anteriores.

---

## Fuentes externas (Reglas 17/25)

(Usadas como contexto, no como resultados propios; mismas del pre-registro
y de `DOCS/MEDICION_V12_LOCAL_2026-12-31.md`.)

1. Biderman et al. 2024, "LoRA Learns Less and Forgets Less", TMLR /
   arXiv:2405.09673v2 (EE. UU.): LoRA regulariza/olvida menos, r=16 aprende
   menos, lr LoRA mayor; medir aprendizaje y olvido.
2. HF PEFT LoRA docs, `https://huggingface.co/docs/peft/main/en/conceptual_guides/lora`:
   escala alpha/√r (rsLoRA), DoRA; ratio alpha=r recomendado.
3. Schulman et al. 2025, "LoRA Without Regret" (HF TRL docs,
   `https://huggingface.co/docs/trl/en/lora_without_regret`): LoRA en todas
   las matrices (MLP+atención), lr ~10× full FT, rank suficiente.

---

## Conclusión

Hipótesis pre-registrada H1 **no rechazada** (criterios A1–A4 cumplidos):
el adaptador v13 no regresa frente al base en heldout id (11 = 11) ni en
ocultos (11 = 11) ni en el control de olvido (27 = 27), y reduce la pérdida
de las corridas v1–v3 (lost 1 frente a 2–3). Resultado honesto: paridad
validada, **sin mejora neta** de capacidad; cualquier afirmación superior
exigiría n mayor y nuevo pre-registro.

---

Assisted-by: mimo-v2.6-flash (token-plan-sgp)
