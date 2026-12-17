# Pre-registro — evaluador del localizador offline n≥30 (WP4, 2026-12-17)

**Reglas:** 12, 16, 17, 18.
**Requisito:** REQ-055.
**Estado:** escrito antes de descargar el corpus y medir.

## 1. Pregunta

¿El localizador BM25 (`lai locate`, con prior de ruta para tests) mantiene un
recall de archivos gold útil en una muestra de **n≥30** instancias reales de
SWE-bench Verified, y el bloque de prompt respeta el presupuesto de contexto?

## 2. Diseño

- **Muestra:** 30 instancias de `swebench/data/instances.jsonl` de repos
  pequeños: `pytest-dev/pytest`, `psf/requests`, `mwaskom/seaborn`,
  `pallets/flask` (se toman todas las disponibles hasta 30).
- **Snapshots:** descarga del código fuente en `base_commit` desde
  `https://github.com/<repo>/archive/<sha>.tar.gz` (público, sin API key ni
  inferencia); se verifica que el árbol extraído existe.
- **Gold:** rutas del campo `patch` (solución, no `test_patch`).
- **Comando por instancia:** `lai locate --query-file <problem_statement>
  --root <repo> --limit 5 --json`.
- **Métricas:** hit@1/3/5, MRR, IC95 Wilson de hit@5; se exige además
  `format_for_prompt(..., 3500)` con longitud ≤ 3500 en todas las muestras.
- Reproducible: `scripts/fetch_localizer_corpus.py` +
  `scripts/evaluate_localizer.py`.

## 3. Predicción

- hit@5 ≥ 0.60 (≥ 18/30).
- MRR ≥ 0.40.
- 100% de bloques de prompt dentro del cap de 3.500 caracteres.
- `complete=true` en todas las instancias (ninguna supera `max_files`).

## 4. Falsación

Si no se cumple hit@5, MRR o el cap, se documenta el resultado y **no** se
sube la nota; no se tuneará el localizador con esta misma muestra salvo
protocolo nuevo con split desarrollo/confirmación 15/15 pre-registrado.

## 5. Límites

- 30 instancias de 4 repos pequeños: muestra de disponibilidad, no aleatoria
  de SWE-bench Verified (500).
- Localización a nivel archivo (top-5), no de línea ni resolución SWE.
- Sin embeddings ni modelo; BM25 léxico + prior de ruta.
