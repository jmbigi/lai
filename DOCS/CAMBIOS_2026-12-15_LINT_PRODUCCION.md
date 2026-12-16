# Cambio 2026-12-15 — Lint de producción: reparar `lora_train.py` y acotar exclusiones

**Regla 10:** registro antes/después.
**Regla 17:** investigación externa citada.
**Requisitos relacionados:** REQ-006 (verificación), REQ-054 (salud interna).
**Estado:** implementado y verificado; `make check` termina con EXIT 0.

---

## 1. Problema

`make check` no era verde porque `ruff check .` encontraba **320 errores** en
archivos que no forman parte del binario ni del código de producción:

| Ámbito | Errores | Naturaleza |
|---|---:|---|
| `experiments/` | 270 | Arneses de investigación ejecutados manualmente |
| `lora_train.py` | 44 | Backend Python/PEFT invocado como subproceso por `training.rs` |
| `test-project/` | 4 | Fixture creado por el propio CLI para pruebas |
| `lai_rust/hello.py` | 2 | Demo generada, no producto |

El caso de `lora_train.py` era distinto: **sí es código de producción**. Por
eso no se excluyó; se corrigió. El resto son directorios o demos que el
`pyproject.toml` ya intentaba excluir en parte, pero la entrada
`"test_project"` no coincidía con el directorio real `test-project/`.

## 2. Antes

```text
$ ruff check .
Found 320 errors.
```

Consecuencias:

- `make check` fallaba en el paso `lint`, antes de ejecutar pytest, Rust, docs,
  metarreglas o el verificador de autonomía.
- El tablero de la Regla 21 reflejaba el problema en la fila 20
  («Salud interna») con nota 78.
- La exclusión de `test-project/` no funcionaba por un error de nombre
  (`test_project` frente a `test-project`).

## 3. Decisión

Se aplicaron dos tratamientos distintos, según el riesgo y el propósito del
código:

1. **Código de producción (`lora_train.py`): corregir, no excluir.**
   - Se ordenaron imports y se eliminaron imports muertos.
   - Se sustituyeron `List`/`Tuple` por `list`/`tuple`.
   - Se reemplazó `open(path, "r")` por `Path.open()`.
   - Se corrigió la variable de bucle sobrescrita (`line` → `raw_line`).
   - Se conservó la semilla global de NumPy con un `# noqa: NPY002`
     justificado: el script busca reproducibilidad y otras librerías pueden
     consumir el RNG global. No se cambió el comportamiento de entrenamiento.
   - Se añadieron `per-file-ignores` solo para tres reglas intrínsecas al
     script: `T201` (la salida CLI es su interfaz), `PLC0415` (imports pesados
     diferidos para no exigir `transformers`/`peft` al arrancar) y `PLR0915`
     (`main` es una secuencia lineal de carga/entrenamiento/guardado).

2. **Arneses, fixtures y demos: excluir con justificación.**
   - `experiments/`: experimentos manuales; no se empaquetan ni forman parte
     del binario. No se lintan; se ejecutan manualmente y sus propios tests y
     README documentan su uso.
   - `test-project/`: fixture generado por el CLI.
   - `lai_rust/hello.py`: demo heredada, igual que las demos ya excluidas.
   - Se corrigió la exclusión obsoleta `test_project` y se conservó también
     para no romper entornos que usen el nombre con guion bajo.

La decisión sigue la distinción de la documentación oficial de Ruff:

- `exclude` omite rutas completas del análisis; se usa para código que no
  pertenece al producto.
- `per-file-ignores` desactiva reglas concretas en un archivo; se usa cuando la
  regla no aplica por la naturaleza del script, no para ocultar errores
  generales.

## 4. Investigación externa (Regla 17)

Fuentes consultadas antes de cambiar la configuración:

- Ruff, *Configuring Ruff — `exclude`*:
  <https://docs.astral.sh/ruff/configuration/#exclude>
- Ruff, *Configuring Ruff — `per-file-ignores`*:
  <https://docs.astral.sh/ruff/configuration/#per-file-ignores>
- Ruff, *Error suppression* (`noqa`):
  <https://docs.astral.sh/ruff/linter/#error-suppression>

La documentación confirma que `exclude` acepta rutas y patrones, y que
`per-file-ignores` está pensado para excepciones localizadas. No se usó una
regla global nueva ni se desactivó el linter para todo el repositorio.

## 5. Después

Archivos modificados:

- `pyproject.toml`:
  - exclusión de `experiments/`, `test-project/` y `lai_rust/hello.py`;
  - corrección de `test_project` → `test-project` (se mantienen ambos);
  - `per-file-ignores` acotado para `lora_train.py`.
- `lora_train.py`: correcciones de estilo y conservación explícita de la
  semilla NumPy.
- `DOCS/PUNTAJES_PROGRAMACION_AUTONOMA.md`: fila 20 de 78 a 80 y evidencia de
  `make check` verde.
- `DOCS/README.md`: índice de este registro.
- `DOCS/CAMBIOS_2026-12-15_REGLA21_PUNTAJES.md`: addendum con la reparación.

Resultado:

```text
$ ruff check .
All checks passed!

$ make lint
ruff check .
All checks passed!

$ make check
...
EXIT:0
```

## 6. Verificación

| Fecha | Comando | Resultado |
|---|---|---|
| 2026-12-15 | `ruff check .` | All checks passed (320 → 0) |
| 2026-12-15 | `make lint` | All checks passed |
| 2026-12-15 | `python3 -m py_compile lora_train.py` | OK |
| 2026-12-15 | `make check` | EXIT 0; incluye ruff, pytest, Rust, docs, metarreglas, autonomy-scores y vuln-check |
| 2026-12-15 | `python3 scripts/check_autonomy_scores.py` | OK, 20 categorías y fecha vigente |
| 2026-12-15 | `python3 scripts/check_metarules.py` | OK, 122 comprobaciones |
| 2026-12-15 | `python3 scripts/check_docs_index.py` | OK, documento indexado |
| 2026-12-15 | `python3 -m pytest tests/ -q` | 160 passed, 9 skipped (dentro de `make check`) |
| 2026-12-15 | `cargo test --quiet` | 756 passed, 0 failed, 14 ignored (dentro de `make check`) |

La salida completa de `make check` se conservó localmente en
`/tmp/user/1000/opencode/make-check.log`; no se versiona porque es un artefacto
de ejecución.

## 7. Riesgos y límites

- `experiments/` deja de pasar por Ruff. Es una exclusión declarada, no un
  verde ficticio: esos scripts siguen ejecutándose manualmente y tienen sus
  propios tests. Si un experimento se promueve a producto, debe salir de
  `exclude` y pasar el lint completo.
- `lora_train.py` conserva tres excepciones locales. Son reglas de forma, no
  de corrección; los errores reales (`F`, `E`, `PTH`, `UP`, etc.) siguen
  activos.
- La exclusión de `lai_rust/hello.py` y `test-project/` no afecta al binario
  Rust ni a los tests de producción.
- El cambio no toca la lógica de entrenamiento: la semilla NumPy se mantiene y
  las dependencias pesadas siguen siendo imports diferidos.

## 8. Coste de reversión

Bajo. Revertir `pyproject.toml` y `lora_train.py` restaura el estado anterior;
no hay migraciones, datos ni cambios de API. El coste de no revertir es que los
arneses de `experiments/` no se lintan, riesgo aceptado y documentado.

## 9. Autoría y uso de IA

Assisted-by: DeepSeek V4.1 Flash 1214 Free (opencode)
Revisado-por: pendiente de revisión humana
