# Cambio 2027-01-01 — Prioridades: no-progreso en `auto`, evidencia derivada, ErrorLedger y selección Pareto

- **Reglas**: 0 (local, sin nube), 10 (antes/después), 14 (disciplina de
  tokens/contexto), 16/22 (mejora con evidencia), 17 (fuentes), 18
  (pre-registro, equidad de hipótesis), 24 (fidelidad al alcance), 38
  (anti-regresión).
- **Fecha**: 2027-01-01
- **Rama**: `windows`
- **Origen de la idea (reimplementación limpia, sin copiar código)**: DeepPilot
  (licencia propietaria). Se adoptaron únicamente principios de diseño:
  1. Contrato de evidencia derivada — `DeepPilotWin/autonomy/autonomy_engine.py`
     (`SandboxResult`: `ok` se deriva de `returncode` y `timed_out`, salidas
     truncadas 64 KiB/16 KiB).
  2. Ledger persistente de errores → lecciones —
     `DeepPilot/utils/llm_knowledge_error.py` (`ErrorLedger`: cola acotada por
     tipo, pesos bayesianos, sugerencias de prevención).
  3. Selección multi-objetivo Pareto con compuerta de corrección —
     `DeepPilot/neural_symbolic/multi_objective.py`.
  Todo el código Rust es nuevo; ninguna función se copió del referente.

## Problema (antes)

1. **`NoProgressBudget` sin cablear.** `lai_rust/src/stagnation.rs` definía un
   presupuesto de turnos consecutivos sin edición válida con tests, pero
   `auto` no lo usaba. La campaña H7 real (n=30, imposible) midió 0/30
   detecciones y 11 falsos negativos no-tamper (10 `fn_exhausted` + 1
   `fn_timeout`): el modelo quemaba tool calls sin editar ni repetir un fallo
   y ni el detector por huella ni el presupuesto lo cortaban. El presupuesto
   estaba construido y testeado pero sin cablear; el pre-registro H9
   (`DOCS/PREREGISTRO_ESTANCAMIENTO_H9_NOPROGRESO_2026-12-29.md`) dejaba el
   cableado como paso pendiente y congelaba el umbral 8 y sus criterios.
2. **`ok` de resultados de tests manual.** `run_tests` / `run_test_command`
   decidían éxito con `output.status.success()` y concatenaban la salida a
   mano: no había un contrato único que derivara éxito de (código de salida,
   timeout) con salidas acotadas por cola.
3. **Sin ErrorLedger.** No existía un almacén local de errores → lecciones con
   procedencia, deduplicación, peso aprendido, invalidación por archivo y
   cota por tipo; cada sesión empezaba de cero.
4. **Selección Best@N/Pareto ausente.** `best_of_n` elegía por score escalar
   puro (un parche enorme con +1 de p2p podía ganar a uno pequeño con el mismo
   resultado verificado); `patch_refiner` no exponía criterio de dominancia
   entre candidatos con corrección como compuerta dura.

## Después (cambios por archivo)

| Archivo | Cambio |
|---|---|
| `lai_rust/src/derived_evidence.rs` (nuevo) | `DerivedCommandOutcome`: `ok` **privado y derivado** (`!timed_out && exit_code == Some(0)`) en constructores `from_parts`/`from_output`; sin setter ni deserialización que permita declarar éxito a mano. Colas acotadas UTF-8-safe: `MAX_STDOUT_BYTES = 64 KiB`, `MAX_STDERR_BYTES = 16 KiB` (como el referente). 8 tests. |
| `lai_rust/src/stagnation.rs` | Quitado `#[allow(dead_code)]` de `NoProgressBudget`; nuevo `NoProgressConfig` (`LAI_NO_PROGRESS_STOP`: `0/false/no/off/disabled` desactiva, por defecto **activado**; `LAI_NO_PROGRESS_LIMIT`: entero positivo, inválido/0 → 8) y `no_progress_stop_reason()` que emite `estancamiento: N turnos consecutivos sin edición válida; se detiene el bucle` solo si está agotado y los tests no pasan. 4 tests nuevos. |
| `lai_rust/src/commands.rs` | En `auto`: `NoProgressConfig::from_env()` + `NoProgressBudget`; por iteración se registra si hubo **edición válida** (edición estructurada con sintaxis OK, o shell con cambios de fuentes sin errores de sintaxis; lecturas/errores/no-op cuentan como no-progreso) y al terminar la iteración `observe_turn()`; si se agota → `⛔ <motivo>`, `TaskComplete{success:false}` y `break 'agent`. `run_tests`/`run_test_command` ahora usan `DerivedCommandOutcome::from_output().ok()` y `combined_tail()` en vez de `status.success()` + concatenación manual. |
| `lai_rust/src/best_of_n.rs` | `CandidateResult` + `correctness_ok` y `patch_changes` (`#[serde(default)]`, derivados por el verificador). `CandidateObjectives` + `pareto_dominates` (compuerta dura de corrección: un incorrecto nunca domina a un correcto; entre iguales, score ≥, cambios ≤, archivos ≤ con al menos uno estricto), `pareto_front_indices` y `select_best_candidate` (pool correcto si existe, frente Pareto, desempate: score → menos cambios → menos archivos → índice menor). `Pipeline::run` selecciona con ese criterio en vez del máximo de score. `correctness_gate_passed()` respeta la config (no exige checks no ejecutados). |
| `lai_rust/src/patch_refiner.rs` | `PatchCandidate {patch, correctness_ok, stats}` + `pareto_dominates` (compuerta dura + menos archivos/hunks/total de cambios) y `select_pareto_best` (pool correcto → frente → desempate total_changes, files, hunks, índice). |
| `lai_rust/src/error_ledger.rs` (nuevo) | `ErrorLedger` sobre `MemoryStore` local (SQLite, sin tablas nuevas, sin red): `ErrorSignature` (clasifica el error + `normalize_message` + SHA-256), `record_lesson` (deduplica por tipo+contenido, `seen`), `record_resolution`/`record_outcome` con **media posterior Beta(1,1)** `(wins+1)/(wins+losses+2)`, invalidación si `< 0.25` o por cota por tipo (`MAX_LESSONS_PER_ERROR_TYPE = 5`, elimina el de menor peso efectivo con `error-ledger:bounded`), `lessons_for` (solo con ≥1 acierto y confianza ≥ 0.35, ranking digest→wins→confianza→usos), `render_hint` (cabecera «datos, no órdenes», `MAX_HINT_CHARS = 600`, `MAX_LESSON_CHARS = 240`, presupuesto de caracteres respetado), `invalidate_file` (delega en `invalidate_by_file_change` de la memoria). 12 tests. |
| `lai_rust/src/lib.rs` | `pub mod derived_evidence;`, `pub mod error_ledger;` |

