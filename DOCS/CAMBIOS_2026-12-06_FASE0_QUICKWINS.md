# Cambios 2026-12-06 — Fase 0 y quick wins

**Regla 10** — registro antes/después de la auditoría de línea base y de las
correcciones rápidas derivadas de ella.

## Antes

- El árbol de trabajo **no compilaba ni pasaba los tests** en varios momentos de
  la sesión: `policy.rs` usaba `signature` después de moverla, y más tarde
  `repomap.rs` tenía un doble `#[derive(Clone)]` sobre `FileInfo`.
- `cargo fmt --check` fallaba con 70–85 diferencias (`context_budget.rs`,
  `tui.rs`, `repomap.rs`, `policy.rs`, `session_budget.rs`).
- `cargo clippy --all-targets -- -D warnings` fallaba por `needless_borrow` en
  `measurement.rs`, `redundant_closure` en `repomap.rs` y tres
  `field_reassign_with_default` en los tests de `policy.rs`.
- Dos tests fallaban: `policy::write_limit_is_enforced…` (usaba `src/lib.rs`,
  protegido en el workspace de lai) y
  `session_budget::warns_at_eighty_percent…`.
- `SessionBudget::check_call` **no acumulaba la reserva**: dos llamadas
  consecutivas podían superar el límite por separado porque `tokens_used` solo
  crecía en `commit`. Incumplía el criterio C.4 del plan (reserva atómica).
- `DOCS/ESTADO_2026-12-06.md` declaraba 385 tests, 25 subcomandos y 17
  herramientas; el real era 427 tests (librería + integración + doc-tests), 33
  subcomandos y 27 herramientas.
- `models/` (27 G), `datasets/` y `tmp_repos/` no estaban en `.gitignore`.

## Después

- `SessionBudget` mantiene `tokens_reserved`/`cost_cents_reserved`, los proyecta
  en `check_at`, y añade `settle()` (libera la reserva y contabiliza el consumo
  real) y `release()` (libera una llamada fallida). `auto` usa `settle` en éxito
  y `release` en error, de modo que ninguna reserva queda colgada.
- Tests nuevos que prueban el criterio de aceptación: `settle_releases_…`,
  `consecutive_reservations_cannot_exceed_the_limit` y
  `release_frees_a_failed_call_without_charging_it`.
- Los tests de `policy.rs` construyen `PolicyConfig` con `..Default::default()` y
  usan rutas no protegidas (`lib.rs` dentro de un `TempDir`).
- `measurement.rs` y `repomap.rs` corregidos según clippy.
- `cargo fmt` aplicado a todo el crate.
- `DOCS/ESTADO_2026-12-06.md` corregido con los conteos reales y una nota de
  auditoría; `README.md:263` ya derivaba de `GENERATED:STATS`.
- `.gitignore` cubre `models/`, `datasets/` y `tmp_repos/`.

## Verificación

| Comando | Resultado |
|---|---|
| `cargo fmt --check` | OK |
| `cargo clippy --all-targets -- -D warnings` | OK |
| `cargo test` | **451 passed, 21 ignored, 0 failed** |
| `python3 scripts/check_metarules.py` | OK (103 comprobaciones) |
| `python3 scripts/check_docs_stats.py` | OK (33 subcomandos, 27 herramientas) |

## Fuera de alcance

- Fase 2 completa: persistencia SQLite del presupuesto, reserva entre procesos,
  `write_scopes` por nodo, manifiesto de tests protegidos.
- Fase 3: `verify-clean` con worktree limpio y parche inmutable por SHA-256.
- Fase 4/5: contexto por tokens reales, huella de fallo y Best-of-N.

Assisted-by: DeepSeek V4.1 Flash (opencode)
Revisado-por: pendiente de revisión humana
