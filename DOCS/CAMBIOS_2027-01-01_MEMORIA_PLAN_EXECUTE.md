# Cambio 2027-01-01 — Memoria episódica en `plan execute` y subagentes (Tema 15 / REQ-040, TOP10 §8.1)

- **Reglas**: 10 (antes/después), 14 (tokens/contexto), 17 (fuentes primarias),
  18/22 (avance verificable), 24 (fidelidad al alcance), 32 (revisión de
  progreso), 38 (anti-regresión: tests permanentes).
- **Fecha**: 2027-01-01
- **Rama**: `windows`

## Problema

Tras el cambio `DOCS/CAMBIOS_2027-01-01_MEMORIA_TEMA15.md` (invalidación por
archivo editado y hit-rate por tier), el único hueco funcional de integración
de la memoria 4-tier era el ejecutor de planes:

- `lai plan execute` (rama clásica `execute_plan_steps`) y la rama
  `--decompose` (`execute_tree` → subagentes) **no consultaban la memoria
  episódica** ni inyectaban recuerdos en ningún prompt, no escribían el
  desenlace del plan en memoria y no invalidaban recuerdos obsoletos por los
  archivos editados por los pasos/hojas.
- `TOP10_IMPROVEMENTS.md` §8.1 lo listaba como pendiente:
  «Añadir `MemoryStore` a `AutoMode` / `PlanExecutor`: antes de cada paso,
  `query_semantic(task_context)` → inyectar en prompt; tras cada escritura,
  `store_episodic(action, result, sha256_file)`».
- `ROADMAP_DETAILED_TABLE.md` / `ROADMAP_STATUS_TABLE.md` (Tema 15):
  «**Falta**: integración en `plan execute`; benchmark real de hit-rate».

## Antes

- Solo `cmd_auto` consultaba la memoria episódica (bloque `<memoria_previa>`
  construido inline), registraba `MemoryLookup` e invalidaba/guardaba memoria
  episódica al final.
- `execute_plan_steps` no tenía `MemoryStore`; `replan_remaining` no veía
  recuerdos; `subagent_executor::execute_leaf` no consultaba memoria; las
  ediciones de hojas descompuestas no invalidaban recuerdos referenciados
  (ni en `auto` con plan estructurado).

## Después

