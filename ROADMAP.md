# LAI v5.0 - Roadmap y Tareas Pendientes

> **Aviso de vigencia (2026-11-26).** Este roadmap describe el stack
> `docker-compose` de la fase v5.0 (llama.cpp, gateway, langfuse, joern,
> codebadger, mem0, graphiti, neo4j, Dafny, TLA+, Marabou, ERAN…). **Ese stack
> no forma parte del lai actual**: el proyecto se apoya en modelos locales vía
> Ollama/llama.cpp y en verificación determinista (compilador, linter, tests).
> Las tareas de abajo se conservan como registro histórico y **no** son
> objetivos comprometidos. El trabajo realmente pendiente está en
> `swebench/README.md` (corrida piloto) y en `DOCS/CAMBIOS_2026-11-26_PENDIENTES.md`.

---

## 🧭 Estrategia vigente 2026-12-18: modelos pequeños más inteligentes (Regla 26)

**Hipótesis rectora:** no depender de LLMs grandes ni escalar parámetros por defecto. La vía es servir modelos locales pequeños (≤3B, Regla 19) y ganar capacidad con andamiaje, herramientas, memoria, enrutamiento medido, verificación y especialización; el modelo mayor **local** es una escalada explícita y medida, nunca una dependencia silenciosa, y la nube sigue prohibida (Regla 0).

**Palancas con evidencia local y primaria externa (arXiv API, 2026-12-18; catálogo Regla 25):**

- [x] **Herramientas y parsers tolerantes** — tool calling nativo + fallback de texto/CLI; Toolformer (arXiv:2302.04761). Recupera llamadas aunque el modelo no emita `tool_calls` (medido: parser CLI `replace_lines`/`run_command`, tests 2026-12-18).
- [x] **Memoria y recuperación (RAG)** — Lewis et al. (arXiv:2005.11401); A/B real `auto` qwen2.5-coder:0.5b: ON 30/30 vs OFF 0/30, McNemar p=1,86e-9.
- [x] **Enrutamiento/cascada con compuerta medida** — FrugalGPT (2305.05176), RouteLLM (2406.18665); H4 cumple el criterio puntual pre-registrado 1.5b vs 3b en extracción (`b=1,c=0`, McNemar exacto p=1,000, IC95% pareado [-9,8;+3,1] pp; no-inferioridad formal no demostrada) y gate `min_measured_success_rate`. H1/H2/H3 refutadas: sin paridad no hay sustitución.
- [ ] **Andamiaje simple, reflexión y verificación** — Agentless (2407.01489), Reflexion (2303.11366), cómputo de verificación en tiempo de inferencia (2408.03314). Pendiente: reducir hojas del plan para tareas simples y hacer el subagente de edición robusto sin modelo mayor (corrida 14b: árbol incompleto; el cuello es el mecanismo, no el tamaño).
- [x] **Especialización local LoRA/QLoRA + servicio incremental** — PEFT/LoRA real (no `llama-finetune`) con flywheel de 8 estilos y recuperación de fallos reales; **v10**: base 3/192 vs adaptado 24/192 OOD (McNemar p=2,0e-05), 3/3 semillas en L2, categoría 13=60; **servicio local persistente (Regla 30)** con guardián congelado 32+32, promoción solo sin regresión, KPIs e informes por hora. Fuentes: Distilling Step-by-Step (2305.02301), LoRA (2106.09685), Qwen2.5 (2412.15115). **Pendiente**: auditoría de olvido a escala (REQ-048), SWE real (pilotos 0/5 invalidados como medición del modelo; `DOCS/MEDICION_SWE_SCAFFOLDS_2026-12-21.md`) y comparación de tamaños concluyente (1,5B +2,1 pp p=0,86; 3B QLoRA entrenado, evaluación pendiente).
- [x] **Servicio de especialización siempre activo + anti-excusas (Reglas 30/31)** — bucle local que investiga (minería de 149 lecciones y mediciones), especializa (LoRA incremental) y demuestra (guardián congelado); cada ciclo pre-registra una hipótesis de **una variable** y registra el resultado a favor o en contra. Sin GPU no simula: espera y lo declara. `scripts/training_service.py`, `scripts/research_miner.py`, `scripts/unblocker.py`.
- [ ] **Conocimiento local verificable y multilingüe** — bases versionadas + fuentes globales (Regla 25): Sarvam-M, Mantra-14B, Swallow, SEA-LION, LatamGPT, Multi-SWE-bench (2504.02605).

