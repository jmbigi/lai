# Medición T1b: candidatos múltiples y selección por tests públicos (2026-12-25)

**Reglas:** 0, 12, 13, 15, 17, 18, 22, 24, 26, 34, 35.
**Categoría 14:** **45/100 — sin cambio.** Gate C de T1b no superado.

## 1. Pregunta y pre-registro

¿Tres candidatos del 3B local, seleccionados por tests públicos existentes
(sin tests ocultos, sin `test_patch`, sin `FAIL_TO_PASS`), resuelven ≥2/6 en
Dev6 frente a 0/6 de T1a-E8?

Pre-registro: `DOCS/PREREGISTRO_T1B_2026-12-25.md`.

## 2. Implementación

- Modo `edits_multi` en `swebench/agentless_repair.py`.
- Tres candidatos por tarea: `(temperature, seed)` = `(0.0,42)`, `(0.4,43)`,
  `(0.8,44)`, hasta 3 ediciones cada uno.
- Selección por tests públicos que mencionan la función/clase objetivo:
  - Django: `tests/runtests.py --settings=test_sqlite`.
  - Resto: `pytest -q -x`.
  - Timeout 75 s; `status=0` pasa, `status=1` falla, `status=2` sin
    señal/timeout.
- Orden de selección: pasa > sin señal > falla; empate por menor diff.
- No se usaron tests ocultos, `test_patch`, parche gold ni `LAI_TEST_CMD`.
- No se modificaron tests; todos los parches tocan solo código fuente.

## 3. Resultado Dev6

| Instancia | Parche | Resuelta | F2P | P2P | Selección |
|---|---:|---:|---:|---:|---|
| `django__django-13417` | 542 B | **no** | **2/2** | 253/280 | candidato 0, tests públicos fallan |
| `django__django-15814` | 861 B | **no** | 0/1 | 29/29 | candidato 0, sin tests |
| `matplotlib__matplotlib-13989` | 920 B | **no** | 0/1 | 405/411 | candidato 0, tests públicos pasan |
| `scikit-learn__scikit-learn-10297` | 884 B | **no** | 0/1 | 28/28 | candidato 2, tests públicos pasan |
| `sphinx-doc__sphinx-10323` | 721 B | **no** | 0/1 | 22/40 | candidato 1, tests públicos fallan |
| `sympy__sympy-11618` | 337 B | **no** | 0/1 | 3/4 | candidato 0, tests públicos fallan |

Resumen oficial:

- **0/6 resueltas** (0 %; n=6, PRELIMINAR).
- **6/6 con parche no vacío** (mejora sobre 4/6 de T1a-E8).
- 0 errores de infraestructura; 0 tests editados.
- `django__django-13417` es un **casi-acierto**: resuelve los 2 tests F2P, pero
  rompe 27 tests P2P. La selección pública no encontró un candidato que
  preservara P2P.

Informe: `swebench/data/evaluation/t1b-edits-multi-dev6/report.json`.

## 4. Decisión

Gate C-T1b exigía **≥2/6 resueltas**. El resultado es **0/6** → **falla**.
Por el pre-registro:

- **no se ejecuta** n=29;
- T1b se cierra como negativo;
- **14 sigue en 45/100**;
- no se repite el mismo adaptador ni el mismo modo sin cambios de mecanismo.

## 5. Diagnóstico

1. **Más parches no es más resolución.** T1b subió la cobertura de parches de
   4/6 a 6/6, pero ningún parche resolvió. La selección por tests públicos no
   puede ver el `FAIL_TO_PASS` oculto y, en dos tareas, aceptó parches que
   pasaban los tests públicos pero no corregían el bug.
2. **El casi-acierto de django-13417 muestra el cuello real:** el modelo puede
   producir un parche que satisface el test del issue, pero rompe regresiones.
   Falta un bucle que use el fallo de los tests públicos como **feedback** para
   reparar la regresión, no solo para seleccionar.
3. **Sphinx y sympy** también rompen P2P (22/40 y 3/4), señal de que el modelo
   generaliza mal fuera de la función mutada.
4. El resultado es coherente con `arXiv:2612.30224`: los agentes pequeños
   fallan sobre todo en la edición; seleccionar sin un oráculo fiel no basta.

## 6. Coste y siguiente hipótesis

- T1b: ~3 min de agente + ~1 min de evaluación; 3 candidatos por tarea.
- Siguiente hipótesis **T1c** (no ejecutada): usar el fallo de los tests
  públicos como **feedback de reparación** después de la selección, con un
  presupuesto acotado de 2–3 rondas y la misma prohibición de tests ocultos.
  Puerta: Dev6 ≥2/6 y ≥4/6 parches; si pasa, n=29.
- Sin esa inversión, **14 se queda en 45**. No hay un camino corto comprobado
  para un ≤3B.

## 7. Evidencia

- `DOCS/PREREGISTRO_T1B_2026-12-25.md`
- `swebench/data/predictions/t1b-edits-multi-dev6.jsonl` (ignorado por git)
- `swebench/data/evaluation/t1b-edits-multi-dev6/report.json`
- `swebench/data/logs/t1b-edits-multi-dev6/*.log`
- `experiments/calibration_ladder/t1b_dev6.log`, `t1b_eval.log`

Assisted-by: DeepSeek V4.1 Flash (opencode)
Revisado-por: pendiente de revisión humana
