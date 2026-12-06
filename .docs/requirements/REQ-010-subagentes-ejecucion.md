---
id: REQ-010
titulo: Ejecución de subagentes LLM por nodo hoja con budget, checkpoint y rollback
estado: Aprobado
prioridad: P1
version: 1.0
fecha_creacion: 2026-12-03
responsable: Operador de lai
---

# REQ-010 — Ejecución de subagentes LLM por nodo hoja con budget, checkpoint y rollback

## Contexto

La jerarquía de planificación (REQ-008) marca nodos `Required` que exceden la capacidad del ejecutor. Esos nodos necesitan un subagente LLM con presupuesto de tokens/tiempo, punto de control y capacidad de rollback para completarse sin comprometer el árbol padre.

## Requisito

lai debe ejecutar subagentes LLM por nodo hoja, cada uno con `RouteRequest` propio, verificador determinista, presupuesto de tokens/tiempo, registro de intentos y escalado, con punto de control y rollback ante fallo.

## Criterios de aceptación

- [x] Un nodo `Required` se expande solo si el modelo produce JSON válido y el validador lo acepta.
- [x] Los hijos no introducen dependencias inexistentes ni ciclos.
- [x] La profundidad y el número de nodos respetan la política.
- [x] Cada hijo tiene modelo, verificación y presupuesto.
- [x] Un fallo de hijo se propaga al padre con diagnóstico.
- [x] `lai_rust/src/subagent_executor.rs` implementa el executor con sandbox + token/time budget + verificación por nodo + rollback.
- [x] `lai_rust/src/hierarchy.rs` integra el subagent executor.
- [x] `cargo test` pasa.

## Trazabilidad

- `lai_rust/src/subagent_executor.rs` — `REQ-010`.
- `lai_rust/src/hierarchy.rs:589` — `REQ-010`.
- `lai_rust/src/decomposition.rs:2,299` — `REQ-009, REQ-010`.
- `DOCS/CAMBIOS_2026-12-03_FASE2_5.md` — completa REQ-010.

## Evidencia

| Fecha | Comando | Resultado |
|---|---|---|
| 2026-12-04 | `cargo test subagent_executor::` | Tests del executor pasan. |
| 2026-12-06 | `cargo test` | Suite completa OK. |

## Notas

La Fase 1 no ejecuta subagentes LLM por nodo ni expande nodos `Required`. Esas capacidades están en Fase 2 del plan SLM jerárquico.