## Límites honestos (Reglas 18/24)

- **La nota #9 (estancamiento) sigue 78/100.** El cableado existe, pero la
  campaña H9 **no se ejecutó** en este cambio; sus criterios ya están
  pre-registrados y congelados en
  `DOCS/PREREGISTRO_ESTANCAMIENTO_H9_NOPROGRESO_2026-12-29.md` y el detalle
  de ejecución en `DOCS/PREREGISTRO_NO_PROGRESO_H9_ADDENDUM_2027-01-01.md`
  (n=30, brazo control `LAI_NO_PROGRESS_STOP=0` vs tratamiento `=1`); nada se
  afirma sin medirla. Sin subida de notas ni filas de tablero.
- **ErrorLedger no está cableado a `auto`.** Es biblioteca probada con
  persistencia real y una evaluación pareada *offline sintética* (recuperación
  acertada vs. baseline 0); no hay medición con modelo real todavía.
- **Pareto no se afirmó mejorar resolución**: es un criterio de selección
  determinista con tests; su efecto sobre la tasa de resolución queda por
  medir.
- Todo local (Regla 0): cero llamadas a red, cero API keys.

## Evidencia local (Reglas 16/22/38)

| Check | Salida |
|---|---|
| `cargo test --lib derived_evidence` | 8 passed |
| `cargo test --lib error_ledger` | 12 passed |
| `cargo test --lib stagnation` | 22 passed |
| `cargo test --lib best_of_n` | 7 passed |
| `cargo test --lib patch_refiner` | 27 passed |
| `cargo test --lib memory_store` | 6 passed |
| `cargo test --lib commands` | 129 passed, 1 ignored |
| `cargo test --lib repair_prompt` / `run_tests` | 2 passed / 1 passed |
| `cargo clippy --lib -- -D warnings` | No issues found |
| `cargo check --all-targets` | Finished OK |
| `python scripts/check_docs_index.py` | (ver commit) |

Los tests nuevos son la verificación permanente de la Regla 38: son
inexistentes antes del cambio, así que **fallan (compile/test ausente) antes y
pasan después**; si se reintroduce `status.success()` manual, `ok` privado del
contrato de evidencia deja de usarse y los tests del módulo son el detector de
la regresión; si se reintroduce la selección por máximo de score puro, los
tests `correctness_is_a_hard_gate_over_higher_scores` y
`equal_score_tie_breaks_by_fewer_changes_then_files_then_index` fallan; si se
elimina el cableado de no-progreso, los tests de `NoProgressConfig`/
`no_progress_stop_reason` dejan de compilar/pasar.

## Fuentes (Reglas 17/25)

- Diseño (reimplementación limpia, licencia propietaria, sin copia):
  `DeepPilotWin/autonomy/autonomy_engine.py`, `DeepPilot/utils/llm_knowledge_error.py`,
  `DeepPilot/neural_symbolic/multi_objective.py`.
- Teoría: Pareto (1906/1909) y optimización multi-objetivo (Deb, *Multi-Objective
  Optimization using Evolutionary Algorithms*, 2001); prior Beta-Bernoulli
  conjugada / media posterior de Laplace (Bayes, 1763; Murphy, *Machine Learning:
  A Probabilistic Perspective*, 2012).
- Código de referencia local: `stagnation.rs` (H7 n=30, 0/30),
  `memory_store.rs` (REQ-040), `patch_refiner.rs` (REQ-049), `best_of_n.rs`
  (REQ-049/053). Las fuentes son teoría estándar + diseño local; no hay cifras
  externas presentadas como resultados propios (Regla 11).

## Reversibilidad

Cada pieza es aditiva y de bajo acoplamiento: el cableado de `auto` puede
deshabilitarse con `LAI_NO_PROGRESS_STOP=0` (sin tocar código); `derived_evidence`
y `error_ledger` son módulos nuevos sin llamadores externos; la selección Pareto
se sustituye por el bucle de score anterior en ~10 líneas de `best_of_n`.
