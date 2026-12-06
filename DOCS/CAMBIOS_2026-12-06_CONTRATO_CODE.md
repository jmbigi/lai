# Cambios 2026-12-06 — Contrato ejecutable en `lai code`

**Regla 10** — registro antes/después.

## Antes

- `lai code` aceptaba cualquier salida que **compilara** (`ast.parse`). El
  único juez de la corrección era la sintaxis, así que un modelo de 8B podía
  devolver código incorrecto y declararlo válido.
- `--yolo` guardaba incluso si la validación fallaba.
- No había forma de expresar en la descripción de la tarea qué comportamiento
  debía cumplir el código generado.

## Después

- `lai_rust/src/contract.rs`: contrato derivado de la **especificación**, no del
  modelo.
  - `Contract::from_description` reconoce un bloque `CONTRACT:`/`CONTRATO:` y
    líneas sueltas `f(...) == valor` (con división de `==` a nivel superior,
    respetando paréntesis, corchetes, llaves y strings).
  - `as_prompt_section` incluye los casos en el prompt como criterios de
    aceptación explícitos.
  - `harness` genera un arnés Python sin lógica de negocio que carga el módulo,
    evalúa cada caso y compara por igualdad.
  - `run_contract` ejecuta el arnés con timeout y devuelve
    `ContractRun { passed, total, passed_cases, output }`.
- `cmd_code`:
  1. valida sintaxis (condición necesaria);
  2. si hay contrato, escribe el candidato **renderizado** y lo evalúa;
  3. si falla, realimenta al modelo con la salida del contrato y reintenta;
  4. solo guarda si el contrato pasa; si no, restaura el archivo original (o
     elimina el archivo nuevo) y sale con código 1;
  5. `--yolo` ya no guarda un candidato que incumple un contrato declarado.

## Verificación

| Comando | Resultado |
|---|---|
| `cargo fmt --check` | OK |
| `cargo clippy --all-targets -- -D warnings` | OK |
| `cargo test` | **548 passed**, 21 ignored, 0 failed |
| `cargo test contract` | 30 passed |
| `python3 scripts/check_metarules.py` | OK (103) |
| `python3 scripts/check_docs_stats.py` | OK |

## Límites declarados

- **Solidez, no completitud:** si el contrato pasa, el código cumple los casos
  declarados. Un modelo débil puede fallar casos que otro resolvería.
- Si no se declara contrato, solo se valida sintaxis y se avisa por consola; no
  se presenta como corrección verificada.
- El contrato se evalúa en el intérprete `python3` del sistema, con el timeout
  indicado; no sustituye a `verify-clean` ni a la aceptación de Fase 3.
- Los casos de aceptación los escribe el operador; el modelo no los genera.

Assisted-by: DeepSeek V4.1 Flash (opencode)
Revisado-por: pendiente de revisión humana
