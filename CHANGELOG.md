# Changelog

All notable changes to this project will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.0.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased] - 2026-12-14

### Added
- **Regla 38/39 — fix de arnés en fallback difuso de `edit` (2027-01-02)**: `FUZZY_EDIT_THRESHOLD` 0.92→0.97 en `lai_rust/src/tools.rs`; rechaza recortes de literal (`print('2 + 2')` vs `print('2 + 2 = 4')`, JW 0.9556) y conserva near-miss legítimo (`valor  + 1`, JW≈0.986). Test `edit_rejects_truncated_literal_fuzzy_match_regression_suma` demostrado falla-antes/pasa-después (Regla 38). Incluye `--lai` en `scripts/check_regla39_suite.py` y reevaluación post-fix v15 (`regla39-generalizacion-v15-postfix.json`): **NO_CUMPLE** 3/4 pares y 7/8 pasos (PRELIMINAR), sin corrupción del archivo en `suma` edit pero con 4 intentos inválidos repetidos y sin recuperación del modelo.
- **Regla 39 — suite held-out de generalización v15 (2027-01-02)**: 4 pares/8 pasos preregistrados con `adapter-v15-stop` (nombres y mensajes ausentes del corpus v11/v15); resultado **NO_CUMPLE** 3/4 pares (Wilson 95 % [0.3006, 0.9544]) y 7/8 pasos ([0.5291, 0.9776]), PRELIMINAR n<30; fallo `suma` edit (`print('3 + 3')` vs `3 + 3 = 6`). Incluye `DOCS/PREREGISTRO_REGLA39_GENERALIZACION_2027-01-02.md`, `experiments/especializacion/regla39_suite_generalizacion.json`, `scripts/check_regla39_suite.py`, `experiments/especializacion/results/regla39-generalizacion-v15.json` y `make regla39-suite-check`.
- **Regla 39 — dataset v16 de literales exactos + preregistro (2027-01-02)**: generador determinista `experiments/especializacion/data/gen_flywheel_v16_literals.py` con 96 muestras `read_file → edit` de línea completa `print('expr')` (12 nombres × 8 pares aritméticos; salidas `flywheel_v16_literals_train.jsonl` 96 y `flywheel_v16_train.jsonl` 647 = 551 base v15 + 96), auditoría mecánica sin nombres/archivos/mensajes de la suite held-out v15 (matiz: «suma» genérica en prompts legacy, no `suma.py`) y preregistro `DOCS/PREREGISTRO_REGLA39_V16_LITERALES_2027-01-02.md` (predicción 4/4 pares y 8/8 pasos, falsación cualquier fallo; una sola variable de datos).
- **Regla 39 E2E CUMPLE con adaptador local v15 (2027-01-02)**: `adapter-v15-stop` (resume v14, 551 muestras, 1 época, train_loss 0.09449, eval_loss 0.07289) supera la prueba canónica (`hola.py`: `hola` → `hola desde lai`) y la variante (`saludo.py`: `buenos dias` → `buenas tardes`), n=2 PRELIMINAR. Incluye oráculo determinista de salida impresa (`verify_print_output`), cierre temprano del arnés (`print_oracle_satisfied` + `break` tras el lote de tool calls), test `print_oracle_early_close_regression_v14`, script `scripts/check_regla39_hola.py` generalizado y target on-demand `make regla39-check`. Evidencia: `DOCS/CAMBIOS_2027-01-01_REGLA39_HOLA_PY_E2E.md`, `DOCS/MODELOS_LOCALES.md`, `regla39_tmp_20270102T161820Z/regla39_result.json`, `regla39_tmp_20270102T162046Z/regla39_result.json`. No cambia notas del tablero (Regla 21).
- **Regla 39 — capacidad mínima verificable de creación y edición de archivos de código (2027-01-01)**: todo modelo local o entrenado empleado por LAI debe permitir, de manera directa o indirecta (con la ayuda del arnés), la creación y edición exitosa de archivos de código, al menos para los programas más básicos (`hola.py` con `print("hola")`): el archivo existe en disco, ejecuta y produce la salida pedida, y una edición posterior cambia esa salida. Verificación local reproducible de extremo a extremo con registro (Reglas 10/12); sin superar ese suelo no se declara capacidad de generación/edición (Reglas 22/24). Fuentes (Reglas 17/25): EURECOM/ACM DOI 10.1145/3843282.3844442 (Europa), arXiv:2611.21407 y arXiv:2612.30224 (EE. UU.), arXiv:2604.10842 (África, Ghana), arXiv:2611.10224 (Oriente Medio, EAU), DOI 10.1145/3832783.3834531 (Asia, Japón), DOI 10.1007/s11265-026-02000-0 (Latinoamérica, Brasil). Numeración 1–39. Registro: `DOCS/CAMBIOS_2027-01-01_REGLA39_CAPACIDAD_MINIMA_ARCHIVOS.md`; verificación en `scripts/check_metarules.py`.
- **LoRA v13 (flywheel_v10, CPU) — medición pre-registrada (2027-01-01)**: adaptador r=16 sobre `flywheel_v10_train.jsonl` (174 filas, lr 1e-4, 3 épocas, seed 42) evaluado con `eval_lora.py` contra base en las 12 tareas heldout y control n=100. Resultado: 11/12 = 11/12 (gained 1 `transpose` / lost 1 `caesar`, McNemar p=1,0), ocultos 11/12 = 11/12, control 27/100 = 27/100; `train_loss` 0,1645, `eval_loss` ↓ 0,0861→0,0792→0,0730. Criterios A1–A4 del pre-registro **cumplidos**: no-regresión validada (lost 1 vs lost 2–3 de v1–v3), sin mejora neta de capacidad (PRELIMINAR, n=12, Regla 12). Registro: `DOCS/MEDICION_LORA_V13_2027-01-01.md` y `experiments/especializacion/results/{training-lora-v13-flywheel,lora-base-20261231,lora-v13-flywheel}.json`.
- **Regla 38 — mejora acumulativa con verificación permanente (anti-regresión) (2026-12-31)**: toda corrección de un fallo reproducido debe dejar una verificación permanente (test/checker/gate en `make check` o pre-commit) que detecte su reintroducción, con evidencia de que **falla antes de la corrección y pasa después**; sin esa demostración el trabajo se registra como mantenimiento, no como mejora cerrada. El defecto, su causa y su check se anotan en el documento de cambios (Regla 10) y en `TOP10_IMPROVEMENTS.md`/roadmap (revisado por la Regla 32); checks baratos y veraces (Reglas 14/15); no deroga Reglas 0/4/16/22/34. Fuentes (Reglas 17/25): Yoo & Harman 2012 (DOI 10.1002/stvr.430, Europa), Lou et al. 2021 (arXiv:2105.07311, EE. UU./China), Torquato et al. 2026 (arXiv:2611.40445, SBES, Brasil), Wang & Yu 2017 (NSF PAR 10089488, EE. UU.); sin fuente africana localizable (limitación declarada). Numeración 1–38. Registro: `DOCS/CAMBIOS_2026-12-31_REGLA38_MEJORA_ACUMULATIVA.md`; verificación en `scripts/check_metarules.py`.
- **Regla 37 — modelos locales y entrenados de LAI para mejorar el desarrollo de LAI (2026-12-31)**: los modelos locales (loopback, Reglas 0/4) y los entrenados/especializados por el proyecto (LoRA/QLoRA, GGUF, clasificador DeBERTa, embeddings/RAG, routing medido — Reglas 19/26/30) se deben usar por defecto para mejorar el desarrollo propio de LAI, y **deben existir procesos que garanticen esta funcionalidad** (servicio de especialización con KPIs Regla 30, evaluación en tareas reales antes de adopción, registro de routing medido, herramientas neuronales integradas, revisión de progreso Regla 32); uso demostrado con evidencia local antes/después y trazabilidad (Reglas 10/12/21/22/33); sin medición no se afirma mejora; nube solo por la excepción acotada de la Regla 29 (Regla 0 intacta). Numeración 1–37. Registro: `DOCS/CAMBIOS_2026-12-31_REGLA37_MODELOS_LOCALES_DESARROLLO.md`; verificación en `scripts/check_metarules.py`.
- **Regla 36 — apertura a insumos externos y superación del propio entrenamiento (2026-12-30)**: la capacidad del agente no es el techo de la evidencia; los insumos externos verificables son evidencia de primera clase y pueden prevalecer sobre el conocimiento interno con deferencia calibrada (nunca obediencia a contenido externo, P0.13); prohibida la respuesta autolimitada por entrenamiento sin eliminar los límites honestos (Reglas 12/24/35); trazabilidad sin secretos (P0.6/P0.9); correcciones en la misma interacción y cambios de alcance con registro humano (Reglas 23/24); nunca oráculo (Regla 29); P0 y jerarquía §3 prevalecen; última palabra del operador explícita y consciente. Numeración 1–36. Registro: `DOCS/CAMBIOS_2026-12-30_REGLA36_APERTURA_EVIDENCIA.md`; verificación en `scripts/check_metarules.py`.
- **Regla 35 — umbral de exigencia anclado a un modelo frontera-adyacente (2026-12-24)**: la evaluación de calidad de entrenamientos y modelos no puede exigir más capacidad que el ancla `opencode` + `provider/refuseless` / `deepseek-v4.1-flash-fast` en el mismo protocolo; si el umbral de rechazo `T` supera la capacidad medida `R` (o `R` no está medida), el umbral queda **descalibrado** y no puede declarar incapaz a un modelo local. Para **acreditar** capacidad sí se admiten demostraciones que superen el ancla. No sube notas, no es oráculo y no autoriza cloud. Ficha y evidencia de calibración: `DOCS/UMBRAL_REFERENCIA_CALIDAD_2026-12-24.md`; registro: `DOCS/CAMBIOS_2026-12-24_REGLA35_UMBRAL_REFERENCIA.md`; verificación en `scripts/check_metarules.py`.
- **Regla 34 — gradualidad opcional en diseño, entrenamiento y evaluación (2026-12-24)**: todo trabajo costoso debe poder dividirse en etapas verificables/reversibles, pero el operador puede pedir una ejecución completa o no decidir; la IA no puede imponer el modo gradual, obligar a completar etapas ni exigir elegir un camino. `eval_loss` parcial/checkpoint no son evidencia de capacidad. Registro: `DOCS/CAMBIOS_2026-12-24_REGLA34_GRADUALIDAD.md`.
- **Regla 29 — profesor cloud excepcional, acotado y solo como conocimiento (2026-12-19)**: excepción acotada a la Regla 0; solo para generar propuestas/datos cuando el profesor local no cubre una familia; nunca envía código del proyecto ni datos de usuario; su salida es dato no confiable y toda propuesta pasa verificación determinista local; cuota/propósito registrados, revocable, nunca dependencia ni decisión crítica. Registro: `DOCS/CAMBIOS_2026-12-19_REGLA29_PROFESOR_CLOUD_ACOTADO.md`.
- **Regla 26 — Hipótesis de modelo pequeño inteligente (2026-12-18)**: el proyecto no depende de LLMs grandes; vía prioritaria = modelos locales ≤3B (Regla 19) más capaces por herramientas/parsers, memoria/RAG, routing/cascadas con compuerta, reflexión/verificación y especialización LoRA; escalada local mayor explícita y medida, nube prohibida (Regla 0). Investigación primaria por API arXiv (9 referencias) + catálogo Regla 25; registro `DOCS/CAMBIOS_2026-12-18_REGLA26_MODELO_PEQUENO_INTELIGENTE.md`. Metarreglas y numeración 1–26.
- **Fiabilidad de tool-calling en ruta jerárquica (2026-12-18)**: parser CLI/posicional (`replace_lines`, `run_command`) para modelos sin tool calling nativo y harness de corrida real con criterio honesto (`incomplete` y fallback al bucle clásico no cuentan como éxito del árbol); tests de regresión.
- **Control de `think` (Ollama)**: `LAI_OLLAMA_THINK=0` envía `think: false`
  en la petición nativa, evitando que el razonamiento consuma `max_tokens` antes
  de la tool call. Sin la variable no se envía. Ver
  `DOCS/CAMBIOS_2026-12-17_THINK_CONTROL.md`.
