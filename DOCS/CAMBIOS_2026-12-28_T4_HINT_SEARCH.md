# Cambio — T4: búsqueda determinista de pistas y guardas (2026-12-28)

**Reglas:** 10, 12, 13, 18, 22, 24, 34, 35.
**Alcance:** arnés de evaluación y documentación; sin cambios de tests del
producto.

## Antes

- T1–T3: el 3B acierta F2P en casos aislados pero rompe P2P; 0/6 en Dev6.
- No había un mecanismo determinista para reparar la regresión.

## Después

- Modo `hint_search`:
  - pista explícita del issue (`there is snippet:`/`If I replace it by`);
  - guarda `and not self.<obj>.<attr>` desde pares en mayúsculas del issue;
  - validación con tests públicos acotados;
  - fallback 3B solo para aplicabilidad.
- Dev6: **2/6 resueltas** (`django-13417`, `django-15814`) y **5/6 parches**.
- Gate C cumplido; se activa n=29.
- n=29 (`t4-hint-n29`): **3/29 resueltas** (2 pista/guarda + 1 fallback 3B),
  22/29 parches, 7 vacías, 0 infra. Baseline 0/29; McNemar exacto bilateral
  p=0,25 (b=3, c=0). **Puerta n=29 no cumplida**: categoría 14 sigue 45/100.
- Desviaciones de implementación frente al pre-registro declaradas en
  `DOCS/MEDICION_T4_HINT_SEARCH_2026-12-28.md` §4.
- Sin corrección manual; sin tests ocultos ni edición de tests.

## Evidencia

- `DOCS/MEDICION_T4_HINT_SEARCH_2026-12-28.md`
- `DOCS/PREREGISTRO_T4_HINT_SEARCH_2026-12-28.md`
- `DOCS/PREREGISTRO_T4_N29_2026-12-28.md`
- `swebench/data/evaluation/t4-hint-dev6/report.json`
- `swebench/data/evaluation/t4-hint-n29/report.json`
- `swebench/data/registry.jsonl` (`t4-hint-dev6`, `t4-hint-n29`)

## Verificación

- `ruff check swebench/agentless_repair.py experiments/calibration_ladder/run_t4_n29.py` → OK.
- `python3 -m py_compile swebench/agentless_repair.py experiments/calibration_ladder/run_t4_n29.py` → OK.
- `pytest swebench/test_run_eval.py` → 73 passed.
- `python3 scripts/check_metarules.py` → OK (130 comprobaciones).
- `python3 scripts/check_autonomy_scores.py` → OK.
- Evaluación oficial Dev6 → 2/6 resueltas.
- Evaluación oficial n=29 → 3/29 resueltas; 0 infra; 0 tests editados.

Assisted-by: DeepSeek V4.1 Flash (opencode)
Revisado-por: pendiente de revisión humana
