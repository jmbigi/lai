# CAMBIOS 2026-12-30 — Arreglo de 3 defectos de `lai` detectados en pruebas locales (Reglas 10/16/17/22)

## Problema (antes)

Pruebas locales reales con el modelo entrenado (8 escenarios, 2026-12-29/30)
detectaron 3 defectos verificables en el CLI:

1. **`lai code <desc> x.rs` falla siempre (3/3 iteraciones).**
   `validate_code()` (`commands.rs`) ejecutaba `python3 -c "import ast..."`
   sin importar la extensión del destino, y el prompt decía
   "Generate ONLY valid Python code". Un `fn doble(x: i32)` nunca pasa
   `ast.parse` → "FILE NOT CREATED", EXIT=1. El dispatcher por extensión
   ya existía en `validate_syntax()` pero el flujo `code` no lo usaba.
2. **`lai plan generate` ignora `--model` y sale con EXIT=0 en error.**
   `create_plan_from_task()` cargaba `lai_models.json` y enrutaba al perfil
   del registro (qwen3:8b en Ollama) sin mirar el `--model` pedido; con el
   servidor local de prueba devolvía 404 "model not found" y el proceso
   terminaba igualmente con código 0 (el `Err(e)` solo hacía `eprintln!`).
3. **`lai fix fichero.py --auto` imprime "✅ Fix complete" sin cambiar nada.**
   `cmd_fix()` solo tenía rama Rust (clippy/fmt bajo `Cargo.toml`); para un
   `.py` no entraba en ninguna rama e igualmente imprimía éxito.

## Cambios (después)

- `lai_rust/src/planner.rs`
  - `same_model()` (insensible a mayúsculas y `:`/`-`).
  - En `create_plan_from_task`: si **ningún** perfil del registro corresponde
    al `--model` pedido, se construye un perfil sintético con ese modelo y el
    `--base-url` dado (aviso explícito por consola); si corresponde, el
    registro manda como hasta ahora (REQ-007 intacto).
  - `cmd_plan` (`commands.rs`): `Plan generate` en error → `exit(1)`.
- `lai_rust/src/commands.rs`
  - `target_language()`, `validate_code_for()` (dispatch por extensión:
    py→ast, rs→`rustc --edition 2021 --crate-type lib --emit=metadata`,
    js→`node --check`; sin parser local fiable → no se bloquea, igual que
    `validate_syntax`), `render_for_target()` (destino no-Python existente =
    reemplazo completo; el flujo de inserción con sangría es Python).
  - `cmd_code`: prompt con el lenguaje del destino; envoltorio
    `class Test:` y contrato ejecutable solo para Python (para no-Python se
    declara "solo sintaxis" — Regla 6, sin afirmar más de lo verificado).
  - `cmd_fix` reescrito: rama Python con `ruff` (`check --fix` / `format`),
    rama Rust igual pero **sin éxito falso**: se acumulan motivos
    `unresolved`; sin nada ejecutado o con pendientes → mensaje honesto y
    `exit(1)`. Helpers: `bash_run`, `ruff_available`, `ruff_run`,
    `join_output`, `dir_looks_python`.
  - Tests unitarios `code_language_tests` (3 tests: mapa de lenguajes,
    dispatch de validación con rustc real, render no-Python).

## Metodología (antes/después, n, criterio) — Reglas 16/22

| Defecto | Antes (n=1 o 3) | Después (n) | Criterio |
|---|---|---|---|
| `code x.rs` | 0/3 OK (SyntaxError ast) | ver tabla de pruebas | EXIT=0 + archivo creado + `Validation passed` |
| `plan generate --model` | 404 + EXIT=0 | ver tabla de pruebas | usa el modelo pedido o EXIT≠0 |
| `fix .py --auto` | éxito sin cambios | ver tabla de pruebas | ruff aplica/verifica o EXIT≠0 con motivo |
| regresión `code` .py | PASS (2 escenarios) | `cargo test` + re-ejecución | mismos escenarios siguen PASS |

## Verificación (resultados reales, 2026-12-30)

| Defecto | Antes | Después (n=1 por escenario) | Criterio |
|---|---|---|---|
| `code x.rs` | 0/3 OK, EXIT=1, sin archivo | **EXIT=0, archivo creado** (`fn double_number(num: i32) -> i32 { num * 2 }`), `Validation passed (syntax only)` | EXIT=0 + archivo + validación |
| `plan generate --model` | 404 + EXIT=0, sin archivos | **aviso "no está en el registro" + usa `base-q4_k_m.gguf` en 8080**, SPEC.md/PLAN.json/PLAN_TREE.json creados, EXIT=0 real | usa el modelo pedido |
| `fix .py --auto` | "✅ Fix complete" sin cambios | `ruff: Found 2 errors (2 fixed, 0 remaining)` → imports eliminados + `ruff format` (`def calcular_total(precios):`), EXIT=0 | cambios verificados en el archivo |
| honestidad `fix` (nuevo) | — | `.txt` sin arreglador → `❌ No se ejecutó ningún arreglador`, **EXIT=1** | sin éxito falso |
| regresión `code` .py | PASS (2 escenarios) | `cargo test --lib` → **832 passed, 0 failed** (829 + 3 nuevos `code_language_tests`) | sin regresiones |

- `cargo fmt --check` EXIT 0 · `cargo clippy --all-targets -- -D warnings` EXIT 0 ·
  `cargo test --lib` 832/0.
- Re-ejecución de las pruebas 3 (code .rs), 5 (fix .py) y 8 (plan generate)
  con el servidor local 8080 y el modelo `base-q4_k_m.gguf` (scripts en
  `%TEMP%\opencode\rerun3.ps1`, `rerun5.ps1`).

## Fuentes (Regla 17)

- rustc `--emit=metadata` / `--crate-type lib` (type-check sin link):
  <https://doc.rust-lang.org/rustc/command-line-arguments.html> y
  <https://rustc-dev-guide.rust-lang.org/backend/libs-and-metadata.html>.
- `node --check` "Syntax check the script without executing":
  <https://nodejs.org/api/cli.html>.
- `ruff check --fix` y configuración por proyecto (`pyproject.toml`):
  <https://docs.astral.sh/ruff/tutorial>, <https://docs.astral.sh/ruff/usage>,
  <https://docs.astral.sh/ruff/configuration>.
- Códigos de salida de procesos (exit ≠ 0 en fallo): manejo propio en
  `std::process::exit` de Rust (`std::process::exit` docs, doc.rust-lang.org).

## Límites

- ts/tsx/jsx/go: sin parser local fiable en el flujo `code` → no se
  validan (mismo criterio que `validate_syntax`); se declara.
- Contrato ejecutable (`CONTRACT:`) sigue siendo solo-Python.
- `fix --fix-type types` para Python no tiene auto-fix local → exit 1
  honesto (mypy no reescribe código).