**Métrica de éxito de la hipótesis:** subir las categorías del tablero con evidencia e2e local y denominador (Reglas 12/21/22), sin inflar notas; cuando un modelo pequeño no baste, se registran la escalada y el motivo, no se oculta. El servicio añade KPIs propios (aceptación **sin regresión** en el guardián, estancamiento, crecimiento de datos verificados y errores) que no sustituyen la revisión humana. Detalle, antes/después y referencias: `DOCS/CAMBIOS_2026-12-18_REGLA26_MODELO_PEQUENO_INTELIGENTE.md` y `DOCS/SERVICIO_ESPECIALIZACION_2026-12-20.md`.

**Alineación 2026-12-20 (Reglas 30/31).** El servicio de especialización y el desbloqueador anti-excusas se integran en esta estrategia: investigar → pre-registrar → entrenar → medir en guardián → promover solo sin regresión. No sustituyen la auditoría de olvido (REQ-048) ni la transferencia a SWE (categoría 14 sigue 45), y L1/L2 siguen siendo tests confirmatorios externos, no criterios de aceptación del servicio.

## 🧠 Plan transversal: inteligencia por cómputo (2026-12-22)

**No es un tema 27 ni una promesa de capacidad.** Es la regla de decisión para
las palancas anteriores: maximizar el **éxito verificado por unidad de cómputo**
(tokens, latencia, energía cuando se mide e intervención humana), no el número
de parámetros ni el número de agentes.

- **Cascada con compuerta:** 0.5B → 1.7B/3B → 7B local solo cuando el
  verificador no acepta; medir falsos aceptados y coste por éxito.
- **Base compartida + LoRA:** una base pequeña y adaptadores por rol, no un
  modelo por nodo; auditoría de olvido antes de promover.
- **Test-time compute con verificador:** best-of-N solo cuando la incertidumbre
  lo justifica; nunca siempre activo.
- **Contratos por arista y checkpoint por subgrafo:** validar la unión entre
  nodos, no solo cada nodo; recuperación acotada.
- **Contexto mínimo y determinista primero:** localizador, RRF, memoria y tests
  antes de gastar tokens.

El plan completo, con hipótesis, n, métricas, falsación y fuentes, está en
`DOCS/PLAN_INTELIGENCIA_POR_COMPUTO_2026-12-22.md`. Es una propuesta: no cambia
notas del tablero (Regla 21) ni declara mejoras hasta medirlas (Reglas 12/18/22).

---

## Estado Actual: ✅ COMPLETADO (Core) — registro histórico del commit 0a649b6

> Esta sección describe el estado del commit `0a649b6` y se conserva como
> registro. No es el estado actual del proyecto; para el estado vigente ver
> `ROADMAP_STATUS_TABLE.md`, `ROADMAP_DETAILED_TABLE.md` y
> `DOCS/PLAN_MAESTRO_ESTADO.md`.

### Implementado (Commit 0a649b6)
- **10 Herramientas Estratégicas** como módulos Rust
- **Framework de Benchmarks** con contratos obligatorios
- **CLI `lai bench`** funcional
- **Infraestructura Docker** completa
- **Tests unitarios** (17 passing)

---

## 📋 TAREAS PENDIENTES (histórico — ver aviso de vigencia arriba)

> Ninguna de estas tareas se ha ejecutado. Requieren el stack `docker-compose`
> descrito arriba, que no está en uso.

### 1. Tests de Integración con Servicios Reales
**Prioridad: ALTA** | **Estimación: 2-3 días**

```bash
# Levantar stack completo
docker-compose up -d

# Verificar servicios
docker-compose ps

# Ejecutar tests de integración
cd lai_rust && cargo test --test infrastructure -- --ignored
```

