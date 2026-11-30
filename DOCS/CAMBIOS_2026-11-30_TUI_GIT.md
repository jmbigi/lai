# Cambios 2026-11-30: TUI Git Panel

## Resumen
Panel Git completo en la TUI con vista de staged/unstaged/both diffs, staging/unstaging, commit, undo y rollback.

## Antes
- No había panel Git en la TUI
- No integración visual de git status/diff
- No keybindings para operaciones git

## Después
### Nueva funcionalidad
- **Panel Git** (`Ctrl+5`): Lista de archivos con estado (staged/unstaged)
- **Vistas de diff** (`s` toggle): Unstaged / Staged / Both
- **Operaciones**:
  - `Enter` - Stage archivo
  - `x` - Unstage archivo
  - `u` - Undo último commit (soft reset HEAD~1)
  - `R` - Rollback último commit (hard reset HEAD~1)
  - `c` - Commit (mensaje por defecto "lai: auto commit")
  - `s` - Cambiar vista diff
- **Scroll**: `↑/↓` navegar, `←/→` / `PgUp/PgDown` scroll diff
- **Status bar**: Muestra `Git:u/U/R` como recordatorio

### Implementación
- `GitPanelState` con `GitDiffView` enum (Unstaged/Staged/Both)
- `load_git_status()` parse `git status --porcelain=v1`
- `get_git_diff()` ejecuta `git diff`/`git diff --cached`/`git diff HEAD`
- `git_stage_file()`, `git_unstage_file()`, `git_undo_file()`, `git_rollback_file()`, `git_commit()`

## Archivos modificados
- `lai_rust/src/tui.rs` — `GitPanelState`, handlers, renderizado, keybindings

## Tests
- 271 tests Rust pass
- 118 tests Python pass

## Regla 10
Documentado antes/después. Trazabilidad en commit `a7316f6`.