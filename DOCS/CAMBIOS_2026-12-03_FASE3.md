# Registro de Cambios — Fase 3: Agregación Semántica, Medición Real y Especialistas

**Fecha:** 2026-12-03
**Estado:** En ejecución
**Regla 10:** Este documento registra el estado ANTES y DESPUÉS de la Fase 3.

---

## Motivación

La Fase 2.5 implementó ejecución real de subagentes por nodo hoja (`SubAgentExecutor`). Queda pendiente:

1. **Agregación semántica** de resultados de subagentes en nodos padre (hoy `execute_tree` solo concatena outputs)
2. **Medición real** de tiempo/tokens/energía por modelo/clase en hardware del operador
3. **Especialistas locales** (LoRA/QLoRA, cuantización, validadores) registrados en `ModelRegistry`
4. **Routing adaptativo** basado en fallos observados (aprendizaje de `RoutingPolicy`)

Esto implementa **REQ-011** (agregación), **REQ-012** (medición), **REQ-013** (especialistas), **REQ-014** (routing adaptativo).

---

## Estado ANTES (Fase 2.5 completada)

### Arquitectura actual

| Módulo | Responsabilidad | Estado |
|--------|-----------------|--------|
| `decomposition.rs` | `Decomposer` + `DeterministicValidator` (12 tests) | ✅ Completo |
| `hierarchy.rs` | Árbol + `decompose_all` + `execute_tree` (11 tests) | ✅ Completo |
| `subagent_executor.rs` | `SubAgentExecutor::execute_leaf` real (4 tests) | ✅ Completo |
| `planner.rs` | `auto_decompose` flag | ✅ Completo |
| `commands.rs` | `plan execute --decompose` | ✅ Completo |
| `routing.rs` | `ModelRegistry`, `RoutingPolicy`, selección determinista | ✅ Completo |

### Limitaciones conocidas (Fase 2.5)

| Aspecto | Estado actual |
|---------|---------------|
| Agregación de resultados | `execute_tree` solo concatena outputs; sin síntesis semántica |
| Medición real | No hay benchmark por modelo/clase; `energy_wh_per_1k_tokens` no se usa |
| Especialistas | `ModelProfile` no tiene campos para adaptadores LoRA/QLoRA |
| Routing adaptativo | `RoutingPolicy` estática; no aprende de fallos |

### Archivos existentes relevantes

```
lai_rust/src/
├── decomposition.rs         # 900 líneas, 12 tests
├── hierarchy.rs             # 1000 líneas, 11 tests
├── subagent_executor.rs     # 1500 líneas, 4 tests
├── planner.rs               # 739 líneas
├── commands.rs              # 207 KB
├── routing.rs               # 900 líneas, 14 tests
├── tools.rs                 # ToolRegistry (17 herramientas)
├── llm.rs                   # LlmClient
├── telemetry.rs             # Eventos LlmCall, ToolCall, Checkpoint, etc.
├── change_engine.rs         # Checkpoints, rollback
└── verification_engine.rs   # Verificación multinivel
```

---

## Estado DESPUÉS (Planificado)

### Nuevos módulos

| Archivo | Responsabilidad | REQ | Tests estimados |
|---------|-----------------|-----|-----------------|
| `aggregation.rs` | `Aggregator`: síntesis semántica de outputs de hijos en nodo padre usando LLM local | REQ-011 | 10 |
| `measurement.rs` | `MeasurementEngine`: benchmark real por modelo/clase (tokens, tiempo, energía) | REQ-012 | 8 |
| `specialist.rs` | `SpecialistRegistry`: LoRA/QLoRA + cuantización + validadores; extiende `ModelProfile` | REQ-013 | 10 |
| `adaptive_routing.rs` | `AdaptiveRouter`: aprende de fallos, ajusta `RoutingPolicy` dinámicamente | REQ-014 | 8 |

### Módulos modificados

| Archivo | Cambios |
|---------|---------|
| `hierarchy.rs` | `execute_tree` usa `Aggregator` para nodos internos; `HierarchyNode` guarda `aggregated_output` |
| `routing.rs` | `ModelProfile` extendido con `adapter_path`, `base_model`, `quantization_method`, `specialist_for`; `RoutingPolicy` con `learning_enabled`, `history_path` |
| `subagent_executor.rs` | Reporta métricas detalladas a `MeasurementEngine` |
| `commands.rs` | Nuevos subcomandos: `lai measure`, `lai specialist`, `lai routing adapt` |
| `lib.rs` | Registra módulos nuevos |

### Nuevos tipos de datos (previstos)

