# CAMBIOS_2026-12-15_PYTEST_INTERPRETE

**Fecha:** 2026-12-15
**Reglas aplicables:** 6 (honestidad), 10, 15, 16, 17
**Estado:** implementado y verificado

---

## Antes (medido)

En Windows (esta máquina), `cargo test --lib`: 707 pasan, **2 fallan**:

- `commands::project_verification_tests::run_tests_on_generated_python_project_distinguishes_pass_fail`
- `commands::project_verification_tests::pythonpath_includes_project_dir`

Ambos por «un proyecto mínimo válido debe pasar sus tests». Reproducción
manual: `python -m pytest -q` en un directorio temporal con
`mod.py` + `test_mod.py` → `1 passed` (exit 0). El proyecto está bien; el
problema es el entorno:

```
python_bin() -> "python3"   (C:\Program Files\QGIS 3.34.8\bin\python3.exe, 3.12.4)
python3 -c pass              -> exit 0   (parece válido)
python3 -c "import pytest"   -> exit 1   (No module named pytest)
python  -c "import pytest"   -> exit 0   (C:\Python314\python.exe)
```

Causa: `python_bin()` solo comprueba `--version`, que un intérprete
parcial supera; `run_tests` ejecuta después `python3 -m pytest`, que no
existe en ese intérprete. Un proyecto correcto se reporta como roto.

## Después (mínimo)

1. Nueva `python_with_pytest()` en `commands.rs`: elige el primer
   intérprete de `["python3", "python"]` que supere
   `-c "import pytest"` (código de salida 0); si ninguno puede,
   conserva el comportamiento anterior (`python_bin()`).
2. `run_tests` usa `python_with_pytest()` para la rama Python.
   `python_bin()` no cambia para el resto de usos (validación de sintaxis
   con `py_compile`, que no necesita pytest).

## Warnings de clippy (mismo cambio)

`cargo clippy` daba 4 warnings que la política del proyecto (deny en CI)
no admite. Corregidos sin cambiar comportamiento:

- `benchmark/rapl.rs:175` `collapsible_match` → guards `if config.include_*` en el `match`.
- `commands.rs:4681` y `4746` `question_mark` → operador `?` (misma semántica de `None`).
- `sandbox_crossplatform.rs:313` `new_without_default` → `impl Default for AppContainerBackend`.

## Verificación ejecutada (2026-12-15)

| Comando | Antes | Después |
|---|---|---|
| `cargo test --lib` | 707 ok, 2 fail, 9 ignored | **709 ok, 0 fail, 9 ignored** |
| `cargo clippy` | 4 warnings | **0 warnings** |
| `cargo fmt --check` | ok | ok |

Logs: `logs/cargo_test_lib5.log` (antes), `logs/cargo_test_lib6.log`
(después), `logs/clippy_short.log` (antes), `logs/clippy_after.log`
(después).

## Referencias (Regla 17) — consultadas 2026-12-15, antes de cerrar el cambio

1. pytest, *Usage and Invocations* / *import mechanisms and sys.path*:
   `python -m pytest` añade el directorio actual a `sys.path`
   (https://doc.pytest.org/en/4.6.x/usage.html) — justifica mantener
   `PYTHONPATH` explícito en `run_tests`.
2. Python docs, *site* (https://docs.python.org/3/library/site.html) y
   *The initialization of the sys.path module search path*
   (https://docs.python.org/3/library/sys_path_init.html): `PYTHONPATH` y
   site-packages se resuelven por intérprete y entorno.
3. Stack Overflow, *ModuleNotFoundError: No module named 'pytest'*
   (https://stackoverflow.com/questions/55652866/modulenotfounderror-no-module-named-pytest):
   pytest se instala en un entorno concreto; otro intérprete no lo ve.
   Mismo síntoma que el medido aquí con el `python3` de QGIS.

Cautela: ninguna fuente se cita por encima de la medición local; el
diagnóstico se basa en las reproducciones de arriba.
