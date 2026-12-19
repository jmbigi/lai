# Medición — Localizador BM25 offline ampliado n=40 (5 repos) con línea/hunk — 2026-12-19

**Categoría:** 1 — Comprensión del repositorio y contexto
**Reglas:** 10, 12, 18, 22, 24
**Alcance:** `scripts/evaluate_localizer.py` + `lai locate --json` sobre
snapshots reales de SWE-bench descargados desde GitHub archive en
`base_commit` (sin red durante la evaluación ni modelo; Regla 0).

## Objetivo

Ampliar la medición previa (n=30, 4 repos pequeños) más allá de esos repos y
**medir también línea/hunk**: el localizador ya devuelve `files[].lines =
[{line, preview}]` en `lai locate --json`, pero el evaluador solo medía nivel
archivo (hit@k/MRR). Se añadió extracción de gold de línea/hunk desde el
`patch` unified (`@@ ... +s,n @@`: líneas `+` como líneas nuevas cambiadas,
rangos de hunk por archivo; borrado puro usa el punto de inserción).

## Corpus y método

- Instancias: `swebench/data/instances.jsonl` (500 filas, 12 repos). Se
  seleccionaron **40 instancias (todas las disponibles) de 5 repos**:
  `pytest-dev/pytest` 19, `pylint-dev/pylint` 10, `psf/requests` 8,
  `mwaskom/seaborn` 2, `pallets/flask` 1.
- Descarga: `python scripts/fetch_localizer_corpus.py --instances
  swebench/data/instances.jsonl --repos pytest-dev/pytest psf/requests
  mwakom/seaborn pallets/flask pylint-dev/pylint --max-instances 40
  --repos-dir <dir> --manifest-out <man>` → **40/40 descargadas, 0 fallos**
  (~104 s).
- Evaluación: `python scripts/evaluate_localizer.py --instances
  swebench/data/instances.jsonl --repos-dir <dir> --json-out <json>` con
  `lai_rust/target/debug/lai` (2026-12-19 14:27) → **n=40, 0 errores** (~25 s,
  460 instancias sin snapshot local se omiten).
- Métricas nuevas: `line_hit@1`/`line_hit@5` (alguna línea candidata coincide
  con una línea gold `+`), `hunk_hit@5` (línea candidata dentro de un hunk
  gold), `line_recall` (líneas gold cubiertas / total gold).

## Resultados (2026-12-19)

| Métrica | n=30 previo (4 repos) | n=40 nuevo (5 repos) |
|---|---:|---:|
| hit@1 | — | 11/40 = 0,275 |
| hit@3 | — | 25/40 = 0,625 |
| **hit@5** | 22/30 = 0,733 [0,556–0,858] | **29/40 = 0,725** IC95 [0,572–0,839] |
| MRR | 0,433 | 0,455 |
| complete | 30/30 | 40/40 |
| **line_hit@1** | — | **1/40 = 0,025** |
| **line_hit@5** | — | **5/40 = 0,125** IC95 [0,055–0,261] |
| **hunk_hit@5** | — | **9/40 = 0,225** |
| **line_recall** | — | **0,038** |

Desglose por repo (hit@5 · line_hit@5 · hunk_hit@5 · line_recall):

| Repo | n | hit@5 | line_hit@5 | hunk_hit@5 | line_recall |
|---|---:|---:|---:|---:|---:|
| mwaskom/seaborn | 2 | 2/2 | 0/2 | 0/2 | 0,000 |
| psf/requests | 8 | 7/8 | 1/8 | 2/8 | 0,031 |
| pylint-dev/pylint | 10 | 7/10 | 1/10 | 2/10 | 0,006 |
| pytest-dev/pytest | 19 | 13/19 | 3/19 | 5/19 | 0,064 |
| pallets/flask | 1 | 0/1 | 0/1 | 0/1 | 0,000 |

- **Archivo**: el hit@5 se sostiene al ampliar a 40/5 repos (0,725 vs 0,733;
  IC solapados).
- **Línea/hunk (hallazgo honesto)**: muy bajo — solo 5/40 instancias tienen
  alguna línea candidata igual a una línea gold y 9/40 caen en un hunk; la
  recall de líneas es 0,038. El localizador BM25 actual es útil para acotar
  archivos, no líneas concretas.

## Evidencia de regresión

- `tests/test_evaluate_localizer.py` → **13 passed** (nuevos: parseo de
  `+`/hunks y borrado puro, métricas línea/hunk en stub, agregado con Wilson
  de `line_hit@5`, compatibilidad sin `lines` en el payload).
- `ruff check .` → OK (cambios Python).

## Límites honestos (por qué #1 sube 80→84)

- Subconjunto de SWE-bench: 40/500 instancias y 5/12 repos (sin
  django/sympy/sphinx/matplotlib/scikit-learn/astropy/xarray, los grandes).
- El corpus no se versiona (se descarga con el script; reproducible).
- El localizador sigue siendo BM25 léxico sin embeddings; las métricas de
  línea/hunk son débiles (línea candidata = top de líneas por archivo que
  devuelve el localizador, limit 5 archivos).
- Evaluación determinista de una sola corrida; sin validación externa.

## Archivos

- `scripts/evaluate_localizer.py` (métricas línea/hunk + parser gold)
- `tests/test_evaluate_localizer.py` (13 tests)
- `DOCS/PUNTAJES_PROGRAMACION_AUTONOMA.md` (fila #1 80→84 + historial)
- `DOCS/CAMBIOS_2026-12-18_REGLA26_MODELO_PEQUENO_INTELIGENTE.md` (Addendum 9)
