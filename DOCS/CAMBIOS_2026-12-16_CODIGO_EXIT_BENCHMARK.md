# Cambio 2026-12-16 — `lai code` con exit code real y benchmark de modelos

**Regla 10:** registro antes/después.
**Regla 17:** documentación oficial citada.
**Requisitos relacionados:** REQ-006 (verificación), REQ-054 (salud interna).
**Estado:** implementado y verificado.

---

## 1. Problema

`lai code` podía terminar con **código 0** aunque no hubiera generado nada
aceptable. Ejemplo real con el especialista Q4:

```text
Iteration 1 of 3
Validation error: SyntaxError ...
Iteration 2 of 3
Error generating code: HTTP 400 ...
Iteration 3 of 3
Error generating code: HTTP 400 ...
Failed after 3 iterations
EXIT:0
```

Consecuencias:

- Scripts y benchmarks no podían distinguir éxito de fallo por el exit code.
- `evaluate.py` dependía de buscar texto («Contrato superado») porque el
  código de salida no era fiable.
- La rama `--yolo` sin contrato podía escribir un candidato con **sintaxis
  inválida** después de agotar las iteraciones.

Además no había un benchmark reproducible de código avanzado en el repo: las
pruebas de modelos se hacían con scripts temporales.

## 2. Antes

- `cmd_code` retornaba `()` y el camino de error de generación hacía `return;`
  sin cambiar el estado del proceso.
- El camino `yolo && contract.is_empty()` no comprobaba si la sintaxis había
  pasado; podía guardar un archivo roto.
- No existía `scripts/benchmark_models.py`.
- La comparación de modelos avanzados era manual y no versionada.

## 3. Decisión

1. **Exit code real.** Cuando se agotan las iteraciones por error de generación,
   `cmd_code` termina con `std::process::exit(1)`.
2. **No escribir sintaxis inválida.** Se añade `syntax_ok`; `--yolo` sin
   contrato solo guarda candidatos que hayan pasado la validación sintáctica.
3. **Benchmark reproducible.** Se añade `scripts/benchmark_models.py`:
   - una tarea avanzada fija (`TokenBucket`),
   - tests independientes con `pytest`,
   - comparación de modelos vía endpoints OpenAI-compatible,
   - salida de tabla y JSON,
   - soporte para modelos entrenados en puertos locales.
4. **Regresión.** Se añade `lai_rust/tests/code_failure_exit.rs`, que levanta un
   servidor HTTP mínimo y comprueba que un fallo de generación:
   - termina con exit code distinto de 0,
   - no deja archivo si el destino no existía,
   - restaura el contenido original si el archivo ya existía,
   - imprime el motivo.

## 4. Investigación externa (Regla 17)

- Rust `std::process::exit`:
  <https://doc.rust-lang.org/std/process/fn.exit.html> — termina el proceso con
  el código indicado; es el mecanismo usado por el CLI para fallos de generación.
- pytest, *Usage — Exit codes*:
  <https://docs.pytest.org/en/stable/how-to/usage.html#exit-codes> — el código
  de salida distingue tests pasados, fallidos y errores de colección; el
  benchmark usa esa señal.
- Python `subprocess.run`:
  <https://docs.python.org/3/library/subprocess.html#subprocess.run> — base del
  runner reproducible y de sus timeouts.

No se cambió el contrato de `lai code` ni su interfaz; solo la señal de error y
la escritura segura.

## 5. Después

Archivos modificados:

- `lai_rust/src/commands.rs`:
  - `syntax_ok` para distinguir sintaxis válida de contrato superado;
  - `std::process::exit(1)` en el fallo de generación;
  - `--yolo` no escribe candidatos con sintaxis inválida;
  - mensaje final más preciso: «No se generó código aceptable».
- `lai_rust/tests/code_failure_exit.rs`: regresión con servidor HTTP local.
- `scripts/benchmark_models.py`: benchmark avanzado reproducible.
- `DOCS/README.md`: índice de este registro.
- `CHANGELOG.md`: entradas de corrección y benchmark.

Ejemplos de uso del benchmark:

```bash
python3 scripts/benchmark_models.py \
  --model qwen2.5:1.5b=http://127.0.0.1:11434/v1 \
  --model qwen2.5-coder:7b=http://127.0.0.1:11434/v1 \
  --model qwen3:8b=http://127.0.0.1:11434/v1 \
  --json /tmp/model-bench.json
```

Modelos entrenados servidos localmente:

```bash
python3 scripts/benchmark_models.py \
  --model base-0.5b=http://127.0.0.1:18090/v1 \
  --model adapted-0.5b=http://127.0.0.1:18091/v1
```

## 6. Verificación

| Fecha | Comando | Resultado |
|---|---|---|
| 2026-12-16 | `cargo test --test code_failure_exit --quiet` | 2 passed; fallo con exit != 0, sin archivo y restauración del original |
| 2026-12-16 | `cargo fmt --check` | OK |
| 2026-12-16 | `cargo clippy --all-targets -- -D warnings` | OK |
| 2026-12-16 | `cargo test --quiet` | OK |
| 2026-12-16 | `lai code` contra especialista Q4 con prompt completo | EXIT 1, sin archivo |
| 2026-12-16 | `lai code` con `qwen2.5-coder:7b` y tarea simple | EXIT 0, archivo correcto |
| 2026-12-16 | `python3 scripts/benchmark_models.py --model qwen2.5-coder:7b=...` | Tabla y JSON generados |
| 2026-12-16 | `python3 -m py_compile scripts/benchmark_models.py` | OK |
| 2026-12-16 | `python3 scripts/check_docs_index.py` | OK |

La prueba de regresión usa un servidor HTTP local efímero; no depende de
llama.cpp, Ollama ni red externa.

## 7. Riesgos y límites

- `std::process::exit(1)` no ejecuta destructores; es el comportamiento que ya
  usaban otros caminos de error de `lai code`. No hay recursos durables abiertos
  en ese punto.
- El benchmark es un **smoke test de una tarea**, no un benchmark estadístico.
  No sustituye SWE-bench, ni una campaña con `n ≥ 30`.
- Los modelos entrenados requieren levantar sus servidores; el script no los
  arranca ni descarga modelos.
- El benchmark usa `pytest`; si no está instalado, el resultado será un error
  de ejecución, no un aprobado.

## 8. Coste de reversión

Bajo. Revertir `commands.rs`, el test y el script restaura el comportamiento
anterior; no hay migraciones ni datos. El coste de no revertir es que un fallo
de generación vuelve a devolver exit 0 y puede dejar archivos inválidos con
`--yolo`.

## 9. Autoría y uso de IA

Assisted-by: DeepSeek V4.1 Flash 1214 Free (opencode)
Revisado-por: pendiente de revisión humana
