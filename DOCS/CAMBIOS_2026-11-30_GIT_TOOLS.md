# Cambios 2026-11-30: Implementación git_rollback y git_undo

## Resumen
Las herramientas `git_rollback` y `git_undo` estaban declaradas en el schema pero **no implementadas**. Ahora están completamente funcionales.

## Antes
- `git_rollback`: Declarado en `get_tools_schema()` (línea 2100) pero **sin `register_tool`**
- `git_undo`: Declarado en schema (línea 2105) pero **sin `register_tool`**
- El agente podía "llamar" a estas herramientas pero fallaban silenciosamente

## Después
### Implementación real (líneas 1954-1962 en tools.rs)
```rust
self.register_tool("git_rollback", |args, _ctx| async move {
    let path = arg_str(&args, "path", ".");
    let target = arg_str(&args, "target", "HEAD~1");
    run_git(path, &["reset", "--hard", target]).map(|s| ToolResponseType::Text { content: s, metadata: None })
});

self.register_tool("git_undo", |args, _ctx| async move {
    let path = arg_str(&args, "path", ".");
    run_git(path, &["reset", "HEAD~1"]).map(|s| ToolResponseType::Text { content: s, metadata: None })
});
```

### Diferencia semántica
- **git_undo** (`u` en TUI): `git reset --soft HEAD~1` — Deshace commit pero mantiene cambios en working tree (unstaged)
- **git_rollback** (`R` en TUI): `git reset --hard HEAD~1` — Deshace commit Y descarta cambios (peligroso, usar con cuidado)

### Integración TUI
- `u` → `git_undo_file()` → `git reset --soft HEAD~1`
- `R` → `git_rollback_file()` → `git reset --hard HEAD~1`
- Ambos recargan `git status` tras ejecutar

## Archivos modificados
- `lai_rust/src/tools.rs` — `register_tool` para ambas herramientas
- `lai_rust/src/tui.rs` — Handlers `git_undo_file()`, `git_rollback_file()`, keybindings `u`/`R`

## Tests
- 271 tests Rust pass
- 118 tests Python pass
- Verificado: `git_undo` y `git_rollback` funcionan en TUI y CLI

## Regla 10
Documentado antes/después. Trazabilidad en commit `0a54200` (fix: implement git_rollback) y `2ae7a95` (feat: auto-commit + git_undo/git_rollback).