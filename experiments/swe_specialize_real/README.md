# Especialización SWE real 3B (P4, 2026-12-24)

Piloto autorizado por el operador: entrenar un adaptador QLoRA sobre
**parches gold reales** del split `train` de SWE-bench y evaluarlo pareado
contra el baseline local.

## Estado

- Datos: **328 train / 82 val**; repos `conan-io/conan`, `celery/celery`,
  `docker/compose` (disjuntos de la muestra de evaluación).
- Pre-registro: `DOCS/PREREGISTRO_SWE_REAL_3B_2026-12-24.md` (RP-2026-012).
- Entrenamiento: Qwen2.5-3B-Instruct + QLoRA NF4 r16/α32, 2 épocas,
  `max_seq_len` 1536 (2048 dio OOM en 8 GB), seed 42.
- Evaluación prevista: `--agentless --agentless-mode block`, 29 tareas
  S0-válidas, oráculo oculto, red `none`.
- **Resultado (2026-12-24): 0/29**; 20 parches evaluados, 9 vacíos; control
  base + block **0/29** (18 parches, 11 vacíos); 0 ganancias, 0 regresiones.
  La especialización no transfiere en este piloto. **14 sigue en 45.**
  Detalle: `DOCS/MEDICION_SWE_REAL_3B_2026-12-24.md`.

## Pipeline reproducible

```bash
# 1. Datos crudos del split train (una vez; sin dependencia de cloud en runtime)
python3 experiments/swe_specialize_real/collect_train.py

# 2. Clones locales de repos (disjuntos de la evaluación)
mkdir -p experiments/swe_specialize_real/repos
git clone https://github.com/conan-io/conan.git experiments/swe_specialize_real/repos/conan
git clone https://github.com/celery/celery.git experiments/swe_specialize_real/repos/celery
git clone https://github.com/docker/compose.git experiments/swe_specialize_real/repos/compose

# 3. Pares prompt/completion con hashes
python3 experiments/swe_specialize_real/build_dataset.py

# 4. Entrenamiento (fallback 1536 tras OOM a 2048)
PYTORCH_CUDA_ALLOC_CONF=expandable_segments:True \
python3 experiments/especializacion/train_lora.py \
  --model /home/kubuntu/models/hf/Qwen2.5-3B-Instruct \
  --train experiments/swe_specialize_real/train.jsonl \
  --val experiments/swe_specialize_real/val.jsonl \
  --out experiments/swe_specialize_real/adapter \
  --epochs 2 --rank 16 --alpha 32 --lr 2e-4 \
  --max-seq-len 1536 --grad-accum 8 --device cuda --load-in-4bit \
  --eval-batch-size 1 --seed 42
```

## Controles

- No se usa ningún `test_patch`, test oculto ni gold de la muestra de
  evaluación.
- Se excluyen los 500 `instance_id` de `swebench/data/instances.jsonl`.
- Los repos de entrenamiento son disjuntos de django/sympy/sphinx/matplotlib/
  scikit-learn.
- Split determinista 80/20, seed 42; hashes en `dataset.meta.json`.
- Si el adaptador no supera la puerta, se publica el negativo y no se cambia
  la nota.

## Calidad de datos

- Auditoría: `python3 experiments/swe_specialize_real/audit_p5_data.py` →
  `p5_data_audit.json`.
- Plan de mejora de datos/etapas previas:
  `DOCS/PLAN_MEJORA_DATOS_14_2026-12-24.md` (contexto AST, tests públicos,
  negativos duros, estratificación y prueba rápida).

## Artefactos

- `raw_train.jsonl`, `raw_train.meta.json`
- `train.jsonl`, `val.jsonl`, `dataset.meta.json`
- `adapter/` (métricas y pesos LoRA)
- `repos/` (clones locales; no se versionan)

Assisted-by: DeepSeek V4.1 Flash (opencode)
Revisado-por: pendiente de revisión humana
