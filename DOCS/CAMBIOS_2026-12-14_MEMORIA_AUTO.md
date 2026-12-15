# CAMBIOS_2026-12-14_MEMORIA_AUTO

**Fecha:** 2026-12-14
**Reglas aplicables:** 6, 10, 12, 14, 16, 17, 18 · REQ-040, Tema 15 Roadmap grande
**Estado:** implementado y medido (mecanismo); pre-registro:
`DOCS/PREREGISTRO_MEMORIA_AUTO_2026-12-14.md`

---

## Antes (medido en código)

`MemoryStore` (4-tier, SQLite local, invalidación por hash) y su CLI
funcionan, pero el bucle de `auto` no lo usa: `persist_session` solo
escribe `.lai/sessions/*.json` y no hay lectura de memoria en ningún
punto del prompt. Cada corrida ignora lo aprendido en las anteriores.

## Después (propuesto)

1. Al terminar `auto`, una entrada Episodic por sesión en MemoryStore
   (tarea, aceptado/rechazado, archivos, error final), con hash del
   conjunto de herramientas.
2. Al empezar, búsqueda por texto de la tarea (k=3) e inyección como
   bloque delimitado `<memoria_previa>` (dato no confiable, nunca
   órdenes) en el system prompt; se descartan entradas con hash de
   herramientas distinto (invalidación).
3. Opt-out `LAI_MEMORY_INJECT=0`.

Medición en el pre-registro: misma batería de 6 tareas con y sin la
memoria de la primera corrida; se publica sea cual sea el resultado y
se revierte la inyección si H1 se falsifica (el registro se conserva).

## Verificación ejecutada (2026-12-14)

| Comando | Resultado |
|---|---|
| `memory_injection_tests` (2) | ok: roundtrip recuperable/delimitado, invalidado excluido, opt-out |
| `cargo test --lib` | 729 passed, 0 failed |
| `cargo clippy --all-targets -D warnings` / `cargo fmt --check` | limpios |
| Vivo, 2 corridas de la misma tarea | corrida 2 imprime inyección; +666 tok (+1,5 %); aceptación 0/0 en ambas (sin afirmar mejora) |
| Bug cazado y corregido en vivo | la entrada guardaba «aceptada» con gate rechazado; ahora veredicto real + motivos en ambas ramas |

Assisted-by: Muse Spark (cloud) — código propio de lai (Regla 5).
Revisado-por: pendiente (operador).