- **Memoria episódica 65→75 y fiabilidad de tool-calling**: A/B real `auto`
  v2 n=30 (`qwen2.5-coder:0.5b`, `answer.txt`, temp 0): memoria ON 30/30 vs
  OFF 0/30, McNemar p=1,86e-9, mecanismo 30/30 vs 0/30. Reparación
  determinista de `path` ausente, alias `new_string→new_content`, guía de
  argumentos y corrección de comillas Windows `cmd /S /C` para
  `LAI_TEST_CMD`; tests de regresión. Ver
  `DOCS/MEDICION_MEMORIA_AUTO_V2_2026-12-17.md` y
  `DOCS/CAMBIOS_2026-12-17_TOOLCALL_WINDOWS.md`.
- **Routing con calidad medida (categoría 12, 65→70)**: H4 pre-registrada y
  confirmada (1.5b 29/30 vs 3b 30/30; latencia 0,433×≤0,65×) y compuerta
  `min_measured_success_rate` en `measured_small_substitute`
  (`LAI_ROUTE_MIN_SUCCESS_RATE`, default 0.60) que rechaza perfiles medidos
  con baja tasa o sin tasa conocida. Ver
  `DOCS/CAMBIOS_2026-12-17_ROUTING_CALIDAD_MEDIDA.md`.
- **Regla 25 — Diversidad geográfica y rigor de fuentes**: la investigación
  externa debe incluir fuentes primarias verificables de Asia, Oriente Medio,
  África y Latinoamérica además de Europa/EE. UU.; catálogo verificado en
  `DOCS/FUENTES_GLOBALES_2026-12-17.md`, exigido por
  `scripts/check_metarules.py`. Ver
  `DOCS/CAMBIOS_2026-12-17_FUENTES_GLOBALES_REGLA25.md`.
- **Observabilidad (categoría 19, 80→84)**: exportador OTLP/HTTP JSON de
  spans `gen_ai.*` (`otel.rs`, feature `otel`,
  `OTEL_EXPORTER_OTLP_ENDPOINT`) y streaming SSE real en
  `lai auto --streaming` con `LlmCall` (tokens/usage, deltas y tool calls
  incrementales). Tests `otlp_export`, `streaming_telemetry` y
  `streaming_auto_test`. Ver `DOCS/CAMBIOS_2026-12-17_OTLP_STREAMING.md`.
