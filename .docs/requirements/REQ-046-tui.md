---
id: REQ-046
titulo: Interfaz de usuario terminal (TUI)
estado: Aprobado
prioridad: P1
version: "1.0"
fecha_creacion: "2026-12-03"
responsable: "lai-core"
---

# REQ-046: Interfaz de usuario terminal (TUI)

## Descripción
El comando `lai tui` lanza una interfaz terminal interactiva con paneles: árbol de archivos, chat, diff viewer, log de herramientas, sesiones, git status, y modo Plan/Act.

## Criterios de aceptación (MoSCoW)

### Must Have
- Paneles: archivos (navegación, abrir), chat (historial, input), diff (antes/después), tools log, sessions, git (status/diff/log)
- Modo Plan: ver SPEC.md, PLAN.json, PLAN_TREE.json, ejecutar paso a paso
- Modo Act: `lai auto` integrado con streaming de tool calls
- Navegación teclado: Tab/Shift-Tab paneles, flechas, Enter, Esc, Ctrl+C
- Streaming de tool calls en tiempo real con duración
- Rechazar stdin/stdout piped (solo TTY real)

### Should Have
- Syntax highlighting en diff y código
- Búsqueda en chat/logs (Ctrl+F)
- Copiar al portapapeles (OSC 52)
- Temas configurables (catppuccin, dracula, etc.)

### Could Have
- Mouse support (scroll, click)
- Split panes redimensionables
- Plugin system para paneles custom

### Won't Have
- GUI gráfica (solo terminal)
- Web UI (fuera de alcance)

## Referencias de implementación
- `lai_rust/src/tui.rs` - `TuiApp`, paneles, event loop
- `lai_rust/src/commands.rs` - `cmd_tui()`

## Evidencia
| Fecha | Comando | Resultado |
|-------|---------|-----------|
| 2026-12-03 | `cargo test --lib` | Tests pasan |

## Notas
Interfaz principal para uso interactivo diario. `lai tui` reemplaza `lai chat` + `lai auto` + `lai plan` en una vista unificada.