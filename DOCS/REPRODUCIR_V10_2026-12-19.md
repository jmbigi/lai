# Reproducir v10 (0,5B con 8 estilos) — comandos y huellas

**Fecha:** 2026-12-19. **Reglas:** 10, 14, 15, 19, 22, 24. **REQ-013/REQ-060.**
Todo local: profesor `qwen2.5-coder:7b` en Ollama (`127.0.0.1:11434`), alumno
`Qwen2.5-0.5B-Instruct`, LoRA con `experiments/especializacion/train_lora.py`,
inferencia con `llama-server`. Ningún servicio cloud.

## 0. Requisitos

- `/home/kubuntu/models/hf/Qwen2.5-0.5B-Instruct`
- `/home/kubuntu/models/gguf/qwen2.5-0.5b-instruct-q4_k_m.gguf`
- `llama.cpp` con `llama-server` y `convert_lora_to_gguf.py`
- Ollama con `qwen2.5-coder:7b`, **sin** un modelo cargado en GPU durante el
  entrenamiento ni la evaluación (provoca OOM y timeouts; ver §5)
- `OLLAMA_CONTEXT_LENGTH=16384` en el servicio de Ollama

## 1. Generar el flywheel (profesor local, rejection sampling)

```bash
python3 scripts/data_flywheel.py --bank --per-family 4 --n 200 \
  --seed 20261222 --out experiments/especializacion/data/flywheel_v10.jsonl
# salida esperada: aceptadas 194/200, 49 familias, 8 estilos
sha256sum experiments/especializacion/data/flywheel_v10.jsonl
# b351b513509c0c27c92a3bfe4f53df303368c31f90dcf2771bed9e87b80e6070
```

Los 8 estilos están en `make_bank_task` y son **disjuntos** de los 5 de
`canary_L1` (assert en el propio script y comprobación en
`scripts/build_agentic_canary_l2.py`).

## 2. Split por familia y dataset combinado

```bash
python3 - <<'PY'
import json, random
from pathlib import Path
rows=[json.loads(l) for l in open('experiments/especializacion/data/flywheel_v10.jsonl')]
fams=sorted({r['family'] for r in rows}); rng=random.Random(20261222)
val=set(rng.sample(fams,5))
tr=[r for r in rows if r['family'] not in val]; va=[r for r in rows if r['family'] in val]
Path('experiments/especializacion/data/flywheel_v10_train.jsonl').write_text("".join(json.dumps(r,ensure_ascii=False)+"\n" for r in tr))
Path('experiments/especializacion/data/flywheel_v10_val.jsonl').write_text("".join(json.dumps(r,ensure_ascii=False)+"\n" for r in va))
base=['experiments/especializacion/data/toolcall_curated_v7.jsonl',
      'experiments/especializacion/data/transcripts_v4_train.jsonl',
      'experiments/especializacion/data/create_transcripts_v6.jsonl']
out=Path('/tmp/user/1000/opencode/v10_combined.jsonl')
with out.open('w') as fh:
    for p in base: fh.writelines(open(p).readlines())
    for r in tr: fh.write(json.dumps(r,ensure_ascii=False)+"\n")
print('filas', sum(1 for _ in open(out)), 'val', len(va))
PY
# filas 996, val 20
sha256sum /tmp/user/1000/opencode/v10_combined.jsonl
# d141380ecbb64632e2c14f421ffed7ca7e2464f3cea2c425e962a96af3f1372e
```

## 3. Entrenar (LoRA r16, early stopping por familia)

```bash
curl -s http://127.0.0.1:11434/api/generate \
  -d '{"model":"qwen2.5-coder:7b","keep_alive":0}' >/dev/null   # liberar GPU
OLLAMA_NUM_PARALLEL=1 \
PYTORCH_CUDA_ALLOC_CONF=expandable_segments:True \
python3 experiments/especializacion/train_lora.py \
  --model /home/kubuntu/models/hf/Qwen2.5-0.5B-Instruct \
  --train /tmp/user/1000/opencode/v10_combined.jsonl \
  --val experiments/especializacion/data/flywheel_v10_val.jsonl \
  --out experiments/especializacion/out/toolcall_agentic_v10 \
  --epochs 4 --lr 5e-5 --rank 16 --alpha 32 \
  --max-seq-len 256 --grad-accum 8 --seed 42 --device cuda
# métricas esperadas: samples=996, train_loss≈0,105, early stop en la época 2
sha256sum experiments/especializacion/out/toolcall_agentic_v10/adapter_model.safetensors
# 01d96f8fb034844365994288abf4c4df3978480b4df42a060cf84561bc175c57
```

## 4. Convertir y servir

