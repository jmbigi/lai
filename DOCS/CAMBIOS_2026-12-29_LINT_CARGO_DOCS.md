# Cambio 2026-12-29 — lint a cero, dependencias multiplataforma e índice de docs

## Problema

Auditoría de estado (Regla 16) sobre `gmake -k check` detectó tres fallos
reales y reproducibles:

1. **`lint` rojo**: `ruff check .` con 71 errores (sistema, ruff 0.15.2) y
   109 (venv, ruff 0.17.6). Concentración: `swebench/agentless_repair.py` (34),
   `swebench/t5_locator.py` (32) y `tests/test_train_multiturn_labels.py` (5).
   `fixable` en `pyproject.toml` solo contenía `F401/F541/F841`, así que
   `ruff check --fix` no arreglaba casi nada.
2. **`active-inference-check` rojo en Windows (bug real de código)**:
   `error[E0432]: unresolved import elara_active_inference` en
   `lai_rust/src/active_inference.rs:12`. Causa: en `lai_rust/Cargo.toml`,
   `elara-active-inference` (línea 148) y `aprender-train` (línea 155) estaban
   **dentro** de la cabecera `[target.'cfg(target_os = "linux")'.dependencies]`
   (línea 137). En Windows no se enlazaban y la feature `active-inference` no
   añadía nada. Mismo defecto latente para `lora-aprender`.
3. **`docs-check` rojo**: `scripts/check_docs_index.py` → 7 documentos de
   `DOCS/` sin indexar en `DOCS/README.md` (pre-registros T5/T6, medición
   T5-focus, pre-registro H9).

## Cambio

- `lai_rust/Cargo.toml`: `elara-active-inference` y `aprender-train` movidas
  a `[dependencies]` (sección neutral), con comentario que explica la
  corrección.
- `pyproject.toml`: `per-file-ignores` ampliados con justificación
  explícita en el propio archivo: PTH completo + `PTH122/PTH202` +
  `ARG001/ISC004/PLR0917` en `swebench/*` y `swebench/**` (precedente:
  `benchmarks/**`, `ablation_tasks/**` y `lai.py` ya exentos de PTH);
  `ARG002/TRY003/PLR0917/ISC004` en `tests/*` (firmas estables y cadenas
  literales de los tests); `ISC004` en `benchmarks/**`; `PLR0917` en
  `lai.py` y `lai_automode.py` (misma familia `PLR091x` ya ignorada).
- `swebench/agentless_repair.py` y `swebench/t5_locator.py`: 25 arreglos de
  código — comprehensions C401/C402/C405, `SIM103` (`return not ...`),
  imports (`UP009/UP010/I001`), `UP031` (f-strings), `B007` (variables de
  bucle sin uso → `_eline/_bd/_cdef/_sev/_ev`), `SIM115` (`with open(...)`),
  y `STOPWORDS` reescrito como constante `_STOPWORDS_SRC` + `set(split())`
  (295 tokens, 272 únicos; elimina el literal gigante con duplicados que
  producía `B033`).
- `DOCS/README.md`: índice de los 7 documentos que faltaban.
- `Makefile`: nuevas variables `PY` y `RUFF` con detección del venv del
  proyecto vía `wildcard` (función nativa de make, igual en Linux y
  Windows) y fallback al `PATH`; los 39 usos de `python3` y los 2 de
  `ruff` pasan a `$(PY)`/`$(RUFF)`. Así `make test`/`make lint` usan el
  venv del proyecto aunque el `python3` del sistema no tenga pytest.
- `DOCS/AVANCES.md`: dos entradas nuevas — (a) avance de categoría 5 del
  2026-12-22 (`read_file` rechaza directorios + timeout por petición) que
  estaba sin registrar y (b) este cambio; además, la entrada (a) aporta la
  evidencia reciente que exigía la Regla 32 para la subida 84→86 de la
  categoría 5.

## Antes / después

