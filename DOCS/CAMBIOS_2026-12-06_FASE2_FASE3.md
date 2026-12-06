# Cambios 2026-12-06 — Pendientes de la Fase 2 y Fase 3

**Regla 10** — registro antes/después de los módulos pendientes del plan 2.0.

## Antes

- El presupuesto de sesión era **en memoria y por proceso**: no sobrevivía a un
  reinicio, no había reserva atómica entre workers y un rollback podía dejar
  reservas colgadas.
- No existía confinamiento de escritura por nodo: `PolicyEngine` solo tenía una
  frontera de workspace global y `extra_protected_paths`. Nada impedía que un
  diff tocara `tests/`, `Cargo.lock` o el evaluador.
- No existía verificador independiente: `lai verify` ejecutaba el motor en el
  workspace actual, sin worktree limpio ni integridad por hash.
- No había huella normalizada de fallos ni detector de estancamiento.

## Después

- **`budget_store.rs`** — presupuesto durable en SQLite:
  - Tablas `session_budget` y `budget_events` (auditoría).
  - `reserve()` dentro de `BEGIN IMMEDIATE`: dos conexiones no pueden
    sobreconsumir.
  - `settle()` / `release()` / `reconcile_stale_reservations()`; el presupuesto
    no retrocede con un rollback.
  - `DurableBudget` se activa en `auto` con `LAI_DURABLE_BUDGET=1`; si el
    almacén falla, se avisa y se sigue con el guard en memoria (aviso explícito,
    no silencioso).
- **`write_scope.rs`** — confinamiento L1/L2:
  - Resolución contra la raíz real, rechazo de `..`, de rutas absolutas fuera
    del workspace y de symlinks (incluido el prefijo existente más profundo).
  - Protección por defecto de `tests/`, `test/`, `benches/`, `swebench/`,
    lockfiles y `*_test.rs`; `allow_test_edits` solo abre tests, nunca lockfiles.
  - `check_diff()` valida el diff completo y `max_diff_lines`.
- **`verify_clean.rs` + `lai verify-clean`** — verificador independiente:
  - Exporta el parche a un archivo y lo identifica por SHA-256 (nunca
    `--patch "$(git diff)"`).
  - Crea un worktree `--detach` en el commit base, aplica el parche y ejecuta
    los comandos autorizados sin red.
  - Emite `VerificationResult` con `Success` / `Failed` / `Inconclusive`;
    un timeout es `Inconclusive`, no `Failed`.
  - Comprueba que el repositorio original no cambió y no acepta la tarea por sí
    solo (la autoridad queda en el `PolicyEngine`/operador).
- **`stagnation.rs`** — `FailureFingerprint` normalizada (código de error, rutas
  y números de línea eliminados) y `StagnationDetector` con las reglas del plan:
  mismo parche → parar; hipótesis nueva → reintento justificado; rama sin
  progreso → detener.

## Verificación

| Comando | Resultado |
|---|---|
| `cargo fmt --check` | OK |
| `cargo clippy --all-targets -- -D warnings` | OK |
| `cargo test` | **484 passed, 21 ignored, 0 failed** |
| `lai verify-clean` (repo temporal) | `patch_applied: true`, `status: success`, repo intacto |
| `python3 scripts/check_metarules.py` | OK (103) |
| `python3 scripts/check_docs_stats.py` | OK (34 subcomandos, 27 herramientas) |

## Pendiente declarado

- El presupuesto durable está **opt-in** (`LAI_DURABLE_BUDGET=1`); activarlo por
  defecto requiere decidir el ciclo de vida del archivo `.lai/session_budget.db`.
- `write_scope` no está cableado todavía a la ejecución de planes/subagentes;
  el `PolicyEngine` ya tiene `set_write_scope`/`set_protect_tests` y falta
  pasarlos desde el nodo DAG.
- Landlock sigue sin conectarse a `tools.rs`; el confinamiento real de shell
  depende de bubblewrap (`sandbox`).
- No se ejecutó una campaña SWE (E0–E8); no hay afirmación de mejora de
  capacidad en este cambio.

Assisted-by: DeepSeek V4.1 Flash (opencode)
Revisado-por: pendiente de revisión humana
