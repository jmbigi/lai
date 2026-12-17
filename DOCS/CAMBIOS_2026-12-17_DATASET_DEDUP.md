# Cambio 2026-12-17 — Deduplicado real en el pipeline de datos

**Reglas:** 10, 17, 18 y 22.
**Origen:** `dataset_pipeline.rs` declaraba `deduplicate_exact` y
`deduplicate_fuzzy` en `QualityFilters`, pero **no los aplicaba**.
**Estado:** implementado y probado.

---

## 1. Problema

El pipeline de datos anunciaba deduplicado exacto y aproximado (comentario
«simhash») y exponía `fuzzy_threshold`, pero `apply_quality_filters` solo
filtraba por longitud, repetición, tokens especiales, idioma y calidad. Las
muestras duplicadas llegaban al entrenamiento y sesgaban el adaptador.

## 2. Antes → después (fechado 2026-12-17)

| Estado | Comportamiento |
|---|---|
| Antes | Flags ignorados; duplicados exactos y casi duplicados se conservaban |
| Después | Dedup exacto (contenido normalizado) + SimHash de 64 bits sobre shingles de 3 palabras; se elimina si la distancia de Hamming ≤ `(1 − fuzzy_threshold)·64` |

Con `fuzzy_threshold=0.85` el umbral es de 10 bits; es una decisión de diseño
documentada, no una medición de calidad de modelo.

## 3. Investigación aplicada (Regla 17)

- Charikar (2002), *Similarity Estimation Techniques from Rounding Algorithms*:
  SimHash y distancia de Hamming para similitud aproximada.
- Lee et al. (2022), *Deduplicating Training Data Makes Language Models Better*
  (ACL): el deduplicado de entrenamiento reduce memorización y mejora la
  generalización; motiva aplicar los flags en vez de solo declararlos.
- Regla 19: la base de datos de entrenamiento debe ser trazable y de calidad.

## 4. Funcionalidad

- `lai_rust/src/dataset_pipeline.rs`: `simhash64`, `deduplicate_samples` y su
  llamada en `apply_quality_filters`; contador de duplicados eliminados.
- Tests: `simhash_separates_near_and_far_texts` y
  `dedup_removes_exact_and_near_duplicates` (exacto + aproximado, y flags
  desactivados).

## 5. Evidencia

| Comando | Resultado |
|---|---|
| `cargo test --lib dataset_pipeline::tests` | **4/4 passed** |
| `cargo clippy --all-targets -- -D warnings` | OK |

Los tests verifican que dos textos casi iguales quedan a ≤10 bits y dos
distintos a >10, y que el pipeline elimina 2 de 4 muestras (exacta + cercana)
sin tocar la distinta.

## 6. Límites

- SimHash es probabilístico; textos muy cortos (menos de 3 palabras) producen
  un solo shingle.
- El umbral 0.85 (10 bits) puede ser laxo; no se ha medido su efecto en la
  tasa de resolución del adaptador.
- No hay dedup semántico (embeddings) ni comparación contra el conjunto de
  evaluación.
- No se ejecutó un entrenamiento nuevo; el cambio es de calidad de datos.

## 7. Siguiente paso (no implementado)

- Medir en un corpus real: duplicados eliminados, tokens ahorrados y efecto en
  la pérdida de validación con un pre-registro. Ajustar el umbral con datos, no
  por intuición.

## 8. Autoría y uso de IA

Assisted-by: DeepSeek V4.1 Flash 1214 Free (opencode)
Revisado-por: pendiente de revisión humana