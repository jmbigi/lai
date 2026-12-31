# Medición T1c: feedback de tests públicos para reparar regresiones (2026-12-25)

**Reglas:** 0, 12, 13, 15, 17, 18, 22, 24, 26, 34, 35.
**Categoría 14:** **45/100 — sin cambio.** Gate C de T1c no superado.

## 1. Pregunta y pre-registro

¿Usar el fallo de los tests públicos como **feedback de reparación** después de
la selección de T1b convierte algún casi-acierto de Dev6 en una tarea resuelta
(≥2/6), sin tests ocultos y sin corregir manualmente el parche del modelo?

Pre-registro: `DOCS/PREREGISTRO_T1C_2026-12-25.md`.

## 2. Implementación

- `edits_multi` de T1b + `LAI_AGENTLESS_REPAIR_ROUNDS=2`.
- Tras seleccionar el candidato, si los tests públicos fallan (`status=1`), se
  pasa el fallo al modelo y se le pide un JSON `{old,new}` mínimo.
- `old` debe aparecer exactamente una vez en el archivo actual; `new` debe
  compilar. Solo se edita el archivo objetivo; nunca tests.
- Hasta 2 rondas; se para si los tests públicos pasan o no hay señal.
- No se usaron `FAIL_TO_PASS`, `PASS_TO_PASS`, `test_patch`, parche gold ni
  tests ocultos. No se corrigió ningún parche a mano.

## 3. Resultado Dev6

| Instancia | Parche | Resuelta | F2P | P2P | Reparación |
|---|---:|---:|---:|---:|---|
| `django__django-13417` | 479 B | **no** | 0/2 | 278/280 | `NO_MATCH` en ronda 1 |
| `django__django-15814` | 785 B | **no** | 0/1 | 29/29 | sin tests públicos |
| `matplotlib__matplotlib-13989` | 920 B | **no** | 0/1 | 405/411 | tests públicos pasan; sin feedback |
| `scikit-learn__scikit-learn-10297` | 0 B | **no** | — | — | 3 candidatos vacíos |
| `sphinx-doc__sphinx-10323` | 827 B | **no** | 0/1 | 20/40 | 2 rondas aplicadas; sigue fallando |
| `sympy__sympy-11618` | 953 B | **no** | 0/1 | 3/4 | 2 rondas aplicadas; sigue fallando |

Resumen oficial:

- **0/6 resueltas** (0 %; n=6, PRELIMINAR).
- **5/6 con parche no vacío** (T1b: 6/6; T1a: 4/6).
- 0 errores de infraestructura; 0 tests editados.
- La reparación con tests públicos **no convirtió** ningún casi-acierto en
  resolución. En `django-13417`, además, la selección de T1c eligió un
  candidato distinto que perdió los 2/2 F2P que T1b había logrado.

Informe: `swebench/data/evaluation/t1c-edits-repair-dev6/report.json`.

## 4. Decisión

Gate C-T1c exigía **≥2/6 resueltas**. El resultado es **0/6** → **falla**.
Por el pre-registro:

- **no se ejecuta** n=29;
- T1c se cierra como negativo;
- **14 sigue en 45/100**;
- no se repite el mismo adaptador ni el mismo arnés sin un mecanismo nuevo.

## 5. Diagnóstico

1. **Los tests públicos no son el test del issue.** Reparar contra ellos puede
   mejorar el P2P local sin tocar el `FAIL_TO_PASS` oculto; en sphinx/sympy se
   aplicaron 2 rondas y el F2P siguió en 0/1.
2. **La selección de candidatos es inestable.** T1c eligió para django-13417
   un candidato sin F2P, mientras T1b había elegido uno con 2/2 F2P. La
   selección por tests públicos no ordena por corrección semántica.
3. **El techo sigue siendo la comprensión del issue y la edición semántica**,
   no la cantidad de parches ni el feedback de tests públicos.
4. Coincide con `arXiv:2612.30224`: sin un oráculo fiel, la selección y el
   feedback de ejecución no bastan para un agente pequeño.

## 6. Coste y siguiente decisión

- T1c: ~4 min de agente + ~1,5 min de evaluación. Sin coste cloud en
  inferencia.
- No hay una estrategia ≤3B publicada y reproducible que garantice ≥6/29.
- Antes de otro intento se debe pre-registrar un mecanismo distinto; no se
  repite T1a/T1b/T1c tal cual.
- Si no se invierte en un mecanismo nuevo, **14 se queda en 45**.

## 7. Evidencia

- `DOCS/PREREGISTRO_T1C_2026-12-25.md`
- `swebench/data/predictions/t1c-edits-repair-dev6.jsonl` (ignorado por git)
- `swebench/data/evaluation/t1c-edits-repair-dev6/report.json`
- `swebench/data/logs/t1c-edits-repair-dev6/*.log`
- `experiments/calibration_ladder/t1c_dev6.log`, `t1c_eval.log`

Assisted-by: DeepSeek V4.1 Flash (opencode)
Revisado-por: pendiente de revisión humana
