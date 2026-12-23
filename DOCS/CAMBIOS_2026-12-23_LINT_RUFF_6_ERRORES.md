# Cambio 2026-12-23 — `ruff check .` de 6 errores a 0

**Regla 10:** registro antes/después.
**Regla 16:** diagnóstico previo y comparación de alternativas.
**Regla 17:** investigación externa citada (documentación oficial de Ruff).
**Requisitos relacionados:** REQ-006 (verificación), REQ-054 (salud interna).
**Estado:** implementado y verificado; `ruff check .` y `make lint` en verde.

---

## 1. Problema (diagnóstico antes del cambio)

`ruff check .` fallaba con exactamente **6 errores** en cuatro archivos:

```text
$ ruff check .
T201 `print` found
 --> lai_rust/data/hello.py:1:1
W292 No newline at end of file
 --> lai_rust/data/hello.py:1:23
B023 Function definition does not bind loop variable `ranked`
 --> swebench/measure_localizer_hit.py:124:29
B023 Function definition does not bind loop variable `targets`
 --> swebench/measure_localizer_hit.py:124:49
C416 Unnecessary dict comprehension (rewrite using `dict()`)
 --> tests/test_tool_descriptions.py:18:12
SIM103 Return the condition `"<tool_call" in (case.get("raw_generated") or "")` directly
 --> tests/test_toolcall_contabilidad.py:27:5

Found 6 errors.
```

Diagnóstico por caso:

| # | Regla | Archivo | Causa real |
|---|-------|---------|------------|
| 1-2 | T201, W292 | `lai_rust/data/hello.py` | Demo generada por `lai auto` (`print('Hello, World!')`), no producto. El `pyproject.toml` excluía `lai_rust/hello.py`, pero el artefacto nuevo se escribió en `lai_rust/data/`. |
| 3-4 | B023 | `swebench/measure_localizer_hit.py:123` | `hit` se definía dentro del bucle `for row in rows` y cerraba sobre `ranked`/`targets`; la regla avisa de que el cierre no liga la variable de iteración. En este script el problema es **latente**, no observable: `hit` se usa solo en la misma iteración, antes de reasignar `ranked`/`targets`. |
| 5 | C416 | `tests/test_tool_descriptions.py:18` | Comprehensión `{name: desc for name, desc in iterable}` donde el iterable ya produce pares; equivale a `dict(iterable)`. |
| 6 | SIM103 | `tests/test_toolcall_contabilidad.py:27` | `if cond: return True` / `return False` al final de la función. |

Consecuencia: `make check` falla en el paso `lint` antes de ejecutar el resto de
verificaciones, y la fila «Salud interna» del tablero (Regla 21) no refleja un
estado verde real.

## 2. Alternativas evaluadas (Regla 16)

| Caso | Alternativa | Decisión |
|------|-------------|----------|
| `lai_rust/data/hello.py` | Añadir `per-file-ignores` para T201/W292 | **Rechazada**: es código ajeno al producto; la decisión 2026-12-15 ya excluye demos generadas y reserva `per-file-ignores` para reglas intrínsecas a scripts de producción. |
| `lai_rust/data/hello.py` | Corregir el archivo (quitar `print`, añadir newline) | **Rechazada**: se regenera en cada `lai auto`; el lint volvería a fallar. |
| B023 | Argumentos por defecto que ligan la variable (`def hit(k, ranked=ranked)`) | **Rechazada**: introduce `B006` (default mutable) o exige `noqa`; además oscurece la firma. |
| B023 | Mover `hit` fuera del bucle con parámetros explícitos | **Elegida**: elimina el cierre sobre la variable de iteración y conserva el comportamiento exacto. |
| C416 | `# noqa` | **Rechazada**: la reescritura con `dict()` es trivial y equivalente. |
| SIM103 | Mantener el `if` con `noqa` | **Rechazada**: el retorno directo es equivalente y más corto. |

### Contradicción detectada (P1.10)

El encargo pedía **reemplazar** `"lai_rust/hello.py"` por
`"lai_rust/data/hello.py"`. Al verificar el disco (`ls -l`), **ambos archivos
existen**:

