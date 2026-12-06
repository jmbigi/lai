# Hybrid RAG y presupuesto de contexto

**Módulo:** `lai_rust/src/context_budget.rs`
**Vigente desde:** 2026-12-06
**Estado:** implementado y con tests unitarios (ver §6).

Este documento describe cómo LAI decide qué historial conserva antes de cada
llamada al modelo. No describe un sistema RAG vectorial: es un presupuesto de
contexto con puntuación semántica ligera por *feature hashing*.

---

## 1. Problema

Los modelos locales corren con ventanas de 8k–32k tokens. Un bucle de agente
que nunca recorta el historial expulsa la tarea original y el modelo empieza a
responder preguntas en vez de editar código. En el piloto del 2026-11-26, el
`read_file` de un archivo grande consumía la ventana entera.

El recorte no puede borrar mensajes: cada resultado de herramienta (`tool`)
debe seguir emparejado con su `tool_call_id` o el protocolo de *function
calling* se rompe. Por eso se **elide** el contenido, no el mensaje.

---

## 2. Piezas

| Pieza | Qué hace |
|---|---|
| `estimate_tokens(text)` | Estimación conservadora: `chars / 3 + 1`. Sobreestima, que es el lado seguro. |
| `budget_chars_from_window(window_tokens)` | Caracteres para el historial: `window * 3 * 60 %`. El 40 % restante queda para sistema, herramientas y respuesta. |
| `context_window_from_env()` | Lee `LAI_CONTEXT_WINDOW` (mínimo 1024); por defecto 32768. No consulta al servidor. |
| `condense(messages, max_chars, keep_recent)` | Condensación determinista: conserva sistema y primera tarea, mantiene intactos los últimos turnos y elide resultados antiguos. |
| `HybridRagBudget` | Embedding por *feature hashing* (FNV-1a), similitud coseno y extracción de entidades (rutas, funciones, errores). |
| `condense_hybrid(...)` | Condensación estándar + eliminación de mensajes de baja relevancia si aún no cabe. |
| `condense_rag_preserving(...)` | Condensación estándar + nota de relevancia técnica en salidas elididas. |

### 2.1. `HybridRagBudget`

```rust
pub struct HybridRagBudget {
    embeddings: HashMap<usize, Vec<f32>>,
    dim: usize,
    num_hashes: usize,
}
```

- `embed_text` normaliza a longitud 1; un texto sin palabras útiles produce un
  vector cero.
- `cosine_similarity` devuelve `0.0` si las longitudes no coinciden o si algún
  vector es cero.
- `extract_key_entities` reconoce rutas con extensión conocida, definiciones
  (`fn`, `def`, `function`, `pub fn`, `async fn`) y líneas con
  `error`/`panic`/`Exception`/`failed`.

### 2.2. Configuración

| Variable | Efecto | Default |
|---|---|---|
| `LAI_CONTEXT_WINDOW` | Ventana declarada por el operador | 32768 |
| `LAI_RAG_DIM` | Dimensión del embedding | 256 |
| `LAI_RAG_HASHES` | Número de funciones hash | 4 |

`LAI_RAG_DIM` y `LAI_RAG_HASHES` se leen con `HybridRagBudget::from_env()` y se
usan en `condense_hybrid`/`condense_rag_preserving`. Valores inválidos o cero
conservan el default; no se convierten en cero silenciosamente.

---

## 3. Orden de conservación

1. Mensaje de sistema (índice 0).
2. Primera tarea del usuario.
3. Últimos `keep_recent` mensajes, intactos.
4. Resultados de herramientas antiguos: se sustituyen por un extracto de cabeza
   y cola (1200 caracteres) con el número de caracteres omitidos.
5. Si aún no cabe, se recortan mensajes de asistente antiguos y, como último
   recurso, la cola del mensaje de sistema.

El extracto de cabeza/cola existe porque el marcador de una sola línea hacía
que el modelo volviera a pedir el mismo archivo: en la corrida del 2026-11-28
hubo hasta 16 condensaciones por instancia y muchas sesiones terminaron sin
editar.

---

## 4. Presupuesto por tokens (Fase 4)

`lai_rust/src/token_budget.rs` calcula:

```text
disponible = ventana − sistema − tools − respuesta − margen
```

`auto` lo instala desde la ventana real y deriva de ahí los topes de salida de
herramientas y de contexto de proyecto. Los topes absolutos siguen existiendo
como red de seguridad, pero ya no son el mecanismo principal.

---

## 5. Límites declarados

- La estimación `chars / 3` no es el tokenizador del modelo. Se marca como
  estimación; no se presenta como consumo exacto.
- La puntuación semántica por *feature hashing* no sustituye a un embedding
  real: sirve para ordenar, no para medir calidad.
- La condensación invalida el prefijo del KV cache cuando cambia el historial.
  La reutilización real debe medirse con las métricas del runtime, no suponerse.

---

## 6. Tests

`cargo test context_budget` cubre:

- `embed_text` normalizado y vector cero para texto vacío.
- `cosine_similarity` (idénticos = 1, ortogonales = 0, longitud distinta = 0).
- `score_relevance` cachea embeddings y puntúa distinto según el texto.
- `extract_key_entities` con rutas, definiciones y errores.
- `condense` conserva sistema/tarea y no rompe pares `tool`/`tool_call_id`.
- `condense_hybrid` respeta `max_chars` y conserva la tarea.

---

## 7. Referencias

- `lai_rust/src/context_budget.rs`
- `lai_rust/src/token_budget.rs`
- `DOCS/INFERENCIA_LOCAL_BAJA_GAMA.md` (Regla 11)
