# Medición — Landlock L3 e2e real en Linux (11 escenarios) — 2026-12-19

**Categoría:** 17 — Sandbox y aislamiento (84→87).
**Reglas:** 10, 15, 16, 17, 18, 22, 24.
**Alcance:** `lai_rust/src/landlock_guard.rs` (`WriteConfiner`, `pre_exec`) y
`tools.rs::maybe_confine` (`LAI_LANDLOCK=1`/`LAI_REQUIRE_LANDLOCK=1`) en kernel
Linux real; batería nueva `lai_rust/tests/landlock_real_e2e.rs`; sin modelo ni
cloud.

## Entorno real

- Kernel `7.0.0-48-generic`; `/sys/kernel/security/lsm` incluye `landlock`;
  `CONFIG_SECURITY_LANDLOCK=y`.
- **ABI Landlock detectada por syscall: 8** (`supported_abi()`), no `uname`.
- Un solo host Linux; locale de mensajes en español (`Permiso denegado`).

## Método y resultado (comando real, 2026-12-19)

`cargo test --test landlock_real_e2e -- --ignored --nocapture` → **1 passed;
11/11 escenarios reales PASS; total 17,0 ms** (hijos `sh` con el ruleset
adjuntado en `pre_exec`; directorio «fuera» bajo `HOME`, no en `/tmp` que el
guard permite por diseño):

| # | Escenario | Resultado | Tiempo |
|---:|---|---|---:|
| 1 | `abi_detect`: `supported_abi()` | PASS `abi=8` | 0,0 ms |
| 2 | `allowed_paths`: workspace + temp + `/dev/null` | PASS `n=3` | 0,0 ms |
| 3 | `write_inside_ok`: escribir en workspace | PASS, archivo en host | 1,4 ms |
| 4 | `write_outside_denied`: escribir en `HOME` | PASS: exit≠0, `Permission denied`, archivo ausente | 1,5 ms |
| 5 | `symlink_escape_denied`: symlink ws→fuera | PASS: denegado, destino ausente | 1,3 ms |
| 6 | `parent_relative_escape_denied`: `../` desde ws anidado | PASS: denegado, archivo ausente | 1,5 ms |
| 7 | `rename_cross_boundary_denied`: `mv` ws→fuera | PASS: denegado (`Permiso denegado`), origen permanece, destino ausente | 3,3 ms |
| 8 | `truncate_outside_denied` (ABI≥3): sobrescribir archivo fuera | PASS: denegado, contenido `original` intacto | 1,3 ms |
| 9 | `extra_allowed_path_ok`: ruta extra permitida | PASS, archivo escrito | 1,6 ms |
| 10 | `read_outside_allowed`: leer archivo fuera | PASS (solo se gestionan derechos de escritura) | 5,0 ms |
| 11 | `parent_unrestricted`: padre tras hijo confinado | PASS, escribe fuera | 0,0 ms |

**Hallazgo honesto de la primera corrida**: el escenario 7 falló en el helper
del test porque solo reconocía `Permission denied` en inglés; el kernel sí
había denegado (`mv: ... Permiso denegado`, exit 1). Se corrigió el helper para
marcadores ES/EN (`permiso denegado`, `denied`, `denegado`, …) sin relajar la
aserción (exit≠0 + marcador de permiso + estado de archivos) y se re-ejecutó
todo: 11/11.

## Integración y tests existentes (ejecutados)

- `cargo test --lib tools::tests::run_command_with_landlock_blocks_writes_outside_the_workspace -- --ignored --nocapture`
  → **1 passed** (0,05 s): `ToolRegistry::run_command` con `LAI_LANDLOCK=1` y
  `sandbox:false` escribe dentro y el kernel deniega fuera del workspace.
- `cargo test --lib landlock_guard::tests` → **3 passed, 3 ignored** (ABI,
  `write_mask`, env extra); con `-- --ignored` → **3 passed** en 0,01 s
  (`confine_allows_workspace_and_denies_outside`,
  `confine_blocks_symlink_escape`, `confine_does_not_affect_the_parent`).
- `cargo clippy --all-targets -- -D warnings` → OK; `cargo fmt --check` → OK.

## Límites honestos (por qué #17 sube 84→87 y no más)

- Solo Linux ejecutado (bwrap 7/7 ya medido + ahora Landlock L3 11/11); Windows
  (Docker Desktop) y macOS (Seatbelt) siguen solo con tests de abstracción/argv
  en esta máquina.
- El guard L3 gestiona **solo derechos de escritura** por diseño (lectura y
  ejecución no se restringen); `WriteConfiner::new` permite siempre
  `std::env::temp_dir()` y `/dev/null`; `truncate` exige ABI≥3 (aquí ABI 8).
- Activación **opt-in** (`LAI_LANDLOCK=1`; `LAI_REQUIRE_LANDLOCK=1` falla
  cerrado si no hay Landlock). El test de integración usa `sandbox:false` para
  ejercitar Landlock sin bubblewrap (en `auto`, bwrap tiene prioridad).
- Un solo host/kernel/locale; `tests live` siguen fuera de `make check`
  (ignorados explícitamente); sin validación externa ni repetibilidad
  multi-host. Por eso no se llega a 90 (medición repetida + validación
  externa).

## Decisión

**#17 84→87 (+3)**: se midió el pendiente «Landlock L3 e2e» con 11 escenarios
reales + integración `run_command`; el límite de plataforma (Windows/macOS)
sigue declarado y bloquea 90.

## Archivos

- `lai_rust/tests/landlock_real_e2e.rs` (batería real, `#[ignore]`)
- `DOCS/PUNTAJES_PROGRAMACION_AUTONOMA.md` (fila #17 84→87 + historial)
- `DOCS/CAMBIOS_2026-12-18_REGLA26_MODELO_PEQUENO_INTELIGENTE.md` (Addendum 11)
- `DOCS/README.md` (índice)
