# Cambios 2026-11-30: TUI Session Panel

## Resumen
Panel de gestión de sesiones en la TUI: listar, cargar, crear, eliminar sesiones persistentes.

## Antes
- No había gestión visual de sesiones en la TUI
- Las sesiones se perdían al cerrar la TUI
- No había metadata visible (iteraciones, costo, estado)

## Después
### Nueva funcionalidad
- **Panel Sesiones** (`Ctrl+7`): Lista de sesiones guardadas con metadata
- **Metadata visible**: ID (corto), task preview, iteraciones, costo USD, timestamp, estado (🟢 Active, ✅ Completed, ❌ Failed, ⏸️ Paused)
- **Operaciones**:
  - `Enter` - Cargar sesión (cambia a Chat panel)
  - `n` - Nueva sesión
  - `d` - Eliminar sesión
  - `↑/↓` - Navegar
  - `PgUp/PgDown` - Scroll
- **Persistencia**: JSON en `.lai/sessions/<session_id>.json`
- **Auto-load**: Al iniciar TUI, carga sesiones existentes

### Estructura SessionMeta
```json
{
  "id": "uuid",
  "task": "descripción",
  "model": "nombre_modelo",
  "created_at": "rfc3339",
  "updated_at": "rfc3339",
  "iterations": 5,
  "edits_made": 3,
  "total_cost_usd": 0.001234,
  "status": "Completed"
}
```

## Archivos modificados
- `lai_rust/src/tui.rs` — `SessionPanelState`, `SessionMeta`, handlers, renderizado, persistencia
- `lai_rust/src/commands.rs` — `persist_session()` escribe JSON

## Tests
- 271 tests Rust pass
- 118 tests Python pass

## Regla 10
Documentado antes/después. Trazabilidad en commit `a7316f6`.