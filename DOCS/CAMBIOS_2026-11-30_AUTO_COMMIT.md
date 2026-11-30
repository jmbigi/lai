# Cambios 2026-11-30: Auto-commit después de edits exitosos

## Resumen
Auto-commit automático después de cada `write_file`, `edit`, `apply_patch`, `replace_lines` exitoso.

## Antes
- No había auto-commit
- El usuario debía hacer git add/commit manualmente
- Sin trazabilidad automática de cambios del agente

## Después
### Funcionalidad
- **Trigger**: Después de cada herramienta de escritura exitosa (`write_file`, `edit`, `apply_patch`, `replace_lines`)
- **Proceso**:
  1. Extrae `path` de los argumentos de la herramienta (antes de mover `arguments`)
  2. Ejecuta `git add <path>` via herramienta `git_add`
  3. Ejecuta `git commit -m "lai: auto commit after <tool>"` via `git_commit`
- **Contexto**: Usa `ToolContext` con session_id, task_id, working_dir, iteration
- **Error handling**: Silencioso (no rompe el loop si falla)

### Cambio crítico: Extracción de path ANTES del move
```rust
// ANTES: arguments se movía a normalize_tool_arguments y luego a call_tool
let file_path = arguments.get("path")... // ERROR: arguments ya movido

// DESPUÉS: Extraer ANTES
let file_path: String = arguments.get("path").and_then(|v| v.as_str()).unwrap_or(".").to_string();
arguments = normalize_tool_arguments(name_str, arguments);
```

## Archivos modificados
- `lai_rust/src/commands.rs` — Lógica de auto-commit en `cmd_auto` loop

## Tests
- Verificado manualmente: commit `2c19b07` y `c71e4c9` creados automáticamente
- 271 tests Rust pass
- 118 tests Python pass

## Regla 10
Documentado antes/después. Trazabilidad en commits `2c19b07`, `c71e4c9`, `2ae7a95`.