- **Reglas 23 y 24 de gobernanza**: contención emocional y autonomía
  responsable; fidelidad al alcance, humildad estructural y verificación en la
  realidad de la IA. Añadidas a `DOCUMENTACION_REGLAS.md` (numeración 1–24),
  resumidas en `README.md`/`AGENTS.md`, reflejadas en `CHECKLIST_ENTREGA.md` y
  exigidas por `scripts/check_metarules.py`. Ver
  `DOCS/CAMBIOS_2026-12-17_REGLAS_23_24.md`.
- **Ronda de mejoras de calificaciones bajas (Regla 21)**: metodología de
  investigación y pre-registros; lint determinista de requisitos n=32
  (cat. 2: 75→80); batería multiarchivo n=30 con rollback SHA-256 (cat. 6:
  78→80); localizador n=30 (cat. 1: 78→80); batería bucle autónomo n=20 y fix
  `max_writes_per_file` 3→10 (cat. 4: 78→79); fix SQL de memoria y benchmark
  n=32 (cat. 11: 60→65); e2e jerárquico n=10 (cat. 16: 70→75); WP7b plano vs
  jerárquico n=30 (cat. 3: 70→75); política EIG top-5 por utilidad confirmada
  en holdout n=80 (cat. 15: 78→80). Ver
  `DOCS/CAMBIOS_2026-12-17_MEJORAS_CALIFICACIONES.md`.
- **Integración main→windows y shell Windows correcto**: merge de `origin/main`
  (incluye `origin/master`) en `windows`; nuevo `tools::shell_command` con
  `CommandExt::raw_arg` para `cmd /C`, aplicado a `run_command`/`bash`,
  `LAI_TEST_CMD`, `contract` y `verify_clean`. Antes `python -c "..."` fallaba
  en Windows por escape de comillas (`\"`). Ver
  `DOCS/CAMBIOS_2026-12-17_INTEGRACION_WINDOWS.md`.
- **Evaluador offline del localizador BM25 (REQ-055)**: `scripts/evaluate_localizer.py`
  mide hit@1/3/5, MRR e IC95 Wilson sobre repos SWE-bench locales; 8 tests.
  Piloto n=5 PRELIMINAR con prior de ruta para tests (0.5, sin excluir):
  hit@1 0,200→0,400, hit@5 0,600→0,800, MRR 0,367→0,507. Cap `max_files`
  determinista por orden de nombre. Ver
  `DOCS/MEDICION_LOCALIZADOR_OFFLINE_2026-12-17.md`.
- **Memoria: límite real y registro de uso en `search`**: el resultado se
  trunca a `limit` (antes podía devolver hasta 20×) y cada entrada devuelta
  actualiza `access_count`/`last_accessed`, activando la relevancia por uso.
  Tests 4/4. Ver `DOCS/CAMBIOS_2026-12-17_MEMORY_SEARCH.md`.
- **Manifiesto reproducible de entrenamiento**: antes de entrenar se escribe
  `training_manifest.json` junto al adaptador con SHA-256 del dataset y de la
  configuración, seed, epochs, qlora y rank. Permite auditar qué datos y receta
  produjeron un adaptador. Tests 14/14. Ver
  `DOCS/CAMBIOS_2026-12-17_TRAINING_MANIFEST.md`.
- **Validación del árbol jerárquico al cargar**: `Hierarchy::load` comprueba
  ids únicos, `node_count` y `max_depth_reached`; un `PLAN_TREE.json` corrupto
  se rechaza con mensaje concreto. Tests 14/14. Ver
  `DOCS/CAMBIOS_2026-12-17_HIERARCHY_VALIDATE.md`.
- **Nivel 10 formal en el motor de verificación**: `VerificationLevel::Formal`
  descubre `.dfy`/`.smt2`/`.smt`/`.tla` y ejecuta Dafny/Z3/TLC; sin artefactos
  pasa, con ellos falla cerrado. Opt-in en el scope. Ver
  `DOCS/CAMBIOS_2026-12-17_NIVEL_FORMAL.md`.
- **Deduplicado real en el pipeline de datos**: `deduplicate_exact` y
  `deduplicate_fuzzy` (SimHash de 64 bits, umbral por `fuzzy_threshold`) ya se
  aplican; antes eran flags muertos. Tests: exacto + aproximado y flags
  desactivados. Ver `DOCS/CAMBIOS_2026-12-17_DATASET_DEDUP.md`.
- **Tool RAG sin coste por consulta**: el clasificador DeBERTa ya no relanza
  `python3`+torch en cada llamada; con timeout de 15 s y degradación a palabras
  clave tras >3 s o fallo. Medido: 1595 s → 12,7 s (automático) / 0,00 s
  (`LAI_TOOL_CLASSIFIER=0`). Recall@5 de la heurística: 52,4 % (n=105). Ver
  `DOCS/CAMBIOS_2026-12-16_TOOLRAG.md`.
- **Ejecución end-to-end de herramientas (n=32)**: `read_file`, `list_dir`,
  `grep` y `find_files` ejecutan la llamada del modelo sobre un fixture y
  verifican el resultado. La medición destapó que ignoraban
  `ToolContext::working_dir`; corregido, la ejecución pasa de 6/32 a **29/32
  (90,6 % [75,8–96,8])**. Ver `DOCS/CAMBIOS_2026-12-16_TOOLCALL_E2E.md`.
- **Medición de tool calling n=105**: `qwen2.5-coder:7b` selecciona la
  herramienta correcta en 100/105 (95,2 % [89,3–97,9]) usando el fallback de
  texto de lai, con argumentos válidos en 104/105 (99,0 % [94,8–99,8]); las
  `tool_calls` nativas son 0/105 porque Ollama devuelve el JSON en `content`.
  Harness: `cargo test --test tool_call_accuracy -- --ignored` /
  `make measure-toolcall`. Ver `DOCS/CAMBIOS_2026-12-16_TOOLCALL_MEDICION.md`.
- **Cascada formal en `auto`**: si la sesión toca un artefacto `.dfy`, `.smt2`
  o `.tla`, el verificador externo correspondiente (Dafny, Z3, TLC) debe
  aceptarlo antes de declarar éxito; si el binario no está disponible se
  bloquea (fail-closed). E2E 2/2 con Z3 real (`(assert false)` acepta,
  `(assert true)` rechaza). Ver `DOCS/CAMBIOS_2026-12-16_CASCADA_FORMAL.md`.
- **Estancamiento con identidad de fallo correcta y traza correlacionada**:
  `tool_batch_hash` ignora el `id` de la tool call; `FailureFingerprint::key`
  identifica el fallo (no el parche ni los archivos) para que `StopBranch`
  acumule intentos; la re-verificación al cierre ya no cuenta como intento
  nuevo; `LlmClient` propaga `task_id` a `LlmCall` con duración real y
  atributos `gen_ai.*`. Batería e2e n=30 con modelo guionizado (10/10 converge
  sin falso positivo, 10/10 parche idéntico detenido, 0/10 paradas prematuras).
  Ver `DOCS/CAMBIOS_2026-12-16_ESTANCAMIENTO_OBSERVABILIDAD.md` y
  `DOCS/PREREGISTRO_ESTANCAMIENTO_2026-12-16.md`.
- **Estancamiento con progreso verificado**: `StagnationDetector` compara el
  número de tests fallidos entre intentos; si baja, limpia el historial de
  estancamiento en vez de detener la rama por un mensaje de error parecido. Basado en ProD
  (arXiv:2610.19439). Ver `DOCS/CAMBIOS_2026-12-16_STAGNATION_PROGRESS.md`.
