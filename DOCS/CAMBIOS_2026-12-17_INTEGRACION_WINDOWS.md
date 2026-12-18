# CAMBIOS_2026-12-17_INTEGRACION_WINDOWS

**Fecha:** 2026-12-17
**Reglas aplicables:** 0, 4, 10, 12, 14, 15, 16, 17, 18, 22
**Requisito:** REQ-055
**Estado:** implementado, probado y documentado

---

## Antes

- La rama `windows` (`9810377`, localizador BM25) estaba 20 commits por
  detrás de `origin/main` (`552d364`, que ya contenía `origin/master`): faltaban
  `LAI_TEST_CMD` acotado, `find_files` con sugerencia, búsqueda de memoria por
  entidad, cascada formal, medición de tool calling n=105/e2e n=32,
  estancamiento con progreso, `doctor --strict`, tablero de autonomía, lint de
  producción, manifiesto de entrenamiento, validación de `PLAN_TREE.json`,
  dedup real, Tool RAG sin coste por consulta, y nivel formal en
  `VerificationEngine`.
- En Windows, `run_test_command` (`LAI_TEST_CMD`), `run_command`/`bash`
  (`tools.rs`), `contract.rs` y `verify_clean.rs` construían `cmd /C` con
  `.arg("/C").arg(command_line)`. Rust escapa las comillas internas (`\"`), así
  que comandos acotados con comillas (p. ej. `python -c "import sys; sys.exit(0)"`)
  fallaban con código 1. El test `scoped_test_command_reports_failure` fallaba
  en Windows al integrar `main`.
- El localizador BM25 no tenía evaluador offline ni medición de recall; al
  superar `max_files`, el subconjunto indexado dependía del orden de `read_dir`.
  En el piloto n=5, los archivos de test dominaban el top-3 en 4/5 instancias
  mientras el parche gold de SWE-bench es el parche de solución.
- En Windows fallaban 6 tests Python de los arneses de investigación:
  `scripts/compare_agents.py` y `scripts/ablate.py` llamaban a `bash` (que en
  Windows resuelve al stub de WSL sin distribución) y elegían un binario
  `target/.../lai` sin `.exe`; los tests usaban stubs `#!/bin/bash` no
  ejecutables vía `CreateProcess`.

## Después

- **Integración de `origin/main` en `windows`**: merge de `552d364` sobre
  `9810377`; único conflicto en `DOCS/README.md` (se conservaron ambas listas
  de registros de cambio). Sin conflictos en código. `origin/master` es
  ancestro de `origin/main`, así que el merge incorpora main y master.
- **Shell Windows correcto**: nueva función `tools::shell_command` que en
  Windows usa `CommandExt::raw_arg` (`cmd /C <línea sin escapar>`) y en Unix
  `sh -c`. Se usan en `tools.rs` (`run_command`/`bash`), `commands.rs`
  (`run_test_command`/`LAI_TEST_CMD`), `contract.rs` y `verify_clean.rs`.
  El test `scoped_test_command_reports_failure` usa el intérprete con pytest y
  comillas dobles; pasa en Windows.
- **Localizador (REQ-055)**:
  - `scripts/evaluate_localizer.py` + `tests/test_evaluate_localizer.py`:
    evaluador offline determinista (hit@1/3/5, MRR, IC95 Wilson, `PRELIMINAR`
    si n<30) sobre repos extraídos de imágenes SWE-bench y gold del parche.
  - Pre-registro `PREREGISTRO_LOCALIZADOR_OFFLINE_2026-12-17.md`: H1 (términos
    en backticks) no evaluable (activación 2/5 < 4/5, Regla 18); H2 (prior de
    ruta 0.5 para tests, sin excluir) pre-registrada y medida.
  - Resultado H2 en n=5 PRELIMINAR: hit@1 1/5 → 2/5, hit@3 3/5 → 3/5,
    hit@5 3/5 → 4/5, MRR 0,367 → 0,507; mecanismo activo 5/5. Detalle en
    `DOCS/MEDICION_LOCALIZADOR_OFFLINE_2026-12-17.md`.
  - `collect_source_files` ordena por nombre antes de `max_files` (determinismo).
- **Arneses Python portables en Windows**: `resolve_bash()` (override
  `LAI_BASH`, sondeo `bash -c "exit 0"` y preferencia por Git Bash en
  Windows) en `scripts/compare_agents.py` y `scripts/ablate.py`; `LAI_BIN`
  usa `lai.exe` en Windows; stubs de test portables (`.cmd`/`sys.executable`)
  en `tests/test_compare_agents.py` y `tests/test_ablate.py`. Los 6 tests que
  fallaban pasan (32/32 en ambos archivos).
- **Documentación**: conteo de subcomandos actualizado a 42 en `DOCS/README.md`
  y `DOCS/DOCS_REFERENCE.md`; `AGENTS.md` deja de fijar el número obsoleto.

## Verificación

- `cargo fmt --check` OK.
- `cargo clippy --all-targets -- -D warnings` OK.
- `cargo test --quiet`: lib 762 passed, 0 failed, 12 ignored; todos los targets
  de integración no ignorados OK.
- `cargo test --lib localizer`: 6 passed (incluye prior y cap determinista).
- `cargo test --lib scoped_test_command_reports_failure`: 1 passed en Windows.
- `python -m pytest tests/ -q`: 168 passed, 9 skipped, 0 failed.
- `python -m pytest tests/test_evaluate_localizer.py -q`: 8 passed.
- `python scripts/check_docs_index.py`, `check_docs_stats.py`,
  `check_metarules.py`, `check_tests.py`, `check_autonomy_scores.py`: OK.

## Referencias externas (Regla 17)

- Rust `std::os::windows::process::CommandExt::raw_arg`: append literal sin
  quoting, indicado para `cmd.exe /C`
  (<https://doc.rust-lang.org/stable/std/os/windows/process/trait.CommandExt.html>).
- SWE-bench: Jimenez et al., arXiv:2310.06770 (separación `patch` /
  `test_patch`).
- Agentless: Xia et al., arXiv:2407.01489 (localización determinista previa).
- Repository-level Code Search: Gandhi et al., arXiv:2502.07067 (BM25 como
  etapa de recuperación).
- BM25: Robertson & Zaragoza (2009).

Assisted-by: Command Code — código propio de lai (Regla 5).
Revisado-por: pendiente (operador).
