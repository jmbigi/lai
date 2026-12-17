# Cambio 2026-12-17 — Validación del árbol jerárquico al cargar

**Reglas:** 10, 17 y 22.
**REQ:** REQ-008, REQ-036.
**Estado:** implementado y probado; sin cambio de nota (no hay e2e nuevo).

---

## 1. Problema

`Hierarchy::load` deserializaba `PLAN_TREE.json` sin comprobar invariantes. Un
archivo corrupto o editado a mano (conteo de nodos, profundidad o ids
duplicados) se aceptaba y podía guiar la ejecución por un árbol inconsistente.

## 2. Antes → después (fechado 2026-12-17)

| Estado | Comportamiento |
|---|---|
| Antes | `load` solo validaba el JSON sintáctico |
| Después | `load` valida ids únicos, `node_count` real y `max_depth_reached` real; rechaza con mensaje concreto |

## 3. Investigación aplicada (Regla 17)

- El árbol jerárquico se construye desde `PLAN.json` con validación de DAG y
  ciclos (`validate_plan_dag`, `topological_waves`); la carga desde disco
  quedaba fuera de esa frontera.
- Principio de verificación de artefactos de plan: un artefacto persistido debe
  revalidarse antes de usarse (misma disciplina que `test_manifest` y
  `acceptance`).

## 4. Funcionalidad

- `lai_rust/src/hierarchy.rs`: `Hierarchy::validate` y `validate_node_ids`;
  `load` lo aplica tras deserializar.
- Tests: conteo inconsistente, ids duplicados y profundidad declarada distinta;
  más el test existente de ida/vuelta.

## 5. Evidencia

| Comando | Resultado |
|---|---|
| `cargo test --lib hierarchy::tests` | **14/14 passed** |
| `cargo clippy --all-targets -- -D warnings` | OK |

## 6. Límites

- No valida que los pasos sigan coincidiendo con `PLAN.json` (solo invariantes
  internos del árbol).
- No añade e2e jerárquico con modelo; la categoría 16 sigue limitada por el
  timeout de CPU del camino real.

## 7. Coste de reversión

Bajo: quitar la llamada a `validate` en `load` restaura el comportamiento
anterior (aceptar árboles corruptos).

## 8. Autoría y uso de IA

Assisted-by: DeepSeek V4.1 Flash 1214 Free (opencode)
Revisado-por: pendiente de revisión humana