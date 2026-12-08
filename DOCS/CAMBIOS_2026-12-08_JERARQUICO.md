# Cambios 2026-12-08 — Reparación del modo jerárquico y medición limpia

**Estado:** cambios verificados; medición en curso al redactar este documento.
**Regla 10:** se registra el estado ANTES y DESPUÉS con la evidencia ejecutada.
**Regla 17:** cada cambio responde a un fallo observado, no a una intuición.

## Contexto

La medición del modo jerárquico (`LAI_STRUCTURED_PLANNING=1`) producía
timeouts sistemáticos de 900 s y fallbacks al bucle clásico. El análisis de los
logs mostró que no era lentitud del modelo, sino **fallos del propio lai** que
gastaban llamadas LLM innecesarias o abortaban el plan antes de tiempo.

## Estado ANTES

- `t1_merge` y `t2_duration` agotaban los 900 s de timeout en las corridas del
  jerárquico (`/tmp/jer2.log`, 3 corridas medidas, todas TIMEOUT).
- Cualquier tarea cuyo texto contuviera «fix» o «error» recibía la directiva
  de refinamiento de bug **en cada iteración** (14 inyecciones medidas en el
  log de `t1_merge`), con 2 llamadas LLM extra cada una.
- Al fallar un paso del plan se abortaba el plan entero y se caía al bucle
  clásico, perdiendo el trabajo ya hecho.
- Toda tarea generaba SPEC y PLAN aunque fuera atómica (un solo archivo).
- El arnés de medición leía siempre `target/release/lai`: una recompilación a
  mitad de corrida mezclaba versiones sin avisar.

## Estado DESPUÉS

### 1. Atomizer (ROMA, arXiv:2602.01848) — commit `6043513`

`planner::should_decompose` + `count_workspace_source_files`: si la tarea es
atómica (≤ 1 archivo fuente en el workspace) se omite el plan y se usa el bucle
directo. Cableado en `cmd_auto`.

### 2. Re-planificación acotada (ReCAP, arXiv:2510.23822) — commit `dfda7d8`

`replan_remaining()`: al fallar un paso se regeneran solo los pasos restantes
con el error observado. Presupuesto `MAX_REPLANS = 2`. La cola de pasos es un
`VecDeque` reemplazable (un `for` sobre un iterador consumido no recogía los
pasos nuevos; lo delató el lint «value assigned is never read»).

### 3. Precedencia de operadores — commits `4c5d123`, `18f3970`

La condición era:

```rust
if iteration == 1 && task.contains("bug")
    || task.contains("fix")
    || task.contains("error")
```

En Rust `&&` liga más fuerte que `||`: equivalía a
`(iter==1 && bug) || fix || error`. El contexto de reparación dice «…and fix
it», así que la directiva se inyectaba en todas las iteraciones. Corregido con
`is_bug_task` calculado una vez y `if iteration == N && is_bug_task`. Tres
tests de regresión.

### 4. Arnés con binario congelado — commit `4c6ea8e`

`--binary` + verificación de SHA-256 antes de cada corrida (rc 4 si cambia).
El informe usa el valor real de `--max-iterations` en vez de un 6 fijo.

## Evidencia

| Comprobación | Resultado |
|---|---|
| `cargo test --lib -- --test-threads=2` | 609 passed, 0 failed, 14 ignored |
| `cargo fmt --check` | OK |
| `cargo clippy --lib` | sin avisos nuevos (4 `push_str` en `training.rs`, ajeno) |
| `python3 -m pytest experiments/varianza/` | 12 passed |
| Smoke `t1_merge` con binario congelado `dd7a3819…` | **OK 250,8 s** (antes TIMEOUT 900 s) |
| Medición 15 corridas | en curso; resultado en `DOCS/JERARQUICO_2026-12-08.md` |

## Límites declarados

- El smoke test es n=1: demuestra que el timeout ya no ocurre, no una tasa.
- La medición de 15 corridas se ejecuta con una copia congelada del binario;
  cualquier recompilación durante la misma aborta el arnés por SHA distinto.
- El veredicto del jerárquico sigue sujeto al pre-registro
  (`DOCS/PREREGISTRO_JERARQUICO_2026-12-08.md`) y a la Regla 12: sin `n`, IC y
  contexto no se publica ninguna cifra como resultado.

## Lecciones

- Un warning del linter puede delatar un bug lógico real, no solo estilo.
- La precedencia de operadores en condiciones compuestas merece un test: el
  fallo era invisible en revisión y costaba minutos de GPU por iteración.

Assisted-by: DeepSeek V4.1 Flash (opencode)

## Añadido posterior — Conjunto B multi-archivo (2026-12-08)

El pre-registro (§3.1) exige 5 tareas multi-archivo para el régimen donde la
descomposición sí aplica. Creadas en `scripts/tasks_compare_multi/`:

| Tarea | Régimen |
|---|---|
| `b1_list_endpoint` | endpoint nuevo reutilizando el modelo + test |
| `b2_move_function` | mover función entre módulos y actualizar importadores |
| `b3_cross_module_bug` | bug que cruza firma y llamada en dos módulos |
| `b4_validation_propagation` | validación en el modelo propagada a 2 consumidores |
| `b5_class_refactor` | encapsular clase usada por 3 archivos |

Cada una incluye `setup/`, `verify.sh` y un oráculo. El validador
`scripts/tasks_compare_multi/validate_tasks.py` comprueba las dos direcciones:

| Comprobación | Resultado |
|---|---|
| El `setup/` inicial **falla** `verify.sh` (la tarea mide algo) | 5/5 |
| El oráculo hace que `verify.sh` **pase** (resoluble y grader correcto) | 5/5 |

Sin ejecutar modelos: la medición multi-archivo queda pendiente de los
presupuestos separados `--plan-budget`/`--repair-budget` (requiere recompilar,
así que no se toca hasta que termine la medición en curso).

## Fix posterior — Atomizer distinguía mal tareas greenfield complejas

**Problema:** el Atomizer usaba `workspace_files == 0` → "atómico" sin mirar la
tarea. `t2_duration` (crear `parse_duration.py` con múltiples formatos,
validaciones y casos de error) se trataba como trivial y caía al bucle clásico,
perdiendo la planificación jerárquica.

**Causa:** `should_decompose` retornaba `false` para `workspace_files == 0`
cuando la tarea contenía "crea"/"escribe", sin comprobar si tenía
requisitos complejos (formatos, casos edge, manejo de errores).

**Fix:** añadida lista `COMPLEXITY_MARKERS` (format, validat, error, empty,
parse, convert, etc.). Greenfield con marcadores de complejidad → **sí
descompone**.

**Test:** `atomizer_decomposes_complex_greenfield` verifica que
`Create parse_duration.py...` y tareas similares generan plan.

**Medición:** reiniciada con binario `25be826d...` (antes `dd7a3819...`).
