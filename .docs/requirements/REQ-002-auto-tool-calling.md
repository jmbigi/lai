---
id: REQ-002
titulo: AutoMode con tool calling nativo y bucle determinista
estado: Aprobado
prioridad: P1
version: 1.0
fecha_creacion: 2026-12-03
responsable: Operador de lai
---

# REQ-002 — AutoMode con tool calling nativo y bucle determinista

## Contexto

El modo `auto` debe usar function calling nativo de llama.cpp, no heurísticas
de palabras clave, y debe tener un bucle acotado y verificable. La edición
determinista (`read_file --numbered` + `replace_lines`) es la vía principal.

## Requisito

`lai auto` debe ejecutar un bucle con herramientas locales, límite de
iteraciones, perfil de herramientas, presupuesto de contexto y verificación
determinista; no debe ejecutar tool calls de una respuesta truncada.

## Criterios de aceptación

- [x] `cmd_auto` usa el cliente local y el esquema de herramientas nativo.
- [x] El bucle respeta `--max-iterations` y el perfil (`full`, `bash`, `lazy`).
- [x] Las respuestas con `finish_reason == "length"` no ejecutan tool calls.
- [x] La edición principal es `read_file` con `numbered: true` +
      `replace_lines`; `edit` exige texto exacto.
- [x] El sandbox es opcional y fail-closed cuando se activa.

## Trazabilidad

- `lai_rust/src/commands.rs` — `cmd_auto()` (`REQ-002`).
- `lai_rust/src/tools.rs` — `ToolRegistry` y esquemas.
- `lai_rust/src/context_budget.rs` — presupuesto de contexto.
- `DOCS/CAMBIOS_2026-11-27_MEJORAS.md` — decisiones de diseño.

## Evidencia

| Fecha | Comando | Resultado |
|---|---|---|
| 2026-12-03 | `cargo test --lib` | 258 tests pasaron, incluidos `commands::auto_harness_tests::*` y `commands::normalization_tests::*`. 6 fallos: 5 platform-specific ajenos (sandbox Linux-only, rutas/`sleep` de Windows) y 1 de `hierarchy` del trabajo SLM en curso. |

## Notas

El perfil `bash` es para modelos pequeños; reduce el número de herramientas y
puede saltar la guarda de manifiestos con `cat >`. Usarlo solo en repositorios
confiables.