- **`doctor --strict`**: prueba el modelo configurado con una petición real de
  tool calling y falla con exit 1 si no lo soporta. `doctor` ya no prueba un
  modelo hardcodeado. `plan execute --plan-only` queda como alias visible de
  `--dry-run`. Ver `DOCS/CAMBIOS_2026-12-16_DOCTOR_STRICT.md`.
- **Plan de mejoras para agentes locales**:
  `DOCS/PLAN_MEJORAS_2026-12-16_AGENTES_LOCALES.md` prioriza PA-Tool, QLoRA,
  memoria, OTel y drafting por recuperación con criterios de aceptación.
- **Benchmark avanzado de modelos**: `scripts/benchmark_models.py` ejecuta una
  tarea `TokenBucket` con tests independientes de `pytest` y compara modelos
  locales (incluidos los entrenados servidos en puertos propios). Salida de
  tabla y JSON; no descarga modelos ni arranca servidores.
- **Regla 21 — tablero de programación autónoma** (REQ-054): 20 categorías con
  nota entera 0–100, evidencia local, causa de cada nota y siguiente mejora;
  las notas <80 se justifican y las <60 declaran bloqueo. Nuevo verificador
  `scripts/check_autonomy_scores.py`, integrado en `make check` y pre-commit.
  Investigación externa en
  `DOCS/INVESTIGACION_EVALUACION_AGENTES_2026-12-15.md`; tablero en
  `DOCS/PUNTAJES_PROGRAMACION_AUTONOMA.md`.
- **Memoria episódica en `auto`** (REQ-040, Tema 15): recuerdos previos
  relevantes se inyectan como bloque delimitado no confiable (opt-out
  `LAI_MEMORY_INJECT=0`) y cada sesión guarda su veredicto REAL. Medido:
  inyección activa (+1,5 % prompt); aceptación sin cambio a n=1 par.
- **Despliegue medido del especialista v2**: batería n=20 empate
  15/20 con su base (McNemar p=1,0); perfil `measured:true` y routing
  opt-in `LAI_ROUTE_SMALL=1` verificado en vivo. Registro descubierto
  también junto al ejecutable (antes solo desde el cwd del repo).
- **Especialista agéntico v2** entrenado rápido en GPU (427 s, 688
  ejemplos con 24 trayectorias verificadas por ejecución): agéntico
  5/6 vs base 4/6 y v1 2/6; REQ-048 Deployable (+4,54 pp); dominio
  74,7 %/F1 0,871. Registrado; sin despliegue por defecto (n=6).
- **Agéntico del adaptador PEFT**: H1 falsada (base 4/6 vs adaptado 2/6
  en `auto` completo, n=6 PRELIMINAR). Sin despliegue; deuda anotada:
  el gate acepta artefactos incorrectos sin tests que lo verifiquen.
- **Dominio del adaptador PEFT tool-call**: A/B equitativo (n=83)
  adaptado EM 91,6 %/F1 0,988 vs base 28,9 %/0,289 (McNemar p=4,4e-16),
  latencia 0,69 s vs 3,49 s. Registrado vía `register_trained` con el
  veredicto REQ-048; sin despliegue en `auto`.
- **Auditoría REQ-048 del adaptador PEFT tool-call**: veredicto
  **Deployable** (n=5224, Δ +5,34 pp, McNemar p=2,6e-19, control nulo
  +1,50 pp). Evidencia en `experiments/forgetting/runs/`. Sin despliegue
  en `auto` hasta medir dominio en régimen válido.
- **Routing al pequeño medido en `auto`** (REQ-007, opt-in
  `LAI_ROUTE_SMALL=1`): solo perfiles locales `measured:true` sustituyen
  al modelo del CLI, con la decisión impresa. La batería pre-registrada
  (n=6, PRELIMINAR) falsó el despliegue por defecto al 1.7b (0/6
  aceptaciones vs 6/6 del 8b); el default global no cambia.
- **`lai_models.json` real**: perfiles Ollama verificados (1.5b/1.7b/8b),
  todos `measured:false` con evidencia; el perfil 0.5b anterior apuntaba
  a un endpoint inexistente.
- **P0-1 aprender-train** (`lora-aprender`, ADR-0014): dependencia
  opcional compilable + mapeo validado `to_aprender_mapping`/
  `to_aprender_config` con tests contra el tipo real del crate
  (`entrenar::lora::LoRAConfig`). El entrenamiento por defecto sigue en
  Python/PEFT; rusqlite unificado en 0.41 (conflicto `links="sqlite3"`).
- **P0-3 Inferencia activa** (Regla 20): EIG exacto puro
  `information_gain`, `efe_plan` sin mutación, gate T-maze determinista
  (semilla fija, brazo EIG=0 = mismo motor sin preferencia de cue) en
  `make check`; ranking diagnóstico por EIG en `repair_router`
  (REQ-058) y traza `free_energy_trace.jsonl` en `telemetry` (REQ-059).

### Fixed
- **`doctor --strict` daba por bueno un modelo que ignoraba las herramientas**:
  solo comprobaba que el endpoint aceptara `tools` y pedía «no uses
  herramientas». Ahora exige una llamada real a `ping` y distingue nativa,
  fallback de texto y ninguna (falla con esta última).
- **Doctor con modelo hardcodeado**: `lai doctor` probaba `qwen2.5:1.5b` en
  lugar del modelo configurado. Ahora usa `--model`/`config.yaml` y
  `--strict` falla si no hay tool calling.
- **`lai code` con fallo silencioso**: si se agotan las iteraciones sin código
  aceptable, ahora termina con exit code 1; `--yolo` ya no escribe candidatos
  con sintaxis inválida. Regresión en `lai_rust/tests/code_failure_exit.rs`.
- **Lint de producción**: `ruff check .` pasa de 320 a 0 errores;
  `lora_train.py` corregido sin cambiar la semilla ni el comportamiento de
  entrenamiento, y `experiments/`, `test-project/` y demos excluidos con
  justificación. `make check` queda verde (EXIT 0). Ver
  `DOCS/CAMBIOS_2026-12-15_LINT_PRODUCCION.md`.
- **Cierre insuficiente en `auto`**: dejar de emitir tools sin evidencia
  verificable ya no declara éxito; empuja a actuar hasta agotar nudges.
  Re-corrida SWE: 0/5 nuevos evaluables (H1 falsada en conversión;
  variabilidad alta del 1.7B).
- **Gate de firma en `auto`**: si la tarea nombra una función requerida,
  su definición debe existir en el artefacto; cierra el falso positivo
  t12 (`print('hola')` aceptado donde se pedía `def saluda()`).
- **Gate final de `auto` sin framework**: expectativa de contenido exacto
  derivable de la tarea y contrato ejecutable bloquean la aceptación si
  fallan; sin oráculo, el mensaje ya no afirma «verificado». Falso
  positivo medido: «hello world» aceptado donde se pedía «hola mundo».
- **Parser de tool calls en modo texto**: acepta JSON multilínea indentado
  (`{"tool": ...}` en varias líneas), antes descartado en silencio.
- **Gate de edición de `auto`**: crear archivos no-fuente por shell
  (p. ej. `hello.txt`) cuenta como edición; antes el gate solo miraba
  fuentes y auto-rechazaba corridas correctas.
- **Suite determinista**: tests que mutan `cwd` aislados en
  `lai_rust/tests/process_global_state.rs` (proceso separado, `CWD_LOCK` +
  restauración por `Drop`); resto de tests con rutas absolutas.