```text
-rw-rw-r-- 1 kubuntu kubuntu 22 Dec 22 19:35 lai_rust/data/hello.py
-rw-rw-r-- 1 kubuntu kubuntu 20 Dec 11 07:03 lai_rust/hello.py
```

Eliminar la entrada antigua reintroduciría 2 errores (T201, W292) en
`lai_rust/hello.py`, que sigue siendo una demo con `print('Hello World')` y sin
newline final. Por eso se **conserva** la entrada existente y se **añade** la
nueva. No hay referencias de código a ninguna de las dos rutas: `grep -rn` solo
las encuentra en `pyproject.toml` y en documentos históricos (`DOCS/CAMBIOS_*`).

## 3. Cambios aplicados

1. `pyproject.toml` — se añade `"lai_rust/data/hello.py"` a `exclude` (se
   mantiene `"lai_rust/hello.py"`; ver §2). Criterio del cambio 2026-12-15:
   demos generadas se excluyen, código de producción se corrige.
2. `swebench/measure_localizer_hit.py` — `hit` sale del bucle como función de
   módulo con parámetros explícitos; las llamadas pasan `ranked` y `targets`:

   ```python
   def hit(k: int, ranked: list[str], targets: list[str]) -> bool:
       """¿Está algún fichero del parche oficial en el top-k del ranking?"""
       return any(t in ranked[:k] for t in targets)
   ```

   y en el bucle: `hit(1, ranked, targets)`, `hit(5, ranked, targets)`,
   `hit(8, ranked, targets)` (misma expresión en el `print`). La comparación
   `t in ranked[:k]` y el orden de evaluación no cambian.
3. `tests/test_tool_descriptions.py` — `return dict(re.findall(...))`.
4. `tests/test_toolcall_contabilidad.py` —
   `return "<tool_call" in (case.get("raw_generated") or "")`.

No se añadió ninguna regla global nueva, ni `noqa`, ni `per-file-ignores` en
producción.

## 4. Investigación externa (Regla 17)

Fuentes oficiales de la herramienta (no literatura académica: el alcance es una
regla de lint concreta, no un tema global; se limita la afirmación a eso):

- Ruff, *function-uses-loop-variable* (B023), derivada de flake8-bugbear:
  <https://docs.astral.sh/ruff/rules/function-uses-loop-variable/>
  — “The loop variable is not bound in the function definition”; propone
  argumentos por defecto o `functools.partial`. Aquí se evita el default
  mutable pasando parámetros explícitos.
- Ruff, *unnecessary-comprehension* (C416), derivada de flake8-comprehensions:
  <https://docs.astral.sh/ruff/rules/unnecessary-comprehension/>
  — `{a: b for a, b in iterable}` → `dict(iterable)` cuando los elementos no
  cambian; advierte de falsos positivos solo al iterar un *mapping*, que no es
  el caso (`re.findall` devuelve una secuencia de tuplas).
- Ruff, *needless-bool* (SIM103), derivada de flake8-simplify:
  <https://docs.astral.sh/ruff/rules/needless-bool/>
  — `if x: return True; return False` → `return x`.
- Ruff, *Settings — `exclude`*:
  <https://docs.astral.sh/ruff/settings/#exclude>
  — rutas y patrones que Ruff omite por completo.
- Ruff, *Settings — `per-file-ignores`*:
  <https://docs.astral.sh/ruff/settings/#per-file-ignores>
  — excepciones por archivo/patrón; se usa para reglas que no aplican por la
  naturaleza del archivo, no para ocultar errores generales.
- Ruff, *The Ruff Linter — error suppression*:
  <https://docs.astral.sh/ruff/linter/#error-suppression>
  — `noqa` como último recurso; no se usó.

## 5. Después

Archivos modificados:

- `pyproject.toml` (+1 línea en `exclude`).
- `swebench/measure_localizer_hit.py` (función `hit` a nivel de módulo).
- `tests/test_tool_descriptions.py` (`dict(...)`).
- `tests/test_toolcall_contabilidad.py` (retorno directo).
- `DOCS/CAMBIOS_2026-12-23_LINT_RUFF_6_ERRORES.md` (este registro).
- `DOCS/README.md` (índice).

Diff resumido:

