# Cambios 2026-12-06 — Fase 1: verdad y deuda

**Regla 10** — registro antes/después de los cambios de la Fase 1 del plan de
mejora integral.

## Antes

- `lai --help` listaba **33** subcomandos reales (más el `help` automático) y
  `tools.rs` definía **27** herramientas, pero `README.md` y `AGENTS.md`
  afirmaban 21 subcomandos y 17 herramientas.
- El commit `e4a4592` declaraba «dead code warning (git_update_search_matches
  marked as used)», pero la función seguía sin llamarse: `cargo clippy`
  emitía `method git_update_search_matches is never used`. El `#[allow(dead_code)]`
  se había aplicado a `show_git_log`, no a la función del warning.
- El panel Git de la TUI activaba `search_mode` con `/` pero no procesaba
  texto: `git_update_search_matches` nunca se ejecutaba y `n`/`N` operaban
  sobre una lista de coincidencias siempre vacía.

## Después

- `scripts/check_docs_stats.py` deriva los conteos de artefactos reales:
  `lai --help` (excluyendo `help`) y los `ToolSchema` de `lai_rust/src/tools.rs`.
  Verifica bloques `GENERATED:STATS` en `README.md` y `AGENTS.md`; `--fix` los
  reescribe. No hay conteos escritos a mano en el script.
- `make docs-check` y el hook `check-docs-stats` de pre-commit fallan si la
  documentación se desincroniza. `make check` incluye `docs-check` después de
  `rust-check` para medir el binario recién compilado.
- `README.md` y `AGENTS.md` muestran **33 subcomandos** y **27 herramientas**.
- El panel Git procesa `/`, texto, `Backspace`, `Enter` y `Esc`, y
  `git_update_search_matches` vuelve a tener un llamador real. `cargo clippy
  --all-targets -- -D warnings` queda limpio.

## Verificación

| Comando | Resultado |
|---|---|
| `python3 scripts/check_docs_stats.py` | OK: 33 subcomandos, 27 herramientas |
| `cargo fmt --check` | OK |
| `cargo clippy --all-targets -- -D warnings` | OK (0 warnings) |
| `cargo test` | 427 passed, 0 failed, 21 ignored |
| `python3 scripts/check_metarules.py` | OK (103 comprobaciones) |
| `ruff check .` | 333 errores **preexistentes** (idéntico antes/después); `scripts/` está excluido de ruff |

## Fuera de alcance

- Fase 2 (`SessionBudgetGuard`, `write_scopes`, tests protegidos).
- Fase 3 (`verify-clean` y firma Ed25519).
- La tabla de comandos del README sigue siendo una selección de subcomandos
  principales; `lai --help` es la lista completa.

Assisted-by: DeepSeek V4.1 Flash (opencode)
Revisado-por: pendiente de revisión humana