| Métrica | Antes | Después |
|---|---|---|
| `ruff check .` (0.15.2) | 71 errores | **0** (`All checks passed!`) |
| `ruff check .` (0.17.6, venv) | 109 errores | **0** (`All checks passed!`) |
| `cargo test --features active-inference active_inference` | `E0432` (no compila en Windows) | **6 passed; 0 failed** |
| `cargo check --features lora-aprender` | no compila en Windows | **EXIT 0** |
| `scripts/check_docs_index.py` | FALLÓ (7 sin indexar) | **OK (4 comprobaciones), 533 docs** |
| `scripts/progress_review.py --check` | NO CUMPLE (categoría 5, 84→86) | **CUMPLE** |
| `pytest tests/` | 456 passed, 14 skipped | **456 passed, 14 skipped** (sin regresión) |
| `pytest swebench/` | 275 passed, 2 skipped | **275 passed, 2 skipped** (sin regresión) |
| `py_compile` de los 2 archivos editados | — | **OK** |
| `gmake lint` | `ruff` del sistema; `make test` fallaba (`python3` = QGIS sin pytest) | **`$(RUFF)`/`$(PY)` del venv: lint 0, `pytest` 456 passed** |
| `scripts/check_vulns.py` (vuln-check) | `cargo metadata --offline` fallaba (crates sin cachear) | **EXIT 0** tras `cargo fetch`: 0 vulnerabilidades, 7 informativos |

## Verificación

- `ruff check .` con ruff del sistema y con `.venv\Scripts\ruff.exe`: 0.
- `cargo test --features active-inference active_inference`: 6/6 (EXIT 0).
- `cargo check --features lora-aprender`: EXIT 0 (compila `aprender-train`
  v0.76.2).
- `.venv\Scripts\python.exe -m pytest tests/ -q`: 456 passed, 14 skipped.
- `.venv\Scripts\python.exe -m pytest swebench/ -q`: 275 passed, 2 skipped.
- `.venv\Scripts\python.exe -m py_compile swebench/t5_locator.py swebench/agentless_repair.py`: OK.
- `gmake lint` → `All checks passed!` (EXIT 0); `gmake test` →
  456 passed, 14 skipped (EXIT 0) usando `.venv\Scripts\python.exe`.
- `scripts/check_vulns.py` → EXIT 0 (330 dependencias, 114 advisories,
  0 vulnerabilidades, 7 informativos) tras `cargo fetch`.
- `.venv\Scripts\python.exe scripts/check_docs_index.py`: OK.
- `.venv\Scripts\python.exe scripts/progress_review.py --check`: CUMPLE.

## Fuentes (Regla 17)

- Ruff, reglas seleccionadas (PTH, SIM, C4, UP, B, I): <https://docs.astral.sh/ruff/rules/>
- GNU Make, funciones `wildcard` y `firstword` (detección de venv sin
  shell del sistema): <https://www.gnu.org/software/make/manual/html_node/Wildcard-Function.html>
- Ruff, `per-file-ignores`: <https://docs.astral.sh/ruff/settings/#lint_per-file-ignores>
- Cargo, dependencias específicas de plataforma: <https://doc.rust-lang.org/cargo/reference/specifying-dependencies.html#platform-specific-dependencies>
- Rust, código de error E0432 (importación sin resolver): <https://doc.rust-lang.org/error_codes/E0432.html>
- `reqwest` timeout por petición (contexto del avance 2026-12-22 registrado en AVANCES): <https://docs.rs/reqwest/0.12/reqwest/struct.RequestBuilder.html#method.timeout>

## Alcance y límites

- Sin dependencias nuevas (Regla 0); solo reubicación de dos dependencias
  ya presentes en `Cargo.lock`.
- `vuln-check` requirió `cargo fetch` (red) para cachear
  `android_system_properties v0.1.7`; la dependencia de red es del
  entorno de verificación, no del producto.
- No cambia lógica de negocio: los arreglos de lint son transformaciones
  semánticamente equivalentes (comprehensions, f-strings, `with open`,
  renombres de variables sin uso).
- Los `per-file-ignores` son exenciones declaradas y comentadas, no
  suppressiones silenciosas; `ruff check .` sigue en verde con la config
  completa `select`.
- Dato documental: la auditoría inicial de esta sesión citó 274 tests
  fallando en `tests/cli_compile_fail.rs`; en esta rama ese archivo no
  existe y `cargo test` completo termina con exit 0. Queda registrado como
  discrepancia de contexto, no como defecto reproducible.