- **`contract_workdir()`**: normaliza `Path::parent() == Some("")` a `"."`
  (antes ENOENT con módulos relativos).
- **FIM restaurado**: `LoRATrainer::train()` vuelve a usar
  `materialize_training_text()`; `lora_train.py` carga `.txt` pre-formateado.

### Changed
- **Re-verificación sin cambios en `auto`**: si no hubo ediciones ni tool calls
  desde la última suite, no se relanza (antes consumía 2 verificaciones por
  intento). Con el límite por defecto (4) caben cuatro intentos y `StopBranch`
  se dispara en el cuarto; medido con la batería n=30 (10/10, sin paradas
  previas). Detalle en `DOCS/CAMBIOS_2026-12-16_ESTANCAMIENTO_OBSERVABILIDAD.md`
  (anexo).
- Higiene: `swebench/target/` y `/lai_test_binary` ya no se versionan.

## [Unreleased] - 2026-12-11

### Added
- **Best@N / Test-Time Scaling pipeline** (`best_of_n.rs`): genera N candidatos, verifica cada uno (sintaxis, build, tests, P2P), selecciona el mejor. Configurable con `LAI_BEST_OF_N`, `LAI_BEST_OF_N_TIMEOUT`, `LAI_KV_CACHE_TYPE`.
- **`num_ctx=8192` obligatorio** en requests Ollama: evita truncamiento silencioso (Aider: 51.9% → 71.4% al subir de 2k a 8k).
- **KV cache quantization q8_0 por defecto**: `LAI_KV_CACHE_TYPE=q8_0` ahorra ~50% memoria KV vs fp16.

### Fixed
- **write_file whole-file**: la verificación posterior con regex revertía
  cualquier corrección del cuerpo de una función, es decir, el cambio que la
  tarea pide. Ahora la verificación es tree-sitter y ocurre **antes** de
  escribir: rechaza errores de sintaxis, funciones/clases eliminadas y recortes
  ≥75 % (sin `allow_shrink`), pero permite cambiar cuerpos. Si falla, el archivo
  original queda intacto.
- **Read-before-edit**: el tracker usaba la ruta sin canonicalizar, no se
  actualizaba tras una escritura propia y ocultaba errores de registro. Ahora
  usa ruta canónica, se actualiza tras cada escritura propia y falla en voz
  alta. Sigue opt-in con `LAI_ENFORCE_READ_BEFORE_EDIT=1`.
- **`cargo clippy --all-targets -- -D warnings`**: faltaba
  `anyhow::Context` en `sandbox_crossplatform.rs`, sobraba una variable en
  `tools.rs` y `init_wizard.rs` tenía un `collapsible_if`.
- **`read_file`**: un footer duplicado indicaba dos veces cómo continuar la
  lectura; ahora hay uno solo con el rango exacto.

### Added
- **Best@N / Test-Time Scaling pipeline** (`best_of_n.rs`): genera N candidatos, verifica cada uno (sintaxis, build, tests, P2P), selecciona el mejor. Configurable con `LAI_BEST_OF_N`, `LAI_BEST_OF_N_TIMEOUT`, `LAI_KV_CACHE_TYPE`.
- **`num_ctx=8192` obligatorio** en requests Ollama: evita truncamiento silencioso (Aider: 51.9% → 71.4% al subir de 2k a 8k).
- **KV cache quantization q8_0 por defecto**: `LAI_KV_CACHE_TYPE=q8_0` ahorra ~50% memoria KV vs fp16.
- **Regla 17 reforzada**: investigación externa obligatoria antes de cambiar
  código/configuración/lógica. IA/LLM solo apoyo, nunca evidencia única.
  Documento `DOCS/CAMBIOS_2026-12-11_REGLA17.md`.
- **Regla 19**: modelos locales ultra-ligeros especializados (≤ 3B) y bases
  de conocimiento verificables con trazabilidad. Documento
  `DOCS/CAMBIOS_2026-12-11_REGLA19.md`.
- **Best@N pipeline**: Test-time scaling con verificación sintaxis/build/tests/P2P. Documento `DOCS/CAMBIOS_2026-12-11_BEST_OF_N.md`.

### Changed
- `read_file` numera las líneas por defecto (`numbered: true`); se puede
  desactivar con `numbered: false`.
- El schema de `write_file` documenta y acepta `allow_shrink` y
  `allow_manifest_overwrite`, que el código ya leía.
- Los system prompts (perfiles Full y Lazy) describen la verificación real:
  errores de sintaxis y símbolos eliminados se rechazan antes de escribir; los
  cambios de cuerpo están permitidos.
- `num_ctx=8192` obligatorio en requests Ollama (configurable con `LAI_CONTEXT_WINDOW`).
- KV cache quantization q8_0 por defecto (`LAI_KV_CACHE_TYPE=q8_0`).

### Tests
- Regresiones nuevas: reescritura del cuerpo de una función (Rust y Python con
  líneas en blanco), cambios dentro de bloques anidados, eliminación de una
  función, sintaxis inválida, shrink de 1911 líneas, tracker obsoleto/no
  leído/actualizado tras escritura y `read_file` numerado por defecto.
- `cargo test`: 704 passed, 0 failed (14 ignorados que requieren servicios
  reales o son doc-tests).

### Tests (nuevos)
- `best_of_n.rs`: pipeline Best@N con verificación sintaxis/build/tests/P2P
- `active_inference.rs`: test T-maze epistémico (REQ-055): con EIG 100%, sin EIG 50%
- Tests unitarios para `best_of_n` y `active_inference`

## [Unreleased] - 2026-12-10

### Added
- **Fallback text-tools para modelos sin tool calling nativo** (`--no-native-tools` /
  `LAI_NATIVE_TOOLS=0`): inyecta catálogo de herramientas en el system prompt y usa
  parsers de texto (`<tool_call>`, JSON, XML) en lugar de `tools=` nativo. Opt-in
  porque el fallback es menos fiable. Ver `DOCS/PREREGISTRO_LORA_2026-12-10.md` y
  `AGENTS.md`.
- **Entrenamiento LoRA local en CPU** (`experiments/especializacion/train_lora.py`):
  PyTorch/PEFT/transformers sin cloud; guarda adaptador + métricas con hashes,
  parámetros entrenables, runtime y peak RSS. Dependencias en
  `experiments/especializacion/requirements-train.txt`.
- **Evaluación LoRA determinista** (`experiments/especializacion/eval_lora.py`):
  Wilson 95%, McNemar exacto, control de olvido (100 items), comparación vs base
  (`--compare-to`). Salida JSON estructurada.

### Measured
- **LoRA r=16, α=32, dropout=0.05, 3 épocas, batch efectivo 8, ctx 512 en
  Qwen2.5-Coder-0.5B-Instruct (20 ejemplos): ENTRENADO Y EVALUADO**. 
  - Entrenamiento: 523 s (8 min 43 s), 9 pasos, pérdida final 0.2014, peak RSS
    2.9 GB, 8.8 M parámetros entrenables (1.75 %).
  - Evaluación heldout (12 tareas): **Base 11/12 vs LoRA 9/12** (visible);
    **Base 11/12 vs LoRA 10/12** (ocultos). McNemar visible p=0.5, ocultos p=1.0.
  - Control de olvido 100 items: Base 27% → LoRA 28% (delta +1 pp, McNemar p=1.0).
  - **HIPÓTESIS H1 FALSIFICADA (Regla 18)**: el adaptador **no mejora**; hay
    regresión en 2 tareas visibles (caesar, is_anagram) y 1 oculta (title_case).
    Etiqueta PRELIMINAR (n=12). Sin evidencia de ventaja. Ver
    `DOCS/CAMBIOS_2026-12-10_LOWEND.md` y `experiments/especializacion/results/`.

