---
id: REQ-040
titulo: Almacén de memoria persistente de 4 niveles
estado: Aprobado
prioridad: P1
version: "1.0"
fecha_creacion: "2026-12-03"
responsable: "lai-core"
---

# REQ-040: Almacén de memoria persistente de 4 niveles

## Descripción
El comando `lai memory` gestiona memoria a largo plazo en 4 niveles: sesión, proyecto, usuario, global con proveniencia, invalidación y búsqueda semántica.

## Criterios de aceptación (MoSCoW)

### Must Have
- Nivel 1 - Sesión: contexto efímero (task_id, variables temporales), TTL 1h
- Nivel 2 - Proyecto: patrones de código, decisiones, convenciones, TTL 90d
- Nivel 3 - Usuario: preferencias, plantillas, snippets, TTL 365d
- Nivel 4 - Global: conocimiento compartido (best practices, patrones), TTL indefinido
- CRUD: `set`, `get`, `delete`, `list` por nivel
- Proveniencia: origen (humano, LLM, inferido), confianza, timestamp
- Invalidación: TTL, manual, por obsolescencia (cambio de archivo referenciado)

### Should Have
- Búsqueda semántica (embeddings) dentro de nivel
- Promoción/democión entre niveles
- Export/import para migración

### Could Have
- Sincronización entre máquinas (opcional, cifrado)
- Agregación de estadísticas de uso

### Won't Have
- Almacenamiento de secretos/credenciales (prohibido por P0.6)

## Referencias de implementación
- `lai_rust/src/memory_store.rs` - `MemoryStore`, `MemoryCommands`
- `lai_rust/src/commands.rs` - `cmd_memory()`

## Evidencia
| Fecha | Comando | Resultado |
|-------|---------|-----------|
| 2026-12-03 | `cargo test --lib` | Tests pasan |

## Notas
Memoria estructurada evita "context window overflow" en tareas largas. Usado por `lai auto` y `lai chat`.