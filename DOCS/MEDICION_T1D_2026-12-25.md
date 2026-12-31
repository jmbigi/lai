# Medición T1d: self-test generado desde el issue (2026-12-25)

**Reglas:** 0, 12, 13, 15, 17, 18, 22, 24, 26, 34, 35.
**Categoría 14:** **45/100 — sin cambio.** Gate C de T1d no superado.

## 1. Pregunta y pre-registro

¿Un test de reproducción escrito por el modelo a partir del issue, que falla
antes del parche, permite seleccionar un candidato que resuelva ≥2/6 en Dev6
sin tests ocultos?

Pre-registro: `DOCS/PREREGISTRO_T1D_2026-12-25.md`.

## 2. Implementación

- `edits_multi` con `LAI_AGENTLESS_SELFTEST=1`.
- El modelo escribe `/tmp/lai_selftest.py` desde el issue, el bloque actual y
  los bloques Python públicos del enunciado.
- Solo se conserva el self-test si **falla antes** del parche (`status=1`).
  Si pasa, no compila o da error, se descarta.
- Para cada uno de los 3 candidatos de T1b se ejecuta self-test + tests
  públicos; se puntúa y se elige el mejor.
- Sin `FAIL_TO_PASS`, `PASS_TO_PASS`, `test_patch`, gold ni tests ocultos.
- No se editaron tests del repo; el self-test vive en `/tmp` y no forma parte
  del parche. No se corrigió a mano ningún parche.

## 3. Resultado Dev6

| Instancia | Parche | Resuelta | F2P | P2P | Self-test |
|---|---:|---:|---:|---:|---|
| `django__django-13417` | 409 B | **no** | 0/2 | 277/280 | reproducía; ningún candidato lo pasó |
| `django__django-15814` | 785 B | **no** | 0/1 | 29/29 | reproducía; ningún candidato lo pasó |
| `matplotlib__matplotlib-13989` | 920 B | **no** | 0/1 | 405/411 | reproducía; ningún candidato lo pasó |
| `scikit-learn__scikit-learn-10297` | 0 B | **no** | — | — | 3 candidatos vacíos |
| `sphinx-doc__sphinx-10323` | 0 B | **no** | — | — | 3 candidatos vacíos |
| `sympy__sympy-11618` | 337 B | **no** | 0/1 | 3/4 | reproducía; ningún candidato lo pasó |

Resumen oficial:

- **0/6 resueltas** (0 %; n=6, PRELIMINAR).
- **4/6 parches**, 2 vacías, 0 infra.
- El self-test **sí reprodujo** en 4 tareas, pero **ningún candidato lo hizo
  pasar**; la selección cayó al fallback y el resultado fue igual que T1a en
  resolución.
- 0 tests editados.

Informe: `swebench/data/evaluation/t1d-edits-selftest-dev6/report.json`.

## 4. Decisión

Gate C-T1d exigía ≥2/6 resueltas. El resultado es **0/6** → **falla**.
No se ejecuta n=29; **14 sigue en 45/100**.

## 5. Diagnóstico

1. **Un self-test generado por el 3B no es un oráculo fiable.** Reproduce el
   fallo, pero es demasiado específico o incorrecto; ningún parche candidato lo
   satisface.
2. CodeFuse-Agent (2026) midió que **35,7 %** de las instancias con self-tests
   fallan ground-truth aunque el agente crea que pasan; un solo self-test es
   una señal débil.
3. La selección por self-test no puede sustituir el F2P oculto; el cuello sigue
   siendo la corrección semántica del parche.
4. T1e (consolidar 3 self-tests) se pre-registró como siguiente prueba; si
   también falla, se cierra la línea de self-tests.

## 6. Evidencia

- `DOCS/PREREGISTRO_T1D_2026-12-25.md`
- `swebench/data/predictions/t1d-edits-selftest-dev6.jsonl` (ignorado por git)
- `swebench/data/evaluation/t1d-edits-selftest-dev6/report.json`
- `swebench/data/logs/t1d-edits-selftest-dev6/*.log`
- `experiments/calibration_ladder/t1d_dev6.log`, `t1d_eval.log`

Assisted-by: DeepSeek V4.1 Flash (opencode)
Revisado-por: pendiente de revisión humana
