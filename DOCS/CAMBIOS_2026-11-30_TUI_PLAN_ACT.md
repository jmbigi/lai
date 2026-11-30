# Cambios 2026-11-30: TUI Plan/Act Mode

## Resumen
Implementación del modo Plan/Act en la TUI de lai, permitiendo alternar entre planificación y ejecución estructurada.

## Antes
- No existía modo Plan/Act en la TUI
- El agente ejecutaba directamente sin planificación visible
- No había panel para mostrar pasos del plan

## Después
### Nueva funcionalidad
- **Toggle Plan/Act**: Tecla `Tab` alterna entre modos
- **Panel Plan** (`Ctrl+6`): Lista de pasos con estados (⏳ Pending, 🔄 InProgress, ✅ Completed, ❌ Failed, ⏭️ Skipped)
- **Auto-advance**: Opción para avanzar automáticamente al completar un paso
- **Keybindings**:
  - `↑/↓` - Navegar pasos
  - `Enter` - Toggle estado del paso
  - `a/p` - Modo Act/Plan
  - `n` - Nuevo paso
  - `d` - Eliminar paso
  - `PgUp/PgDown` - Scroll página

### Integración con Agent Loop
- El modo Plan/Act se sincroniza con `agent_mode` en `TuiApp`
- Los eventos `AgentEvent` reflejan el estado del plan
- Preparado para conectar con `planner.rs` (DAG planner + SPEC.md)

## Archivos modificados
- `lai_rust/src/tui.rs` — Estado `PlanPanelState`, handlers `handle_plan_key`, renderizado `render_plan`
- `lai_rust/src/commands.rs` — `AgentMode` enum, `event_tx` para streaming

## Tests
- 271 tests Rust pass
- 118 tests Python pass

## Regla 10
Documentado antes/después de cada cambio individual. Trazabilidad completa en commit `a7316f6`.