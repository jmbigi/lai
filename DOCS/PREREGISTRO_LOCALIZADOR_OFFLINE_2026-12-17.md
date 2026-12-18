# Pre-registro — evaluación offline del localizador BM25 (2026-12-17)

**Reglas:** 12, 16, 17, 18.
**Requisito:** REQ-055.
**Estado:** protocolo y predicción escritos antes de ejecutar la medición.

## 1. Pregunta

¿El localizador BM25 (`lai locate`) recupera los archivos que toca el parche
gold de una incidencia SWE-bench, y una ponderación de términos de consulta
tomados de fragmentos de código mejora el ranking respecto al baseline?

Es el pendiente P2 de `DOCS/PENDIENTES_2026-12-15.md`: medir recall@k/MRR de
archivos gold antes de declarar cualquier utilidad del localizador.

## 2. Diseño

- **Muestra:** las 5 instancias ready de
  `swebench/data/instances.jsonl` con imagen Docker local preparada:
  `django__django-12209`, `sphinx-doc__sphinx-8595`, `sympy__sympy-20916`,
  `scikit-learn__scikit-learn-14141`, `pytest-dev__pytest-5809`.
  `n = 5` → todo resultado es **PRELIMINAR** (Regla 12), sin extrapolar.
- **Corpus:** repositorio en `/testbed` de cada imagen (commit base), extraído
  con `docker cp`; no se modifica.
- **Gold:** rutas tocadas por el campo `patch` de cada instancia (no
  `test_patch`). Se extraen de las cabeceras `diff --git a/... b/...`.
- **Comando:** `lai locate --query-file <problem_statement> --root <repo>
  --limit 5 --json` (binario debug recién compilado, `LAI_LOCALIZE` no aplica).
- **Métricas (nivel archivo):**
  - `hit@k` = 1 si alguna ruta gold aparece en el top-k;
  - `MRR` = `1 / rango del primer acierto gold` (0 si no aparece en top 5);
  - `recall@k` global = media de `hit@k` sobre las instancias;
  - se reportan conteos crudos y, si aplica, IC95 de Wilson para `hit@5`.
- Sin red, sin modelo, sin ajustes durante la corrida.

## 3. Hipótesis H1 (mejora)

**Mecanismo propuesto:** ponderación de términos de consulta por evidencia de
código. Los términos extraídos de fragmentos en backticks simples o bloques
cercados (`` `...` ``, ` ```...``` `) reciben peso 2.0 en la suma BM25; el
resto conserva peso 1.0. Justificación: en búsqueda de código, los
identificadores explícitos citados en el issue son señales de alta precisión
(Agentless, arXiv:2407.01489; búsqueda de código con identificadores y
BM25/BM25F, Robertson & Zaragoza 2009; Gandhi et al., arXiv:2502.07067).

**Predicción:** con el mecanismo activo en al menos 4/5 instancias,
`MRR(H1) > MRR(baseline)` y `hit@3(H1) >= hit@3(baseline)`.

**Falsación:** si `MRR(H1) <= MRR(baseline)` o `hit@3` empeora en cualquier
instancia, se refuta H1 y el cambio se revierte (no se deja por intuición).
Con `n = 5`, incluso si H1 se cumple, solo puede reportarse como **piloto
PRELIMINAR**, no como mejora general.

## 4. Límites

- `n = 5` repos de 5 proyectos; no es una muestra aleatoria de SWE-bench.
- Las imágenes se prepararon en 2026-11-26 y corresponden a 5 de 500
  instancias.
- Se mide localización de archivos a nivel top-5; no se mide línea exacta ni
  tasa de resolución SWE.
- El vocabulario de los issues puede favorecer a BM25; no se compara contra
  embeddings (no hay modelo de embeddings local en esta corrida).

## 5. Activación de H1 (registrada antes de implementar H1)

Se contó la evidencia de código en los 5 enunciados antes de escribir código:

| Instancia | Spans en backticks | Bloques cercados |
|---|---:|---:|
| django__django-12209 | 0 | 0 |
| pytest-dev__pytest-5809 | 9 | 0 |
| scikit-learn__scikit-learn-14141 | 0 | 0 |
| sphinx-doc__sphinx-8595 | 5 | 4 |
| sympy__sympy-20916 | 0 | 0 |

El mecanismo de H1 solo puede actuar en 2/5 instancias (< 4/5 exigido en la
predicción). Según la Regla 18 (equidad de hipótesis), **H1 no se evalúa**: no
recibe una prueba justa en esta muestra y no se implementa.

## 6. Baseline medido (n=5, PRELIMINAR)

Protocolo §2 ejecutado con el binario ya existente (sin cambios):

- `hit@1 = 1/5 = 0,200`; `hit@3 = 3/5 = 0,600`; `hit@5 = 3/5 = 0,600`
  (IC95 Wilson [0,231, 0,882]); `MRR = 0,367`.
- Rangos gold: django 2, pytest 1, scikit-learn 3, sphinx sin acierto,
  sympy sin acierto.
- Patrón observado en los tops: los archivos de test aparecen en el top-3 de
  4/5 instancias (p. ej. `tests/basic/tests.py` primero en django,
  `tests/test_ext_autodoc.py` primero en sphinx) mientras que el parche gold
  de SWE-bench es el parche de solución, separado del `test_patch`.

## 7. Hipótesis H2 (pre-registrada antes de implementar)

**Mecanismo propuesto:** prior de ruta: multiplicar el score BM25 por `0.5`
cuando el archivo pertenece a un directorio de tests (`tests/`, `test/`,
`testing/`) o su nombre sigue la convención de test (`test_*`, `*_test.py`,
`conftest.py`). No se excluyen archivos: un test con evidencia fuerte sigue
pudiendo aparecer.

**Justificación:** SWE-bench separa explícitamente `patch` (solución) de
`test_patch` (pruebas) en cada instancia (SWE-bench, arXiv:2310.06770); el
objetivo de localización para reparar es el archivo de producción. El marco
BM25 admite priors de campo/ruta (Robertson & Zaragoza 2009).

**Predicción:** `MRR(H2) > 0,367` y `hit@3(H2) >= 0,600`, con el mecanismo
activo en 5/5 instancias (todos los repos tienen archivos de test en el
corpus).

**Falsación:** si `MRR(H2) <= 0,367` o `hit@3(H2) < 0,600` en cualquier
instancia, H2 se refuta y el cambio se revierte. Aun cumpliéndose, con n=5
solo es un **piloto PRELIMINAR**, no una mejora general.