```text
 pyproject.toml                      |  1 +
 swebench/measure_localizer_hit.py   | 17 ++++++++++-------
 tests/test_tool_descriptions.py     |  7 +++----
 tests/test_toolcall_contabilidad.py |  4 +---
 4 files changed, 15 insertions(+), 14 deletions(-)
```

## 6. Verificación (salida real, 2026-12-23)

| Comando | Resultado |
|---|---|
| `ruff check .` | `All checks passed!` (6 → 0), EXIT 0 |
| `make lint` | `All checks passed!`, EXIT 0 |
| `python3 -m py_compile swebench/measure_localizer_hit.py tests/test_tool_descriptions.py tests/test_toolcall_contabilidad.py` | EXIT 0 |
| `python3 -m pytest tests/test_tool_descriptions.py tests/test_toolcall_contabilidad.py -q` | `6 passed in 1.77s` |
| `python3 -m pytest tests/ -q` | `397 passed, 9 skipped in 77.00s`, EXIT 0 |
| Comprobación de `hit()` (`hit(1, ['a.py','b.py'], ['b.py']) is False`; `hit(5, …) is True`; `hit(1, [], …) is False`) | `hit() semantica OK` |
| `python3 scripts/check_docs_index.py` | OK, este documento indexado |
| `python3 scripts/check_metarules.py` | `RESULTADO: OK (126 comprobaciones)` |
| `python3 scripts/check_autonomy_scores.py` | `RESULTADO: OK` |
| `python3 scripts/progress_review.py --check` | `VEREDICTO: CUMPLE`, EXIT 0 |

Salidas completas en `/tmp/user/1000/opencode/lint6/` (artefacto local, no
versionado).

## 7. Riesgos y límites

- La exclusión de `lai_rust/data/hello.py` es una exclusión **declarada** de un
  artefacto de demo, no un verde ficticio: el archivo es
  `print('Hello, World!')` generado por `lai auto`. Si ese contenido pasara a
  ser producto, la ruta debe salir de `exclude`.
- `hit` cambia de forma (cierre → función con parámetros). El comportamiento es
  idéntico porque los parámetros se pasan en la misma iteración; se verificó con
  la comprobación explícita de §6. No hay tests unitarios previos para este
  script de medición.
- El documento del 2026-12-15 nombra `lai_rust/hello.py`; es histórico y no se
  corrige retroactivamente (política de `DOCS/README.md`). La diferencia se
  explica aquí.
- Nada de esto altera el binario Rust, el entrenamiento ni el servicio de
  especialización.

## 8. Coste de reversión

Bajo. Revertir los cuatro archivos restaura el estado anterior; no hay
migraciones, datos, API pública ni dependencias nuevas. El coste de no revertir
es nulo: el cambio solo elimina errores de lint y conserva el comportamiento.

## 9. Autoría y uso de IA

Assisted-by: DeepSeek V4.1 Flash (opencode)
Revisado-por: pendiente de revisión humana

## 10. Registros normativos asociados (2026-12-23)

- **Regla 22 / `CHECKLIST_ENTREGA.md`**: fila fechada añadida en
  `DOCS/AVANCES.md` con el antes→después medido (6 errores → 0) y los artefactos
  (los cuatro archivos de código/config y este documento).
- **P1.20**: lección `L-2026-204` en `.docs/lessons/2026.yaml` (último id real
  verificado: `L-2026-203`; se usa el siguiente libre) y sección narrativa en
  `LECCIONES_APRENDIDAS.md`. Hallazgo: la exclusión de Ruff apuntaba a
  `lai_rust/hello.py` mientras el archivo generado vivía en
  `lai_rust/data/hello.py`, así que la política de exclusión de demos dejó de
  aplicarse sin que ningún guardián lo detectara. Recomendación: validar que
  cada entrada concreta (sin glob) de `exclude` exista y fallar si no.
- **Regla 21**: `ruff check .` limpio y `check_autonomy_scores.py` OK, así que se
  actualizó **solo la evidencia** de la fila 20 de
  `DOCS/PUNTAJES_PROGRAMACION_AUTONOMA.md` con fecha y comando real. La nota 89
  **no cambia**: no hay medición nueva de capacidad, solo un lint limpio.