```rust
// aggregation.rs
pub struct Aggregator {
    pub llm_client: LlmClient,
    pub prompt_template: String,
}

pub struct AggregationResult {
    pub summary: String,
    pub key_findings: Vec<String>,
    pub confidence: f32,
    pub cost: ModelCost,
}

// measurement.rs
pub struct MeasurementEngine {
    pub registry: ModelRegistry,
    pub results_path: PathBuf,
}

pub struct MeasurementResult {
    pub model_id: String,
    pub task_class: TaskClass,
    pub prompt_tokens_avg: u32,
    completion_tokens_avg: u32,
    pub latency_ms_avg: u64,
    pub energy_wh_estimate: Option<f64>,
    pub success_rate: f32,
    pub sample_size: u32,
    pub timestamp: String,
}

// specialist.rs
pub struct SpecialistProfile {
    pub base_model: String,
    pub adapter_path: String,
    pub quantization: String, // "AWQ", "GPTQ", "QLoRA"
    pub specialist_for: Vec<TaskClass>,
    pub validation_results: ValidationReport,
}

pub struct SpecialistRegistry {
    pub profiles: BTreeMap<String, SpecialistProfile>,
}

// adaptive_routing.rs
pub struct AdaptiveRouter {
    pub policy: RoutingPolicy,
    pub history: RoutingHistory,
    pub learning_rate: f32,
}

pub struct RoutingHistory {
    pub decisions: Vec<RoutingDecisionRecord>,
    pub outcomes: Vec<RoutingOutcome>,
}
```

---

## Archivos afectados (planificado)

| Archivo | Tipo | Descripción |
|---------|------|-------------|
| `lai_rust/src/aggregation.rs` | Nuevo | Aggregator con síntesis semántica |
| `lai_rust/src/measurement.rs` | Nuevo | MeasurementEngine para benchmark real |
| `lai_rust/src/specialist.rs` | Nuevo | SpecialistRegistry para LoRA/QLoRA |
| `lai_rust/src/adaptive_routing.rs` | Nuevo | AdaptiveRouter que aprende de fallos |
| `lai_rust/src/hierarchy.rs` | Modificar | Integración Aggregator, campo `aggregated_output` |
| `lai_rust/src/routing.rs` | Modificar | ModelProfile extendido, RoutingPolicy con learning |
| `lai_rust/src/subagent_executor.rs` | Modificar | Reporta métricas a MeasurementEngine |
| `lai_rust/src/commands.rs` | Modificar | Subcomandos `measure`, `specialist`, `routing adapt` |
| `lai_rust/src/lib.rs` | Modificar | Registra módulos nuevos |
| `lai_rust/Cargo.toml` | Sin cambios | Deps existentes cubren necesidad |

---

## Decisiones y límites

| Tema | Decisión |
|------|----------|
| **Agregación** | Usa `TaskClass::Summarization` con modelo local; prompt con few-shots de síntesis; validador determinista de estructura |
| **Medición** | `lai measure --model <id> --class <TaskClass> --n <runs>` ejecuta benchmark real; guarda en `measurements/`; actualiza `ModelProfile` |
| **Energía** | Estimación via `energy_wh_per_1k_tokens` del perfil + tiempo real; si no hay coeficiente → `None` (honestidad Regla 6) |
| **Especialistas** | Registro en `ModelRegistry` con `specialist_for: Vec<TaskClass>`; `routing.rs` prefiere especialista para su clase |
| **Routing adaptativo** | Aprende de `RoutingOutcome` (éxito/fallo, latencia, coste); ajusta pesos por `TaskClass`; persiste en `routing_history.json` |
| **Regla 0/4** | Todo local-only; `--allow-remote` solo si operador lo pasa explícitamente |
| **Regla 11/12** | No publicar cifras SWE sin medición real con Wilson 95% y denominador |
| **Determinismo** | Tests con mock `LlmClient`; `Aggregator` y `AdaptiveRouter` testeables sin modelo real |

---

## Evidencia de verificación (pendiente - actualizar al finalizar)

| Check | Comando | Resultado |
|-------|---------|-----------|
| Formato | `cargo fmt --check` | Pendiente |
| Lint | `cargo clippy --all-targets -- -D warnings` | Pendiente |
| Tests | `cargo test` | Pendiente |
| Metarreglas | `python scripts/check_metarules.py` | Pendiente |
| Integración manual | `cargo run -- measure --model qwen3-8b --class CodeEdit --n 5` | Pendiente |

---

## Referencias

- REQ-011: `.docs/requirements/REQ-011-agregacion-semantica.md`
- REQ-012: `.docs/requirements/REQ-012-medicion-real.md`
- REQ-013: `.docs/requirements/REQ-013-especialistas-locales.md`
- REQ-014: `.docs/requirements/REQ-014-routing-adaptativo.md`
- ADR-0005: `DOCS/decisions/ADR-0005-fase3-agregacion-medicion-especialistas.md`
- Fase 2.5: `DOCS/CAMBIOS_2026-12-03_FASE2_5.md`
- Arquitectura: `DOCS/ARQUITECTURA_SLM_JERARQUICA.md`