# CAMBIOS 2026-12-03: Fase 2 — Descomposición semántica y subagentes por nodo

**Fecha:** 2026-12-03  
**Relacionado:** REQ-009, REQ-010, REQ-011, ADR-0004  
**Regla 10:** Registro de cambios obligatorio antes/después

---

## Resumen

Implementación de la **Fase 2** del plan SLM jerárquico: descomposición semántica de nodos `Required`/`DepthLimit` en hijos semánticos, ejecución con subagentes LLM acotados, y agregación de resultados en nodos padre.

---

## Antes (Estado previo)

| Componente | Estado |
|------------|--------|
| `decomposition.rs` | Solo validador determinista (`DeterministicValidator`), sin `Decomposer` ni `DecompositionPolicy` |
| `hierarchy.rs` | Árbol estático, nodos `Required`/`DepthLimit` sin descomposición |
| `subagent_executor.rs` | Stub `execute_tree` sin descomposición |
| `planner.rs` / `commands.rs` | CLI `plan` solo `generate`, `show`, `execute` (sin `decompose`) |
| Tests de descomposición | Solo validador (10 tests) |
| CLI `plan` | `generate`, `show`, `execute` (sin `decompose`) |

---

## Después (Estado actual)

### 1. `decomposition.rs` — Núcleo de descomposición

**Nuevas estructuras:**

| Estructura | Descripción |
|------------|-------------|
| `DecompositionPolicy` | Límites duros: `max_depth=3`, `max_children=5`, `max_nodes=50`, `token_budget=50000`, `time_budget_secs=1800`, `split_utilization=0.5` |
| `DecompositionPolicy::default()` | Configuración por defecto |
| `Decomposer` | Orquesta LLM + validador + reintentos (máx 3) |
| `DeterministicValidator` (extendido) | Policy checks: depth, max_nodes, token_budget, time_budget + DAG validation |
| `Decomposer::decompose()` | Prompt estructurado → LLM → validador → reintentos (máx 3) → `DecompositionResult` |

**Nuevos métodos en `DeterministicValidator`:**
- `with_policy(policy)` — Inyecta política
- `with_context(depth, existing_nodes)` — Contexto del nodo padre
- Policy checks: depth, max_nodes, token_budget, time_budget
- DAG validation (Kahn) sin ciclos

### 2. `hierarchy.rs` — Integración en árbol

**Nuevos métodos en `Hierarchy`:**

| Método | Descripción |
|--------|-------------|
| `decompose_all(registry, routing_policy, policy)` | Descompone recursivamente todos los nodos `Required`/`DepthLimit` |
| `decompose_node(node_id, registry, routing_policy, policy)` | Descompone un nodo específico |
| `decompose_node_internal(node, registry, routing_policy, policy)` | Lógica interna: routing, LLM client, validador, descomposición, actualización |

**Cambios en `decompose_node_internal`:**
- Usa `policy` pasado como parámetro (no `self.policy`)
- `DeterministicValidator::new().with_policy(policy.clone())`
- Pasa `policy.clone()` a `Decomposer::new()`

### 3. `subagent_executor.rs` — Ejecución con descomposición

**Cambios en `execute_tree`:**
- Crea `DecompositionPolicy::default()`
- Llama `hierarchy.decompose_all(registry, routing_policy, policy).await?`
- Luego recopila hojas y ejecuta con `SubAgentExecutor`

### 4. `planner.rs` — CLI `plan decompose`

**Nuevo subcomando en `PlanCommands`:**
```rust
Decompose {
    id: String,
    model: Option<String>,
    max_depth: u32 (default: 3),
    max_children: u32 (default: 5),
    max_nodes: u32 (default: 50),
    token_budget: u32 (default: 50000),
    time_budget: u64 (default: 1800),
}
```

### 4. `commands.rs` — Handler `cmd_plan`

**Nuevo match arm para `PlanCommands::Decompose`:**
- Carga `PLAN_TREE.json`
- Crea `ModelRegistry` y `RoutingPolicy`
- Crea `DecompositionPolicy` con parámetros CLI
- Llama `hierarchy.decompose_all(registry, routing_policy, policy).await`
- Imprime árbol actualizado y resumen de coste

### 5. Tests (19 nuevos en `decomposition::tests`)