1. `lai_rust/src/commands.rs` — vía única de consulta/inyección:
   - `render_memory_block(&[SearchResult]) -> Option<String>`: bloque
     `<memoria_previa>` (idéntico al que construía `cmd_auto` inline; marca
     los recuerdos como DATOS no confiables, P0.13).
   - `query_episodic_memory_for_prompt(store, query, task_id, limit)`:
     `search_episodic_merged` + `memory_hits_by_tier` +
     `telemetry::record_memory_lookup` + `render_memory_block`. Toda consulta
     (de `auto`, `plan execute` o subagentes) cuenta en la métrica hit-rate.
   - `invalidate_memories_for_edited(store, &[String]) -> u64`: invalida por
     archivo editado (warning a stderr si falla una ruta, no aborta).
   - `store_plan_episodic_memory(store, task_description, task_id, outcome,
     completed, total, failed_step, edited_files: Option<&[String]>)`:
     entrada episódica `plan: … | resultado: … | pasos: c/t | fallo: … |
     archivos: …` (source `plan`, tags `plan`, `plan-execute`).
   - `cmd_auto` usa `query_episodic_memory_for_prompt` y
     `invalidate_memories_for_edited` (sin duplicar el formato del bloque).
   - `execute_plan_steps`: crea `MemoryStore` (opt-out `LAI_MEMORY_INJECT=0`),
     consulta `plan.task_description` al inicio e imprime
     `🧠 Memoria episódica (plan): …` si hay bloque; lo pasa a
     `replan_remaining(…, memory_block: Option<&str>)` para la replanificación;
     registra `session_edited` desde `snapshot_paths` de los pasos completados
     (normalizados `\`→`/`); al final invalida esos archivos y guarda la
     entrada episódica con outcome real (`completada` / `fallida` /
     `bloqueada` / `bloqueada (presupuesto)`).
   - `cmd_plan` rama `--decompose`: tras `execute_tree` guarda la entrada
     episódica del plan (outcome según `result.success`, fallo y pasos);
     archivos = `desconocidos` (las hojas no exponen sus ediciones aquí; la
     invalidación ocurre dentro de `execute_tree`).
   - Tests permanentes `commands::plan_memory_tests` (5).
2. `lai_rust/src/subagent_executor.rs`:
   - `subagent_memory_block(node, task_id) -> Option<String>`: consulta
     episódica por `node.name + node.description` vía
     `commands::query_episodic_memory_for_prompt` (mismo registro de métrica).
   - `execute_leaf`: añade el bloque al prompt del subagente e imprime
     `🧠 Memoria episódica (hoja <id>): …`.
   - `extract_edited_paths_from_tool_calls(&[ToolCallRecord]) -> Vec<String>`:
     rutas de tool calls de escritura exitosos (`write_file`, `edit`,
     `replace_lines`, `apply_patch`, claves `path`/`file_path`/`target_file` y
     array `files`, normalizadas y únicas).
   - `execute_tree`: acumula las rutas editadas por las hojas e invalida al
     final con `invalidate_memories_for_edited` (idempotente; cubre también
     `auto` con plan estructurado, donde `session_edited` no ve ediciones de
     subagentes).
   - Test permanente `subagent_executor::memory_edit_tests` (1).
3. Roadmap actualizado con la evidencia real (solo texto; notas y % sin tocar,
   Regla 21): `ROADMAP_DETAILED_TABLE.md` (Tema 15),
   `ROADMAP_STATUS_TABLE.md` (Tema 15), `TOP10_IMPROVEMENTS.md` (§8 estado).
   Queda pendiente 8.4: evaluación de hit-rate con 20 tareas con/sin memoria.

## Fuentes (Regla 17)

- Primarias (contrato del proyecto):
  - `.docs/requirements/REQ-040-memory.md` — «Usado por `lai auto` y
    `lai chat`», invalidación por obsolescencia (cambio de archivo referenciado),
    trazabilidad/procedencia.
  - `lai_rust/src/commands.rs` (`cmd_auto` memoria episódica, `execute_plan_steps`,
    `replan_remaining`, `plan_step_snapshot_paths`), `lai_rust/src/memory_store.rs`
    (`invalidate_by_file_change`, `search`, `store`), `lai_rust/src/telemetry.rs`
    (`record_memory_lookup`), `lai_rust/src/subagent_executor.rs`
    (`execute_leaf`, `execute_tree`, `ToolCallRecord`).
  - `TOP10_IMPROVEMENTS.md` §8 (pasos 8.1–8.4) como plan de referencia.
- No se usaron cifras externas; toda la evidencia es ejecución local del host
  Windows (fecha 2027-01-01).

## Evidencia (2027-01-01, host Windows)

| Comprobación | Resultado |
|---|---|
| `cargo fmt --check` | OK |
| `cargo test --lib plan_memory_tests` | **5 passed / 0 failed** |
| `cargo test --lib memory_edit_tests` | **1 passed / 0 failed** |
| `cargo test --lib memory_tier_tests` | **1 passed / 0 failed** |
| `cargo clippy --lib -- -D warnings` | OK (0 avisos) |
| `check_docs_index.py` | OK |
| `check_tests.py` | OK |
| `check_metarules.py` | OK |
| `progress_review.py --check` | VEREDICTO CUMPLE |

## Reversibilidad

Cambio aditivo y local (2 archivos Rust + roadmap/docs). Rollback = revert del
commit. Sin cambio de presupuestos, rutas protegidas ni herramientas; la
consulta de memoria es opt-out con `LAI_MEMORY_INJECT=0` (mismo flag que
`auto`) y sin store disponible el comportamiento es idéntico al anterior.

## Relación con Regla 38

Cada comportamiento nuevo tiene test permanente en `cargo test --lib` (bloque
no confiable, consulta + hit-rate, invalidación por archivo editado, entrada
episódica del plan con outcome/archivos, extracción de rutas de tool calls).
No corrige un fallo reproducido: es avance funcional, por lo que no aplica la
demostración falla-antes/pasa-después.

---

Assisted-by: mimo-v2.6-flash (token-plan-sgp)
