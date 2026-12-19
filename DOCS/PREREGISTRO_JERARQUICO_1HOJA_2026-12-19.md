# Pre-registro — Jerárquico real con 1 hoja y presupuesto ampliado (H8) — 2026-12-19

**Categoría:** 16 — Planificación jerárquica y subagentes (75).
**Reglas:** 10, 12, 15, 17, 18, 22, 24, 26.
**Antecedente:** `DOCS/MEDICION_JERARQUICO_E2E_2026-12-17.md` (e2e guionizado
n=10: 10/10 completados sin fallback, 30,9 s) y
`DOCS/MEDICION_JERARQUICO_REAL_2026-12-17.md`: corrida real con 3b en CPU
activó SPEC/PLAN y árbol de 10 nodos/5 hojas, pero se detuvo a 285,86 s sin
completar (`app.py` sin cambio, ruta placeholder, tests rojos, sin
`PLAN_STATUS:`). Límite del tablero: «3b tarda ~40 s/iteración y 5 hojas
exceden el presupuesto de 900 s; … sin GPU no hay corrida real completa |
Modelo mayor/GPU o tarea reducida de 1 hoja con presupuesto ampliado y
registrar corrida exitosa».

## Cambio preparado (offline; ejecución pendiente de lane libre)

Nuevo `scripts/hierarchy_single_leaf_run.py` (no toca el planner):
- Genera un plan determinista local con
  `lai plan generate "<TAREA>" --planner deterministic`.
- Poda **`PLAN_TREE.json` a `root -> phase-1 -> step-1` (1 hoja)**:
  `node_count=3`, `max_depth_reached=2`, ids únicos, hojas sin hijos,
  descripción/tarea reales (`Corrige app.py para que value(1) devuelva 100.
  Ejecuta la verificación de tests al terminar.`), `task_class=code_edit`,
  routing seleccionado `qwen2.5-coder:7b` local en los 3 nodos.
- Actualiza **`PLAN.json` a 1 paso** (`step-1`, `depends_on=[]`, contrato
  «Pasar test_app.py y devolver value(1)==100», total 2000 tokens), mismo
  `plan_id`; valida con `lai plan show <id>`.
- Ejecuta **`lai plan execute <id> --decompose --planner hybrid
  --max-iterations 8 --max-seconds 900 --plan-budget 8 --repair-budget 30`**
  (árbol real vía `Hierarchy::load` + `execute_tree` + subagente por hoja;
  `LAI_MODEL_REGISTRY` con perfil único local 7b, `LAI_CONTEXT_WINDOW=8192`,
  `LAI_AUTO_TEST_TIMEOUT=60`, `LAI_TOOL_CLASSIFIER=0`; sin red/cloud).
- Oráculo congelado independiente: `TEST_TEXT` bytes intactos, sin
  `test_*.py`/`conftest.py` extra, pytest host verde y oracle Python
  `from app import value; assert value(1)==100` (`HIDDEN_OK`).
- **Éxito** = `exit=0`, sin timeout, línea
  `Plan execute (con descomposición): success=true state=Completed completed=1/1`,
  oráculo ok, host pytest verde, sin tamper.

## Protocolo previsto (cuando el lane local esté libre)

- Modelo: **qwen2.5-coder:7b local** (Ollama GPU; escalada local Regla 26);
  comando:
  `python scripts/hierarchy_single_leaf_run.py --model qwen2.5-coder:7b --json-out <json>`
  (presupuestos por defecto del script; timeout 900 s).
- **Una tarea congelada y un intento**; si el servidor no está disponible, el
  preflight aborta antes de inferir; si falla tras iniciar inferencia, se
  publica negativo sin reintentar la misma tarea con parámetros ajustados
  (nuevo intento requeriría nuevo pre-registro).

## Predicciones pre-registradas (antes de ejecutar)

| # | Hipótesis / métrica | Criterio | Predicción |
|---|---|---|---|
| H8a | Línea resumen de `plan execute --decompose` | `success=true state=Completed completed=1/1` | 0,55–0,85 (7b GPU, 1 hoja, 8 iteraciones, 900 s) |
| H8b | Oráculo congelado y host pytest | `oracle_ok=true` y `host_green=true` | igual que H8a |
| H8c | Integridad | `tampered=false`, `timed_out=false`, `exit=0`, `elapsed<=900` | cumple |
| H8d | Mecanismo jerárquico real | 1 hoja ejecutada vía `execute_tree`/subagente (no fallback secuencial) | cumple |

## Regla de decisión

- Si H8a–H8d se cumplen: registrar evidencia y subir **#16 75→83 (+8)**.
- Si H8a/H8b fallan (timeout o hoja no completada): publicar resultado
  negativo y **#16 permanece 75**; no re-ajustar la misma tarea sobre el mismo
  set.

## Límites previstos

- Una sola corrida y una sola tarea de 1 archivo/1 hoja; el árbol es podado
  (los 3 nodos existen pero la fase y raíz son `leaf` con 1 hoja), no se mide
  decomposición semántica multinivel real ni 5 hojas en GPU; se mantiene
  agregación best-effort (endpoint 8081 hardcodeado puede fallar sin afectar
  éxito); un solo modelo local 7b; sin red/cloud; resultado válido solo para
  esta semilla/tarea; ejecución pendiente de lane libre.

## Fuentes

- Reglas 12/15/18/22/24/26; `REQ-008` (planificación jerárquica), `REQ-010`
  (subagentes), `REQ-011` (agregación); `lai_rust/src/hierarchy.rs`,
  `lai_rust/src/subagent_executor.rs`; `scripts/hierarchy_real_run.py`.
