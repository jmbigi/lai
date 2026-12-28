# Cambio — T2: mini-coder-1.7B con arnés bash local (2026-12-27)

**Reglas:** 10, 12, 13, 18, 22, 24, 34, 35.
**Alcance:** arnés de evaluación, modelo local y documentación; sin cambios de
tests del producto.

## Antes

- T1a–T1e: 3B adaptado + arneses edits/self-test; 0/6 en Dev6.
- No se había medido ningún modelo ≤3B con entrenamiento SWE nativo.

## Después

- `lai-mini-coder-1.7b:latest` (GGUF IQ4_NL, 1,7B, MIT, contexto 32k).
- Modo `bash_agent`: una orden bash por respuesta, 20 pasos, timeout 60 s,
  `/testbed`, sin tests ocultos.
- Dev6: **0/6 resueltas**, 5/6 parches, 0 infra.
  - `django-13417`: 2/2 F2P, pero P2P 0,911 (25 fallos) → casi-acierto.
  - 3 tareas dejaron archivos de test/repro en el parche; sphinx tocó `pom.xml`.
- Gate C falla; no n=29; **14 sigue en 45/100**.

## Evidencia

- `DOCS/MEDICION_T2_MINI_CODER_2026-12-27.md`
- `DOCS/PREREGISTRO_T2_MINI_CODER_2026-12-25.md`
- `swebench/data/predictions/t2-mini-coder-dev6.jsonl` (ignorado)
- `swebench/data/evaluation/t2-mini-coder-dev6/report.json`

## Verificación

- `python3 -m py_compile swebench/agentless_repair.py` → OK.
- `ruff check swebench/agentless_repair.py` → OK.
- `python3 -m pytest swebench/test_run_eval.py -q` → 73 passed.
- Evaluación oficial `swebench/evaluate.py` → report.json.

Assisted-by: DeepSeek V4.1 Flash (opencode)
Revisado-por: pendiente de revisión humana
