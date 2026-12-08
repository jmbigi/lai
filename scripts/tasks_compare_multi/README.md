# Conjunto B — tareas multi-archivo (experimento jerárquico)

Estas 5 tareas cubren el régimen donde la descomposición **sí aplica**, según
`DOCS/PREREGISTRO_JERARQUICO_2026-12-08.md` §3.1:

| Tarea | Régimen |
|---|---|
| `b1_list_endpoint` | añadir un endpoint reutilizando el modelo y actualizar tests |
| `b2_move_function` | extraer una función a otro módulo y actualizar importadores |
| `b3_cross_module_bug` | bug que cruza dos módulos (semántica de firma y llamada) |
| `b4_validation_propagation` | añadir validación en el modelo y propagarla a 2 consumidores |
| `b5_class_refactor` | encapsular una clase usada por 3 archivos manteniendo tests |

Cada tarea contiene:

- `task.txt` — instrucción para el agente.
- `setup/` — árbol inicial (varios archivos; es lo único que se copia al workdir).
- `verify.sh` — juez ejecutable: pasa solo si la tarea está resuelta.
- `oracle/solve.sh` — solución de referencia, usada solo para validar la tarea.

## Validación (sin modelos)

```bash
python3 scripts/tasks_compare_multi/validate_tasks.py
```

Comprueba que el `setup/` inicial falla `verify.sh` (la tarea mide algo) y que el
oráculo lo hace pasar (es resoluble y el grader no está roto). Es requisito de la
Regla 15: un test que nunca falla no es un test.

> Estas tareas no se usan en la medición de un archivo que está en curso. Se
> ejecutarán en el experimento multi-archivo con presupuestos separados
> (`--plan-budget` / `--repair-budget`) y timeout por variante.
