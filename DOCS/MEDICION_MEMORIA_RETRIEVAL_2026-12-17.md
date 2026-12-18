# Medición — retrieval de memoria n=32 y fix SQL (WP6) — 2026-12-17

**Reglas:** 12, 15, 17, 18, 22. **Requisito:** REQ-040 / REQ-054 (categoría 11, 60→65).

## Bug reproducido (baseline)

`MemoryStore::search` ordenaba candidatos SQL por `confidence DESC,
last_accessed DESC LIMIT limit*20` antes de puntuar por solapamiento de tokens.
En la batería `lai_rust/tests/memory_retrieval_battery.rs` (n=32 consultas; 65
distractores de confianza 0.30 por tema y una memoria gold de confianza 0.10):

```
memoria n=32: recall@3=0.000 (0/32) MRR=0.000 missing=[0..31]
```

La memoria relevante nunca se puntuaba por quedar fuera de los 60 candidatos.

## Fix

Se elimina el corte por confianza/limit en SQL: se recuperan todos los
candidatos que coinciden por token, se puntúan en Rust con
`compute_relevance_score` y se trunca a `limit` al final (manteniendo el
registro de `access_count`/`last_accessed` y la exclusión de invalidadas).

## Resultado tras el fix (comando real)

`cargo test --test memory_retrieval_battery -- --nocapture`:

```
memoria n=32: recall@3=1.000 (32/32) MRR=1.000 missing=[]
test result: ok. 2 passed; 0 failed
```

## Predicción pre-registrada

Recall@3 ≥0,90 y MRR ≥0,70 tras reproducir el fallo: **cumple** (1,000 / 1,000).
`invalidated_memories_are_excluded_by_default` sigue en verde.

## Límites y decisión de nota

- Batería sintética del autor; mide recuperación, no resolución con LLM.
- Sin modelo local real no se ejecuta A/B de `auto` con/sin memoria; la nota
  sube 60→65 (banda 61–79, evidencia parcial) y **sigue <70** con la limitación
  declarada. Queda pre-registro/arnés listo para la campaña real.

## Fuentes

Generative Agents arXiv:2304.03442; LongMemEval arXiv:2410.10813.
