# Pre-registro — retrieval de memoria n=32 y fix de candidatos SQL (WP6, 2026-12-17)

**Reglas:** 12, 15, 16, 17, 18.
**Requisito:** REQ-040 / REQ-054 (categoría 11, nota 60).
**Estado:** escrito antes de implementar y medir.

## 1. Pregunta

¿El ranking de `MemoryStore::search` recupera la memoria relevante cuando hay
muchas memorias con mayor confianza que no coinciden con la consulta, y qué
calidad tiene la recuperación en una batería etiquetada de n=32 consultas?

## 2. Bug candidato (a confirmar con test)

`search()` selecciona candidatos en SQL con
`ORDER BY confidence DESC, last_accessed DESC LIMIT limit*20` y solo después
puntúa por tokens. Una memoria relevante con confianza menor puede quedar
fuera del top de candidatos y no ser recuperada.

**Mecanismo propuesto:** seleccionar candidatos por coincidencia de tokens (o
límite amplio sin sesgo de confianza) y puntuar en Rust; mantener el `limit`
final y el registro de uso.

## 3. Diseño y métricas

- Batería `lai_rust/tests/memory_retrieval_battery.rs` con **n=32 consultas**
  y memorias etiquetadas (ES/EN; distintos tipos, tags, fechas, aceptada/
  rechazada, invalidadas y distractores de confianza alta).
- Baseline: código actual (se espera fallo reproducible en los casos de
  menor confianza si el bug existe).
- Métricas: Recall@3 (¿está la memoria gold en top-3?), MRR, entradas
  invalidadas excluidas.
- **Mecanismo activo:** el test del bug debe fallar con el código anterior y
  pasar tras el fix.

## 4. Predicción

- Baseline: al menos 1 caso del benchmark no recupera la memoria gold por el
  sesgo de candidatos (se reporta el número real medido).
- Tras el fix: Recall@3 ≥ 0.90 (≥ 29/32) y MRR ≥ 0.70.
- Las memorias invalidadas no aparecen en resultados por defecto.

## 5. Falsación

Si el bug no se reproduce, no se atribuye mejora por ese mecanismo; si tras
el fix no se cumple Recall@3/MRR, se documenta y no se sube la nota.

## 6. Límites

- Batería sintética escrita por el autor; mide recuperación, no mejora de
  resolución con un LLM.
- Sin modelo local real no se ejecuta A/B de `auto` con/sin memoria; por el
  techo honesto la nota sube como máximo a 65 y sigue <70 con la limitación
  declarada.
- Fuentes: Generative Agents arXiv:2304.03442 (relevancia/recencia/
  importancia); LongMemEval arXiv:2410.10813 (evaluación de memoria).
