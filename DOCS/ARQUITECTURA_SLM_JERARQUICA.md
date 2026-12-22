# Arquitectura SLM jerárquica de lai

**Fecha:** 2026-12-03
**Estado:** Fases 0–5 implementadas; la contribución e2e, la auditoría de olvido
a escala y SWE n≥30 siguen siendo mediciones parciales. Este documento se
actualizó el 2026-12-22 para no declarar como pendiente lo que ya existe.
**Requisitos:** `REQ-007`, `REQ-008`.
**Decisión:** [`decisions/ADR-0003-routing-jerarquico.md`](decisions/ADR-0003-routing-jerarquico.md).

## 1. Resumen

lai incorpora tres ideas al planificador, sin abandonar la Regla 0:

1. **Selección por capacidad, no por tamaño bruto.** Un modelo pequeño puede
   ser preferible si está adaptado a la tarea y demuestra capacidad suficiente.
2. **Sostenibilidad como restricción.** El coste de inferencia (tokens, USD y,
   cuando el perfil lo declara, energía) se contabiliza por nodo y por árbol.
3. **Jerarquía determinista con profundidad adaptativa.** El plan se organiza
   en raíz → fases topológicas → pasos. Los nodos que exceden la capacidad del
   ejecutor se marcan para descomposición; no se inventan hijos.

La implementación es deliberadamente conservadora: **no afirma** que lai tenga
una flota de modelos, **no mide** energía en tiempo real y **no ejecuta** todavía
subagentes LLM por nodo. Lo que existe se puede inspeccionar en `PLAN_TREE.json`
y se calcula con datos declarados.

## 2. Evidencia externa verificada

Las cifras siguientes son **externas**. No son resultados de lai y no deben
presentarse como tales (Regla 11). Se verificaron en las fuentes indicadas el
2026-12-03.

### 2.1 Especialización de modelos compactos

- **Christou & Tsoumakas (2026), arXiv:2606.22606.** Un Qwen2.5-0.5B ajustado
  alcanza micro-F1 de clase positiva **0.83** en extracción de relaciones de
  dominio general, frente a **0.69** de GPT-5.4 y **0.66** de Claude Sonnet 4.6
  en zero-shot. En el dominio literario, el modelo ajustado reporta **0.92**
  frente a **0.83** de GPT-5.4. El propio trabajo advierte que esto no implica
  que los SLM sean intrínsecamente mejores: la adaptación dirigida compensa el
  tamaño. El modelo cabe en una GPU de consumo.
- **Ferrazzi et al. (LREC 2026), DOI 10.63317/2c6cyoc8xohu.** En 20 tareas
  clínicas italianas y 12 datasets, Qwen3-1.7B ajustado obtiene una media de
  **63.9**, **+9.2** sobre Qwen3-32B con 4 ejemplos. Salvedad del trabajo: en
  distribución fuera del dominio (out-of-distribution) los SLM siguen por
  debajo del modelo de 32B; la ventaja se reduce.
- **Dikici & Bilgin (2026), DOI 10.1111/exsy.70331.** Revisión sistemática de 68
  estudios. Reporta que LoRA ofrece aceleraciones de **2–10×** reteniendo
  **95–99 %** de la precisión y ~**90 %** menos parámetros entrenables; en
  dominio, **85–90 %** de precisión a **10–25 %** del coste computacional de un
  LLM. También documenta la brecha en razonamiento complejo: GPT-4 **92.13 %**
  frente a CodeT5-Large **57.58 %**.
- **Pham et al. (SLM-Bench, Findings EMNLP 2025), DOI
  10.18653/v1/2025.findings-emnlp.1165.** Benchmark de 15 SLM, 9 tareas, 23
  datasets, 4 configuraciones de hardware y 11 métricas. **No compara contra
  LLM grandes**; la energía y el CO₂ son estimaciones con fórmulas, no
  mediciones en tiempo real.

**Conclusión honesta:** la especialización es una hipótesis respaldada en
tareas acotadas, no una ley general. El routing de lai debe exigir evidencia
por modelo y por clase de tarea, y debe permitir marcar `measured: false`.

### 2.2 Sostenibilidad

