# ADR-0003 — Routing de modelos y planificación jerárquica determinista

**Fecha:** 2026-12-03
**Estado:** Aceptado
**Decisores:** Operador de lai
**Requisitos relacionados:** REQ-007, REQ-008

## Contexto

El planificador de lai usaba un único modelo para generar el SPEC y el PLAN. No
había registro de capacidades, no se distinguía entre tareas acotadas y tareas
abiertas, y no existía un árbol que mostrara la jerarquía del plan ni el coste
por nodo. El operador pidió incorporar la selección por especialización, la
sostenibilidad como restricción y la planificación jerárquica de profundidad
adaptativa, con evidencia externa verificable y sin dependencia cloud.

La revisión de evidencia dejó tres conclusiones:

1. La especialización de modelos compactos tiene respaldo en tareas acotadas,
   pero no es una ley general; en out-of-distribution y razonamiento complejo
   los modelos mayores siguen teniendo ventaja.
2. Las cifras de sostenibilidad del documento de origen no se pudieron
   confirmar en su totalidad; solo se usan las fuentes verificadas y se marcan
   las limitaciones.
3. La planificación jerárquica tiene evidencia prometedora, pero no existe una
   profundidad óptima universal. La profundidad debe depender de la capacidad
   del ejecutor y de la verificación.

## Opciones consideradas

1. **No cambiar nada.** Mantener un solo modelo y un DAG plano. Se descartó:
   no responde a la petición, no permite contabilizar coste y no distingue
   tareas acotadas de tareas abiertas.
2. **Añadir un router opaco basado en un LLM.** Pedir a un modelo que eligiera
   otro modelo en cada paso. Se descartó: introduce no determinismo, coste
   adicional y una dependencia circular de capacidad; además dificulta los
   tests.
3. **Routing determinista por reglas + árbol determinista.** Se eligió esta
   opción: registro declarativo, filtros explícitos, selección por capacidad y
   riesgo, fallback explícito y árbol reproducible. La descomposición semántica
   se deja para una fase posterior con validación.
4. **Implementar ya la delegación recursiva completa.** Se descartó para esta
   entrega: requiere presupuestos por nodo, validadores, agregación y medición;
   hacerlo sin esa base produciría una falsa sensación de capacidad.

## Decisión

Se adopta:

- `lai_rust/src/routing.rs` con `ModelRegistry`, `ModelProfile`,
  `RoutingPolicy`, `RouteRequest`, `RoutingDecision`, `CostEstimate` y
  `Escalation`.
- `lai_rust/src/hierarchy.rs` con `HierarchyPolicy`, `HierarchyNode`,
  `DecompositionStatus`, `Hierarchy` y `CostSummary`.
- Routing real de SPEC (`Planning`/`OpenEnded`) y PLAN
  (`Decomposition`/`SchemaBound`) en `planner.rs`.
- `PLAN_TREE.json` como artefacto de planificación.
- `lai plan generate/show/execute` como interfaz real.
- Registro local-only por defecto; `allow_remote` sigue siendo una excepción
  explícita y no una dependencia.
- Coste/energía solo con datos declarados; `None` si faltan.
- Sin Reglas 14/15: los conceptos se incorporan como arquitectura, requisitos
  y documentación para no romper el invariante `1–13` del verificador.

## Consecuencias

### Positivas

- La selección de modelo es inspeccionable y testeable sin llamar al LLM.
- El árbol y el coste quedan versionados en `PLAN_TREE.json`.
- Los nodos que exceden capacidad se detectan antes de ejecutar.
- El coste incompleto se muestra como incompleto, no como cero.
- La Regla 0 se mantiene: el routing local es el defecto.

### Coste

- Hay que mantener el registro de modelos y la evidencia de medición.
- El árbol añade un artefacto más que puede quedar obsoleto si se edita el plan
  a mano; `plan show` valida el id.
- La Fase 2 requerirá presupuestos y validadores adicionales.

### Límites

> **Actualización 2026-12-22:** los dos primeros límites describen el estado en
> el momento de la decisión (2026-12-03). La Fase 2 se implementó después
> (`decomposition.rs`, `subagent_executor.rs`); se conservan aquí como registro
> histórico, no como estado actual. La deuda vigente es de medición e2e,
> auditoría de olvido y SWE, no de módulos ausentes.

- No había descomposición semántica automática en la decisión original.
- No había ejecución de subagentes LLM por nodo en la decisión original.
- No hay medición energética real.
- No hay una flota de modelos medida.
- El routing remoto no está habilitado por defecto.

## Referencias

- `DOCS/ARQUITECTURA_SLM_JERARQUICA.md` — evidencia, diseño y límites.
- `DOCS/PLAN_2026-12-03_SLM_JERARQUICO.md` — fases.
- `.docs/requirements/REQ-007-routing-modelos.md`
- `.docs/requirements/REQ-008-planificacion-jerarquica.md`
- `DOCS/CAMBIOS_2026-12-03_SLM_JERARQUICO.md` — registro antes/después.