**Servicios a validar:**
- [ ] **llama.cpp** (puerto 8080) - inferencia LLM local
- [ ] **gateway** (puerto 8081) - routing y MCP
- [ ] **ollama** (puerto 11434) - alternativa LLM
- [ ] **langfuse** (puerto 3000) - observabilidad
- [ ] **mcp-hangar** (puerto 8084) - seguridad MCP
- [ ] **joern** (puerto 8082) - CPG analysis
- [ ] **codebadger** (puerto 8083) - vulnerability scanning
- [ ] **prometheus** (puerto 9090) - métricas
- [ ] **grafana** (puerto 3001) - dashboards
- [ ] **mem0** (puerto 8000) - memoria vectorial
- [ ] **graphiti** (puerto 8001) - memoria temporal + neo4j
- [ ] **neo4j** (puertos 7474/7687) - grafo de conocimiento
- [ ] **dafny** - verificación formal
- [ ] **tla/tlc** - model checking
- [ ] **alpha-beta-crown** - verificación neuronal
- [ ] **marabou** - verificación neuronal SMT
- [ ] **eran** - verificación neuronal abstract interpretation

### 2. Tests con Dependencias Externas
**Prioridad: ALTA** | **Estimación: 1-2 días**

Instalar y configurar:
- [ ] **Dafny 4.x** - `dotnet tool install -g dafny`
- [ ] **TLA+ Toolbox / TLC** - Java + tla2tools.jar
- [ ] **Joern** - ya en docker, validar CPG generation
- [ ] **Mem0/Graphiti** - APIs en docker, testear memory adapters
- [ ] **Langfuse** - configurar proyecto, testear trace ingestion
- [ ] **Z3/CVC5** - SMT solvers para verificación

### 3. Performance Tuning basado en Benchmarks
**Prioridad: MEDIA** | **Estimación: 1-2 semanas**

Ejecutar benchmarks completos:
```bash
# Todos los benchmarks
lai bench all --iterations 20 --output results.json --format json

# Benchmarks específicos
lai bench run lai.retrieval.hybrid --iterations 50
lai bench run lai.code_analysis.cpg --iterations 20
lai bench run lai.testing.property --iterations 30
```

**Métricas objetivo:**
- [ ] **Latencia p50 < 100ms** para Hybrid RAG retrieval
- [ ] **Latencia p95 < 500ms** para Hybrid RAG retrieval
- [ ] **CPG generation < 30s** para proyectos medianos
- [ ] **Property testing < 10s** para funciones simples
- [ ] **Memory usage < 512MB** en benchmarks estándar
- [ ] **Success rate > 95%** en todos los benchmarks

### 4. Mejoras de Arquitectura
**Prioridad: MEDIA** | **Estimación: 2-4 semanas**

- [ ] **Implementar CapabilityAdapter real** para cada herramienta (reemplazar MockAdapter)
- [ ] **Integrar MemoryStore** con Mem0/Graphiti reales
- [ ] **Conectar VerificationEngine** con Dafny/TLA+ reales
- [ ] **Integrar CodeAnalysis** con Joern/Codebadger reales
- [ ] **Conectar Observability** con Langfuse real
- [ ] **Implementar MCP Hangar** client real
- [ ] **Integrar NeuralVerification** con α,β-CROWN/Marabou/ERAN reales

### 5. Hardening y Producción
**Prioridad: BAJA** | **Estimación: 1-2 semanas**

- [ ] **Rate limiting** en gateway
- [ ] **Autenticación/Autorización** en API
- [ ] **TLS/SSL** para todos los servicios
- [ ] **Backup/restore** para bases de datos (neo4j, langfuse-db, prometheus)
- [ ] **Log aggregation** (Loki/ELK)
- [ ] **Alerting** (Alertmanager + reglas)
- [ ] **CI/CD pipeline** (GitHub Actions/GitLab CI)
- [ ] **Documentación API** (OpenAPI/Swagger)

### 6. Features Avanzadas
**Prioridad: BAJA** | **Estimación: 2-4 semanas**

- [ ] **OPA/Rego policies** - políticas declarativas
- [ ] **Tree-sitter** - parsing incremental multilenguaje
- [ ] **OpenTelemetry** - instrumentación estándar
- [ ] **SyGuS/CEGIS** - síntesis de programas
- [ ] **LibAFL** - fuzzing basado en cobertura
- [ ] **Mutmut** - mutation testing para Python
- [ ] **Z3/CVC5/Why3** - verificación deductiva avanzada

---