```bash
python3 /home/kubuntu/llama.cpp/convert_lora_to_gguf.py \
  experiments/especializacion/out/toolcall_agentic_v10 \
  --base /home/kubuntu/models/hf/Qwen2.5-0.5B-Instruct \
  --outfile /tmp/user/1000/opencode/adapter_v10/v10_seed42.gguf --outtype f16
# sha256 f78f1a9c6a91a592a801eeb45b47efb9853363a5a8cd3d9b16801799d8e40b6f

/home/kubuntu/llama.cpp/build/bin/llama-server \
  -m /home/kubuntu/models/gguf/qwen2.5-0.5b-instruct-q4_k_m.gguf \
  --lora /tmp/user/1000/opencode/adapter_v10/v10_seed42.gguf \
  --port 18082 --ctx-size 8192 --jinja --alias v10-0.5b
```

## 5. Evaluar (preflight obligatorio)

```bash
python3 scripts/agentic_ab.py --tasks experiments/agentic_ab/canary_L1.json \
  --base-url-adapted http://127.0.0.1:18082/v1 --model-adapted v10-0.5b \
  --preflight 4 --parallel-pairs 2 \
  --json-out experiments/agentic_ab/runs/L1-base-vs-v10-seed42b.json
python3 scripts/agentic_ab.py --tasks experiments/agentic_ab/canary_L2.json \
  --base-url-adapted http://127.0.0.1:18082/v1 --model-adapted v10-0.5b \
  --preflight 4 --parallel-pairs 2 \
  --json-out experiments/agentic_ab/runs/L2-base-vs-v10-seed42.json
python3 scripts/ood_confirm.py \
  experiments/agentic_ab/runs/L1-base-vs-v10-seed42b.json \
  experiments/agentic_ab/runs/L2-base-vs-v10-seed42.json
```

El arnés **aborta antes de medir** si un endpoint no responde o no sirve el
alias (`check_endpoint`), y **aborta la corrida** si >35 % de los trials agotan
el timeout (`--max-timeout-rate`, por defecto 0,35). Ambos guards existen por dos
corridas reales invalidadas el 2026-12-19: brazo base caído (0/96 en 0,06 s) y
Ollama 7B ocupando la GPU (todos los trials a 180 s). Esas corridas se conservan
marcadas `INVALIDO` y no entran en ningún cálculo.

## 6. Reproducir los bancos de test

```bash
python3 scripts/build_agentic_canary_v3.py   # familias CANARY (ID/OOD por familia)
python3 scripts/build_agentic_canary_l1.py   # 5 estilos nuevos
python3 scripts/build_agentic_canary_l2.py   # CANARY2 + 5 estilos nuevos
python3 scripts/validate_agentic_ab_tasks.py --canary3
python3 scripts/validate_agentic_ab_tasks.py --l1
python3 scripts/validate_agentic_ab_tasks.py --l2
```

## 7. Coste medido

| Paso | Tiempo |
|---|---|
| Flywheel 200 tareas (profesor 7B local) | ~1 h 50 min |
| Entrenamiento (4 épocas, early stop) | 438 s |
| Conversión LoRA → GGUF | ~1 min |
| Evaluación L1/L2 (96 tareas, 2 pares en paralelo) | 40–60 min cada set |

---

Assisted-by: DeepSeek V4.1 Flash (refuseless) — agente; revisión humana pendiente.

## 8. Repetir con las 3 semillas pre-registradas

Repetir §3–§5 cambiando `--seed 42` por `--seed 43` y `--seed 44` (mismos datos,
mismos hiperparámetros, misma conversión y mismo comando de evaluación, con
`--json-out .../L2-base-vs-v10-seed43.json` y `...seed44.json`). Después:

```bash
python3 scripts/seed_variance.py \
  experiments/agentic_ab/runs/L2-base-vs-v10-seed42.json \
  experiments/agentic_ab/runs/L2-base-vs-v10-seed43.json \
  experiments/agentic_ab/runs/L2-base-vs-v10-seed44.json
# esperado: +15,6 / +15,6 / +10,4 pp; 3/3 con McNemar p<0,05;
# media +13,9 pp, sd 3,0 pp
```

Control ID (familias vistas, no OOD):

```bash
python3 scripts/agentic_ab.py --tasks experiments/agentic_ab/tasks_v1.json \
  --base-url-adapted http://127.0.0.1:18082/v1 --model-adapted v10-0.5b \
  --preflight 4 --parallel-pairs 2 \
  --json-out experiments/agentic_ab/runs/ID-tasks_v1-base-vs-v10-seed42.json
# esperado: base 3/32 vs v10 11/32, McNemar p=0,0078
```