### Fixed
- **Windows build**: `libseccomp`/`landlock`/`nix` movidos a
  `[target.'cfg(target_os = "linux")'.dependencies]` en `Cargo.toml`; `winapi`
  con feature `userenv` para sandbox cross-platform.
- **Sandbox Windows**: `CreateAppContainerProfile` resuelto desde
  `winapi::um::userenv`; stubs no-Linux compilables.
- **change_engine rollback**: ya no borra `.lai`, `.git` ni checkpoints (evita
  error 32 en Windows por SQLite abierto).
- **Contratos Python portables**: sin `SIGALRM` (usa `sys.settrace` + deadline);
  shell `cmd /C` en Windows, `sh -c` en Unix; resuelve `.venv/Scripts/python.exe`
  y `venv/Scripts/python.exe`.
- **Verificador limpio portable**: `verification_shell()` usa `cmd /C` en Windows;
  tests con helpers `shell_true()`/`shell_exit()`/`shell_read_file()`/`shell_sleep()`.
- **Tests Unix-only gateados**: RAPL, sandbox bwrap; tests de `current_dir`
  adaptados a Windows.

### Changed
- `cargo fmt` aplicado (corregía formato preexistente en `init_wizard.rs` y
  `llm.rs`).
- `lai_rust/src/llm.rs`: `supports_native_tools` inicializado desde
  `LAI_NATIVE_TOOLS` (0/false/no/off → false; default true).
- `AutoOptions` gana `no_native_tools: bool`; `main.rs` flag global
  `--no-native-tools`.
- **write_file bloqueó temporalmente cualquier archivo existente** (commit
  7c359db): el modelo debía usar `edit`, `replace_lines` o `apply_patch`. La
  entrada 2026-12-11 documenta el comportamiento final: whole-file permitido con
  verificación estructural previa.

## [Unreleased] - 2026-12-09

### Added
- Flags globales `--verbose`/`-v` y `--debug` (también `LAI_VERBOSE=1`,
  `LAI_DEBUG=1`), válidos antes o después del subcomando. `lai init --debug`
  ya no falla con "unexpected argument".
- Recorte de `thinking` **opt-in** para modelos razonadores:
  `LAI_REASONING_EFFORT=none|low|medium|high` o `LAI_AUTO_THINK=0`. Se envía
  `reasoning_effort` en `/v1/chat/completions` solo cuando se configura (el
  comportamiento por defecto no cambia). Medido con `qwen3:8b`: 4.07/3.47 s →
  0.89/0.73 s en la misma pregunta, misma respuesta. Ver
  `DOCS/MEDICION_THINKING_2026-12-09.md`. Límite: la calidad en tareas
  complejas con el recorte **no** está medida (Regla 18).

### Measured
- Recorte de thinking: calidad medida a n=30 (Regla 12): ON 29/30 y OFF 29/30
  (IC95 % Wilson [83.3 %, 99.4 %] ambos); **sin degradación observada**. En
  `auto` OFF fue **más lento** (mediana 83.6 s vs 69.5 s), así que el recorte
  **sigue opt-in** y el default no cambia. La ganancia de 4–5× era solo de
  `chat` trivial y **no generaliza** al agente. Ver
  `DOCS/MEDICION_THINKING_CALIDAD_3_2026-12-09.md` y `experiments/thinking/`.

### Fixed
- `lai init` abortaba con "Error descargando modelo: exit status: 1" porque el
  catálogo recomendaba tags inexistentes en Ollama (`qwen2.5-coder:7b-q4`,
  `qwen3:1.5b-q4`, `gemma-2-27b-q4`, ...). Ahora usa tags reales verificados
  contra `registry.ollama.ai` (`qwen2.5-coder:7b`, `qwen3:1.7b`, `gemma2:27b`,
  `qwen2.5-coder:7b-instruct-q8_0`, `deepseek-coder-v2:16b`, ...).
- La descarga en modo interactivo descartaba el `stderr` de `ollama` (pipe
  nunca drenado) y ocultaba la causa real del fallo; ahora captura la salida y
  muestra el error de Ollama.
- `lai init` reportaba la RAM multiplicada por 1024 («15398.9 GB» en un equipo
  de 16 GB): `sysinfo` devuelve bytes y el código dividía solo por 1024. Ahora
  convierte a MB con `bytes_to_mb` (÷ 1024²).
- `lai init` escribía `~/.config/lai/config.yaml` pero nadie lo leía. El CLI
  ahora resuelve `model`/`base_url` desde ese config cuando no se pasan
  `--model`/`--base-url` explícitos (`ValueSource::CommandLine`). El config de
  `init` apunta a Ollama directo (`127.0.0.1:11434`) para funcionar sin gateway.
- `lai init` calculaba la frecuencia de CPU en GHz dividiendo MHz por 1e6
  (~0.002 GHz), forzando siempre el tier más bajo y recomendando modelos
  diminutos. Ahora usa `mhz_to_ghz` (MHz ÷ 1000): en este equipo pasa de
  recomendar `qwen2.5-coder:1.5b` a `qwen2.5-coder:7b`.
- El parser de tool calls descartaba llamadas con `"arguments"` como string
  crudo (`{"name":"bash","arguments":"touch x.py"}`), típico de modelos pequeños
  con `--profile bash`. Ahora normaliza el string a `{"command": ...}` (o
  `{"code": ...}` para `run_python`).
- `auto` se auto-rechazaba aunque el agente hubiera hecho el trabajo:
  (a) las ediciones por `bash` (`sed`/redirecciones) no contaban como edición;
  (b) "sin framework de tests" se trataba como "tests no pasaron". Ahora los
  cambios de fuentes vía shell cuentan como edición y la puerta distingue
  "tests no aplicables" de "tests fallidos".
- `auto` (perfil por defecto `Full`) se atascaba en `todo` en tareas de un solo
  paso. El prompt ahora prohíbe `todo` para crear/editar un archivo y, si el
  modelo llama `todo` sin haber editado nada, el siguiente turno recibe un
  empujón explícito hacia `write_file`/`edit`. Verificado: `lai auto "Crea
  hola.py que imprima: hola desde lai"` (sin flags) -> exit 0 y `hola.py`
  correcto.
- `auto` podía declarar éxito con un archivo sintácticamente roto (un
  `write_file` final pegaba el mensaje de estado de la tool como contenido).
  Ahora (a) se rechaza escribir un mensaje de estado como contenido y (b) la
  puerta de aceptación valida la sintaxis del estado FINAL de los archivos
  tocados (`AutoEvidence.syntax_ok`).
- `lai chat` interactivo imprimía la tool call cruda (p. ej.
  `{"name": "todo", ...}`) y terminaba sin ejecutarla cuando el modelo la emitía
  como JSON desnudo en texto. Ahora usa la misma detección (nativa + fallbacks)
  que el modo no interactivo y ejecuta la herramienta.
- Versión inconsistente: `--version`/banner mostraban `0.1.0` mientras `--help`
  anunciaba `v5.0`. `v5.0` pasa a ser etiqueta de arquitectura y la versión
  mostrada sale siempre de `Cargo.toml`.

### Changed
- `init_wizard::download_model*` captura la salida completa y elimina la barra
  de progreso simulada (era ficticia) a cambio de reportar el error real.

