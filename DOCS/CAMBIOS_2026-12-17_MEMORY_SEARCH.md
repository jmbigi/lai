# Cambio 2026-12-17 — Búsqueda de memoria: límite real y registro de uso

**Reglas:** 10, 17 y 22.
**REQ:** REQ-040.
**Estado:** implementado y probado.

---

## 1. Problema

`MemoryStore::search` tenía dos defectos de personalización:

1. La SQL recuperaba `limit*20` candidatos para puntuar y, tras ordenar, **no
   truncaba** a `limit`: un `search(limit=5)` podía devolver hasta 100 entradas
   y contaminar el contexto.
2. No actualizaba `access_count` ni `last_accessed` de lo devuelto. La
   relevancia híbrida usa esos campos, así que el ranking siempre veía `count=0`
   y la memoria no aprendía de su propio uso.

## 2. Antes → después (fechado 2026-12-17)

| Estado | Comportamiento |
|---|---|
| Antes | `limit` ignorado (hasta 20×) y `access_count` congelado |
| Después | `results.truncate(limit.max(1))` y `access_count+1`/`last_accessed` para cada resultado devuelto |

## 3. Investigación aplicada (Regla 17)

- Park et al. (2023), *Generative Agents* (arXiv:2304.03442): la recuperación de
  memoria combina **recencia, importancia y relevancia**; sin registrar el uso,
  la recencia no puede actualizarse.
- Anderson & Schooler (1991), *Reflections of the environment in memory*: la
  frecuencia y la recencia de acceso son señales de disponibilidad; motiva
  registrar `access_count`/`last_accessed` en cada recuperación.

## 4. Funcionalidad

- `lai_rust/src/memory_store.rs`: truncado a `limit` y actualización de acceso
  de los resultados devueltos; error explícito si el UPDATE falla.
- Test `search_respects_limit_and_updates_access_stats`: 5 memorias, `search(2)`
  devuelve 2; la segunda búsqueda ve `access_count >= 1`.

## 5. Evidencia

| Comando | Resultado |
|---|---|
| `cargo test --lib memory_store::retrieval_tests` | **4/4 passed** |
| `cargo clippy --all-targets -- -D warnings` | OK |

## 6. Límites

- El UPDATE en lectura es un efecto lateral deliberado; en bases de solo lectura
  fallará y se reporta (no se silencia).
- No se ha medido el efecto en la tasa de resolución de `auto`; solo la
  corrección del ranking y del límite.
- La relevancia sigue siendo léxica (sin embeddings); `search_semantic` delega
  en la búsqueda por tokens.

## 7. Coste de reversión

Bajo: quitar el truncado y el UPDATE restaura el comportamiento anterior (con
los dos defectos medidos).

## 8. Autoría y uso de IA

Assisted-by: DeepSeek V4.1 Flash 1214 Free (opencode)
Revisado-por: pendiente de revisión humana