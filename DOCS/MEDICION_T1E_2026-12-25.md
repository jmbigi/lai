# Medición T1e: consolidación de varios self-tests (2026-12-25)

**Reglas:** 0, 12, 13, 15, 17, 18, 22, 24, 26, 34, 35.
**Categoría 14:** **45/100 — sin cambio.** Gate C de T1e no superado.

## 1. Pregunta y pre-registro

¿Consolidar 3 self-tests independientes generados desde el issue y ordenar los
candidatos por cuántos pasan mejora la selección de T1d y alcanza ≥2/6 en Dev6
sin tests ocultos?

Pre-registro: `DOCS/PREREGISTRO_T1E_2026-12-25.md`.

## 2. Implementación

- `edits_multi` con `LAI_AGENTLESS_SELFTEST=aggregate`.
- 3 self-tests por tarea (`seed/temperature` = 7/0.2, 8/0.5, 9/0.8); solo se
  conservan los que fallan antes del parche.
- Para cada candidato se ejecutan todos los self-tests conservados; la
  puntuación prioriza cuántos pasa, luego tests públicos y menor diff.
- Sin `FAIL_TO_PASS`, `PASS_TO_PASS`, `test_patch`, gold ni tests ocultos.
- No se editaron tests del repo; los self-tests viven en `/tmp`; no se corrigió
  a mano ningún parche.

## 3. Resultado Dev6

| Instancia | Parche | Resuelta | F2P | P2P | Self-tests |
|---|---:|---:|---:|---:|---|
| `django__django-13417` | 409 B | **no** | 0/2 | 277/280 | 3 reproducen; 0/3 pasados |
| `django__django-15814` | 806 B | **no** | 0/1 | 29/29 | 3 reproducen; 0/3 pasados |
| `matplotlib__matplotlib-13989` | 920 B | **no** | 0/1 | 405/411 | 3 reproducen; 0/3 pasados |
| `scikit-learn__scikit-learn-10297` | 0 B | **no** | — | — | 3 reproducen; 3 candidatos vacíos |
| `sphinx-doc__sphinx-10323` | 560 B | **no** | 0/1 | 20/40 | 3 reproducen; 0/3 pasados |
| `sympy__sympy-11618` | 337 B | **no** | 0/1 | 3/4 | 3 reproducen; 0/3 pasados |

Resumen oficial:

- **0/6 resueltas** (0 %; n=6, PRELIMINAR).
- **5/6 parches**, 1 vacía, 0 infra.
- La consolidación de 3 self-tests **no cambió** la selección: ningún candidato
  pasó ninguno de los tests generados.
- 0 tests editados.

Informe: `swebench/data/evaluation/t1e-edits-aggregate-dev6/report.json`.

## 4. Decisión

Gate C-T1e exigía ≥2/6 resueltas. El resultado es **0/6** → **falla**.
No se ejecuta n=29; **14 sigue en 45/100**. La línea de self-tests se cierra.

## 5. Diagnóstico

1. **El problema no es la cantidad de self-tests, sino su calidad.** Los tres
   reproducen el fallo, pero ninguno describe la corrección que el modelo puede
   producir.
2. CodeFuse-Agent (2026) ya advertía **35,7 %** de falsa confianza con
   self-tests de un rollout; aquí la consolidación no rescata la señal.
3. La selección por self-tests no sustituye el F2P oculto. El cuello es la
   corrección semántica del parche y la comprensión del issue.
4. Se cierra T1a–T1e como la línea de arneses sobre el 3B adaptado; el siguiente
   paso es cambiar de modelo/variable (T2) o de datos, no repetir self-tests.

## 6. Evidencia

- `DOCS/PREREGISTRO_T1E_2026-12-25.md`
- `swebench/data/predictions/t1e-edits-aggregate-dev6.jsonl` (ignorado por git)
- `swebench/data/evaluation/t1e-edits-aggregate-dev6/report.json`
- `swebench/data/logs/t1e-edits-aggregate-dev6/*.log`
- `experiments/calibration_ladder/t1e_dev6.log`, `t1e_eval.log`

Assisted-by: DeepSeek V4.1 Flash (opencode)
Revisado-por: pendiente de revisión humana