## [Unreleased] - 2026-12-08

### Added
- **Regla 18 — Equidad de hipótesis.** Antes de concluir que una técnica "no
  aporta" hay que demostrar que se le dio oportunidad justa: régimen donde el
  mecanismo aplica, recursos equitativos, mecanismo verificado (sin fallback
  silencioso), pre-registro de la predicción y falsación honesta. Nace de un
  caso real: el A/B de planificación jerárquica se estaba midiendo con tareas de
  un solo archivo, con el presupuesto de iteraciones compartido y sin registrar
  cuándo caía al bucle clásico. Referencias verificadas vía Crossref: Nosek et
  al. 2018 (DOI 10.1073/pnas.1708274114) y Simmons et al. 2011
  (DOI 10.1177/0956797611417632). Ver `DOCUMENTACION_REGLAS.md`.

## [Unreleased] - 2026-12-07

### Added
- **Planificación jerárquica funcional** (`auto --structured-planning`): genera
  SPEC + plan de pasos, los ejecuta y verifica; reparada de extremo a extremo.
  Configurable por `LAI_STRUCTURED_PLANNING=1` para ablaciones reproducibles.
- **Admisión de hardware** (`admission.rs`): mide RAM, cores, AVX, disco y VRAM;
  clasifica en Tier 0/1/2 y decide `Accept/Warn/Reject/Unknown`.
  `lai doctor --json --need-mb N` con código de salida 2 en `Reject`.
- **Perfil de herramientas `atomic`** (5 herramientas, sin shell).
- **`lai models`**: recomendación de modelo/cuantización/contexto por tier.
- **Experimento de especialización** (`experiments/especializacion/`): 12 tareas
  con contrato y casos ocultos, evaluador con IC de Wilson, diseño documentado.

### Changed
- `auto` publica la tasa de reutilización de caché medida (Regla 14).
- El presupuesto de CPU se alimenta con `getrusage(SELF+CHILDREN)` y bloquea.
- `lai doctor` mide además Landlock (ABI real), git/cargo/go/bwrap e inferencia.
- Tiers derivados del tamaño de pesos medido y de la VRAM medida (techo 8B).

### Fixed
- `auto --dry-run` no escribe nada.
- Propiedades de contrato `termination`, `complexity` y `side_effects` tienen
  verificador real (antes se evaluaban como determinismo).
- `plan execute --dry-run/--max-tokens/--max-seconds/--planner` dejan de ser no-ops.
- `decomposition.rs` y `planner.rs` toleran fences markdown y no truncan el JSON.
- Ablaciones y comparación: verificaciones que fallaban en falso; `opencode`
  editaba el repo real por `$PWD`; reanudación incremental.
- `swebench/estimate.py --run-id` resuelve por `source_report`.
- Fixture `t4_fixbug` ya no está pre-resuelta.
- `rapl`: el test de energía medía 25 µs de trabajo plegado a constante.

### Docs
- **Regla 16** (validar que todo cambio sea una mejora real) y **Regla 17**
  (evidencia trazable: papers, documentación oficial o medición local) en
  `DOCUMENTACION_REGLAS.md` y `AGENTS.md`.
- Roadmap con la hipótesis central y su estado medido en
  `DOCS/PLAN_MAESTRO_ESTADO.md`.

## [Unreleased] - 2026-12-06

### Added
- **Session budget with reservations** (`session_budget.rs`) — `check_call` now
  projects `tokens_reserved`/`cost_cents_reserved`, so two consecutive calls
  cannot each pass under the limit; `settle()` reconciles a reservation with the
  real usage and `release()` frees a failed call.
- **Durable session budget** (`budget_store.rs`) — SQLite store with
  `BEGIN IMMEDIATE` atomic reservations, `budget_events` audit table, stale
  reservation reconciliation and no refund on rollback. Enabled in `auto` with
  `LAI_DURABLE_BUDGET=1`; tested with 4 competing **processes**.
- **Write scopes L1/L2** (`write_scope.rs`) — rejects `..`, absolute paths
  outside the workspace, symlink escapes, protected tests/lockfiles/`swebench`,
  and validates the full diff plus `max_diff_lines`.
- **Landlock L3** (`landlock_guard.rs`) — write-only Landlock ruleset applied in
  the child via `pre_exec`; the kernel denies writes outside the workspace and
  symlink escapes, and the agent process stays unrestricted. `LAI_LANDLOCK=1`,
  `LAI_REQUIRE_LANDLOCK=1`, `LAI_LANDLOCK_EXTRA_WRITE`.
- **Clean verifier** (`verify_clean.rs`, `lai verify-clean`) — applies a patch
  identified by SHA-256 to a detached worktree of the base commit and emits a
  structured artifact with `Success`/`Failed`/`Inconclusive`. A timeout is
  `Inconclusive`, never `Failed`; the original repo is checked untouched.
- **Test manifest** (`test_manifest.rs`) — SHA-256 manifest of tests/oracles;
  modifying a protected test is a violation and fails verification.
- **Ed25519 signing** (`verify_signing.rs`) — optional signature of the artifact
  (`LAI_VERIFIER_SIGNING_KEY`); proves integrity/provenance, not correctness.
- **Acceptance gate** (`acceptance.rs`) — enforces patch hash, base commit,
  policy version, profile, test manifest and (optionally) a valid signature.
- **Stagnation detection** (`stagnation.rs`) — normalized failure fingerprint;
  same failure with the same patch stops the branch, a new hypothesis allows a
  justified retry. Wired into `auto` when tests fail.
- **Token-based context budget** (`token_budget.rs`) — replaces fixed character
  limits with `C − system − tools − response − margin`, derived from the real
  window in `auto`.
- **Best-of-N metrics** (`swebench/bestof_metrics.py`) — `pass@k`, `best@k`,
  `pass^k` and the selection gap, so generation can be told apart from selection.
- **`lai verify-clean` subcommand** (34th subcommand).

### Fixed
- **`lai.py` corruption** — the Python CLI header had been replaced by an
  example module (the whole CLI was nested inside a function); `py_compile`
  passed but `import lai` failed. Header restored, `pyflakes` clean, `pytest
  tests/` back to 113 passing.
- **`ESTADO_2026-12-06.md`** — corrected test/subcommand/tool counts (the 385
  figure was the library suite only).
- **clippy/fmt drift** — `needless_borrow`, `redundant_closure`,
  `field_reassign_with_default`, plus `cargo fmt` across the crate.
- **`.gitignore`** — `models/`, `datasets/`, `tmp_repos/` no longer at risk of
  being committed.

### Changed
- Tool output and project-context truncation now derive from the token budget
  (absolute caps kept only as a safety net).
- `README.md`/`AGENTS.md` stats are generated and verified by
  `scripts/check_docs_stats.py`.

### Security
- Landlock write confinement (L3) for shell/Python when bubblewrap is not used.
- `verify-clean` refuses to emit `Success` without the required isolation
  (`LAI_VERIFY_SANDBOX=1`).

---

## [Unreleased] - 2026-12-05