- **Sundaram, Kamdar & Kumar (ICAIR 2025), DOI 10.34190/icair.5.1.4345.**
  Reporta que los SLM consumen **60–70 % menos energía y agua** por consulta,
  con precisión comparable en Math/Reading; en Puzzles la precisión cae. El
  estudio compara servicios comerciales web (ChatGPT, Gemini, DeepSeek, Claude)
  y estima a partir del tiempo de respuesta; DeepSeek está contaminado por
  latencia de red. **No son modelos locales ni mediciones de lai.**

**Cifras no verificadas:** el documento de origen citaba rangos de memoria
(0.05–12.4 GB frente a 16–64+ GB), horas por consulta (0.06–0.22 h frente a
4.06+ h) y un factor de 4–10× de energía. No se confirmaron en las fuentes
consultadas; por tanto **no se usan** en la documentación de lai ni en el
código. El código solo calcula energía si un perfil declara un coeficiente
explícito.

### 2.3 Planificación jerárquica y recursiva

- **ROMA (Alzu'bi et al., 2026), arXiv:2602.01848.** Árboles de subtareas con
  dependencias, ejecución paralela y agregación que comprime y valida. Roles
  **Atomizer, Planner, Executor, Aggregator**. Describe sistemas heterogéneos
  que mezclan modelos y herramientas según coste, latencia y capacidad, y
  trazas jerárquicas. **No afirma** «miles de subagentes»; eso es una
  implicación de diseño.
- **ReCAP (Zhang et al., NeurIPS 2025), arXiv:2510.23822.** Descomposición con
  plan-ahead y reinyección estructurada de los planes padre. Coste lineal con
  la profundidad. Reporta **+32 %** en Robotouille síncrono y **+29 %** en
  asíncrono bajo pass@1 estricto.
- **RAO (Gandhi et al., 2026), arXiv:2605.06639.** Agente recursivo entrenado
  por RL para delegar. En DeepDive pasa de **0.24** a **0.40**. Profundidad
  máxima 6 en entrenamiento y 12 en evaluación; generaliza más allá de la
  ventana de contexto y reduce wall-clock. **No se verificó** la afirmación de
  «profundidad media 4 frente a 2.9» que aparecía en el documento de origen.
- **RLM (Zhang, Kraska & Khattab, 2025/2026), arXiv:2512.24601.** Trata prompts
  arbitrariamente largos como entorno externo y descompone recursivamente de
  forma programática. RLM-Qwen3-8B reporta **+28.3 %** sobre Qwen3-8B; el
  abstract habla de «hasta dos órdenes de magnitud» más allá de la ventana.
  **No se verificó** el rango exacto «6–11 millones de tokens» del documento de
  origen; no se publica como cita textual.
- **Sharma & Mehta (2025), arXiv:2510.03847.** Formaliza **SLM-default,
  LLM-fallback** con routing por incertidumbre y cascadas de verificadores.
  SLM de 1–12B (hasta 20B), **10×–100×** menor coste por token; schema-first,
  JSON Schema, guided decoding y LoRA/QLoRA. Señala límites en razonamiento
  abierto y planificación de horizonte largo.

**Conclusión honesta:** la jerarquía y la delegación tienen evidencia
prometedora, pero no hay una receta universal. La profundidad debe responder a
la capacidad del ejecutor y a la verificación, no a un número mágico.

## 3. Principios de diseño adoptados

1. **Regla 0 primero.** El routing solo considera endpoints locales por
   defecto. Un endpoint remoto requiere `allow_remote` explícito y sigue siendo
   una excepción, no una dependencia.
2. **Determinismo.** Mismas entradas → mismo árbol y mismas decisiones. Se usan
   `BTreeMap`/`BTreeSet` y orden por `id`; no se depende del orden de un
   `HashMap`.
3. **Sin datos inventados.** Si falta el tamaño, el coste o la energía, el
   campo es `None` y se emite un warning. Nunca se rellena con `0.0`.
4. **Fallback explícito.** Una decisión de routing puede incluir un modelo de
   escalado, pero no se aplica en silencio. La estructura `Escalation` existe
   para que el llamador decida.
5. **Trazabilidad.** Cada nodo conserva su `RouteRequest`, el perfil elegido, el
   fallback, el coste estimado, el estado de presupuesto y los warnings.
6. **Separación planificación/ejecución.** La jerarquía es un artefacto de
   planificación. No ejecuta subagentes ni crea hijos semánticos en Fase 1.
7. **Verificación por nodo.** Cada nodo conserva el `VerificationScope` del
   paso; la ejecución sigue usando el `VerificationEngine` existente.

## 4. Arquitectura de módulos

```text
lai_rust/src/
├── routing.rs      # Registro de modelos, política y decisión de routing
├── hierarchy.rs    # Árbol determinista, estados de descomposición y coste
├── planner.rs      # SPEC + PLAN + PLAN_TREE.json; usa routing
├── commands.rs     # plan generate/show/execute; ejecución de pasos
└── llm.rs          # Cliente local; is_local_url() aplica la Regla 4
```

### 4.1 `routing.rs`

Tipos principales:

```rust
pub enum TaskClass {
    Planning, Decomposition, CodeEdit, CodeReview, Verification,
    Summarization, Extraction, Classification, ToolCalling, General,
}

pub enum TaskConstraint { SchemaBound, OpenEnded }
pub enum RiskLevel { Low, Medium, High, Critical }
pub enum BudgetStatus { Within, Exceeded, Unverifiable }

pub struct ModelProfile {
    pub id: String,
    pub endpoint: String,
    pub model: String,
    pub parameter_count_b: Option<f64>,
    pub quantization: Option<String>,
    pub context_window: u32,
    pub max_output_tokens: u32,
    pub task_classes: Vec<TaskClass>,
    pub measured: bool,
    pub evidence: Option<String>,
    pub input_cost_usd_per_million: Option<f64>,
    pub output_cost_usd_per_million: Option<f64>,
    pub energy_wh_per_1k_tokens: Option<f64>,
}
```

`ModelProfile::capacity_tokens(utilization)` calcula:

```text
capacidad = floor(context_window × utilization) − max_output_tokens
```

Es la capacidad de prompt que queda después de reservar la salida. Si el
resultado es 0, el nodo no puede ejecutarse con ese perfil.

`ModelRegistry` valida:

- al menos un perfil;
- IDs únicos;
- endpoint y modelo no vacíos;
- `context_window >= 1024`;
- `0 < max_output_tokens <= context_window`;
- `task_classes` no vacío;
- valores numéricos no negativos.

Origen del registro, por orden:

1. `LAI_MODEL_REGISTRY` (ruta a un JSON).
2. `lai_models.json` en el directorio de trabajo.
3. Perfil sintético único con `measured: false` y evidencia explícita.

Ejemplo de `lai_models.json`:

```json
{
  "profiles": [
    {
      "id": "qwen3-8b-local",
      "endpoint": "http://localhost:8080/v1",
      "model": "qwen3-8b",
      "parameter_count_b": 8.0,
      "quantization": "Q4_K_M",
      "context_window": 16384,
      "max_output_tokens": 4096,
      "task_classes": ["planning", "decomposition", "code_edit", "code_review", "verification", "summarization", "extraction", "classification", "tool_calling", "general"],
      "measured": true,
      "evidence": "DOCS/MODELOS_LOCALES.md: 8/62 SWE, PRELIMINAR",
      "input_cost_usd_per_million": null,
      "output_cost_usd_per_million": null,
      "energy_wh_per_1k_tokens": null
    }
  ]
}
```

> `measured: true` exige evidencia enlazada. El perfil anterior es un ejemplo
> de formato; no declara una medición nueva. La única medición SWE registrada
> hoy es la de `DOCS/MODELOS_LOCALES.md`.

### 4.2 Política de routing

`RoutingPolicy` por defecto:

```rust
RoutingPolicy {
    default_max_parameters_b: 12.0,
    require_measured: false,
    max_prompt_tokens: None,
    max_total_tokens: None,
    max_energy_wh: None,
    allow_remote: false,
}
```

Algoritmo:

1. Filtrar perfiles que soportan la `TaskClass`.
2. Si `allow_remote == false`, descartar endpoints no locales
   (`llm::is_local_url`).
3. Descartar perfiles cuyo `context_window` no cubre
   `prompt + completion`.
4. Descartar perfiles cuyo `max_output_tokens` no cubre `completion`.
5. Si `require_measured`, descartar perfiles sin medición.
6. Ordenar por `parameter_count_b` ascendente (desconocido al final) y por `id`.
7. Elegir:
   - **Tarea abierta, razonamiento o riesgo alto/crítico:** el mayor perfil
     disponible como principal; el menor como fallback.
   - **Tarea acotada y riesgo bajo/medio:** el menor perfil capaz cuyo tamaño
     no supere `default_max_parameters_b`; si ninguno cumple, el menor
     disponible con warning. El mayor distinto queda como fallback.
8. Calcular `CostEstimate` y `BudgetStatus`.
9. Si no hay candidatos, devolver `Err` con la razón. No hay fallback
   silencioso.

`BudgetStatus`:

- `Exceeded` si `max_prompt_tokens`, `max_total_tokens` o `max_energy_wh` se
  superan.
- `Unverifiable` si hay un límite energético declarado pero el perfil no tiene
  coeficiente de energía.
- `Within` en el resto.

### 4.3 `hierarchy.rs`

`HierarchyPolicy` por defecto:

```rust
HierarchyPolicy {
    max_depth: 4,
    max_children: 8,
    split_utilization: 0.75,
    min_leaf_tokens: 256,
    max_nodes: 128,
}
```

Los valores por defecto de `max_depth`, `max_children` y `max_nodes` se pueden sobrescribir con variables de entorno antes de iniciar `lai`:

- `LAI_MAX_DEPTH` — profundidad máxima del árbol (default `4`).
- `LAI_MAX_CHILDREN` — hijos máximos por nodo (default `8`).
- `LAI_MAX_NODES` — número total máximo de nodos (default `128`).

Ejemplo:

```bash
LAI_MAX_DEPTH=8 LAI_MAX_NODES=512 cargo run -- plan generate "tarea"
```

Construcción:

1. Validar la política.
2. Validar el DAG del plan (dependencias existentes y ausencia de ciclos).
3. Calcular olas topológicas deterministas.
4. Crear la raíz `root` (agregación, sin routing).
5. Crear una fase `phase-N` por ola, con los pasos de esa ola como hijos.
6. Para cada paso:
   - inferir `TaskClass` por herramienta/nombre;
   - construir `RouteRequest`;
   - rutar contra el registro;
   - calcular capacidad;
   - marcar `Leaf`, `Required`, `DepthLimit` o `RoutingUnavailable`.
7. Calcular `node_count`, `max_depth_reached`, warnings y `CostSummary`.

Estados de descomposición:

- `Leaf`: el nodo cabe en la capacidad y tiene routing (o no requiere
  inferencia).
- `Required`: el nodo excede la capacidad. Se sugiere un número de hijos
  `ceil(required / capacity)` acotado por `max_children`. **No se crean hijos.**
- `DepthLimit`: se alcanzó `max_depth` sin poder descomponer más.
- `RoutingUnavailable`: no hay perfil que cumpla la petición.

### 4.4 Contabilidad de coste

`CostSummary` agrega:

- `prompt_tokens`, `completion_tokens`, `total_tokens`;
- `estimated_usd`: `Some` solo si **todos** los nodos con routing tienen tarifas
  de entrada y salida; si falta una, `None`;
- `estimated_energy_wh`: `Some` solo si **todos** los nodos con routing tienen
  coeficiente de energía; si falta uno, `None`;
- `nodes_with_estimate` / `nodes_without_estimate`: nodos con/sin coste USD;
- `budget_exceeded_nodes` / `budget_unverifiable_nodes`.

La regla es explícita: **un total incompleto no se presenta como total**. Se
presenta como `None` y se indica cuántos nodos no tienen datos.

## 5. Flujo de `lai plan`

```text
lai plan generate "tarea"
  → ModelRegistry (env / lai_models.json / sintético)
  → route(Planning, OpenEnded) → SPEC
  → route(Decomposition, SchemaBound) → PLAN
  → Hierarchy::from_plan → PLAN_TREE.json
  → imprime SPEC, PLAN, árbol y coste

lai plan show <id>
  → carga PLAN.json y PLAN_TREE.json
  → valida el id
  → imprime SPEC.md, plan, árbol y coste

lai plan execute <id> [--max-iterations N] [--verify]
  → carga PLAN.json
  → ejecuta pasos en orden topológico
  → actualiza PLAN.json (Executing/Completed/Failed/Blocked)
```

## 6. Límites y no-claims

- **No hay una flota de SLMs medida.** El registro acepta perfiles declarados;
  solo Qwen3-8B tiene una corrida SWE registrada (8/62, PRELIMINAR).
- **La descomposición semántica existe, pero su contribución e2e no está
  demostrada.** `decomposition.rs` expande nodos con validación y límites de
  profundidad/nodos; falta una corrida n≥30 que compare el árbol frente a un
  plan plano y mida el coste de coordinación.
- **La ejecución de subagentes por nodo existe.** `subagent_executor.rs` define
  prompt, routing, verificador, presupuesto y rollback por hijo; los pasos sin
  herramienta se omiten con aviso. Falta medir la tasa de éxito y el coste
  oculto frente a la ejecución plana.
- **No hay medición energética real.** Solo estimación declarativa.
- **No hay routing remoto por defecto.** `allow_remote` es una excepción
  explícita y no elimina la Regla 4.
- **No se afirmó que los SLM sean siempre mejores.** La evidencia muestra
  ventajas en tareas adaptadas y límites en out-of-distribution/razonamiento
  complejo.
- **No se usan las cifras no verificadas** del documento de origen (memoria,
  horas por consulta, factor 4–10×). Se omiten deliberadamente.

## 7. Hoja de ruta

| Fase | Contenido | Estado |
|---|---|---|
| 0 | Documentación, evidencia y límites | Completada |
| 1 | `routing.rs`, `hierarchy.rs`, `PLAN_TREE.json`, `plan generate/show/execute` | Implementada |
| 2 | Descomposición semántica con LLM, nodos hijos validados, ejecución de subagentes por nodo | Implementada (`decomposition.rs`, `subagent_executor.rs`); e2e n≥30 pendiente |
| 3 | Medición real de energía/tiempo por modelo y por tarea; calibración del routing | Implementada (`measurement.rs`, `lai measure`/`calibrate`); energía real sujeta a RAPL |
| 4 | Fine-tuning/LoRA de especialistas locales y evaluación por clase de tarea | Implementada (PEFT LoRA/QLoRA, v10 OOD p=2,0e-05); olvido a escala y SWE pendientes |
| 5 | Routing adaptativo basado en fallos observados y verificación por nodo | Implementada (`adaptive_routing.rs`, `adaptation.rs`) |

> **Lectura correcta (2026-12-22):** «implementada» significa que el mecanismo y
> sus tests existen, no que su contribución esté demostrada. La deuda real es de
> medición e2e, auditoría de olvido y SWE, no de módulos ausentes.

## 8. Referencias

- Christou, T. & Tsoumakas, G. (2026). *Sub-Billion, Super-Frontier: ...*
  arXiv:2606.22606. <https://arxiv.org/abs/2606.22606>
- Ferrazzi, F. et al. (2026). *Small LLMs for Medical NLP...* LREC 2026,
  pp. 2440–2457. DOI: 10.63317/2c6cyoc8xohu.
- Pham, M. et al. (2025). *SLM-Bench...* Findings of EMNLP 2025,
  pp. 21369–21392. DOI: 10.18653/v1/2025.findings-emnlp.1165.
- Dikici, A. & Bilgin, T. (2026). *Small Language Models: A Systematic Review
  of Computational Trade-Offs, Privacy Advantages and Deployment in Intelligent
  Systems.* Expert Systems. DOI: 10.1111/exsy.70331.
- Sundaram, S., Kamdar, R. & Kumar, S. (2025). *...* ICAIR 2025, pp. 498–508.
  DOI: 10.34190/icair.5.1.4345.
- Zhang, C. et al. (2025). *ReCAP...* NeurIPS 2025. arXiv:2510.23822.
  <https://arxiv.org/abs/2510.23822>
- Gandhi, K. et al. (2026). *RAO...* arXiv:2605.06639.
  <https://arxiv.org/abs/2605.06639>
- Zhang, A., Kraska, T. & Khattab, O. (2025/2026). *RLM...*
  arXiv:2512.24601. <https://arxiv.org/abs/2512.24601>
- Alzu'bi, A. et al. (2026). *ROMA...* arXiv:2602.01848.
  <https://arxiv.org/abs/2602.01848>
- Sharma, R. & Mehta, A. (2025). *Small Language Models for Agentic Systems...*
  arXiv:2510.03847. <https://arxiv.org/abs/2510.03847>

**Fecha de consulta:** 2026-12-03; estado del código actualizado 2026-12-22.
