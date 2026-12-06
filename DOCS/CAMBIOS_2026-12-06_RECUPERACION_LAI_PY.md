# Cambios 2026-12-06 — Recuperación de `lai.py` (corrupción en HEAD)

**Regla 10** — registro antes/después de un defecto de integridad detectado
durante la verificación final.

## Antes

- `lai.py` (CLI Python legado) estaba **estructuralmente corrupto** desde el
  commit `e33a406` («auto commit after replace_lines»): las primeras líneas
  eran un módulo `fibonacci` de ejemplo y todo el CLI real quedó anidado dentro
  de `fibonacci_iterative`.
- `python3 -m py_compile lai.py` **pasaba**, porque el cuerpo completo era
  válido dentro de esa función. Por eso ninguna comprobación sintáctica lo
  detectó.
- `import lai` fallaba con `NameError: name 'Optional' is not defined` (el
  `from typing import …` estaba en la línea 1063, después de su primer uso).
- `pytest tests/` **no recolectaba**: `ERROR tests/test_lai.py` y
  `tests/test_lai_extra.py` con el mismo `NameError`.

## Después

- La restauración se aplicó en el commit `2fefdc0` («restore lai.py header,
  imports and CLI entry point»); esta nota documenta el hallazgo y la
  verificación, no un cambio de código adicional.
- Se recuperó el encabezado sano de `a3f63cd` (última versión correcta) y se
  conservó el cuerpo actual del archivo, que sí tenía mejoras posteriores
  (formato `black`, correcciones de `bare pass`).
- `python3 -m py_compile lai.py` → OK.
- `python3 -m pyflakes lai.py` → sin nombres indefinidos.
- `python3 -c "import lai"` → OK.
- `pytest tests/` → **113 passed, 9 skipped** (antes: 2 errores de colección).
- Se conservó una copia del archivo corrupto en
  `/tmp/user/1000/opencode/lai_corrupt_backup.py` para trazabilidad.

## Verificación

| Comando | Resultado |
|---|---|
| `python3 -m py_compile lai.py` | OK |
| `python3 -m pyflakes lai.py` | sin `undefined name` |
| `python3 -c "import lai"` | OK |
| `pytest tests/` | 113 passed, 9 skipped |
| `pytest swebench/` | 234 passed |
| `cargo test` | 511 passed, 21 ignored, 0 failed |
| `cargo clippy --all-targets -- -D warnings` | OK |
| `python3 scripts/check_metarules.py` | OK (103) |

## Notas

- `lai_fixed.py` (3 KB, del 4 de diciembre) es un artefacto versionado ajeno a
  este cambio; no se ha tocado.
- La reconstrucción no elimina la causa: `auto` puede volver a sobrescribir un
  archivo con código de ejemplo. La defensa es el verificador (`verify-clean`)
  y la guarda de manifiestos/`allow_shrink`, no solo `py_compile`.

Assisted-by: DeepSeek V4.1 Flash (opencode)
Revisado-por: pendiente de revisión humana
