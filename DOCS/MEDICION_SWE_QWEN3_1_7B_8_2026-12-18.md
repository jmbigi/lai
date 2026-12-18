# Medición: SWE con qwen3:1.7b (≤3B), 8 instancias (2026-12-18)

**Pre-registro:** `DOCS/PREREGISTRO_SWE_QWEN3_1_7B_8_2026-12-18.md`.
**Reglas:** 12, 13, 14, 18, 19, 21, 22, 24, 26. **REQ-061. Categorías 14/12.**
**Registro:** `retry8-qwen3-1.7b-sub8-20261218` (autoritativa).
**Etiqueta:** PRELIMINAR (n=8).

---

## 1. Intervención

Mismas 8 instancias, mismo arnés y binario, **contexto real 16384** verificado en
`/api/ps`, cambiando solo el modelo: `qwen3:1.7b` (≤3B, Ollama/GPU) en lugar de
`qwen2.5-coder:7b`.

## 2. Resultado

| Modelo | Parches evaluables | Resueltas | Placeholders | Infra |
|---|---:|---:|---:|---:|
| `qwen2.5-coder:7b` (ctx 16k) | 1/8 | 0/8 | 0/8 | 0 |
| **`qwen3:1.7b` (ctx 16k)** | **4/8** | **0/8** | **0/8** | 0 |

Parches: `pytest-dev__pytest-5809` (445 B), `astropy__astropy-12907` (675 B),
`astropy__astropy-13236` (1241 B), `sphinx-doc__sphinx-8595` (715 B). Los cuatro
`evaluated`, ninguno resuelto.

Wilson de resolución: 0/8 = **[0 – 32,4] %** (cota superior ≈3/n).

## 3. Contraste con las hipótesis

| Hipótesis | Veredicto |
|---|---|
| H-Q1: ≥1 parche evaluable | **Se cumple** (4/8) |
| H-Q2: no peor que el 7b (1/8) | **Se cumple y mejora** (4× más parches) |
| H-Q3: ¿resuelve? | **No** (0/8) |

## 4. Lectura honesta

1. **El modelo ≤3B produce más parches que el 7b** en este arnés y conjunto
   (4/8 vs 1/8), sin placeholders. Es consistente con su ventaja sintética
   (28/32 vs 31/32: casi empatan) y con que el 7b se enreda en reparaciones
   largas.
2. **Ninguno resuelve.** Cuatro parches evaluables y cero verdes significa que
   el contenido del parche no satisface los tests. El cuello sigue siendo la
   corrección, no la generación de un diff.
3. n=8 es PRELIMINAR; un parche acertado habría dado 12,5 % [1,6–45] %, así que
   no se descarta que con más instancias aparezca alguno. No se extrapola.
4. Esto **no sube la nota 14** (sigue 45): la condición es resolución medida con
   denominador, no producción de parches.

## 5. Decisión y siguiente paso

- Se documenta como **mejora de mecanismo** (4× parches con un modelo 4× menor)
  y se registra en el histórico.
- Siguiente intervención con más probabilidad de mover la nota: **reparación
  determinista del parche** (validar sintaxis y aplicar solo hunks que compilen)
  o **localización a nivel de hunk** con el test del issue como guía; el modelo
  ya genera el diff.
- Alternativa de escalada: 7b con la misma reparación determinista para separar
  «modelo» de «reparación».

## 6. Límites

- n=8 PRELIMINAR, muestra por disponibilidad, comparación entre modelos no
  pareada por instancia.
- `qwen3:1.7b` es de razonamiento: parte del presupuesto va en pensamiento (no
  se usó `LAI_OLLAMA_THINK=0` para no cambiar dos variables).
- El archivo de predicciones contiene filas de corridas anteriores; la fila
  autoritativa de esta campaña es la del subconjunto de 8
  (`retry8-qwen3-1.7b-sub8-20261218`). La fila del archivo completo (35 filas)
  queda registrada con nota explícita para trazabilidad, no como resultado.

## 7. Reproducir

```bash
OLLAMA_CONTEXT_LENGTH=16384 ollama serve   # verificar /api/ps
python3 swebench/run_eval.py --instance django__django-12209 \
  --instance pytest-dev__pytest-5809 --instance scikit-learn__scikit-learn-14141 \
  --instance astropy__astropy-12907 --instance astropy__astropy-13033 \
  --instance astropy__astropy-13236 --instance sphinx-doc__sphinx-8595 \
  --instance sympy__sympy-20916 --model qwen3:1.7b \
  --max-iterations 10 --timeout 1800 --context-window 16384 --keep-going --force
python3 swebench/evaluate.py --predictions swebench/data/predictions/qwen3_1.7b.jsonl \
  --instance django__django-12209,pytest-dev__pytest-5809,scikit-learn__scikit-learn-14141,astropy__astropy-12907,astropy__astropy-13033,astropy__astropy-13236,sphinx-doc__sphinx-8595,sympy__sympy-20916 \
  --run-id retry8-qwen3-1.7b-sub8-20261218 --timeout 1800 --keep-going --force
```

---

Assisted-by: DeepSeek V4.1 Flash (refuseless) — agente; revisión humana
pendiente. Inferencia y evaluación 100 % locales.
