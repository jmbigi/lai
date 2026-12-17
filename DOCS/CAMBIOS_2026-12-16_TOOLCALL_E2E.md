# Cambio 2026-12-16 — Ejecución end-to-end de herramientas y `working_dir`

**Reglas:** 10, 12, 17, 18 y 22.
**Requisito:** REQ-051.
**Pre-registro:** `DOCS/PREREGISTRO_TOOLCALL_E2E_2026-12-16.md`.
**Estado:** medido con un modelo local; defecto real corregido.

---

## 1. Problema

La medición de selección (n=105) no comprobaba que la llamada **ejecutara** y
resolviera la tarea. Al añadir la ejecución (marco BFCL/SEAL) apareció un
defecto: `read_file`, `list_dir`, `grep` y `find_files` resolvían rutas contra el
cwd del proceso e **ignoraban** `ToolContext::working_dir`. Cualquier consumidor
que fije workspace (ejecutor de planes, subagentes, tests) leía el directorio
equivocado.

## 2. Antes → después (fechado 2026-12-16)

| Momento | Selección | Ejecución end-to-end |
|---|---|---|
| Antes del arreglo | 29/32 (90,6 %) | **6/32 (18,8 %)** [8,9–35,3] |
| Después del arreglo | 29/32 (90,6 %) | **29/32 (90,6 %)** [75,8–96,8] |

Los 3 fallos restantes son de selección (`list_dir`→`find_files`,
`find_files`→`read_file`), no de ejecución.

## 3. Investigación aplicada (Regla 17)

- BFCL, *Berkeley Function Calling Leaderboard*: distingue evaluación AST de
  **ejecución** (`exec(A) = exec(GT)`) y advierte que AST puede aceptar llamadas
  que no funcionan en un backend real.
  <https://gorilla.cs.berkeley.edu/blogs/8_berkeley_function_calling_leaderboard.html>
- ToolBench/ToolEval: **pass rate** como medida de si la tarea se completa, no
  solo si la llamada existe. <https://arxiv.org/abs/2307.16789>
- SEAL: mide por separado selección de herramienta, acierto de parámetros y
  pass rate final. <https://arxiv.org/abs/2409.15523>
- Decisión: medir ejecución real sobre un fixture y corregir el grounding del
  workspace antes de atribuir el fallo al modelo.

## 4. Funcionalidad

- `lai_rust/src/tools.rs`: `resolve_tool_path(path, working_dir)` y variantes
  `*_tool_in` para `read_file`, `list_dir`, `grep` y `find_files`; las
  definiciones sin contexto quedan solo para tests (`#[cfg(test)]`).
- Test `read_tools_resolve_paths_against_context_working_dir`: con
  `ToolContext::working_dir` apuntando a un tempdir, las cuatro herramientas
  resuelven rutas relativas correctamente.
- `lai_rust/tests/tool_e2e_execution.rs`: 32 tareas sobre un fixture; ejecuta
  solo herramientas de solo lectura y verifica el marcador en la salida.

## 5. Evidencia

| Comando | Resultado |
|---|---|
| `cargo test --test tool_e2e_execution -- --ignored --nocapture` | selección 29/32; ejecución 29/32 (90,6 %) |
| `cargo test --lib read_tools_resolve_paths` | passed |
| `cargo test --lib tools::tests` | OK |
| `cargo fmt --check` / `cargo clippy --all-targets -- -D warnings` | OK |

## 6. Límites

- Solo herramientas de solo lectura; no mide escritura, shell ni git.
- Un modelo, un perfil y un fixture pequeño.
- El marcador verifica presencia del dato; no valida formato ni pasos múltiples.
- No es BFCL ni ToolBench: se usa su marco, no sus cifras.

## 7. Coste de reversión

Bajo: las variantes `*_tool_in` son aditivas; revertir deja las herramientas
ignorando `working_dir` (comportamiento anterior, con el fallo medido).

## 8. Autoría y uso de IA

Assisted-by: DeepSeek V4.1 Flash 1214 Free (opencode)
Revisado-por: pendiente de revisión humana