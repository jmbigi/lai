# Cambios 2026-12-06 — Entrenamiento con metodología verificable

**Regla 10** — registro antes/después. Principio aplicado: la calidad del
resultado no debe depender del modelo, sino del método.

## Antes

- `lai code` aceptaba cualquier salida que **compilara** (`ast.parse`). Un
  modelo débil podía devolver código sintácticamente válido y semánticamente
  incorrecto, y `lai code` lo daba por bueno:
  `def my_method(): pass` pasaba la "validación" y se escribía en disco.
- `scripts/prepare_specialist_datasets.py` construía el dataset partiendo
  cuerpos de funciones de repositorios en `prompt`/`completion`. No había
  ningún punto del proceso que comprobase que la respuesta fuese correcta: se
  entrenaba al modelo a **autocompletar**, no a **acertar**.
- No existía forma de medir cuántos candidatos de un modelo superan realmente
  un criterio, así que no se podía estimar el coste de entrenar un especialista.

## Después

- **`contract.rs`** — contrato ejecutable derivado de la especificación:
  - El operador declara casos `expresión == esperado` en la descripción.
  - Se genera un arnés Python que carga el candidato, evalúa cada caso y emite
    `CONTRACT_PASSED n/n` o `CONTRACT_FAILED k/n` con el detalle.
  - Una excepción, un símbolo ausente o un error de carga son **fallos**, no
    aprobados. 28 tests cubren estos casos.
- **`lai code` acepta por comportamiento** (no solo por sintaxis):
  - Con contrato: genera, valida sintaxis, ejecuta el contrato y **solo guarda
    si pasa**. Si no pasa tras N intentos, no deja archivo incorrecto y sale
    con código 1.
  - Sin contrato: avisa explícitamente de que solo se valida la sintaxis.
  - `--yolo` ya no puede guardar algo que incumpla un contrato declarado.
- **`specialist_data.rs` + `lai specialist synthesize`** — generación de datos
  por *rejection sampling*:
  - Cada candidato se verifica contra el contrato en un directorio temporal.
  - Solo los aceptados entran en `train.jsonl`/`val.jsonl`.
  - Dedup por contenido normalizado, decontaminación de tareas duplicadas,
    split determinista por hash y tope de muestras por tarea.
  - `manifest.json` registra tasa de aceptación, motivos de descarte por tarea
    y SHA-256 del conjunto de entrenamiento.
  - Si ningún candidato pasa, no se escribe dataset (salida con error).

## Garantía exacta

- **Solidez**: toda muestra del dataset supera su contrato, por construcción.
- **No completitud**: un modelo débil produce *menos* muestras, no peores.
- **No se afirma** que la metodología convierta un modelo pequeño en uno grande;
  se afirma que un aprobado significa algo.

## Verificación

| Comando | Resultado |
|---|---|
| `cargo test --lib contract` | 28 passed |
| `cargo test --lib specialist_data` | 9 passed |
| `cargo test` | 548 passed, 21 ignored, 0 failed |
| `cargo clippy --all-targets -- -D warnings` | OK |
| `cargo fmt --check` | OK |

## Documentación

- `DOCS/ENTRENAMIENTO_METODOLOGIA.md` — principio, flujo, controles de calidad,
  coste y límites declarados.
- `README.md` — sección de especialistas con `synthesize` como primer paso.

## Fuera de alcance

- Solo `python` como lenguaje de contrato.
- Contrato por igualdad de resultados; sin propiedades (terminación, coste).
- No se ha ejecutado la comparación "modelo pequeño + metodología" frente a
  "modelo grande sin metodología"; el mecanismo está, el resultado no se afirma.

Assisted-by: DeepSeek V4.1 Flash (opencode)
Revisado-por: pendiente de revisión humana
