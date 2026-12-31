# Medición parcial P5 — checkpoint-16 en 5 tareas (2026-12-24)

**Reglas:** 12, 15, 18, 22, 24, 26, 34.
**Categoría:** 14. **La nota no cambia.**
**Run:** `p5-ck16-partial-20261224`.
**Estado:** prueba **parcial y exploratoria**; no es la muestra de 29 ni una
medición de capacidad.

## 1. Qué se probó

- P5 se detuvo en el paso **23/144**; el último checkpoint disponible era
  `checkpoint-16` (adaptador parcial).
- Se convirtió a GGUF y se sirvió como `lai-p5-ck16:latest`.
- Se eligieron **5 tareas representativas**, una por repo:
  `django__django-11999`, `sympy__sympy-11618`,
  `sphinx-doc__sphinx-10323`, `matplotlib__matplotlib-13989`,
  `scikit-learn__scikit-learn-10297`.
- Arnés: Agentless block, sin pistas del oráculo, evaluación oficial.

## 2. Resultado

| Tarea | Parche | Resuelta |
|---|---|---:|
| django__django-11999 | 1.016 B | **No** |
| sympy__sympy-11618 | vacío | No |
| sphinx-doc__sphinx-10323 | vacío | No |
| matplotlib__matplotlib-13989 | vacío | No |
| scikit-learn__scikit-learn-10297 | 615 B | **No** |

- **0/5 resueltas**; 2 parches evaluados, 3 vacíos, 0 infraestructuras.
- No se calcula McNemar ni se compara con la puerta: n=5 y checkpoint
  temprano; no tiene potencia.

## 3. Lectura

- El checkpoint-16 **no muestra señal de resolución** en esta muestra pequeña.
- No prueba que P5 completo vaya a fallar: el adaptador estaba al ~11 % del
  entrenamiento y 5 tareas no representan las 29.
- Tampoco justifica declarar una mejora. **Categoría 14: 45/100.**
- Decisión: no reanudar automáticamente. El operador puede decidir continuar
  P5 hasta el final, parar aquí, o cambiar de camino; la ejecución gradual es
  opcional (Regla 34).

## 4. Evidencia

- `swebench/data/evaluation/p5-ck16-partial-20261224/report.{json,md}`
- `swebench/data/predictions/p5-ck16-partial-20261224.{jsonl,meta.json,config.json}`
- `experiments/swe_specialize_real/adapter_p5/trainer/checkpoint-16/`
- `experiments/swe_specialize_real/p5_ck16_adapter.gguf`

Assisted-by: DeepSeek V4.1 Flash (opencode)
Revisado-por: pendiente de revisión humana

## 5. Segunda prueba parcial (5 tareas adicionales)

Se repitió con otras 5 tareas, una por repo: `django__django-13417`,
`sympy__sympy-13877`, `sphinx-doc__sphinx-7454`,
`matplotlib__matplotlib-22719`, `scikit-learn__scikit-learn-12682`.

- **3 parches** generados, **2 vacíos**, **0/5 resueltas**.
- Acumulado de las dos pruebas: **10 tareas, 5 parches, 5 vacíos, 0 resueltas**.
- Sigue siendo un checkpoint temprano (16/144) y una muestra diagnóstica; no
  es la puerta de 29 ni evidencia de capacidad.
- **Categoría 14: 45/100.** No se reanuda automáticamente.

Evidencia: `swebench/data/evaluation/p5-ck16-partial2-20261224/report.{json,md}`.

## 6. Tercera prueba parcial (10 tareas adicionales)

Otras 10 tareas, dos por repo: django 14559/15814, sympy 16597/19346,
sphinx 8035/8593, matplotlib 23476/24870, scikit-learn 13439/14629.

- **6 parches**, **4 vacíos**, **0/10 resueltas**.
- Acumulado de las tres pruebas: **20 tareas, 11 parches, 9 vacíos, 0 resueltas**.
- Checkpoint-16 (16/144) sigue siendo temprano; el resultado es diagnóstico y
  no alcanza la puerta de 29 ni demuestra capacidad.
- **Categoría 14: 45/100.** No se reanuda automáticamente.

Evidencia: `swebench/data/evaluation/p5-ck16-partial3-20261224/report.{json,md}`.

## 7. Cierre de la muestra: 29/29 con checkpoint-16

Se completaron las 9 tareas restantes. Resultado global del checkpoint-16:

- **29 tareas intentadas**, **18 parches** evaluados, **11 vacíos**, **0 resueltas**.
- 0 infraestructuras.
- Sigue siendo un checkpoint temprano (16/144) y no es el P5 completo.
- Categoría 14: **45/100**. No se reanuda automáticamente.

Evidencia: `swebench/data/evaluation/p5-ck16-partial4-20261224/report.{json,md}`.
