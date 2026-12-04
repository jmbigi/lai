---
id: REQ-009
titulo: Descomposición semántica automática de nodos Required/DepthLimit
estado: Aprobado
prioridad: P1
version: 1.0
fecha_creacion: 2026-12-03
---

## Descripción

Implementar un `Decomposer` que tome nodos del árbol jerárquico marcados como `Required` o `DepthLimit` y genere hijos semánticos ejecutables mediante un modelo local, con validación determinista estricta.

## Criterios de aceptación

1. **Módulo `decomposition.rs`** con:
   - `Decomposer { llm_client, validator }`
   - `DecompositionRequest { parent_node, available_tools, context_budget, max_children }`
   - `DecompositionResult { children: Vec<HierarchyNode>, warnings }`
   - Método `decompose(req) -> Result<DecompositionResult, String>`

2. **Prompt estructurado** al LLM local:
   - Usa `routing` para `TaskClass::Decomposition`, `TaskConstraint::SchemaBound`
   - Schema JSON estricto con campos: `id, name, description, tool, arguments, depends_on, estimated_tokens, risk_level`
   - Instrucciones: pasos atómicos, respetar `max_children` y `context_budget`

3. **Validador determinista** (`DeterministicValidator`):
   - IDs únicos dentro de los hijos
   - Dependencias acíclicas (DAG válido)
   - `tool` existe en `ToolRegistry` o es `null` (paso de razonamiento)
   - `estimated_tokens <= context_budget`
   - `risk_level` en {Low, Medium, High, Critical}
   - Si falla → reintento con feedback (máx 3) → error explícito

4. **Integración en `hierarchy.rs`**:
   - `fn decompose_node(&mut self, node_id: &str, registry: &ModelRegistry, routing_policy: &RoutingPolicy) -> Result<(), String>`
   - `fn decompose_all(&mut self, registry: &ModelRegistry, routing_policy: &RoutingPolicy) -> Result<Vec<String>, String>` (recorre árbol, descompone todos los `Required`/`DepthLimit`)
   - Asigna `routing` a cada hijo vía `routing.rs`

5. **Tests unitarios** (mín 12):
   - Descomposición exitosa genera hijos válidos
   - Validador rechaza IDs duplicados
   - Validador rechaza ciclos
   - Validador rechaza tool inexistente
   - Validador rechaza tokens excedidos
   - Validador rechaza risk_level inválido
   - Reintento con feedback corrige error
   - Fallo tras 3 reintentos devuelve error explícito
   - Nodo `Leaf` no se descompone
   - Nodo `RoutingUnavailable` no se descompone
   - Asignación de routing a hijos
   - Determinismo: misma entrada → misma salida (seed fijo)

## Trazabilidad

- **Arquitectura**: `DOCS/ARQUITECTURA_SLM_JERARQUICA.md` (sección Descomposición semántica)
- **Plan**: `DOCS/PLAN_2026-12-03_SLM_JERARQUICO.md` (Fase 2)
- **Cambios**: `DOCS/CAMBIOS_2026-12-03_FASE2.md`
- **ADR**: `DOCS/decisions/ADR-0004-descomposicion-subagentes.md`
- **Código**: `lai_rust/src/decomposition.rs`, `lai_rust/src/hierarchy.rs`

## Evidencia de cumplimiento

- [x] Módulo creado y compila
- [x] Tests pasan (`cargo test decomposition::`)
- [x] Integración en hierarchy.rs compila
- [x] `cargo fmt --check` OK
- [x] `cargo clippy --all-targets -- -D warnings` OK
- [x] `python scripts/check_metarules.py` OK (REQ referenciado fuera de .docs/requirements)