### 7. Núcleo de Inferencia Activa (Active Inference Core) — **NUEVO (Regla 20)**
**Prioridad: ALTA** | **Estimación: 4-8 semanas**

Implementación del bucle de percepción-acción-aprendizaje bajo el Principio de Energía Libre (FEP) de Friston, diferenciando explícitamente la inferencia activa de la predicción de siguiente token (inferencia amortizada pasiva). Ver **Regla 20** en `DOCUMENTACION_REGLAS.md`.

#### 7.1 Núcleo matemático mínimo (POMDP tiempo discreto)
- [ ] **Modelo generativo explícito**: matrices $\mathbf{A}$ (verosimilitud $p(o|s)$), $\mathbf{B}$ (transiciones $p(s'|s,a)$), $\mathbf{D}$ (prior $p(s_0)$), $\mathbf{C}$ (log-preferencias $\log \tilde{p}(o)$).
- [ ] **VFE (Percepción)**: minimización de $F[q] = \mathbb{E}_{q(s)}[\log q(s) - \log p(o,s)]$ respecto a $q(s)$ (actualización bayesiana exacta o campo medio).
- [ ] **EFE (Acción/Planificación)**: evaluación de políticas $\pi$ via $G(\pi) = \text{Riesgo}(\pi) - \text{EIG}(\pi)$ con:
  - **Término epistémico (EIG exacta)**: $I(S;O|\pi) = H(q(o|\pi)) - \mathbb{E}_{q(s|\pi)}[H(p(o|s))]$ — ganancia de información esperada.
  - **Término pragmático (Riesgo)**: $D_{\mathrm{KL}}(q(o|\pi)\Vert \tilde{p}(o))$.
- [ ] **Aprendizaje de parámetros**: actualización conjugada Dirichlet sobre $\mathbf{A}, \mathbf{B}, \mathbf{D}$ con pseudo-conteos ponderados por $q(s)$.
- [ ] **Aprendizaje de estructura (Bayesian Model Reduction)**: discriminación entre modelos generativos rivales $\{\mathcal{M}_k\}$ via EFE generalizada.

#### 7.2 Criterios de aceptación (Regla 20 — obligatorios)
- [ ] **Causalidad epistémica**: anular $\text{EIG}=0$ altera sistemáticamente trayectorias en el entorno de prueba "laberinto en T / habitación oscura con pista" (éxito 100 % con EIG vs ~50 % sin EIG).
- [ ] **Acoplamiento único**: percepción, aprendizaje y acción optimizan cotas del mismo funcional $F/G$.
- [ ] **Modelo generativo inspeccionable**: matrices A, B, C, D accesibles y auditables (no caja negra).

#### 7.3 Arquitecturas híbridas LLM + Inferencia Activa (sentido débil → fuerte)
- [ ] **LLM como proponente de modelos del mundo (Wen 2025; Chouhan 2026)**: LLM genera hipótesis $(\mathbf{A}, \mathbf{B}, \mathbf{C})$ desde descripción simbólica; núcleo FEP instancia POMDP, minimiza $G(\pi)$, ejecuta políticas epistémicas. Bucle cerrado: VFE $F$ supera umbral → refutación → reconsulta LLM con evidencia.
- [ ] **Reducción de modelos bayesiana sobre hipótesis LLM**: LLM propone conjunto $\{\mathcal{M}_1,\dots,\mathcal{M}_K\}$; núcleo calcula políticas maximizando $I(\mathcal{M};O|\pi)$ y descarta hipótesis via reducción bayesiana.
- [ ] **Modulación por energía libre en agentes LLM (FEP-Agent, 2026)**: entropía epistémica sobre trayectorias de razonamiento para decidir detener muestreo, consultar herramientas o explorar ramas.

#### 7.4 Integración con stack actual de LAI
- [ ] **Planner jerárquico (`hierarchy.rs`, `decomposition.rs`)**: sustituir heurísticas de descomposición por políticas que minimizan $G(\pi)$ con horizonte $T>1$.
- [ ] **Router de reparación (`repair_router.rs`)**: usar término epistémico para seleccionar acciones de diagnóstico que maximicen información sobre causa raíz (vs. escalado ciego).
- [ ] **Subagent executor (`subagent_executor.rs`)**: cada hoja del plan ejecuta bucle VFE/EFE local con presupuesto de tokens y checkpoint/rollback.
- [ ] **Contratos de verificación (`contract.rs`, `acceptance.rs`)**: VFE como cota de sorpresa; aceptación requiere $F < \epsilon$ y evidencia de ganancia de información.

#### 7.5 Benchmarks de validación (Regla 12/18)
- [ ] **Laberinto en T / Dark Room con pista** (implementación NumPy de referencia): éxito ≥ 95 % con EIG, ≤ 55 % sin EIG ($n \ge 200$, IC Wilson 95 %).
- [ ] **Gameworld 10k (VERSES AXIOM)**: replicar eficiencia muestral ~3k pasos / 950K params vs DreamerV3 24k pasos / 420M params (TERCEROS, no medido en LAI).
- [ ] **ARC-AGI-3 `ls20` (Chouhan 2026)**: bucle hipótesis→acción epistémica→refutación→revisión sin recompensas externas.
- [ ] **SWE-bench (piloto propio)**: medir reducción de tokens/contexto al usar acciones epistémicas dirigidas vs. exploración $\epsilon$-greedy.

#### 7.6 Referencias primarias (verificadas, Regla 17)
- Friston et al. (2017) *Active Inference: A Process Theory*. Neural Computation 29(1). DOI: 10.1162/NECO_a_00912
- Da Costa et al. (2020) *Active inference on discrete state-spaces*. J. Math. Psych. 99. DOI: 10.1016/j.jmp.2020.102447
- Parr, Pezzulo, Friston (2022) *Active Inference: The Free Energy Principle in Mind, Brain, and Behavior*. MIT Press.
- Champion et al. (2025) *A concise mathematical description of active inference in discrete time*. J. Math. Psych. / arXiv.
- Friston et al. (2025/2026) *Active inference and artificial reasoning*. arXiv:2512.21129 / Nature Communications.
- Wen (2025) *World Model Proposal and Iterative Falsification with LLMs and Active Inference*. arXiv.
- Chouhan (2026) *Toward Turing's Child Machine: Active Inference with LLMs*. Zenodo.
- Soothsayer Analytics & VERSES (2025–2026) *Third-Party Validation of AXIOM on Gameworld 10k*.
- Heins et al. (2022) *pymdp: A Python library for active inference*. JOSS 7(73). DOI: 10.21105/joss.04098

---

## 🚀 COMANDOS ÚTILES

## 🚀 COMANDOS ÚTILES

```bash
# Levantar todo
docker-compose up -d

# Ver logs
docker-compose logs -f [servicio]

# Ejecutar tests unitarios
cd lai_rust && cargo test --lib --test core --test benchmarks

# Ejecutar benchmarks
cd lai_rust && cargo run -- bench all --iterations 20 --output benchmark-results.json

# Benchmark específico
cd lai_rust && cargo run -- bench run lai.retrieval.hybrid --iterations 50

# Listar benchmarks disponibles
cd lai_rust && cargo run -- bench list

# Detener todo
docker-compose down

# Limpiar todo (incluye volúmenes)
docker-compose down -v
```

---

## 📊 MÉTRICAS DE ÉXITO

| Métrica | Target | Estado |
|---------|--------|--------|
| Core compilation | 0 errors | ✅ |
| Unit tests passing | 17/17 | ✅ |
| Integration tests | 0/10 | ⏳ |
| External deps tests | 0/15 | ⏳ |
| Benchmark latency p50 | < 100ms | ⏳ |
| Benchmark success rate | > 95% | ⏳ |
| Memory usage | < 512MB | ⏳ |
| Docker stack health | 22/22 healthy | ⏳ |

---

## 📋 REGLAS DE ADMISIÓN (Sección 7.3 - Obligatorio)

Una herramienta **SOLO** entra en producción cuando:

- [ ] 1. Supera las pruebas funcionales
- [ ] 2. Cumple los contratos de seguridad (Sección 5)
- [ ] 3. Tiene resultados reproducibles (múltiples ejecuciones)
- [ ] 4. No degrada garantías existentes (fail-closed, verification)
- [ ] 5. Demuestra mejora medible O capacidad nueva necesaria (benchmark vs baseline)
- [ ] 6. Tiene mantenimiento y versiones controladas (semver, changelog)
- [ ] 7. Dispone de mecanismo de desactivación (feature flag, kill switch)
- [ ] 8. No introduce dependencias innecesarias (minimalismo)

**Regla de oro:** Una herramienta que no demuestra valor medible en `lai bench` permanece experimental o se descarta.

---

## 🚫 QUÉ NO HACER (Sección 9 - Prohibido)

| ❌ Decisión Prohibida | ✅ Alternativa Correcta |
|---|---|
| Sustituir ExecutionEngine por LangGraph | LangGraph como alternativa experimental (Phase 9) |
| Instalar Mem0 y Zep/Graphiti simultáneamente | Benchmark propio primero, elegir uno |
| Reemplazar FTS5 por embeddings | Hybrid RAG (FTS5 + embeddings + RRF) |
| Usar LLM como verificador | Verificadores externos: Dafny, TLC, α,β-CROWN, Hypothesis |
| Considerar Hypothesis = Dafny | Hypothesis = testing (evidencia experimental), Dafny = verificación formal |
| Ejecutar todas las herramientas MCP directo | MCP Hangar + digest pinning + integrity checks |
| Ejecutar análisis CPG en cada operación | Bajo demanda, cacheado |
| Adoptar DAGent como dependencia crítica | DAG nativo + DAGent como referencia |
| Incorporar verificadores neuronales sin modelos | Solo cuando existan componentes NN que verificar |
| Medir éxito por respuestas del LLM | Métricas objetivas: latency, tokens, verification rate, error rate |

---

## 🏗️ PRINCIPIOS ARQUITECTÓNICOS (Sección 4)

- **Adapter Pattern:** Cada herramienta externa tiene un `CapabilityAdapter` 
- **Contratos Internos Estables:** `CapabilityAdapter` trait + `ExecutionRequest/Result`
- **Fail-Closed:** Si integridad no verificada → bloquear ejecución
- **Verificación Acotada:** `ResultStatus` distingue `VERIFIED` (formal) vs `PASSED` (testing)
- **Integridad de Herramientas:** fingerprint + executable hash + container hash + deps versions
- **Medición Obligatoria:** Cada adapter registra métricas completas (Sección 5.4)
- **Autoridad del Núcleo:** LLM propone, núcleos deterministas deciden

---

## 🔒 CONTRATOS OBLIGATORIOS (Sección 5)

### 5.1 Contrato de Ejecución (`CapabilityAdapter`)
```rust
trait CapabilityAdapter {
    fn capability_id(&self) -> String;
    fn tool_version(&self) -> String;
    fn definition_hash(&self) -> String;
    async fn health_check(&self) -> HealthCheckResult;
    async fn preflight(&self, request: &ExecutionRequest) -> PreflightResult;
    async fn execute(&self, request: ExecutionRequest) -> ExecutionResult;
    async fn validate(&self, result: &ExecutionResult) -> ValidationResult;
    async fn get_metrics(&self, execution_id: &str) -> Option<ExecutionMetrics>;
}
```

### 5.2 Estados de Resultado (`ResultStatus`)
| Estado | Significado | Es Éxito? |
|---|---|---|
| `VERIFIED` | Verificado formalmente (Dafny, TLC, α,β-CROWN) | ✅ |
| `PASSED` | Test/check pasó (Hypothesis, lint, type-check) | ✅ |
| `FAILED` | Fallo reproducible | ❌ |
| `COUNTEREXAMPLE_FOUND` | Contraejemplo válido (Hypothesis, Marabou) | ❌ |
| `PARTIAL` | Completado parcialmente | ⚠️ |
| `UNKNOWN` | Evidencia insuficiente | ⚠️ |
| `TIMEOUT` | Presupuesto temporal agotado | ⚠️ |
| `RESOURCE_LIMIT` | Límite de recursos alcanzado | ⚠️ |
| `BLOCKED` | Condición obligatoria impidió continuar | ⚠️ |
| `ERROR` | Error interno | ❌ |

**Regla:** `TIMEOUT` ≠ `VERIFIED`, `UNKNOWN` ≠ `PASSED`, `PARTIAL` ≠ `SUCCESS`

### 5.3 Contrato de Integridad (Pre-ejecución)
1. Verificar identidad (nombre, versión, instance_id)
2. Validar fingerprint definición (SHA-256)
3. Validar hash ejecutable/imagen contenedor
4. Verificar versiones dependencias fijadas
5. Validar permisos explícitos
6. Verificar aislamiento (filesystem, red)
7. Comprobar límites ejecución (CPU, memoria, timeout)

### 5.4 Contrato de Medición (Por ejecución)
```text
tool_version, definition_hash, execution_time, cpu_time, memory_peak,
tokens_input, tokens_output, network_io, result_status, verification_status,
error_count, timeout_count, resource_limit_count
```

---

## 🎯 PLAN DE IMPLEMENTACIÓN PRIORIZADO (Sección 6)

| Fase | Incorporaciones | Prioridad | Criterio de Salida |
|---|---|---|---|
| 1 | **MCP Hangar + Integridad** | Crítica | Integridad 100%, discrepancias bloqueadas, auditoría completa |
| 2 | **Langfuse** | Crítica | Línea base: coste, latencia, herramientas, errores, verificaciones |
| 3 | **Hypothesis + Mutation Testing** | Muy Alta | Detectar mutaciones relevantes, reproducir contraejemplos |
| 4 | **Hybrid RAG** | Muy Alta | Mejora estadísticamente significativa vs FTS5 baseline |
| 5 | **Joern + codebadger** | Alta | CPG generation, taint tracking, vulnerability detection |
| 6 | **Memoria (Mem0/Graphiti)** | Alta | Benchmark propio: decisiones, contratos, dependencias |
| 7 | **Planificación DAG** | Alta | DAG nativo + comparación vs DAGent |
| 8 | **Dafny + TLA+** | Media-Alta | Módulos críticos: permisos, estado, planificador, transacciones |
| 9 | **LangGraph** | Media | Solo si reduce tokens/latencia SIN reducir verification rate |
| 10 | **α,β-CROWN / Marabou / ERAN** | Condicional | Cuando existan componentes NN que verificar |

---

## 📊 MÉTRICAS DE BENCHMARK (Sección 7.1)

| Dimensión | Métricas |
|---|---|
| **Calidad** | Exactitud, Recall@K, MRR, nDCG |
| **Verificación** | % propiedades verificadas, verification rate |
| **Seguridad** | Vulnerabilidades, controles incumplidos, integrity failures |
| **Rendimiento** | Latencia p50, p95, p99, throughput |
| **Eficiencia** | Tokens/tarea, CPU/tarea, memory/tarea |
| **Recuperación** | Recall@5, Recall@10, MRR@10, nDCG@10 |
| **Robustez** | Comportamiento entradas adversariales, fuzzing |
| **Fiabilidad** | Reproducibilidad, recovery rate, MTTR |
| **Mantenimiento** | Complejidad ciclomática, dependencias, LOC |
| **Autonomía** | % tareas sin intervención, human-in-the-loop rate |

**Comparación Obligatoria:** Mismo corpus, mismas consultas, mismos criterios, versiones fijadas, configuraciones documentadas, conjuntos de evaluación separados.

**Significancia Estadística:** p-value < 0.05, Cohen's d effect size, intervalos de confianza 95%.

---

## 🛠️ HERRAMIENTAS ADICIONALES A EVALUAR (Sección 8)

| Tecnología | Aplicación | Valor | Fase |
|---|---|---|---|
| **Z3** | SMT solving, constraints | Muy Alto | 6 |
| **CVC5** | SMT, logical reasoning | Muy Alto | 6 |
| **Why3** | Deductive verification | Muy Alto | 6 |
| **Semgrep** | Static analysis, security rules | Alto | 5 |
| **Tree-sitter** | Incremental parsing multi-lang | Alto | 6 |
| **OpenTelemetry** | Standard instrumentation | Muy Alto | 5 |
| **OPA/Rego** | Declarative policies | Muy Alto | 4/5 |
| **SyGuS/CEGIS** | Program synthesis | Muy Alto | 6 |
| **LibAFL** | Coverage-guided fuzzing | Alto | 6 |
| **Mutmut** | Mutation testing Python | Alto | 3 |

**Tres prioritarias:** OPA/Rego (políticas), Tree-sitter (parsing), OpenTelemetry (instrumentación).

---

## 🔗 RECURSOS