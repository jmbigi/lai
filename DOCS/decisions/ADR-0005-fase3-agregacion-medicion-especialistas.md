# ADR-0005: Agregación semántica, medición real y especialistas locales (Fase 3)

**Estado:** Aceptado
**Fecha:** 2026-12-03
**Relacionado:** REQ-011, REQ-012, REQ-013, REQ-014, ADR-0004

---

## Contexto

La Fase 2.5 completó la ejecución real de subagentes por nodo hoja (`SubAgentExecutor::execute_leaf`). El árbol jerárquico se descompone y ejecuta, pero:

1. **Agregación**: `execute_tree` solo concatena outputs de hijos; no hay síntesis semántica.
2. **Medición**: No hay benchmark real por modelo/clase; `ModelProfile` usa coeficientes teóricos.
3. **Especialistas**: `ModelProfile` no distingue adaptadores LoRA/QLoRA ni cuantizaciones.
4. **Routing**: `RoutingPolicy` es estática; no aprende de fallos observados.

Estas cuatro capacidades son independientes pero sinérgicas: la agregación necesita modelo local (routing), la medición alimenta el routing, los especialistas mejoran accuracy por clase, y el routing adaptativo usa todo lo anterior.

---

## Opciones consideradas

### Opción A: Implementar todo en un módulo monolítico `phase3.rs`
- **Ventaja**: Un solo archivo, acoplamiento interno fácil.
- **Desventaja**: 2000+ líneas; difícil testear, revisar, mantener; viola separación de responsabilidades.

### Opción B: Cuatro módulos independientes + integración en existentes
- **Ventaja**: Separación clara; cada módulo testeable independientemente; reutilizable.
- **Desventaja**: Más archivos; requiere integración cuidadosa en `hierarchy.rs`, `routing.rs`, `commands.rs`.

### Opción C: Postergar agregación/medición/especialistas; solo routing adaptativo
- **Ventaja**: Menor alcance inmediato.
- **Desventaja**: Routing adaptativo sin datos de medición ni especialistas tiene poco valor; agregación es necesaria para completar jerarquía.

---

## Decisión

**Opción B**: Cuatro módulos nuevos + integración en módulos existentes.

| Módulo | Responsabilidad | REQ | Integración |
|--------|-----------------|-----|-------------|
| `aggregation.rs` | `Aggregator`: síntesis semántica de outputs hijos → padre | REQ-011 | `hierarchy.rs::execute_tree` llama tras ejecutar hijos |
| `measurement.rs` | `MeasurementEngine`: benchmark real por modelo/clase | REQ-012 | `subagent_executor` reporta métricas; `commands.rs` subcomando `measure` |
| `specialist.rs` | `SpecialistRegistry`: LoRA/QLoRA + cuantización + validadores | REQ-013 | `routing.rs::ModelProfile` extendido; `route` prefiere especialista |
| `adaptive_routing.rs` | `AdaptiveRouter`: aprende de fallos, ajusta `RoutingPolicy` | REQ-014 | `routing.rs::RoutingPolicy` con `adaptive`; `route` opcional usa `AdaptiveRouter` |

### Detalles de implementación

#### `aggregation.rs` (REQ-011)
- `Aggregator { llm_client, prompt_template }`
- `aggregate(children_outputs, task_description) -> AggregationResult { summary, key_findings, confidence, cost }`
- Usa `TaskClass::Summarization`, `SchemaBound`; validador determinista de estructura
- Integración: `hierarchy.rs::execute_tree` llama tras ejecutar hijos de nodo interno

#### `measurement.rs` (REQ-012)
- `MeasurementEngine { registry, results_path }`
- `measure(model_id, task_class, n_runs) -> MeasurementResult { prompt_tokens_avg, completion_tokens_avg, latency_ms_avg, energy_wh_estimate, success_rate, sample_size }`
- Subcomando `lai measure --model <id> --class <TaskClass> --n <runs>`
- Actualiza `ModelProfile::energy_wh_per_1k_tokens` y `measured` (si n>=30)
- `subagent_executor` reporta métricas a `MeasurementEngine`

#### `specialist.rs` (REQ-013)
- Extensión `ModelProfile`: `adapter_path`, `base_model`, `quantization`, `specialist_for: Vec<TaskClass>`, `validation_report`
- `SpecialistRegistry` con validador: carga adaptador + base, ejecuta suite por `TaskClass`, genera `ValidationReport`
- `routing.rs::route` prefiere perfil con `specialist_for` conteniendo la `task_class`
- Subcomando `lai specialist train/validate/list`

#### `adaptive_routing.rs` (REQ-014)
- `AdaptiveRouter { policy, history, learning_rate }`
- `RoutingHistory { decisions, outcomes }` con ventana deslizante (default 1000)
- `learn_from_outcome` registra éxito/fallo, latencia, tokens; ajusta pesos por `TaskClass`
- `RoutingPolicy::adaptive`, `learning_rate`, `history_path`
- `route` opcionalmente usa `AdaptiveRouter` si `policy.adaptive`
- Subcomando `lai routing adapt/enable/disable/history`

---

## Consecuencias

### Positivas
- Separación clara: cada capacidad en su módulo, testeable independientemente.
- Sinergia: medición → routing adaptativo; especialistas → mejor accuracy → mejor routing.
- Subcomandos CLI para operador: `measure`, `specialist`, `routing adapt`.
- `ModelProfile` enriquecido con datos reales (`measured`, `energy_wh_per_1k_tokens`, `specialist_for`).
- Routing adaptativo usa datos reales (no heurísticas).

### Negativas / Costes
- Cuatro módulos nuevos (~3000 líneas totales con tests).
- Integración en `hierarchy.rs`, `routing.rs`, `subagent_executor.rs`, `commands.rs`.
- `ModelProfile` más complejo; migración de `lai_models.json` existente.
- `AdaptiveRouter` añade estado mutable persistido (`routing_history.json`).

### Riesgos
- **Agregación**: LLM local puede generar síntesis inválida → validador determinista + reintentos.
- **Medición**: Benchmarks lentos (n runs × modelos × clases) → suite configurable, paralelizable.
- **Especialistas**: Entrenamiento LoRA/QLoRA requiere GPU/tiempo → CLI opcional, validador rápido.
- **Routing adaptativo**: Inestabilidad si `learning_rate` alto → default conservador (0.1), ventana deslizante.

---

## Referencias

- REQ-011: `.docs/requirements/REQ-011-agregacion-semantica.md`
- REQ-012: `.docs/requirements/REQ-012-medicion-real.md`
- REQ-013: `.docs/requirements/REQ-013-especialistas-locales.md`
- REQ-014: `.docs/requirements/REQ-014-routing-adaptativo.md`
- Fase 3: `DOCS/CAMBIOS_2026-12-03_FASE3.md`
- ADR-0004: `DOCS/decisions/ADR-0004-descomposicion-subagentes.md`