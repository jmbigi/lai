# Cambios 2026-11-30: Layout Resizable con Mouse Drag

## Resumen
Implementación de layout redimensionable en la TUI usando mouse drag para los divisores de paneles.

## Antes
- Layout fijo con porcentajes hardcodeados: 20% file tree, 55% main, 25% tool log
- Sin posibilidad de ajustar el tamaño de los paneles
- Sin soporte para eventos de mouse

## Después
### Nueva funcionalidad
- **Divisores arrastrables**: Click y arrastra en los divisores entre paneles
  - Divisor 0: entre File Tree (izquierda) y Main (centro)
  - Divisor 1: entre Main (centro) y Tool Log (derecha)
- **Restricciones**: Mínimo 5%, máximo 90% por panel
- **Feedback visual**: Los ratios se actualizan en tiempo real al arrastrar
- **Mouse capture**: Habilitado/deshabilitado automáticamente al entrar/salir de la TUI

### Implementación
- **Estado de arrastre**: `dragging_divider`, `drag_start_x`, `drag_start_ratios`
- **handle_mouse**: Maneja `MouseEventKind::Down/Drag/Up` para botón izquierdo
- **update_layout_ratios**: Actualiza ratios con límites mín/máx (5%-90%)
- **render**: Usa `layout_ratios` dinámicos en lugar de porcentajes fijos
- **Mouse capture**: `EnableMouseCapture`/`DisableMouseCapture` en setup/restore

### Keybindings existentes mantenidos
- `Ctrl+1..7`: Cambiar panel activo
- `Tab`: Toggle Plan/Act
- `:` / `Ctrl+P`: Command palette
- Vim keys: `h/j/k/l`, `g/G`, `k/j` en todos los paneles

## Archivos modificados
- `lai_rust/src/tui.rs` — Estado de arrastre, handle_mouse, update_layout_ratios, render dinámico, mouse capture

## Tests
- 271 tests Rust pass
- 118 tests Python pass
- Build release: ✅

## Regla 10
Documentado antes/después. Trazabilidad en commit `f6b57bb`.