---
id: REQ-008
titulo: Planificación jerárquica determinista con profundidad adaptativa
estado: Aprobado
prioridad: P1
version: 1.0
fecha_creacion: 2026-12-03
responsable: Operador de lai
---

# REQ-008 — Planificación jerárquica determinista con profundidad adaptativa

## Contexto

El planificador generaba un DAG plano de pasos. No había un artefacto que
mostrara la jerarquía, ni una señal de que un paso excediera la capacidad del
modelo asignado, ni un resumen de coste por nodo. La profundidad de
descomposición no se adaptaba a la complejidad local.

La evidencia externa revisada en
[`../../DOCS/ARQUITECTURA_SLM_JERARQUICA.md`](../../DOCS/ARQUITECTURA_SLM_JERARQUICA.md)
respalda la planificación jerárquica y la delegación recursiva, pero no ofrece
una profundidad universal. La política debe ser explícita y determinista.

## Requisito

lai debe construir un árbol jerárquico determinista a partir del plan DAG,
asignar routing a los nodos que requieren inferencia, marcar los nodos que
exceden la capacidad del ejecutor y contabilizar el coste del árbol sin
inventar datos.

## Criterios de aceptación

- [x] Existe `HierarchyPolicy` validada (`max_depth`, `max_children`,
      `split_utilization`, `min_leaf_tokens`, `max_nodes`).
- [x] El árbol tiene raíz, fases topológicas y pasos; el orden es determinista
      con `BTreeMap`/`BTreeSet`.
- [x] Cada paso conserva nombre, descripción, clase de tarea, tokens, riesgo,
      verificación y routing.
- [x] Un nodo que excede la capacidad se marca `Required` con hijos sugeridos;
      no se crean hijos semánticos en Fase 1.
- [x] Un nodo en `max_depth` se marca `DepthLimit`.
- [x] Un nodo sin modelo se marca `RoutingUnavailable` con la razón.
- [x] `CostSummary` devuelve `None` para USD/energía si falta cualquier dato;
      no usa `0.0` como sustituto.
- [x] `PLAN_TREE.json` se guarda y se puede cargar.
- [x] `render_tree()` muestra modelo, estado de descomposición y coste.
- [x] `plan generate`, `plan show` y `plan execute` funcionan.
- [x] `plan execute` actualiza el estado del plan y guarda `PLAN.json`.
- [x] Hay tests de árbol, determinismo, capacidad, profundidad, routing
      ausente, coste completo/incompleto, save/load y DAG inválido.
- [x] `cargo test` pasa.

## Trazabilidad

- `lai_rust/src/hierarchy.rs` (`REQ-008`).
- `lai_rust/src/planner.rs` — `PLAN_TREE.json`.
- `lai_rust/src/commands.rs` — `plan generate/show/execute`.
- `DOCS/ARQUITECTURA_SLM_JERARQUICA.md` — diseño y límites.
- `DOCS/PLAN_2026-12-03_SLM_JERARQUICO.md` — fases.

## Evidencia

| Fecha | Comando | Resultado |
|---|---|---|
| 2026-12-04 | `cargo test hierarchy::` | 11 tests pasaron (árbol determinista, capacidad, profundidad, routing no disponible, coste, persistencia `PLAN_TREE.json`). |

## Notas

La Fase 1 no ejecuta subagentes LLM por nodo ni expande nodos `Required`. Esas
capacidades están declaradas en la Fase 2 del plan y no deben presentarse como
implementadas.