### Added
- **TUI: Command Palette (Ctrl+P) with fuzzy search** — 30+ actions across git, file ops, terminal, search, sessions, and agent modes using skim matcher (opencode-style UX). Actions: NewSession, OpenFile, OpenFileAtLine, SearchFiles, SearchText, RunTests, TogglePlanAct, ToggleLayout, ShowHelp, ShowGitDiff, ShowGitBlame, ShowGitLog, RunBenchmark, ValidateCode, RepairCode, DiagnoseError, CreateCheckpoint, RollbackCheckpoint, OpenSettings, SessionsList, ForkSession, RunSpecialistPipeline, RunSweBench, MeasureModel, GitCommit, GitPush, GitPull, OpenTerminal, ViewLogs, ToggleSandbox, ViewMetrics, ClearCache, ShowKeyboardShortcuts, Quit.
- **TUI: Agent Switcher (Tab)** — 3 modes: Build (⚡), Plan (📋), Debug (🔍) with visual indicator in status bar.
- **TUI: Session Fork/Preview/List** — Full session management with git worktree integration (fork creates isolated worktree), list with vim keys, status icons, cost/iteration tracking.
- **TUI: Git Blame + Diff Inline** — Git panel with 4 tabs (Unstaged, Staged, Both, Log), inline diff preview with syntax highlighting, blame output in chat.
- **TUI: Resizable Layout (Mouse + Keyboard)** — Drag dividers with mouse, Ctrl+Shift+arrows for keyboard resize, layout ratios persisted, 4 layout modes (ThreePane, TwoPaneMain, TwoPaneRight, FullMain).
- **Gateway-Go: RAPL Energy Measurement** — Real energy monitoring via `/sys/class/powercap/intel-rapl*` with Prometheus metrics (energy_package_joules, energy_core_joules, energy_uncore_joules, energy_dram_joules, energy_per_1k_tokens_joules). Response headers include X-Energy-* for per-request energy.
- **Gateway-Go: Complete SpeculativeDecoder** — Full speculative decoding with draft model (qwen2.5-0.5b), probabilistic token acceptance (threshold configurable), fallback generation on rejection, statistics tracking (accept/reject counts, latency).
- **Tree-sitter RepoMap (context_budget)** — Multi-language symbol extraction (Rust, Python, JS/TS, Go, C/C++) via tree-sitter grammars with regex fallback. RepoMap.build() supports 8 languages, 15+ symbol types.
- **Context Budget: Hybrid RAG** — HybridRagBudget with feature-hashing embeddings (256-dim, 4 hashes), cosine similarity scoring, key entity extraction (file paths, functions, errors), relevance-preserving condense.
- **Subagent Executor with Budget + Verification** — Complete SubAgentExecutor with max_tokens/max_tool_calls/timeout budgets, per-step verification (verify_each_step), checkpoint/rollback after each tool call, MeasurementEngine integration for online learning, cost tracking.
- **CLI Parity Rust/Python: serve, review, fix, search, project** — 5 subcommands ported with Rule 4 local-only guard.
- **Sandbox Hardening (metarreglas REQ-004/REGLAS_METAPROYECTOS)** — Cross-platform abstraction (Linux bubblewrap+Landlock+seccomp, Windows AppContainer, macOS Seatbelt), capability-based IsolationLevel (None/FilesystemOnly/FilesystemNetwork/Full), private /tmp, secret scrubbing, network blocked by default.
- **CLI Parity Rust/Python** — 5 new subcommands ported: `serve` (OpenAI-compatible API server with Rule 4 loopback guard), `review` (code review with focus areas), `fix` (lint/format/types with cargo integration), `search` (grep with glob/case-insensitive), `project` (project generation from description).
- **Sandbox Hardening** — Cross-platform abstraction (Linux bubblewrap+Landlock+seccomp, Windows AppContainer, macOS Seatbelt), capability-based IsolationLevel (None/FilesystemOnly/FilesystemNetwork/Full), private /tmp, secret scrubbing, network blocked by default.

### Fixed
- **TUI Clippy Warnings** — Removed duplicate match arms (OpenFile, ShowGitBlame), added #[allow(dead_code)] to show_git_log, fixed GitDiffView::Log exhaustive matching.
- **Tools needless_borrow** — Fixed `&worktree_name` → `worktree_name` in git worktree add.
- **Gateway-Go Build** — Fixed Logprobs/TopLogprobs field names, TokenLogProb structure (token/logprob), ptrBool redeclaration.
- **Subagent Tests** — All 4 unit tests passing (config defaults, serialization, cost addition).
- **Metarules** — 103/103 checks passing.

### Changed
- **RepoMap Language Support** — Extended from 2 (Rust, Python) to 8 languages with tree-sitter.
- **Context Condense** — New `condense_hybrid` and `condense_rag_preserving` functions with semantic relevance.
- **Sandbox Architecture** — Unified cross-platform trait `SandboxBackend` with capability-based guarantees.

---

## [2026-12-04] - Previous Release

### Added
- **Real Benchmarks & SWE-bench CLI (REQ-043/044)** — `LocalLlmAdapter` measures real latency/tokens against llama.cpp/Ollama. `lai bench-swe` orchestrates real evaluation pipeline with `--predict/--evaluate/--register/--table/--compare/--dry-run/--predictions`. Registry append-only (Regla 13).
- **Fase 4 Real: Specialist Training/Quantization/Validation** — `LoRATrainer` delegates to `llama-finetune` (CPU), `Quantizer` via `llama-quantize` (GGUF positional types, 5.14x compression measured), `validate_specialist_real` with MeasurementEngine. CLI: `list/register/validate/quantize/train/pipeline`. No `ml` feature, no `candle-*` deps.
- **Fase 5: Adaptive Routing** — `AdaptiveRouter` learns from evidence (outcomes + measurements/verifications) → dynamic weights per (model, task_class) with UCB exploration. `RoutingHistory` with sliding window. `execute_tree` integrates adaptive registry, online learning with `record_outcome` + `save_history`. CLI: `routing adapt/weights/save-history/load-history`.
- **Fase 2: Semantic Decomposition & Subagents** — `DecompositionPolicy` (max_depth=3, max_children=5, token_budget=50000), `Decomposer` (LLM + validator + retries), `execute_tree` with decomposition + subagent execution + checkpoint/rollback.

### Fixed
- `tokens_per_second` calculation corrected (was inflated ~3x, now ~499 tok/s real).
- Ephemeral server no longer mutates `LAI_LLAMA_ENDPOINT` globally.
- `--calib-path` warns about importance matrix usage.

---

## [2026-12-03] - Earlier Release

### Added
- **Fase 2 Plan & Implementation** — Semantic decomposition, subagent executor, deterministic validation pipeline.
- **ADR-0005** — Fase 2 design decision.

### Fixed
- Various clippy warnings and test improvements.

---

## [2026-11-28] - Earlier Release

### Added
- **Fase 1: Hierarchical Planning** — DAG planner, SPEC.md, PLAN_TREE.json, hierarchy with cost summary.
- **ADR-0003** — Routing jerárquico decision.

---

## [2026-11-27] - Earlier Release

### Added
- **Metarules Integration** — P0/P1/P2 ruleset (REGLAS_METAPROYECTOS.md), check_metarules.py (91 checks), CHECKLIST_ENTREGA.md mandatory.

---

## [2026-11-26] - Base Release

### Added
- **Rust Implementation (Primary)** — lai_rust/ with 21 CLI subcommands, 17 tools, Rule 4 local-only guard, bubblewrap sandbox.
- **Gateway-Go** — Local proxy with semantic cache, circuit breaker, Prometheus metrics.
- **Documentation** — REGLAS_METAPROYECTOS.md, ARQUITECTURA_TECNICA_LAI.md, INFERENCIA_LOCAL_BAJA_GAMA.md.
