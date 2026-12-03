---
id: REQ-041
titulo: Planificación DAG y ejecución estructurada
estado: Aprobado
prioridad: P0
version: "1.0"
fecha_creacion: "2026-12-03"
responsable: "lai-core"
---

# REQ-041: Planificación DAG y ejecución estructurada

## Descripción
El comando `lai plan` genera planes de ejecución como DAG (SPEC.md, PLAN.json, PLAN_TREE.json) y los ejecuta secuencialmente con verificación por paso.

## Criterios de aceptación (MoSCoW)

### Must Have
- `generate "tarea"`: produce SPEC.md (requisitos), PLAN.json (DAG pasos), PLAN_TREE.json (jerarquía)
- `show [id]`: validar y mostrar plan + árbol + resumen de costes
- `execute [id] [--verify] [--decompose]`: ejecutar pasos en orden topológico
  - Cada paso: herramienta única, verificación opcional, checkpoint automático
  - Fallo → stop + rollback option
- `decompose [id]`: descomposición semántica recursiva (REQ-009)
- Validación de dependencias: no ciclos, todos los deps existen
- Persistencia: archivos en cwd, IDs únicos (UUID v4)

### Should Have
- Estimación de coste/tiempo por paso (routing + hierarchy)
- Paralelización de pasos independientes (futuro)
- Visualización Mermaid/GraphViz

### Could Have
- Replanificación dinámica ante fallos
- Integración con `lai baseline` para medir impacto

### Won't Have
- Planificación de recursos de infraestructura (k8s, cloud)

## Referencias de implementación
- `lai_rust/src/planner.rs` - `create_plan_from_task()`, `PlanCommands`
- `lai_rust/src/hierarchy.rs` - `Hierarchy`, `decompose_all()`
- `lai_rust/src/commands.rs` - `cmd_plan()`

## Evidencia
| Fecha | Comando | Resultado |
|-------|---------|-----------|
| 2026-12-03 | `cargo test --lib` | Tests pasan |

## Notas
Núcleo de autonomía controlada. `lai auto --structured-planning` usa este pipeline.