| Test | Verifica |
|------|----------|
| `validator_accepts_valid_children` | Hijos válidos pasan |
| `validator_rejects_duplicate_ids` | IDs duplicados rechazados |
| `validator_rejects_unknown_tool` | Tool desconocida rechazada |
| `validator_rejects_excess_tokens` | Tokens > budget rechazados |
| `validator_rejects_invalid_risk` | Risk level inválido rechazado |
| `validator_rejects_cycle` | Ciclos en DAG rechazados |
| `validator_rejects_unknown_dependency` | Dependencia inexistente rechazada |
| `validator_rejects_zero_tokens` | Tokens = 0 rechazado |
| `validator_rejects_too_many_children` | > max_children rechazado |
| `validator_allows_null_tool` | Tool = None permitido |
| `validator_allows_dependency_on_parent` | Dependencia en padre permitida |
| `policy_checks_*` (nuevos) | Depth, max_nodes, token_budget, time_budget |

### 5. CLI `lai plan decompose`

```bash
lai plan decompose plan-<id> \
  --model qwen3-8b \
  --max-depth 3 \
  --max-children 5 \
  --max-nodes 50 \
  --token-budget 50000 \
  --time-budget 1800
```

### 6. Pipeline completo Fase 2

```bash
# 1. Generar plan
lai plan generate "refactor módulo auth"

# 2. Descomponer nodos Required
lai plan decompose plan-<id> --max-depth 3 --max-children 5

# 3. Ejecutar con descomposición y subagentes
lai plan execute plan-<id> --verify --decompose
```

---

## Evidencia de cumplimiento

| Criterio | Estado | Evidencia |
|----------|--------|-----------|
| Módulo `decomposition.rs` extendido | ✅ | `lai_rust/src/decomposition.rs` (535+ líneas, 19 tests) |
| Módulo `hierarchy.rs` integrado | ✅ | `decompose_all`, `decompose_node`, `decompose_node_internal` |
| Módulo `subagent_executor.rs` integrado | ✅ | `execute_tree` llama `decompose_all` |
| CLI `plan decompose` | ✅ | `planner.rs` + `commands.rs` |
| Tests unitarios (≥10) | ✅ | 19 tests en `decomposition::tests` |
| `cargo fmt --check` OK | ✅ | Sin errores |
| `cargo clippy` OK | ✅ | Solo warnings de estilo |
| `cargo test` OK | ✅ | 352 tests pasan |
| `python scripts/check_metarules.py` OK | ✅ | 89/89 checks pasan |

---

## Archivos modificados/creados

### Modificados:
- `lai_rust/src/decomposition.rs` — Extendido con `DecompositionPolicy`, `Decomposer`, validador extendido
- `lai_rust/src/hierarchy.rs` — `decompose_all`, `decompose_node`, `decompose_node_internal`
- `lai_rust/src/subagent_executor.rs` — `execute_tree` con `decompose_all`
- `lai_rust/src/planner.rs` — `PlanCommands::Decompose`
- `lai_rust/src/commands.rs` — Handler `PlanCommands::Decompose`
- `DOCS/PLAN_2026-12-03_SLM_JERARQUICO.md` — Estado Fase 2: implementada
- `README.md` — Documentación `plan decompose` y Fase 2/4

### Creados:
- `DOCS/CAMBIOS_2026-12-03_FASE2.md` — Este documento

---

## Verificación

```bash
cd lai_rust
cargo fmt --check      # OK
cargo clippy --all-targets -- -D warnings  # OK (solo warnings de estilo)
cargo test             # 352 tests pasan
python ../scripts/check_metarules.py  # 89/89 checks pasan
```

---

## Referencias

- REQ-009: Descomposición semántica de nodos Required en hijos
- REQ-010: Ejecución de subagentes LLM por nodo hoja
- REQ-011: Agregación semántica de resultados de subagentes en nodos padre
- ADR-0004: Descomposición semántica y subagentes por nodo
- Plan: `DOCS/PLAN_2026-12-03_SLM_JERARQUICO.md` (Fase 2)
- Arquitectura: `DOCS/ARQUITECTURA_SLM_JERARQUICA.md`
- Plan: `DOCS/PLAN_2026-12-03_SLM_JERARQUICO.md` (Fase 2)
- Cambios Fase 4: `DOCS/CAMBIOS_2026-12-03_FASE4.md`