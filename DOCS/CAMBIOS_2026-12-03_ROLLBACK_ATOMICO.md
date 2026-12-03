# Cambios 2026-12-03 — Rollback atómico en SubAgentExecutor

**Regla 10:** registro antes/después de los cambios.
**Relacionado:** Mejora #3 de la lista priorizada, REQ-010

---

## Estado ANTES

- `subagent_executor.rs::execute_leaf()` hacía rollback **siempre al checkpoint inicial** (`initial_checkpoint`) ante cualquier fallo:
  - Límite de tool calls alcanzado
  - Error LLM
  - Timeout LLM
  - `finish_reason == "length"`
  - Argumentos inválidos
  - Tool call fallida
  - Verificación fallida
- `ChangeEngine::create_checkpoint()` captura estado **ANTES** de aplicar cambios (pre-apply)
- No existía método para crear checkpoint desde estado actual en disco (post-apply)
- Tests solo verificaban rollback básico (un checkpoint)

## Estado DESPUÉS

### `lai_rust/src/change_engine.rs`

- **Nuevo método:** `create_checkpoint_from_disk(file_paths, description)`
  - Captura estado **actual en disco** de los archivos especificados
  - Para archivos existentes: snapshot del contenido actual
  - Para archivos nuevos: registra en `created_files` para eliminarlos en rollback
  - Útil para checkpoints post-apply tras tool calls exitosos

### `lai_rust/src/subagent_executor.rs`

- **Rollback atómico:** todos los puntos de fallo ahora usan `checkpoints.last()` (último checkpoint exitoso) en lugar de `initial_checkpoint`
- **Checkpoints post-apply:** tras cada tool call exitosa (`write_file`, `edit`, `replace_lines`, `apply_patch`), crea checkpoint con `create_checkpoint_from_disk` capturando el/los archivo(s) modificados
- **Imports:** añadido `std::path::PathBuf`
- **Extracción temprana:** rutas modificadas se extraen antes de mover `tool_args` (evita borrow error)

### Tests

- **`change_engine::tests::test_atomic_rollback_multiple_checkpoints`**: verifica rollback único al último checkpoint post-apply preserva estado correcto (simula flujo real de subagent_executor)

---

## Archivos afectados

| Archivo | Cambio |
|---------|--------|
| `lai_rust/src/change_engine.rs` | Nuevo `create_checkpoint_from_disk()`, test atómico |
| `lai_rust/src/subagent_executor.rs` | Rollback al último checkpoint, checkpoints post-apply por tool call |

---

## Evidencia de verificación

| Check | Comando | Resultado |
|-------|---------|-----------|
| Compilación | `cargo check` | OK |
| Tests unitarios | `cargo test` | **314 passed** |
| Test atómico específico | `cargo test test_atomic_rollback_multiple_checkpoints` | OK |
| Metarreglas | `python scripts/check_metarules.py` | **91 OK** |

---

## Decisiones y límites

- **Solo rollback único:** subagent_executor solo hace rollback una vez al último checkpoint (no rollbacks encadenados). Esto coincide con el diseño actual donde cada fallo termina la ejecución del subagente.
- **Tools cubiertas:** `write_file`, `edit`, `replace_lines`, `apply_patch` (las que modifican archivos). Otras tools usan checkpoint pre-apply genérico.
- **No hay checkpoint tras cada tool call fallida:** si falla, se hace rollback y termina; no se crea checkpoint de estado fallido.

---

## Referencias

- Mejora #3: "Añadir rollback atómico de archivos y estado si falla una tool call en subagent_executor.rs"
- REQ-010: Ejecución de subagentes LLM por nodo hoja
- `DOCS/CAMBIOS_2026-12-03_FASE2_5.md` — Fase 2.5 donde se introdujo SubAgentExecutor real