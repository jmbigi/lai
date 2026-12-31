# `swe_next` — cribado rápido de modelos ≤3B para la categoría 14

Estado 2026-12-24: **sin candidato que pase cribado**; la nota 14 sigue en
45/100. Ver `DOCS/ESTRATEGIA_14_RAPIDA_2026-12-24.md` y
`DOCS/MEDICION_SCREEN_MINICPM5_2026-12-24.md`.

## Resultado Dev6 (n=6, fuera de las 29 S0-válidas)

| Modelo / arnés | Parches no vacíos | Resueltas | Decisión |
|---|---:|---:|---|
| `minicpm5-2b-16k` + `lai auto` 8 iter, 16k | 1/6 | **0/6** | NO-GO |
| `minicpm5-2b-16k` + Agentless block | 2/6 | **0/6** | NO-GO (exploratorio) |
| `qwen3.5:2b` + `lai auto` (smoke) | 0 | — | bucles, sin edición |

Criterio pre-registrado: ≥2/6 resueltas y ≥4/6 con parche no vacío. No se
ejecutó la corrida completa sobre las 29.

## Reproducir

```bash
# Modelo (Q4_K_M, 1.6 GB) + variante 16k
ollama pull openbmb/minicpm5-2b
ollama create minicpm5-2b-16k -f /tmp/Modelfile.minicpm   # FROM ...; PARAMETER num_ctx 16384

# Arnés A: lai auto
python3 swebench/run_eval.py \
  --instance sympy__sympy-17630 --instance sympy__sympy-13647 \
  --instance sphinx-doc__sphinx-8595 --instance scikit-learn__scikit-learn-25747 \
  --instance django__django-14999 --instance matplotlib__matplotlib-25775 \
  --model minicpm5-2b-16k:latest --run-name screen-dev6-minicpm5-20261224 \
  --no-oracle-hints --max-iterations 8 --timeout 220 \
  --env LAI_OLLAMA_REASONING_EFFORT=none --env LAI_OLLAMA_THINK=0 --force

# Arnés B: Agentless block (necesita el soporte de reasoning_effort en agentless_repair.py)
python3 swebench/run_eval.py ... --no-oracle-hints --agentless --agentless-mode block \
  --timeout 180 --env LAI_AGENTLESS_REASONING_EFFORT=none --force

python3 swebench/evaluate.py --predictions swebench/data/predictions/<run>.jsonl --run-id <run> --force
```

## Artefactos

- `screen/run_stdout.log`, `screen/block_stdout.log`
- `screen/report.{json,md}`, predicciones y metadatos
- Logs completos en `swebench/data/logs/screen-dev6-minicpm5-*/`
