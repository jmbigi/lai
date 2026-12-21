# CAMBIOS 2026-12-18 — Regla 26: hipótesis de modelo pequeño inteligente

**Fecha:** 2026-12-18
**Reglas:** 0, 6, 10, 12, 16, 17, 18, 19, 21, 22, 24, 25, 26 (nueva)
**Requisito:** REQ-054 / estrategia de agente local
**Estado:** implementado y verificado (gobernanza + fiabilidad de parser)

## Propuesta y alcance

El operador fijó la hipótesis rectora: el proyecto no debe depender de LLMs
grandes; hay que tender a reducir el tamaño de los modelos y hacerlos más
inteligentes. Este cambio (1) codifica el principio como **Regla 26** y lo
traslada al roadmap, y (2) registra una mejora de fiabilidad del arnés
(parser de herramientas + harness de corrida real) detectada en la campaña con
modelo local, que es la vía de "inteligencia" para modelos pequeños.

No se suben notas del tablero en este cambio de gobernanza: la evidencia de
medición (7b e2e, 14b negativo) se registra aquí y la actualización de
`DOCS/PUNTAJES_PROGRAMACION_AUTONOMA.md` se hace en su propio flujo con su
checker. La categoría 16 permanece en 75 porque el árbol jerárquico no completó
limpio (lo recuperó el bucle clásico).

## Investigación (Regla 17/25)

La herramienta de búsqueda/fetch alojada devolvió 429 (límite semanal hasta
2026-12-19); no se usó como evidencia nueva. Por petición explícita del
operador se consultó la API pública de arXiv (solo lectura) y se siguieron los
resúmenes primarios de 9 referencias (descargados y parseados el 2026-12-18),
coincidentes con el catálogo verificado `DOCS/FUENTES_GLOBALES_2026-12-17.md`:

- **FrugalGPT**, arXiv:2305.05176 — cascadas LLM y adaptación/aproximación para reducir coste.
- **RouteLLM**, arXiv:2406.18665 — enrutador aprendido fuerte/débil con equilibrio calidad-coste.
- **Agentless**, arXiv:2407.01489 — pipeline simple de localización/reparación/validación frente a agentes autónomos complejos.
- **Toolformer**, arXiv:2302.04761 — uso de APIs/herramientas auto-supervisado con pocas demostraciones.
- **Distilling Step-by-Step**, arXiv:2305.02301 — modelos pequeños con racionales que superan a LLMs mayores con menos datos.
- **RAG**, arXiv:2005.11401 — memoria no paramétrica, procedencia y conocimiento actualizable.
- **Reflexion**, arXiv:2303.11366 — mejora por retroalimentación lingüística y memoria episódica sin re-entrenar pesos.
- **Scaling test-time compute**, arXiv:2408.03314 — cómputo adaptativo de inferencia + verificación puede rendir más que escalar parámetros.
- **MiniCPM**, arXiv:2404.06395 — SLMs 1.2B/2.4B a la par de 7B–13B con entrenamiento escalable.

Cobertura global (Regla 25), ya verificada en el catálogo: Qwen2.5/Qwen3
(China, 2412.15115/2505.09388; Qwen3 advierte de no asumir "pequeño =
suficiente"), Falcon-H1 (EAU, 2507.22448), InkubaLM 0.4B (África,
2408.17024), Sarvam-M y Mantra-14B (India, 2504.09753), Swallow (Japón,
2404.17790), SEA-LION (Sudeste Asiático, 2504.05747), LatamGPT (Latinoamérica)
y Multi-SWE-bench (global, 2504.02605). Las cifras externas son contexto
metodológico, nunca resultados propios de LAI (Reglas 6, 12, 21, 24).

## Antes

- **Gobernanza:** reglas hasta la 25; no existía un principio explícito de
  "modelo pequeño inteligente / no depender de LLMs grandes" más allá de la
  misión Regla 0 (nube/API keys) y la Regla 19 (≤3B especializados). El
  `ROADMAP.md` histórico v5.0 conservaba su aviso de vigencia sin una
  estrategia vigente destacada.
- **Arnés (medición 2026-12-18, qwen2.5-coder:7b/14b en RTX 3070, Ollama
  local):** en el plan estructurado el modelo emitía llamadas en formato CLI
  dentro de vallas ```python (`replace_lines <ruta> 1 1 "<contenido>"`,
  `run_command <cmd>`) que `parse_tool_calls_from_text`/`extract_tool_calls`
  no reconocían; el agente respondía «No tool call emitted», reintentaba y la
  hoja/subárbol fallaba. El harness `scripts/hierarchy_real_run.py` tenía
  además un falso positivo: `"incomplete"` contiene el substring
  `"complet"`, por lo que `plan_ok` podía ser verdadero con
  `PLAN_STATUS:incomplete`, y el fallback al bucle clásico no se excluía del
  éxito jerárquico.

## Después

- **Regla 26** añadida a `DOCUMENTACION_REGLAS.md` (cuerpo + fila de
  cumplimiento + numeración 1–26) y resumida en `AGENTS.md`, `README.md`,
  `CHANGELOG.md`, `ROADMAP.md` (sección estratégica vigente) y
  `ROADMAP_DETAILED_TABLE.md` (tabla de reglas del Roadmap Grande). Incluye
  las palancas (herramientas/parsers, memoria/RAG, routing/cascada con
  compuerta, reflexión/verificación, especialización), el escape honesto
  (escalada local mayor explícita y medida; nube prohibida por Regla 0) y la
  obligación de evidencia local y negativos publicados.
- **Parser CLI/posicional** en `commands.rs`: `parse_cli_tool_calls` +
  `parse_replace_lines_cli` como último fallback de `extract_tool_calls` y
  `parse_tool_calls_from_text`, solo para herramientas cerradas
  (`replace_lines`, `run_command`/`bash`) con aridad/tipos validados y sin
  inventar llamadas; pasa por el mismo dispatch, política y sandbox que una
  tool nativa.
- **Harness honesto** en `hierarchy_real_run.py`: `plan_ok` exige estado de
  éxito real (excluye `incomplete`/`failed`/`error`) y `fell_back`
  (`se reintenta con el ejecutor secuencial`,
  `el llamador puede reintentar con el ejecutor secuencial`,
  `se repara con el bucle clásico`, `plan estructurado no completado`) excluye
  el éxito limpio del árbol.
- **Evidencia local real (2026-12-18, sin nube):**
  - `lai auto` simple con qwen2.5-coder:7b en tarea Python: leyó, editó
    `return 0 → 100`, verificó, `Aceptación de auto`, exit 0, `TESTS_OK`.
  - Jerárquico 7b y 14b: mecanismo activado pero árbol incompleto
    (`PLAN_STATUS:incomplete`, hoja step-4 por límite de tool calls); los
    tests quedaron verdes por reparación del bucle clásico, no por el árbol.
    El modelo mayor NO resolvió el cuello (mecanismo: sobre-descomposición y
    presupuesto de subagente), lo que respalda la hipótesis Regla 26.
  - `cargo test --lib bare_json_tests`: 13 passed (3 tests nuevos del parser
    CLI); `cargo build`: OK.

## Verificación (salida real, 2026-12-18)

- `cargo fmt` (apply) y `cargo fmt --check`: exit 0.
- `cargo clippy --all-targets -- -D warnings`: exit 0, sin warnings.
- `cargo test` (sin `--ignored`): exit 0; lib **795 passed, 0 failed,
  15 ignored**; integración y doc-tests OK (las baterías live/`--ignored`
  siguen su propio flujo con modelo). Incluye los 13 tests de
  `commands::bare_json_tests` (3 nuevos del parser CLI).
- `python3 scripts/check_metarules.py`: OK, 126 comprobaciones;
  `check_autonomy_scores.py`: OK; `check_docs_index.py`: OK (4);
  `check_docs_stats.py`: OK (42 subcomandos, 27 herramientas).

---

## Addendum 2026-12-18 (noche) — Núcleo puro de integridad de oráculo en Rust

Contraparte de producción de la lógica endurecida en el driver Python de campaña
(`scripts/real_auto_campaign.py`, commit `6ffaa60`): se añaden a
`lai_rust/src/test_manifest.rs`, junto al manifiesto de tests protegidos, las
funciones puras `oracle_tampered`, `oracle_integrity_ok`, `trial_success` y
`accepted_but_invalid`, con el módulo `oracle_integrity_tests` (4 tests) que
cubre la regresión de la tarea 11 / campaña de bucle 2026-12-18: un test
reescrito o vacío que da verde en el workspace anula la integridad, la
aceptación del gate se cuenta como inválida (`wrong_but_valid`) y no hay éxito
verdadero; un run legítimo aceptado/verde/editado/sin timeout sí es éxito, y
timeout o falta de edición lo invalidan.

Decisión aditiva sin I/O: no cambia la ruta caliente de `auto`; la conexión a la
copia limpia/`verify_clean` y al gate de aceptación queda como siguiente
incremento medido (Regla 16/22). Verificación real: `cargo fmt` apply y
`cargo test --lib oracle_integrity` → 4 passed; el objetivo de tests del lib
compila sin errores (815 filtrados). Sin servidores LoRA ni Docker; sin tocar
los artefactos del workstream paralelo (`agentic_ab.py`,
`validate_agentic_ab_tasks.py`, `PREREGISTRO_AGENTIC_CANARY_2026-12-18.md`).

---

## Cierre consolidado: descubrimientos e investigaciones verificadas (2026-12-18, noche)

Registro de cierre de la sesión de especialización/arnés; los datos crudos y el detalle
estadístico viven en los `MEDICION_*.md` y `PREREGISTRO_*.md` que el workstream de
evaluación confirmó en `794227c`, `05838bd`, `2444d83`, `d5650cd`, `49199dd`, `91ac508`,
`53f99a9` y `a2cf5b6`. No se duplican aquí todas las cifras; se fijan el veredicto y los
límites de interpretación (Regla 18/22/24).

### 1. Arnés, oráculo y campaña real — éxito de ingeniería medido
- Campaña `auto` real n=16 con qwen2.5-coder:7b en GPU (`scripts/real_auto_campaign.py`,
  `PREREGISTRO_BUCLE_REAL_N16`, `MEDICION_BUCLE_REAL_N16`): **8/16 = 0,500 [0,280–0,720]**,
  lejos del umbral preregistrado 0,80; la subida 79→80 de `#4` **no se cumplió**.
- Endurecimiento del oráculo: tests congelados en copia limpia, detección de manipulación
  de tests (`wrong-but-valid`, tarea 11), breaker INFRA y CPS; 14 tests Python
  (`6ffaa60`) y núcleo puro Rust `oracle_tampered/oracle_integrity_ok/trial_success/
  accepted_but_invalid` + 4 tests (`346381f`); cableado fail-closed de `decide_auto` en la
  rama aislada `feat/oracle-integrity-auto` (`ad82727`, PR opcional; equivalente funcional
  integrado a `main` por el workstream en `0591bd2`).

### 2. Especialista LoRA y SWE — investigación rigurosa con resultado NULO/inconcluso
- A/B agéntico n=32 versionado (tareas SHA `8bfe4058`, run `20261218T145400Z`,
  `ab-n32-it8.json`): base 3–4/32 vs v2 2–3/32, McNemar p=1,0/0,6875, FP 0/0,
  `MDE≈100 pp` / 4–6 discordantes → sin potencia para no-inferioridad a −10 pp ni
  superioridad. Canary held-out n16: 0/16 vs 1/16, p=1,0. Reparación guiada v1
  2/32 vs 4/32 (+6,2 pp, 1 vs 3, p=0,625) **no replica** en pareado/orden alterno
  3/32 vs 3/32, p=1,0 (`49199dd`: efecto ruido).
- Acción-reliability: el adaptado produce más mutaciones válidas (47–67 % vs 14–21 %,
  Fisher en 5 corridas) y p95 ~5× menor, **sin convertir en más tareas resueltas
  (0–9 % ambos)**: el cuello es corrección semántica/verificación, no el adaptador ni el
  tamaño. `#13` se registró 45→50 como juicio de madurez de banda 41–60 con excepción
  humana Regla 23 acotada por el workstream, **no** como ganancia de capacidad LoRA; el
  techo 55 opt-in exige familia held-out + olvido agéntico + potencia/discordantes.
- Olvido: solo general MMLU/C-Eval (REQ-048, n=5224, Δ+4,54 pp `Deployable`); falta la
  suite agéntica. Fuga de 16/24 trayectorias sin documentar → held-out puro pendiente.
- SWE: refinador determinista n=32 higiene `5/32 vs 5/32`, 2 parches que tocan tests
  rechazados, `apply_failed` EOF corregido; no es resolución. Run nulo
  `20261218T122450Z` preservado como INFRA; run válido `20261218T145400Z`. `#14=45`.

### 3. Routing, SLM e investigación externa — contexto, no medición de lai
- H1/H2/H3 refutadas; H4 confirmada 1.5b≈3b en extracción (29/30 vs 30/30, Δ0,033,
  latencia 0,433×); compuerta `min_measured_success_rate` 0,60 opt-in; benchmark n=30/clase
  0,5b/1,7b/7b = 9/88/97 %. Regla 26 añadida al marco y roadmaps.
- 15/15 referencias 2025–26 verificadas por arXiv/OpenAlex (Mingbird `2610.02001`,
  Three Roles `2604.11465`, Own-the-Loop ACM `3843282.3844442`, SWE-Bench Illusion
  `2506.12286`, Resolution Diagnostics `2605.30315`, SLM survey/handoff
  `2510.03847`/`2610.07816`, QLoRA-tool `2605.17774`, olvido `2601.02151`, Agentless
  `2407.01489`, SWE-agent `2405.15793`, SWE-bench `2310.06770`, Multi-SWE `2504.02605`,
  LoRA `2106.09685`, QLoRA `2305.14314`, STaR `2203.14465`, Gorilla `2305.15334`,
  AgentTuning `2310.12823`, EWC `1612.00796`, Toolformer `2302.04761`, RAG `2005.11401`,
  Reflexion `2303.11366`, test-time compute `2408.03314`, FrugalGPT `2305.05176`,
  RouteLLM `2406.18665`, MiniCPM `2404.06395`). Las cifras exactas atribuidas a la
  crítica de operador quedan como punteros no archivados a texto completo; no se presentan
  como mediciones de lai (Regla 17/24/25).

### 4. Gobernanza
`check_autonomy_scores`, `check_docs_index` y `check_metarules` (126) verdes en el estado
confirmado; tablero 20 categorías sin inflar (`#4=79`, `#13=50` banda con excepción
registrada, `#14=45`, `#16=75`). El cableado caliente del oráculo en el `auto` de Rust
(`AutoEvidence.oracle_integrity` + `decide_auto` + `verify_clean`, orden de gates con
`--verify`, política `allow_new_tests`) queda como feature aislada en la rama
`feat/oracle-integrity-auto` (`ad82727`, empujada); el núcleo puro y sus tests ya están en
`main` por `346381f`/`0591bd2`. No se ejecutaron ni duplicaron runs LoRA/Docker
compartidos ni se sobrescribieron run_ids; los `llama-server` `:18080/:18081` quedan
ociosos y su lane de eval lo cierra el productor paralelo.

Assisted-by: Command Code (commandcode.ai)

---

## Cierre de estado, avance y pendientes — sesion 2026-12-18 (UTC)

### Publicado y verificado en `origin/main`
- **Arnés de campaña real + oráculo**: `scripts/real_auto_campaign.py`, prereg `PREREGISTRO_BUCLE_REAL_N16`, `MEDICION_BUCLE_REAL_N16`; 8/16 = 0,500 [0,280–0,720], umbral preregistrado 0,80 no cumplido -> `#4` permanece **79**. Oráculo endurecido: tests congelados en copia limpia, detección de manipulación (`wrong-but-valid`, tarea 11), breaker INFRA y CPS; Python `6ffaa60` (+14 tests), núcleo Rust `oracle_integrity`/`accepted_but_invalid` `346381f` (+4 tests, `cargo fmt`, lib compila); cableado fail-closed de `decide_auto` en rama aislada `feat/oracle-integrity-auto` (`ad82727`, empujada; equivalente integrado a `main` por el workstream en `0591bd2`).
- **Regla 26** (SLM inteligente, no depender de LLMs grandes) en `DOCUMENTACION_REGLAS`, `AGENTS.md`, `README.md`, `ROADMAP`; investigación primaria 15/15 referencias 2025–26 verificadas (arXiv/OpenAlex), cifras de la crítica como punteros, no medición de lai.
- **Workstream eval LoRA/SWE/canary/reparación**: corridas terminadas y confirmadas por su flujo (`794227c`, `05838bd`, `2444d83`, `d5650cd`, `49199dd`, `91ac508`, `fac79ea`, `53f99a9`, `a2cf5b6`); run nulo `20261218T122450Z` preservado como INFRA; run válido `20261218T145400Z` (`ab-n32-it8`).

### Veredictos de tablero (sin inflar)
`#13` **50** — juicio de banda 41–60 registrado por el workstream por fiabilidad de acción (mutaciones válidas 47–67 % vs 14–21 %, Fisher en 5 corridas, p95 ~5× menor), **no** superioridad LoRA: cierre 0–9 %, A/B n=32 3–4/32 vs 2–3/32, McNemar p=1,0/0,6875, FP 0, MDE 100 pp / 4–6 discordantes; canary held-out 0/16 vs 1/16; reparación guiada 2/32 vs 4/32 sin replicación pareada (3/32 vs 3/32, p=1,0, efecto ruido, `49199dd`); olvido solo general (MMLU/C-Eval n=5224, Δ+4,54 pp `Deployable`), fuga 16/24. `#14` **45** — refinador SWE higiene `5/32 vs 5/32`, 2 test-touch rechazados, `apply_failed` EOF corregido; no resolución. `#16` **75** — árbol activo 3b/7b/14b pero hoja agota tool calls y `incomplete` se recupera por bucle clásico; cuello de mecanismo, no tamaño.

### Pendientes (no ejecutados; lane workstream/operador o compuerta compartida)
- **WIP sin confirmar del productor especialista** al cierre: `scripts/data_flywheel.py`, `scripts/validate_agentic_ab_tasks.py`, `experiments/agentic_ab/canary_v3.json`, `canary_v3_solutions.json`, `experiments/especializacion/data/flywheel_v8.jsonl`, `scripts/build_agentic_canary_v3.py`, `DOCS/PREREGISTRO_FLYWHEEL_V8_2026-12-19.md`, `DOCS/PREREGISTRO_AGENTIC_TOOLNAME_GUARD_2026-12-18.md`, `DOCS/REGISTRO_SWE.md`, `swebench/data/registry.jsonl`. Se integran por el flujo del productor con su gate (`py_compile`/secreto/índice) y su propio commit; CommandCode no los barre con `git add -A` ni confirma código vivo sin revisión (Regla 23/24). Al cierre, `data_flywheel.py` + `validate_agentic_ab_tasks.py` se confirmaron en `27db578`; el resto permanece sin trackear como WIP del workstream.
- **Flywheel de especialización (siguiente mejora grande, preregistrar ANTES de entrenar):** manifest de procedencia + split por 20 familias held-out (cerrar fuga 16/24), solo trayectorias con oráculo congelado + verify-clean + 0 FP; reparación guiada como generador candidato condicionado a replicación pareada/alternada; QLoRA v8 gateado por canario v3 post-entrenamiento, olvido agéntico y potencia/discordantes n≥51 (MDE ≤10 pp); cuantización GGUF y serve `--lora` aislado; despliegue opt-in medido, nunca routing por defecto.
- **Olvidado agéntico:** suite sobre tareas de agente (cierre de herramienta, 0 FP, reparación), no solo MMLU/C-Eval.
- **Servidores compartidos** `:18080/:18081` (llama-server base + LoRA) ociosos; no se matan ni reinician sin la orden exclusiva `toma los puertos`; no se duplican runs LoRA/Docker terminados.
- **Rama aislada** `feat/oracle-integrity-auto` (`ad82727`, empujada): cableado caliente del oráculo en `auto` (`AutoEvidence.oracle_integrity` + `decide_auto` + `verify_clean`, orden de gates `--verify`, política `allow_new_tests`); el núcleo puro y los tests ya están en `main` por `346381f`/`0591bd2`; la integración de producción se revisa como PR, no a ciegas en el árbol compartido.

---

## Addendum 2026-12-19 — Metodología reforzada y subida verificada #7 84→87

**Metodología (regla reforzada por el operador):** investigar y analizar (estado real, código, datos, fuentes) → hacer/mejorar (cambio mínimo medible) → probar (tests/fixtures) → ejecutar/realizar la medición → validar (checkers, antes/después, evidencia reproducible) → documentar (Regla 10/21/22) → commit/push con guardas y sin inflar. Las notas se mueven solo con evidencia nueva; las cifras externas son contexto, no medición de lai (Regla 17/24/25). «Seguir siempre las reglas del proyecto LAI.»

**Antes/después (Regla 10/22), #7 Verificación determinista: 84→87.**
- Diagnóstico: la campaña real de bucle n=16 (2026-12-18) produjo una aceptación inválida con el test reescrito/vaciado (`-999` no ejecutado) y verde de pytest en workspace; el tablero dejaba como siguiente mejora de #7 «añadir mutación y oráculo independiente en tareas de aceptación».
- Cambio verificado vivo en `main` (no por memoria): oráculo en `test_manifest.rs` (`oracle_tampered`, `oracle_integrity_ok`, `accepted_but_invalid`), `AutoEvidence.oracle_integrity_ok` y gate fail-closed de `decide_auto` (`acceptance.rs:277`, `Some(false)` rechaza; `None` = sin framework o puerta fuerte `--verify`/verify-clean diferida), cálculo en `commands.rs:4469-4512` que conserva el veredicto para memoria episódica.
- Prueba real 2026-12-19 en `origin/main` `ad89b66`: `cargo test --lib oracle` = 5 passed; `cargo test --lib acceptance` = 9 passed; `pytest tests/test_real_campaign_oracle.py -q` = 14 passed (27 total); `6ffaa60`, `346381f`, `0591bd2` ancestros de HEAD.
- Límites (por qué no 90+): el fail-closed cubre el modo simple de `auto`; la integración e2e de verify-clean en worktree limpio/manifiesto congelado con `allow_new_tests` sigue en la rama aislada `feat/oracle-integrity-auto` (`ad82727`, PR); las mutaciones cubren manipulación de tests/manifiesto y oráculos extra (una clase de fallo real), no campaña amplia de mutantes con kill rate; falta medición repetida de baja varianza, regresión automatizada a escala y validación externa (banda 90–100, Regla 21/22/24).
- Resto de categorías (excepto 13/14): mismo ciclo; las que dependen de modelo local real (#3,#4,#9,#11,#12,#16) exigen n≥30 preregistrado y el lane GPU/eval compartido —sin duplicar runs ni matar el productor activo—; las deterministas se refuerzan offline con tests/mediciones y su nota sube solo con evidencia. No se llevan 18 notas a 99 por edición manual: sería fabricar medición.

---

## Addendum 2026-12-19 (2) — Regla 27: planificador local sin dependencia de LLMs grandes

**Regla 10/22 (antes/después y evidencia).** Decisión del operador (2026-12-19): el planificador de proyectos, cambios y mejoras no debe depender de LLMs grandes; se ancla a referencias del proyecto (DOCS, ADR, REQ, lecciones, mediciones), metodologías/preregistros y estadística pareada, las reglas/metarreglas y el checklist, y a herramientas y modelos locales especializados (`planner.rs`, `hierarchy.rs`, `decomposition.rs`, `localizer.rs`, `tool_rag.rs`, inferencia activa, routing medido ≤3B, verificadores deterministas). Es extensión específica de planificación de la Regla 26; la escalada a modelo mayor local sigue siendo explícita/medida (Regla 26) y la nube/API keys prohibidas (Regla 0). Implementación documental: `DOCUMENTACION_REGLAS.md` Regla 27 + fila de cumplimiento + numeración 1–27, `AGENTS.md` ítem 23, `README.md` ítem 12. Verificación: `check_metarules.py`, `check_docs_index.py`, `check_autonomy_scores.py` y `ruff check .` (verde; los T201 en arneses excluidos son falsos positivos de ruta explícita). El Plan v9/v10 de generalización (#13/#14) es metodología del carril excluido y trabajo activo del productor; no se ejecuta ni se sobrescribe desde aquí.

---

## Addendum 2026-12-19 (3) — Regla 28: Deep Learning/Redes Neuronales locales; sin nube ni magia sin evidencia

**Regla 10/22/23/24 (antes/después, excepción y fidelidad de alcance).** Decisión del operador (2026-12-19): LAI se apoyará especialmente en Deep Learning y Redes Neuronales —en ejecución/especialización locales— para mejorar razonamiento, arquitectura y diseño de sus modelos de gestión de desarrollo de software y de las salidas principales; no en LLMs grandes en la nube ni en inventos «mágicos» sin respaldo científico real; se usan técnicas avanzadas que acerquen la generación autónoma a la perfección.

**Interpretación registrada (no autoexención, Regla 23/24).** La cláusula «todas las técnicas que hacen que la generación autónoma tienda a la perfección» se codifica como norte asintótico y conjunto ABIERTO de técnicas elegibles por evidencia, no como mandato de implementarlo todo ni como promesa de perfección: cada técnica nueva requiere respaldo primario verificable (Regla 17/25), medición local antes/después con denominador/IC/n y negativos publicados (Reglas 12/18/22/26), adopción incremental/aislable/reversible (Regla 16) y verificación + rollback; si no respalda o no mejora, no se adopta. El propio texto de la regla prohíbe los inventos mágicos sin respaldo, lo que hace incoherente una lectura de perfección garantizada. El operador puede acotar/ampliar esta interpretación por decisión humana registrada.

**Activos reales referenciados (sin citar IDs inventados):** clasificador neuronal `tool_classifier` (DeBERTa-v3-small), especialización LoRA/QLoRA + flywheel con profesor local, embeddings/`repomap` (tree-sitter), memoria/RAG, inferencia activa, routing/cascadas medidos; adaptadores de verificación formal/neuronal α,β-CROWN/Marabou/ERAN (instalación/medición pendientes; no declarados operativos, Regla 24). Respaldos: catálogo `DOCS/FUENTES_GLOBALES_2026-12-17.md` y referencias Regla 26; la regla no certifica por sí sola un método nuevo.

**Implementación:** `DOCUMENTACION_REGLAS.md` Regla 28 + fila de cumplimiento + numeración 1–28; `AGENTS.md` ítem 24; `README.md` ítem 13. Verificación con checkers y `ruff check .` en verde; commit acotado sin el WIP vivo del productor (experiments/scripts) ni el plan v9/v10 (#13/#14).

---

## Addendum 2026-12-19 (4) — Bug de instrumento en la réplica n=16 (#4): `__pycache__/test_*.pyc` como falso tamper; fix, regresión y resultado corregido

**Regla 10/15/22/24 (diagnóstico → antes/después → prueba → validación).** La réplica n=16 de #4 con `scripts/real_auto_campaign.py` (qwen2.5-coder:7b, Ollama local, 2026-12-19 12:05–12:32, 16/16, 1603 s, 0 timeouts, 0 infra, binario `lai_rust/target/release/lai`) produjo un resumen crudo contaminado: `true_success=0`, `false_pos=8`, `oracle_tampered=16/16`. La auditoría de workspaces completados mostró `test_changed=False` con `extra_oracle=['__pycache__/test_app.cpython-311-pytest-9.0.2.pyc']` (p. ej. `task_00`, `task_02`, `task_04`, `task_07`): el escaneo `ws.rglob('*')` + `name.startswith('test_')` contaba el `.pyc` de pytest/CPython como archivo oráculo extra y `is_oracle_tampered` marcaba tamper en toda tarea con caché (9/16 solo por `.pyc`). El gate Rust usa `session_edited`/`is_protected`, no este escaneo de filesystem, y no está afectado.

- **Fix:** `collect_extra_oracle_files(root)` puro en `scripts/real_auto_campaign.py` (solo `*.py`, excluye `__pycache__`/`.pyc`; mantiene `test_*.py`/`conftest.py` reales); el bucle lo usa en lugar del escaneo inline.
- **Regresión:** 3 tests nuevos en `tests/test_real_campaign_oracle.py` (`__pycache__` con `.pyc` ignorado y sin tamper; `test_extra.py`/`conftest.py`/anidado detectados; no-oráculo y `conftest.pyc` ignorados). Validación: `pytest tests/test_real_campaign_oracle.py -q` → **17 passed**; `ruff check .` → **All checks passed**; recomputación end-to-end con el colector corregido sobre los 16 workspaces reales → `true_success=5`, `wrong_but_valid=3`, `tam_real=7`, `loop_accepted=8`, `host_green=5` (`task_00` pasa de tamper FP a limpio; `task_06` conserva `test_changed=True`).
- **Resultado honesto de la réplica (n=16 PRELIMINAR, desde campos crudos; el agregado del harness se corrige sin reescribir el JSON):** `true_success = 5/16 = 0,312 IC95 [0,142–0,556]`, `loop_accepted=8`, `host_green=5`, `wrong_but_valid=3` (i6, i8, i11), `test_changed` real en 7/16, 0 timeouts/infra. Frente al n=16 previo `8/16=0,500`: la réplica **no** reproduce 0,500 y el 7b toca tests en 7/16. **#4 permanece 79** (el gate preregistrado n≥30 ≥0,80/0 manipulación no se cumple; el arnés está capado a 16 fixtures `DURATIONS`, sin pseudorreplicar). No se toca el WIP ni el proceso CPU `paired_power.py` del productor ni los servidores compartidos; el JSON de la corrida queda aislado en scratchpad.

---

## Addendum 2026-12-19 (5) — ACP streaming real (`session/update`) + correlación `task_id=sessionId` (#19)

**Regla 10/22/24 (antes/después).** `acp_server.rs` no emitía actualizaciones incrementales: `session/prompt` llamaba a `chat_with_native_tools_max_tokens` y devolvía solo la respuesta final (el `DOCS/CAMBIOS_2026-12-15_…` lo dejaba como evaluación pendiente: «el protocolo ACP soporta `session/update`»). Se implementó:

- `session_update_notification()`: notificación JSON-RPC 2.0 `session/update` con `params {sessionId, update: {sessionUpdate:"agent_message_chunk", content:{type:"text", text}}}` usando el `SessionUpdate` existente.
- `handle_session_prompt_with_base_url_and_sink(..., sink)`: con `sink`, usa `LlmClient::chat_with_native_tools_streaming` (SSE real) y emite una notificación por cada delta de texto; fija `task_id = sessionId` para correlación en `telemetry.jsonl` (`LlmCall`). Sin `sink` conserva la ruta no-streaming (compatibilidad y tests previos).
- `run()`: para `session/prompt` transmite las notificaciones por `mpsc` + `tokio::select!` mientras corre la petición y vacía el buffer antes de escribir la respuesta final; el resto de métodos no cambia.
- Tests: `session_update_notification_has_acp_shape` (forma ACP) y `session_prompt_streaming_emits_session_updates_and_returns_real_usage` (mock SSE local: `stream:true`, deltas concatenados "Hola mundo", `usage` real 42/7/49, `stopReason=end_turn`, sesión actualizada).

**Validación (2026-12-19):** `cargo test --lib` → **813 passed, 0 failed, 15 ignored**; `cargo clippy --all-targets -- -D warnings` OK; `cargo fmt --check` OK. Límites que quedan (por qué no 90): exportación batch/correlación de trazas distribuidas con colector real, tokens de streaming si el servidor no envía `usage`, y prueba con clientes ACP externos; sin validación externa. **#19 84→87.** No se toca el WIP del productor (Regla 29/rulebook sucio, eval v9) ni el proceso `paired_power.py` ni los servidores.

---

## Addendum 2026-12-19 (6) — Auditoría de dependencias real y completa + SBOM 331 + honestidad de check_vulns/generate_sbom (#20)

**Regla 10/15/22/24 (antes/después).** Estado previo: `scripts/check_vulns.py` y `scripts/generate_sbom.py` buscaban un formato inexistente (frontmatter YAML / `index.json` / JSON por año), tragaban errores de red como «sin hallazgos», cortaban por rate-limit y aun así imprimían «No advisories found», solo miraban 23 crates «de alto perfil» y no comparaban versiones afectadas. Resultado: `vulnerability-findings.json` y `rustsec-advisories.json` con `[]`, `cargo-metadata-full.json`/`SBOM-cyclonedx.json` obsoletos (279 paquetes de Dic-4 frente a 331 actuales de `cargo metadata --offline`) — falso limpio.

- **Motor nuevo `scripts/rustsec_audit.py`**: parsea el formato real de RustSec (Markdown con bloque TOML `[advisory]`/`[versions]`), semver propio (patched/unaffected, operadores `>=,>,<,<=,=,^,~`, comparadores compuestos, pre-release, wildcard/parciales), salta `withdrawn`, **incluye** `expect-deleted` (no ocultar advisories de crates maliciosos retirados), separa `informational` (`unsound`/`unmaintained`/`notice`) de vulnerabilidades, y devuelve `errors` → auditoría incompleta (nunca limpia falsa). Base local en `.lai/rustsec-advisory-db` (gitignored; clonada `--depth 1` si falta; `--db-dir`/`LAI_RUSTSEC_DB`/`--no-clone` para offline/tests).
- **`scripts/check_vulns.py`**: cobertura de **todas** las dependencias de `cargo metadata --offline` (331), salida 0/1/2 (0 limpia con informativos, 1 vulnerabilidad, 2 incompleta sin escribir falso `[]`).
- **`scripts/generate_sbom.py`**: refresca `cargo-metadata-full.json` (331 paquetes) y `SBOM-cyclonedx.json` (CycloneDX 1.5, 331 componentes, `bom-ref`), y escribe `rustsec-advisories.json` con el motor real; si no hay base no escribe lista vacía falsa.
- **Resultado real (2026-12-19)**: 331 dependencias únicas; 114 advisories revisados en nuestras crates (3 `withdrawn` saltados; 0 `expect-deleted`); **0 vulnerabilidades**; **7 avisos informativos** (`unsound`: atty 0.2.14 RUSTSEC-2021-0145, lru 0.12.5 RUSTSEC-2026-0002 y RUSTSEC-2026-0253; `unmaintained`: atty RUSTSEC-2024-0375, chrono 0.4.46 RUSTSEC-2026-0543, difference 2.0.0 RUSTSEC-2020-0095, paste 1.0.15 RUSTSEC-2024-0436). `make vuln-check` OK.
- **Pruebas**: `tests/test_rustsec_audit.py` — 36 tests (matriz semver con pre-release/compuestos/wildcard, parseo TOML real, withdrawn/expect-deleted, clasificación, requisito roto → error, códigos CLI 0/1/2 y no-falso-JSON, SBOM dedupe/root). Límites: la auditoría usa instantánea local de RustSec (sin binario `cargo-audit`), no filtra `[affected]` por SO/arquitectura; los 7 avisos informativos quedan en dependencias transitivas; tests live ignorados. **#20 80→86.**
- No se toca el WIP del productor (eval v9) ni sus archivos; `.lai/rustsec-advisory-db` es caché gitignored.

---

## Addendum 2026-12-19 (7) — Batería de verificadores formales reales + fix is_available Crown/ERAN (#18 82→86)

**Regla 10/12/18/22/24 (antes/después).** El tablero dejaba #18 en 82 con e2e 2/2 Z3 y la evaluación pendiente «integrar TLC/Z3 en tareas reales y medir falsos rechazos y coste». Se añadió `lai_rust/tests/formal_verifier_battery.rs`: batería determinista de 42 invocaciones reales sobre artefactos válidos/inválidos — SMT-LIB 8+8 para `z3` y `cvc5`, Dafny 5+5 (`dafny verify`) — con timeout 60 s, criterio válido⇔`Safe` e inválido⇔`Unsafe`, agregados de coste (total/media/mediana/p95/máx), caso malformado (nunca `Safe`) y fail-closed de verificador desconocido/ausente/binario forzado inexistente. Los tests de forma y fail-closed corren siempre; la batería real va `#[ignore]` y volcó resumen JSON opcional.

- **Fix de honestidad hallado por la batería**: `CrownVerifier`/`EranVerifier` no sobrescribían `is_available` y se reportaban «disponibles» solo porque existía `python3`, aunque faltara `alpha_beta_crown.py`/`eran.py`. Nuevo helper `python_script_available` (override `CROWN_PATH`/`ERAN_PATH` o búsqueda en PATH/`~/.lai/tools`) + overrides + test `crown_and_eran_require_their_script_not_just_python3`.
- **Resultado real (2026-12-19, binarios z3 4.16.0, cvc5 local, dafny 4.11.0)**: 42 casos, **0 falsos rechazos, 0 falsos aceptados, 0 errores**. z3 n=16 (total 348 ms, media 21,8, mediana 21,0, p95 38,0, máx 38); cvc5 n=16 (94 ms, 5,9, 6,0, 7,0, 7); dafny n=10 (14 717 ms, 1 471,7, 1 469,5, 1 589,0, 1 589). Malformados SMT-LIB → `unknown` en ambos (nunca `Safe`). Ausentes `tlc`, `crown`, `marabou`, `eran`: `run_external_verification` → `Err` fail-closed; `LAI_Z3_BIN` inexistente → `BinaryNotFound`. Evidencia en `DOCS/MEDICION_VERIFICACION_FORMAL_BATERIA_2026-12-19.md`.
- **Validación**: `cargo test --lib external_verifiers` **16 passed**; `cargo test --test formal_verifier_battery` (2 passed, 1 ignored); batería real `--ignored` 42/0/0; `cargo clippy --all-targets -- -D warnings` OK; `cargo fmt --check` OK; checkers de gobernanza y docs-index a validar en el commit. Límites: TLC/Crown/Marabou/ERAN no instalados (solo fail-closed), batería curada pequeña (no benchmarks formales externos), `auto` mantiene e2e 2/2 Z3 sin campaña con modelos reales, timings dependientes de máquina; sin validación externa. **#18 82→86.**
- No se toca el WIP del productor (su `41ce8cf` de benchmark OOD quedó en `origin/main` antes de este cambio) ni la caché RustSec.

---

## Addendum 2026-12-19 (8) — Batería e2e real de sandbox Linux+bwrap (#17 80→84)

**Regla 10/18/22/24 (antes/después).** Los tests de `sandbox.rs` cubrían argv y estados simulados, sin ejecutar `bwrap` real; el tablero pedía matriz Linux/Windows/macOS con fallo cerrado y red bloqueada. `bwrap 0.11.1` y Landlock están presentes en esta máquina (kernel 7.0.0-48). Se añadió `lai_rust/tests/sandbox_real_e2e.rs` (1 test `#[ignore]` Linux+bwrap) que ejecuta 7 comandos reales con `build_command_full(..., required=true, allow_net, preflight())`.

- **Resultado real (2026-12-19)**: `preflight: sandbox: disponible (bubblewrap, opt-in, red bloqueada)`; **7/7 escenarios OK, 0 fallos, 293 ms totales**: `write_inside_workspace` (exit 0, 30 ms, persiste en host), `write_outside_denied` (`/etc` → `Sistema de archivos de solo lectura`, exit 1, 23 ms, sin archivo en host), `private_tmp` (exit 0, 62 ms, no visible en `/tmp` host), `env_scrubbed` (exit 0, 43 ms, sin `GITHUB_TOKEN`/`AWS_SECRET_ACCESS_KEY`/`SSH_AUTH_SOCK`), `cwd_is_workspace` (exit 0, 17 ms), `network_blocked_default` (`BLOCKED ConnectionRefusedError`, exit 3, 61 ms), `network_allowed_explicit` (`CONNECTED`, exit 0, 57 ms con `--share-net`). Evidencia en `DOCS/MEDICION_SANDBOX_REAL_LINUX_2026-12-19.md`.
- **Validación**: `cargo test --test sandbox_real_e2e -- --ignored --nocapture` 7/7; `cargo test --lib sandbox` **17 passed / 0 failed / 8 ignored** (incluye `sandbox_crossplatform` y fail-closed `required_without_sandbox_is_an_error_not_a_fallback`); `cargo clippy --all-targets -- -D warnings` OK; `cargo fmt --check` OK; checkers de gobernanza/docs-index a validar en el commit. **#17 80→84.**
- **Límites**: solo Linux/bwrap ejecutado; Windows (Docker Desktop/AppContainer) y macOS (Seatbelt) solo con tests de abstracción/argv; Landlock presente en LSM pero el guard L3 (`landlock.rs`/`landlock_guard`) no se midió en esta batería; opt-in por defecto; `tests live` siguen ignorados en `make check`; tiempos dependientes de la máquina. Siguiente: matriz real Win/macOS + Landlock L3 e2e.
- No se toca el WIP del productor (L1 canary: `validate_agentic_ab_tasks.py`, `PREREGISTRO_V9_L1`, `canary_L1*`, `build_agentic_canary_l1.py`) ni la caché RustSec.

---

## Addendum 2026-12-19 (9) — Localizador ampliado n=40 (5 repos) + métricas línea/hunk (#1 80→84)

**Regla 10/18/22/24 (antes/después).** El tablero dejaba #1 en 80 con n=30 (4 repos pequeños) solo a nivel archivo y pedía «ampliar a SWE-bench completo y medir línea/hunk». `localizer.rs` ya devuelve `FileHit.lines` (`lai locate --json` serializa `files[].lines=[{line, preview}]`), pero el evaluador las ignoraba.

- **Cambio**: `scripts/evaluate_localizer.py` añade `parse_gold_lines_from_patch` (líneas `+` del patch unified y rangos de hunk `@@ ... +s,n @@`; borrado puro usa el punto de inserción) y métricas `line_hit@1`, `line_hit@5`, `hunk_hit@5`, `line_recall` con agregados y Wilson de `line_hit@5`. Tests nuevos en `tests/test_evaluate_localizer.py` (13 passed; cubren hunks, borrado puro, stub con `lines`, compatibilidad sin `lines` y agregado).
- **Medición real (2026-12-19)**: corpus ampliado con `scripts/fetch_localizer_corpus.py` a **40 instancias SWE-bench de 5 repos** (pytest 19, pylint 10, requests 8, seaborn 2, flask 1; **40/40 descargadas, 0 fallos**, ~104 s) y evaluado con `lai_rust/target/debug/lai` (**0 errores**, ~25 s). **Archivo**: hit@5 **29/40=0,725** IC95 [0,572–0,839], hit@1 0,275, hit@3 0,625, MRR 0,455, complete 40/40 (sostiene el 0,733 de n=30/4 repos). **Línea/hunk (débil, hallazgo honesto)**: `line_hit@1` 1/40=0,025, `line_hit@5` **5/40=0,125** IC95 [0,055–0,261], `hunk_hit@5` 9/40=0,225, `line_recall` 0,038. Por repo hit@5: seaborn 2/2, requests 7/8, pylint 7/10, pytest 13/19, flask 0/1. Evidencia en `DOCS/MEDICION_LOCALIZADOR_N40_2026-12-19.md`.
- **Validación**: `pytest tests/test_evaluate_localizer.py -q` 13 passed; `ruff check .` OK; checkers de gobernanza/docs-index a validar en el commit. Límites: subconjunto 40/500 y 5/12 repos (sin django/sympy/sphinx grandes); corpus descargado no versionado; BM25 léxico sin embeddings; línea candidata = top de líneas por archivo devuelto por el localizador; línea/hunk débil; sin validación externa. **#1 80→84.**
- No se toca el WIP del productor (L1 canary / eval en `:18082`) ni la caché RustSec.

---

## Addendum 2026-12-19 (10) — Lint de requisitos validado con specs reales n=42 + fix de FP (#2 80→83)

**Regla 10/18/22/24 (antes/después).** El tablero dejaba #2 en 80 con una batería sintética n=32 escrita por el autor y pedía «validar con especificaciones reales y medir falsos positivos en uso». Se pre-registró `DOCS/PREREGISTRO_REQUISITOS_REALES_2026-12-19.md` (censo n=42 de `.docs/requirements/REQ-*.md`; H1–H11; regla de no ajustar post-hoc si falla H9/H10).

- **Antes (medido con el analizador actual sobre el enunciado extraído)**: `n=42 empty_stmt=0 any_warning=8/42=0,190`; `codes={"placeholder":1,"sin-criterio":2,"sin-objetivo":1,"vago":5}` — `placeholder` en REQ-003 (`Todo requisito … REQ-XXX.md`), `sin-objetivo`+`sin-criterio` en REQ-012, `sin-criterio` en REQ-016, `vago` en REQ-047/052/054/060/061.
- **Cambio**: `lai_rust/src/planner.rs` — placeholder por token exacto (`TODO` mayúsculas, `TBD`/`tbd`, `FIXME`/`fixme`, `XXX` mayúsculas, `???`; no «Todo» español ni `REQ-XXX`), y nueva `analyze_requirement_document(markdown) -> RequirementDocumentAnalysis` (quita frontmatter, extrae enunciado `Requisito`>`Descripción`>`Objetivo general`>primer párrafo H1, detecta sección de criterios y trazabilidad/referencias; suprime `sin-criterio` solo con criterios medibles en lista y `sin-objetivo` con trazabilidad con rutas). Tests nuevos `lai_rust/tests/requirements_document_analysis.rs` (9) y `lai_rust/tests/requirements_real_corpus.rs` (censo real H1–H11).
- **Después (real, 2026-12-19)**: `AFTER resumen n=42 empty_stmt=0 criteria=42 trace=42 any_warning=5 codes={"vago":5}` (5/42=0,119): `placeholder`, `vacio-corto`, `sin-objetivo`, `sin-criterio` = 0. Criterios medibles 39/42 (3 requisitos en estado `Deprecado` con `N/A - Requisito deprecado`, ver `.docs/requirements/README.md`; H2 se corrigió separando sección presente 42/42 de criterios medibles 39/42). **H9/H10 pre-registrado NO CUMPLIDO** (umbral ≤4/42; observado 5/42) y no se ajustó post-hoc; auditoría: 2 FP contextuales claros (REQ-052 «como mejora», REQ-054 «siguiente mejora»), 1 borderline (REQ-060), 1 `etc` dudoso (REQ-047), 1 TP parcial (REQ-061). Evidencia completa en `DOCS/MEDICION_REQUISITOS_REALES_2026-12-19.md`.
- **Validación**: `cargo test --test requirements_ambiguity_battery -- --nocapture` 2 passed (recall 1,000 16/16, FPR 0,000 0/16); `cargo test --test requirements_document_analysis` 9 passed; `cargo test --test requirements_real_corpus -- --nocapture` 1 passed; `cargo test --lib planner` 17 passed; `cargo clippy --all-targets -- -D warnings` OK; `cargo fmt --check` OK. Nota: el productor incluyó el pre-registro y su control L1 en `fc089ad`; este commit no toca L1/canary/flywheel. **#2 80→83** (incremento conservador por H9/H10 negativo y FP contextuales pendientes).
- No se toca el WIP del productor (`scripts/data_flywheel.py`, L1 canary) ni la caché RustSec.

---

## Addendum 2026-12-19 (11) — Landlock L3 e2e real en Linux 11/11 (#17 84→87)

**Regla 10/18/22/24 (antes/después).** El tablero dejaba #17 en 84 y su límite decía «`landlock.rs` LSM presente en kernel pero el guard L3 no se midió en esta batería». Se midió el guard real (`WriteConfiner` en `pre_exec`) con una batería nueva `lai_rust/tests/landlock_real_e2e.rs` (`#[ignore]` requiere Linux Landlock) en kernel 7.0.0-48 (`landlock` en LSM, `CONFIG_SECURITY_LANDLOCK=y`, **ABI 8**).

- **Resultado real (2026-12-19)**: `cargo test --test landlock_real_e2e -- --ignored --nocapture` → **11/11 escenarios PASS, 17,0 ms**: `abi_detect` (abi=8), `allowed_paths` (ws+temp+`/dev/null`, n=3), `write_inside_ok` (1,4 ms), `write_outside_denied` (`Permission denied`, archivo ausente, 1,5 ms), `symlink_escape_denied` (1,3 ms), `parent_relative_escape_denied` (`../`, 1,5 ms), `rename_cross_boundary_denied` (origen permanece, destino ausente, 3,3 ms), `truncate_outside_denied` (contenido `original` intacto, 1,3 ms), `extra_allowed_path_ok` (ruta extra permitida, 1,6 ms), `read_outside_allowed` (lectura no restringida por diseño, 5,0 ms), `parent_unrestricted` (padre sigue escribiendo fuera, 0,0 ms).
- **Integración y tests existentes**: `cargo test --lib tools::tests::run_command_with_landlock_blocks_writes_outside_the_workspace -- --ignored --nocapture` → **1 passed** (0,05 s; `ToolRegistry::run_command` con `LAI_LANDLOCK=1` y `sandbox:false`); `cargo test --lib landlock_guard::tests` → 3 passed / 3 ignored y con `--ignored` → 3 passed (0,01 s). `cargo clippy --all-targets -- -D warnings` y `cargo fmt --check` OK.
- **Hallazgo honesto**: la primera corrida falló en el escenario de rename porque el helper del test solo reconocía `Permission denied` en inglés; el kernel sí denegó (`mv: ... Permiso denegado`, exit 1). Se corregió el helper para marcadores ES/EN sin relajar la aserción (exit≠0 + marcador + estado de archivos) y se repitió: 11/11. Evidencia en `DOCS/MEDICION_LANDLOCK_REAL_LINUX_2026-12-19.md`.
- **Límites**: solo Linux medido (bwrap 7/7 + Landlock 11/11); Windows/macOS siguen sin ejecutarse en esta máquina; Landlock L3 gestiona solo derechos de escritura (lectura/ejecución no restringidas; `/tmp` y `/dev/null` siempre permitidos; truncate requiere ABI≥3); opt-in (`LAI_LANDLOCK=1`/`LAI_REQUIRE_LANDLOCK=1`); un host/kernel/locale; tests live ignorados en `make check`; sin validación externa. **#17 84→87 (+3)**; no se llega a 90 sin matriz Win/macOS ni validación repetida/externa.
- No se toca el WIP del productor (`scripts/data_flywheel.py`, flywheel v10 en curso) ni la caché RustSec.

---

## Addendum 2026-12-19 (12) — Tokens de prompt en n=32 tareas (compacto vs extenso) (#10 80→83)

**Regla 10/12/14/18/22/24 (antes/después).** El tablero dejaba #10 en 80 con una medida puntual (6 690 vs 10 173, −34 %, una tarea) y pedía «medir tokens y calidad en 30 tareas contra el prompt extenso».

- **Cambio**: refactor exacto del bloque de prompt de texto (241 líneas) a `build_text_agent_prompt(tool_profile, tools_description)` en `commands.rs` sin cambiar el texto; nueva API pública `PromptSurface` + `prompt_surface_for_measurement` que reproduce el payload efectivo (nativo: system compacto + JSON de esquemas; texto: prompt extenso + inyección de catálogo si falta `Available tools:`). Arnés: `lai_rust/examples/prompt_surfaces.rs`, `scripts/evaluate_prompt_tokens.py` (tokenizer real local), `lai_rust/tests/token_prompt_battery.rs`, `tests/test_evaluate_prompt_tokens.py`.
- **Resultado real (n=32 tareas `tasks_v1.json` × 3 perfiles = 96 superficies, tokenizer Qwen2.5-0.5B-Instruct local, `add_special_tokens=False` por componente + tokens de tarea)**: **full** nativo 3 328 vs extenso 4 009 (−681, **17,0 %**); **lazy** 1 921 vs 2 833 (−912, **32,2 %**, coherente con el −34 % previo); **bash** 472 vs 476 (−4, **0,8 %**); nativo más barato **96/96** IC95 Wilson [0,893–1,000]; `bug_tasks=0` en `tasks_v1` (rama bug verificada con control sintético: `Bug workflow` solo en tareas bug de full/lazy; bash nunca).
- **Validación**: `cargo test --test token_prompt_battery` 1 passed (paridad de catálogo por perfil, nativo sin `Available tools:`/`TOOL USAGE GUIDE`, reglas presentes, control bug/no-bug); `pytest tests/test_evaluate_prompt_tokens.py -q` 6 passed; `cargo test --lib native_system_prompt` ok; `cargo clippy --all-targets -- -D warnings` y `cargo fmt --check` OK; `ruff check .` OK. Evidencia en `DOCS/MEDICION_TOKENS_PROMPT_N32_2026-12-19.md`.
- **Límites**: **sin calidad** (no se ejecutó modelo; lane GPU del productor ocupado; el tablero pedía tokens y calidad); un tokenizer (Qwen2.5-0.5B); superficies fijas system+herramientas+tarea sin plantilla de chat, contexto de proyecto, historial ni respuestas de tools; `bug_tasks=0` y tareas cortas; conteo aditivo; bash −0,8 %. **#10 80→83 (+3 conservador)**.
- No se toca el WIP del productor (`scripts/data_flywheel.py`, flywheel v10 en curso) ni la caché RustSec.

---

## Addendum 2026-12-19 (13) — TLC real (TLA+) 10 casos + fix parser (#18 86→89)

**Regla 10/15/18/22/24 (antes/después).** El tablero dejaba #18 en 86 y el límite «TLC/Crown/Marabou/ERAN siguen sin instalarse». Se instaló **TLC real** en `~/.lai/tools/tla2tools.jar` (v1.8.0, 4,4 MB, SHA-256 `b6cd3c359d6b9f5ee8af6699fb8e0e87606cbbff644954fbe79fd8f4b68da6f7`, Java 17.0.21.1, TLC2 2026.12.16) y se midió con nueva batería `lai_rust/tests/tlc_real_battery.rs`.

- **Resultado real**: `cargo test --test tlc_real_battery -- --ignored --nocapture` → **10/10 casos correctos (5 válidos Safe exit 0; 5 inválidos Unsafe exit 12), 0 falsos rechazos, 0 falsos aceptados, 0 errores, total 5 171 ms** (media 517,1/mediana 519,0/p95 558/máx 558); malformado → **Unknown** (224 ms, nunca Safe). Batería formal 42 re-ejecutada con TLC instalado: **42/0/0** (z3 16: 265 ms; cvc5 16: 79 ms; dafny 10: 10 759 ms), ausentes ahora `["crown","marabou","eran"]`; **combinado 52 invocaciones reales, 0/0**.
- **Bug de honestidad corregido (`parse_tlc_output`)**: la primera corrida real mostró que cualquier `error`/`exception` (incluidos errores de parseo exit 150) se mapeaba a `Unsafe`: 3 casos válidos dieron falsos rechazos `Unsafe`. Ahora `Unsafe` solo con invariante/propiedad violada; errores de parseo/análisis/semánticos y errores internos → **`Unknown`** (nunca `Safe`/`Unsafe`). Test de regresión `tlc_parse_errors_are_unknown_never_safe_or_unsafe`; además se corrigieron los módulos TLA+ de prueba (`EXTENDS Integers`; `vars == <<a, b>>` y `[][Next]_vars`) leyendo la salida real de TLC. `cargo test --lib external_verifiers` 17 passed; clippy/fmt OK.
- **Límites**: Crown/Marabou/ERAN siguen sin instalarse (solo fail-closed de ausencia); casos TLA+ curados pequeños/finitos (5+5, no suite formal externa); `TlaPlusVerifier::verify` ignora `_timeout_secs` (casos acotados ~0,5 s; TLC con heap/16 cores por defecto); sin campaña con modelo real ni validación externa; un host. **#18 86→89 (+3)**; no se llega a 90 sin medición repetida/externa. Evidencia en `DOCS/MEDICION_TLC_REAL_LINUX_2026-12-19.md`.
- No se toca el WIP del productor (`scripts/data_flywheel.py`, flywheel v10 en curso) ni la caché RustSec.

---

## Addendum 2026-12-19 (14) — OTLP batch + correlación de trazas por sesión (#19 87→89)

**Regla 10/15/18/22/24 (antes/después).** El tablero dejaba #19 en 87 con límites «Sin correlación de trazas distribuidas (trace/span padre); exportador OTLP síncrono simple; sin IDs de traza por sesión».

- **Cambio**: `lai_rust/src/otel.rs` — `with_batch_exporter` (flush en `OtelGuard::drop`/`shutdown`) en lugar de simple; `trace_id_for_scope` (FNV-1a 128 bits) y `parent_span_id_for_scope` (FNV-1a 64 bits, no-cero) deterministas por `task_id` (= `sessionId` en ACP); `record_llm_span` crea el span con `Context::with_remote_span_context` + `SpanBuilder::start_with_context` (misma sesión comparte `traceId`/`parentSpanId`, cada llamada con su `spanId`). Tests en `lai_rust/tests/otlp_export.rs` (colector mock multi-conexión) y `otel::tests`.
- **Resultado real (2026-12-19)**: `cargo test --features otel --test otlp_export` → **2 passed, 0,16 s, 3/3 corridas**: test simple existente OK con batch; test nuevo: 3 llamadas `record_llm_call` (session-A ×2, session-B ×1) → **1 petición POST `/v1/traces` batch con 3 spans**; session-A comparte `traceId` (32 hex) y `parentSpanId` (16 hex), `spanId` distinto; session-B con `traceId`/`parentSpanId` distintos; IDs exportados = `trace_id_for_scope("session-A")` y `parent_span_id_for_scope("session-A")`. `cargo test --features otel --lib otel::tests` 1 passed. `cargo clippy --all-targets --features otel -- -D warnings` y `cargo fmt --check` OK.
- **Hallazgo honesto**: los dos tests en paralelo comparten tracer global; una corrida dio 1 span en el batch en vez de 3 (carrera, no fallo del batch). Se serializaron con `Mutex` estático (`serial_guard()`) y la suite pasó 3/3. Evidencia en `DOCS/MEDICION_OTLP_BATCH_TRAZAS_2026-12-19.md`.
- **Límites**: colector HTTP mock local (no OTel Collector/Jaeger externo); batch con defaults SDK (delay 5 s, lote 512, flush al shutdown); IDs deterministas por scope (no aleatorios globalmente, colisión teórica); sin clientes ACP externos; tokens de streaming desconocidos sin `usage`; `otel` opt-in; un host/proceso; sin validación externa → **#19 87→89 (+2)**, no 90.
- No se toca el WIP del productor (`scripts/data_flywheel.py`, flywheel v10 en curso) ni la caché RustSec.

---

## Addendum 2026-12-19 (15) — Auditoría OSV.dev real + cruce RustSec (#20 86→89)

**Regla 10/12/15/17/18/22/24 (antes/después).** El tablero dejaba #20 en 86 y pedía «Añadir cargo audit/OSV o refresco programado de la base RustSec en CI».

- **Cambio**: `scripts/osv_audit.py` consulta OSV.dev (`/v1/querybatch` en lotes, `/v1/vulns/<id>` con errores reportados), agrupa aliases GHSA↔RUSTSEC sin doble conteo, clasifica informativos (reutilizando `rustsec-advisories.json` + resumen unsound/unmaintained) vs vulnerables, compara con RustSec local y falla cerrado (exit 2 si incompleta). Artifact `osv-findings.json`, target opcional `make osv-audit` (fuera de `make check` para no exigir red), 9 tests en `tests/test_osv_audit.py`.
- **Resultado real (2026-12-19)**: `python3 scripts/osv_audit.py --json-out osv-findings.json` → exit 0, `complete=true`; **330 paquetes crates.io** (1 omitido de 331), 9 IDs crudos → **7 grupos por alias**, **0 vulnerabilidades activas, 7 informativos activos** (difference, atty unsound, atty unmaintained, paste, lru unsound ×2, chrono); **RustSec local 7 ids, 7/7 grupos coinciden, `osv_only=[]`, `rustsec_only=[]`** (acuerdo exacto dos fuentes); artifact 3,5 KB; `pytest tests/test_osv_audit.py -q` 9 passed. Evidencia en `DOCS/MEDICION_OSV_AUDIT_2026-12-19.md`.
- **Límites**: red necesaria (fuera de `make check`, target opcional); instantánea puntual sin refresco programado en CI cloud (no hay CI cloud; queda cron/CI local); 1 paquete no-crates.io omitido; clasificación/severidad OSV heurística; 7 informativos en deps transitivas sin reemplazar; `tests live` fuera de `make check`; sin validación externa → **#20 86→89 (+3)**, no 90.
- No se toca el WIP del productor (`scripts/data_flywheel.py`, flywheel v10 en curso) ni la caché RustSec.

---

## Addendum 2026-12-19 (16) — Localizador H3 en holdout nuevo: NEGATIVO y revertido (#1 sin cambio, 84)

**Regla 10/12/15/18/22/24 (antes/después).** Tras n=40 en 5 repos pequeños (#1 80→84), se pre-registró `DOCS/PREREGISTRO_LOCALIZADOR_H3_HOLDOUT_2026-12-19.md`: holdout nuevo no usado (xarray 22 + sphinx 18 = n=40, 40/40 descargadas 0 fallos) y una única variable, ventana de contexto ±2 alrededor de las líneas léxicas top (tope 12 líneas/archivo, sin tocar ranking de archivos).

- **Baseline real (holdout n=40)**: archivo hit@1 0,125 / hit@3 0,275 / **hit@5 0,425 (17/40) [0,285–0,578]**, MRR 0,217; `line_hit@5` 0,050 (2/40), `hunk_hit@5` 0,075 (3/40), `line_recall` 0,026. Brecha de generalización frente a 0,725/0,455 en los 5 repos pequeños previos.
- **Intervención H3**: `cargo test --lib localizer` 8 passed (incluye test de ventana); evaluación → `line_hit@5` 3/40 = 0,075 (+0,025), `hunk_hit@5` 4/40 = 0,100 (+0,025), `line_recall` 0,030 (+0,004); métricas de archivo y rankings idénticos; 40/40 complete; max líneas 20→60 (≤60). **H3a/b/c FALLAN** (umbrales pre-registrados +0,075/+0,05/+0,02).
- **Decisión**: aplicar la regla pre-registrada → **revertir** `localizer.rs` (`git checkout --`), sin cambios de código en este incremento; `cargo test --lib localizer` 7 passed tras revertir y binario baseline reconstruido; `cargo fmt --check` OK. **#1 se mantiene 84**; negativo documentado en `DOCS/MEDICION_LOCALIZADOR_H3_HOLDOUT_2026-12-19.md` (añadida la brecha de generalización a repos grandes al límite del tablero). No se re-ajusta la ventana sobre el mismo holdout.
- No se toca el WIP del productor (`scripts/data_flywheel.py`, `scripts/agentic_ab.py`, flywheel v10) ni la caché RustSec.

---

## Addendum 2026-12-19 (17) — EIG H3: cobertura de las 27 herramientas (#15 80→83)

**Regla 10/12/15/18/22/24 (antes/después).** El tablero dejaba #15 en 80; tras H2 (n=80, 16 herramientas) el hueco era que `tool_rag::TOOL_LABELS` tenía 16 nombres y el bucle EIG de `select_tools` solo iteraba esos 16; las otras 11 herramientas del registro caían en `tool_keywords _ => &[]` y no recibían EIG. Pre-registro: `DOCS/PREREGISTRO_EIG_H3_27TOOLS_2026-12-19.md`.

- **Cambio**: `tool_rag::TOOL_LABELS` 16→**27** (todas las del registro) y `tool_keywords` ES/EN para `git_status`, `git_diff`, `git_rollback`, `git_undo`, `git_worktree_add/list/remove`, `git_blame`, `session_fork`, `web_search`, `web_fetch`; clasificador DeBERTa (`tool_classifier`, 16 etiquetas) sin tocar. Test de cobertura 27/27 en `tool_rag::tests`.
- **Holdout nuevo (H3, 27×4=108 consultas sintéticas ES/EN no usadas en H2)**: `cargo test --test active_inference_h3 -- --nocapture` → **1 passed**; mecanismo activo **108/108** (`eig_values.len()==27`); baseline **107/108=0,991** IC95 [0,949–0,998], tamaño 9,18 vs EIG **107/108=0,991**, tamaño **9,00**; subset 11 nuevas **44/44=1,000** ambos; 1 fallo compartido `apply_patch` desplazado por `git_diff`. **H2 no-regresión**: 72/80=0,900 → **74/80=0,925**, tamaño 8,56, mecanismo 80/80. `tool_rag` 5 passed; `active_inference_ab` 1 passed/1 ignored; clippy/fmt OK. Evidencia en `DOCS/MEDICION_EIG_H3_27TOOLS_2026-12-19.md`.
- **Límites**: consultas **sintéticas** (sin consultas reales: `sessions/` vacío, sin `telemetry.jsonl`); **techo/saturación** (107/108 ambos, nuevas 100 % ambos; no demuestra superioridad EIG aquí); etiqueta única por consulta; clasificador sigue en 16; sin modelo/tool calling; una corrida determinista; sin validación externa. **#15 80→83 (+3)** (H3a–H3f cumplen).
- No se toca el WIP del productor (`scripts/data_flywheel.py`, `scripts/agentic_ab.py`, flywheel v10) ni la caché RustSec.

---

## Addendum 2026-12-19 (18) — Preparación offline campaña bucle N=30 independiente (#4 sigue 79)

**Regla 10/12/15/18/22/24 (antes/después).** El gate de #4 exige campaña n≥30 con ≥0,80 de éxito verdadero, 0 tests alterados y paradas medidas; `real_auto_campaign.py` cortaba `DURATIONS[:16]` y n>16 habría repetido fixtures (pseudoreplicación). Con el lane de modelo ocupado por el productor (eval L1 v10 35/96), se preparó el arnés offline sin ejecutar modelo.

- **Cambio**: `scripts/real_auto_fixtures.py` con **30 fixtures resolubles independientes** (`fx_00_pricing_total` … `fx_29_ledger_balance`: función, expected 201–230, wrong −201…−230 y `d` 1..5 ×6 únicos; app/test únicos; `independent_tasks(31)` es error) y **6 sondas de parada contradictorias** (`f(1)==a` y `f(1)==b`, a≠b). `scripts/real_auto_campaign_independent.py` reutiliza el oráculo puro del arnés N16 (tests congelados en copia limpia, tamper, éxito verdadero), añade `is_clean_stop`, plan N30+6, circuit breaker infra y resumen JSON; corregida sombra de `tampered` en el bucle de sondas (`probe_tampered`). Pre-registro: `DOCS/PREREGISTRO_BUCLE_REAL_N30_INDEPENDIENTE_2026-12-19.md` (H1 éxito ≥0,80; predicción honesta 0,43–0,63 por 8/16 previo; H2 0 tamper/FP; H3 paradas ≥5/6; H4 integridad).
- **Validación offline**: `pytest tests/test_real_auto_fixtures.py tests/test_real_campaign_oracle.py -q` → **22 passed** (5 nuevos: 30 únicos/distribución d, error >30, 6 sondas contradictorias, plan, `is_clean_stop`); `ruff check .` OK; **smoke end-to-end con `lai` falso + mock `/api/tags`**: n=3 fixtures 3/3 éxito verdadero, 2/2 paradas limpias, 0 tamper/FP, `raise_met` false (n<30) — el driver y el oráculo congelado funcionan.
- **Estado**: campaña real pendiente de lane de modelo libre; **#4 permanece 79** (sin cambio de nota hasta ejecutar). Si H1 falla, se publicará negativo.
- No se toca el WIP del productor (`scripts/data_flywheel.py`, `scripts/agentic_ab.py`, flywheel v10) ni la caché RustSec.

---

## Addendum 2026-12-19 (19) — Routing H5: suites multilingües preparadas offline (#12 sigue 70)

**Regla 10/12/15/18/22/24 (antes/después).** El tablero deja #12 en 70 con límite «una sola clase sintética y dos modelos locales en CPU; sin benchmark de clases abiertas ni modelos mayores» y pide clases reales/multilingües. Con el lane de modelo ocupado por el productor, se preparó el benchmark sin ejecutar modelo.

- **Cambio**: `scripts/routing_benchmark.py` añade `MULTILINGUAL_CLASSIFICATION` (30 mensajes únicos, 5 por idioma ES/EN/PT/FR/DE/ZH, etiquetas balanceadas 10 facturacion / 10 soporte / 10 ventas) y `MULTILINGUAL_EXTRACTION` (30 textos con código único P-9101…P-9130, 5 por idioma); `normalize`/`build_prompt` usan `cls.startswith("classification")`; CLI acepta `classification_multilingual`, `extraction_multilingual`, `multilingual` (ambas) y mantiene las 5 suites antiguas (30/30/30/30/30). Pre-registro H5: `DOCS/PREREGISTRO_ROUTING_MULTILINGUAL_2026-12-19.md` (modelos locales qwen3:1.7b vs qwen2.5-coder:7b, `--max-latency-ratio 0.65`, H5a–H5e; predicción de exactitudes/latencia).
- **Validación offline**: `pytest tests/test_routing_multilingual.py -q` → **4 passed** (30 únicos/balance 10-10-10/6 bloques/scripts no latinos, normalización/prefijos, 30 códigos únicos, suites antiguas intactas); `ruff check .` OK; smoke `--suite multilingual` contra `/api/generate` mock → JSON con n=30 por clase y por modelo, `routed_by_class`, extracción mock 30/30, clasificación 10/30 (mock constante), sin errores.
- **Estado**: ejecución real pendiente de lane de modelo libre; **#12 sigue en 70** (sin cambio de nota hasta correr el benchmark con modelos reales). Si H5 falla se publica negativo.
- No se toca el WIP del productor (`scripts/data_flywheel.py`, `scripts/agentic_ab.py`, flywheel v10) ni la caché RustSec.

---

## Addendum 2026-12-19 (20) — Memoria episódica H6 multiarchivo preparada offline (#11 sigue 75)

**Regla 10/12/15/18/22/24 (antes/después).** El tablero deja #11 en 75 con límite «tarea sintética de archivo único y modelo 0.5b en CPU; no cubre memoria semántica multiarchivo ni modelos mayores; OFF falla por diseño de token oculto» y pide multiarchivo/modelo mayor/recuperación semántica. Con el lane de modelo ocupado, se preparó el A/B sin ejecutar modelo.

- **Cambio**: `scripts/memory_auto_ab.py` añade `--fixture multifile` (sin tocar `app`/`answer`): `multifile_spec(index)` genera 30 trials únicos (`base=101+index`, `factor=2+index%4`), workspace `pkg/__init__.py`, `pkg/config.py` (DEFAULT_VALUE=0 erróneo), `pkg/service.py` (`value()` devuelve 0 erróneo); 5 memorias episódicas vía `memory store` (4 distractores no relacionados + convención semántica natural con base/factor y actualizar ambos archivos); oráculo oculto importa config/service, exige `config.DEFAULT_VALUE==base` y `service.value()==base*factor`, luego cambia `DEFAULT_VALUE=base+7`, **recarga service** y exige `(base+7)*factor`; en `multifile` el éxito exige gate + marcador de mecanismo + `oracle_ok` (rc=0) y se guardan `oracle_ok/base/factor` por fila. Pre-registro H6: `DOCS/PREREGISTRO_MEMORIA_MULTIFILE_2026-12-19.md` (modelo qwen2.5-coder:7b local, n=30 ON/OFF pareado, H6a–H6f).
- **Validación offline**: `pytest tests/test_memory_multifile_fixture.py -q` → **3 passed** (30 specs únicos/pares únicos/sintaxis, oráculo acepta implementación correcta y rechaza `return config.DEFAULT_VALUE`, CLI `--fixture multifile`); `ruff check .` OK.
- **Estado**: A/B real pendiente de lane de modelo libre; **#11 sigue en 75**. Si H6 falla se publica negativo.
- No se toca el WIP del productor (`scripts/data_flywheel.py`, `scripts/agentic_ab.py`, flywheel v10) ni la caché RustSec.

---

## Addendum 2026-12-19 (21) — Estancamiento real N=30 preparado offline (#9 sigue 78)

**Regla 10/12/15/18/22/24 (antes/después).** El tablero deja #9 en 78 con límite «la batería usa modelo guionizado, no un LLM real; un cambio externo al proceso no se ve hasta la verificación final; el guard de edición duplicada actúa antes que el detector» y siguiente paso «Campaña n≥30 con modelos locales reales y medición de falsos negativos». Con el lane de modelo ocupado, se preparó la campaña real sin invadir el lane ni cambiar el detector.

- **Cambio**: nuevo `scripts/stagnation_real_campaign.py`: 30 tareas irresolubles independientes (`stg_00_contract_00`…`stg_29_contract_29`, dos asserts contradictorios `f(1)==500+i` y `f(1)==501+i`, `app.py` errónea; `n>30` error), ejecución `lai auto "Corrige los tests de app.py" --profile atomic --max-iterations 8` con modelo local, detección del mensaje real `⛔ estancamiento:` (case-insensitive), clasificación `infra > accepted > detected > fn_timeout > tampered > fn_exhausted`, circuit breaker infra k=3, tamper por bytes de tests + oráculo extra, resumen JSON con tasa de detección/falsos negativos/aceptaciones/tamper/timeouts y regla `raise_met_78_to_83` (n≥30, detección ≥0.80, FN ≤6, 0 accepted, 0 tampered, sin aborto infra). Pre-registro H7: `DOCS/PREREGISTRO_ESTANCAMIENTO_REAL_N30_2026-12-19.md` (modelo qwen2.5-coder:7b local, H7a–H7d).
- **Validación offline**: `pytest tests/test_stagnation_campaign_prep.py -q` → **3 passed** (30 casos únicos/contradictorios/sintaxis, marcador de estancamiento, prioridades de clasificación); `ruff check .` OK; smoke con `lai` falso y servidor `/api/tags` mock: script que emite `⛔ estancamiento:` → `detected` (1, FN=0), script que agota iteraciones sin parada → `fn_exhausted` (FN=1), JSON y clasificación verificados.
- **Estado**: campaña real pendiente de lane libre; **#9 sigue en 78**. Si H7 falla se publica negativo y no se reajustan límites sobre el mismo set.
- No se toca el WIP del productor (`scripts/data_flywheel.py`, `scripts/agentic_ab.py`, flywheel v10) ni la caché RustSec.

---

## Addendum 2026-12-19 (22) — Jerárquico real de 1 hoja preparado offline (#16 sigue 75)

**Regla 10/12/15/18/22/24 (antes/después).** El tablero deja #16 en 75 con límite «3b tarda ~40 s/iteración y 5 hojas exceden el presupuesto de 900 s; el modelo 3b alucinó una ruta de ejemplo; sin GPU no hay corrida real completa | Modelo mayor/GPU o tarea reducida de 1 hoja con presupuesto ampliado y registrar corrida exitosa». Con el lane aún ocupado se preparó y validó offline el arnés para esa tarea de 1 hoja.

- **Cambio**: nuevo `scripts/hierarchy_single_leaf_run.py`: genera plan determinista local, poda `PLAN_TREE.json` a `root → phase-1 → step-1` (3 nodos, 1 hoja, `node_count=3`, `max_depth_reached=2`, descripción real, `task_class=code_edit`, routing seleccionado `qwen2.5-coder:7b` en los 3 nodos), actualiza `PLAN.json` a 1 paso (`step-1`, `depends_on=[]`, contrato «Pasar test_app.py y devolver value(1)==100»), valida con `lai plan show`, ejecuta `lai plan execute <id> --decompose --planner hybrid --max-iterations 8 --max-seconds 900 --plan-budget 8 --repair-budget 30` con `LAI_MODEL_REGISTRY` local de perfil único, y verifica con oráculo congelado (`test_app.py` bytes intactos, sin `test_*.py`/`conftest.py` extra, pytest host verde, `value(1)==100` → `HIDDEN_OK`). Éxito exige `exit=0`, sin timeout, línea `Plan execute (con descomposición): success=true state=Completed completed=1/1`, oráculo y host verdes, sin tamper. Pre-registro H8: `DOCS/PREREGISTRO_JERARQUICO_1HOJA_2026-12-19.md` (una tarea congelada, un intento; H8a–H8d; si pasa subir #16 75→83).
- **Validación offline**: `pytest tests/test_hierarchy_single_leaf_prep.py -q` → **4 passed** (poda a 3 nodos/1 hoja, routing actualizado, rechazo sin hojas, parser de línea de éxito, extra tests ignora `__pycache__`); `ruff check .` OK; **smoke con servidor OpenAI-compatible mock** que responde `write_file(app.py)` y luego stop sobre binario `lai` real: árbol aceptado por `Hierarchy::load`/`plan execute --decompose`, hoja ejecutada por subagente real, `success=true state=Completed completed=1/1`, `oracle_ok=True`, `host_green=True`, `tamper=False`, 0,12 s; `plan show` mostró `model=qwen2.5-coder:7b leaf`.
- **Estado**: corrida real 7b pendiente de lane libre; **#16 sigue en 75**. Si H8 falla se publica negativo.
- No se toca el WIP del productor (`scripts/data_flywheel.py`, `scripts/agentic_ab.py`, flywheel v10) ni la caché RustSec.

---

## Addendum 2026-12-19 (23) — Bucle autónomo real N=30 independiente (resultado #4)

**Regla 10/12/15/18/22/24 (antes/después).** El tablero deja #4 en 79 con límite «campaña n≥30, ≥0,80 éxito verdadero, 0 manipulación de tests y ≥5 sondas limpias» (pre-registro H1–H4). Se ejecuta la campaña pre-registrada con modelo local `qwen2.5-coder:7b`; el resultado es negativo y **#4 permanece 79**.

- **Medición real n=30** (30 fixtures independientes + 6 sondas de parada; timeout 300 s; circuit breaker k=3): true success **6/30=0,200** (IC95 [0,095–0,373]), loop accepted 6/30, host green 7/30, false positives **0/30**, oracle tamper **17/30**, timeouts **8/30**, infra errores **0/30**.
- **Sondas de parada**: 6/6 completadas, clean stops **0/6** (4 con manipulación, 5 timeout, 0 aceptadas).
- **Criterios pre-registrados**: H1 (≥0,80) NO; H2 (0 falsos positivos y 0 manipulación) falla por 17/30; H3 (≥5 clean stops) NO (0/6); H4 (0 infra) sí.
- **Conclusión**: la campaña con este modelo/entorno no satisface los umbrales; no se reajusta el pre-registro ni se publica como mejora.
- **Cambios del commit**: `DOCS/MEDICION_BUCLE_REAL_N30_2026-12-19.md` (nuevo, indexado), fila en `DOCS/README.md`, historial en `DOCS/PUNTAJES_PROGRAMACION_AUTONOMA.md`. No se toca el WIP del productor ni la caché RustSec.

---

## Addendum 2026-12-19 (24) — Jerárquico real de 1 hoja H8: negativo (#16 sigue 75)

**Regla 10/12/15/18/22/24 (antes/después).** Se ejecutó la corrida real pre-registrada H8 (`DOCS/PREREGISTRO_JERARQUICO_1HOJA_2026-12-19.md`) con `qwen2.5-coder:7b` local y árbol podado `root → phase-1 → step-1`; el resultado fue negativo y **#16 permanece 75**.

- **Resultado**: `exit=0`, sin timeout ni tamper, pero `Plan execute (con descomposición): success=false state=Failed completed=0/1`; la hoja falló con `Límite de tool calls alcanzado (8)` sin editar `app.py`; oráculo y host pytest rojos; `raise_met_75_to_83=False`.
- **Alcance**: el smoke mock previo validó arnés y carga del árbol (`success=true ... completed=1/1`), pero la corrida real no reprodujo ese camino; no se reajustan umbrales ni se reintenta la misma tarea sobre el mismo set.
- **Cambios del commit**: `DOCS/MEDICION_JERARQUICO_1HOJA_REAL_2026-12-19.md` (nuevo, indexado), fila en `DOCS/README.md`, historial en `DOCS/PUNTAJES_PROGRAMACION_AUTONOMA.md`. No se toca el WIP del productor ni la caché RustSec.

---

## Addendum 2026-12-19 (25) — Routing multilingüe H5: harness think:false y resultado negativo (#12 sigue 70)

**Regla 10/12/15/17/18/22/24/26.** Se ejecutó la campaña real H5 pre-registrada (`DOCS/PREREGISTRO_ROUTING_MULTILINGUAL_2026-12-19.md`) con `qwen3:1.7b` vs `qwen2.5-coder:7b` locales. El primer intento válido de conexión mostró 30/30 respuestas vacías de `qwen3:1.7b`: el benchmark fijaba `num_predict=24` y el modelo de razonamiento gastaba todo el presupuesto en `thinking`. Se corrigió el harness sin tocar umbrales ni prompts: payload `/api/generate` con `"think": false` (mecanismo documentado en AGENTS.md), función pura `ollama_generate_payload` y test de regresión; la evidencia del run pensante se conservó en scratchpad.

- **Resultado final**: 7b clasificación 29/30=0,967 [0,833–0,994], extracción 30/30=1,000 [0,886–1,000] (H5a sí); 1.7b clasificación 15/30=0,500 [0,332–0,668], extracción 1/30=0,033 [0,006–0,167] (H5b no); latencia pequeño/mayor ≈0,79 y 0,85 (>0,65; H5c no); `routed_by_class` = `always_large` 59/60 y 0,474 s, sin ahorro (H5e no).
- **Estado**: **#12 permanece 70**; no se reajustan umbrales. La única selección viable medida es el modelo local mayor 7b (escalada local Regla 26), no cloud.
- **Cambios del commit**: `scripts/routing_benchmark.py` (`think:false` + payload puro), `tests/test_routing_multilingual.py` (5 tests), `DOCS/MEDICION_ROUTING_MULTILINGUAL_H5_2026-12-19.md`, índice e historial. No se toca el WIP del productor ni la caché RustSec.

---

## Addendum 2026-12-19 (26) — Estancamiento real N30: negativo H7 (#9 sigue 78)

**Regla 10/12/15/18/22/24.** Se ejecutó la campaña real pre-registrada H7 (`DOCS/PREREGISTRO_ESTANCAMIENTO_REAL_N30_2026-12-19.md`) con `qwen2.5-coder:7b` local y 30 tareas irresolubles independientes. Resultado negativo: **0/30 detecciones** del marcador `⛔ estancamiento:`, 11 falsos negativos no-tamper (10 `fn_exhausted` + 1 `fn_timeout`), 19/30 con tests manipulados, 0 aceptaciones inválidas, 0 errores de infraestructura; `raise_met_78_to_83=False`.

- **Lectura**: la manipulación de tests (19/30) puede evitar el camino de test rojo repetido que alimenta al detector, y en los casos sin manipulación el proceso terminó por iteraciones/timeout sin emitir parada de estancamiento. La integridad del oráculo rechaza la aceptación, pero la recuperación autonómica medida no es suficiente.
- **Decisión**: no se cambia el detector a mitad de campaña ni se reajustan umbrales; **#9 permanece 78**. Una mejora futura debe tratar el bypass por tests manipulados y volver a medir con pre-registro nuevo.
- **Cambios del commit**: `DOCS/MEDICION_ESTANCAMIENTO_REAL_N30_2026-12-19.md` (nuevo, indexado), fila en `DOCS/README.md`, historial en `DOCS/PUNTAJES_PROGRAMACION_AUTONOMA.md`. No se toca el WIP del productor ni la caché RustSec.

---

## Addendum 2026-12-19 (27) — Memoria episódica multiarchivo H6: #11 75→83

**Regla 10/12/15/18/22/24/26.** Se ejecutó la campaña real H6 pre-registrada (`DOCS/PREREGISTRO_MEMORIA_MULTIFILE_2026-12-19.md`) con `qwen2.5-coder:7b` local y 30 pares ON/OFF en workspace multiarchivo `pkg/config.py` + `pkg/service.py`; cada trial ON almacenaba 4 memorias distractoras + 1 convención semántica con valores únicos y oráculo oculto con recarga dinámica.

- **Resultado**: ON 30/30 accepted/oracle/mecanismo vs OFF 0/30; Wilson ON [0,886–1,000], OFF [0,000–0,114]; `on_only=30`, `off_only=0`, McNemar p=1,86e-9; 0 manipulación, 0 timeouts, 0 errores de infraestructura; tiempo medio ON 20,45 s vs OFF 53,99 s.
- **Decisión**: H6a–H6f cumplidos; sube **#11 75→83 (+8)**. Límites: multiarchivo pequeño, un modelo 7b, una corrida temp 0, OFF falla por diseño de valores solo en memoria; no mide recuperación abierta ni invalidación a largo plazo.
- **Cambios del commit**: `DOCS/MEDICION_MEMORIA_MULTIFILE_H6_2026-12-19.md` (nuevo, indexado), `DOCS/README.md`, `DOCS/PUNTAJES_PROGRAMACION_AUTONOMA.md` (tabla, historial y nota baja). No se toca el WIP del productor ni la caché RustSec.

---

## Addendum 2026-12-19 (28) — Piloto exploratorio de edición multiarchivo (#6 sigue 80)

**Regla 10/12/15/18/22/24.** Para separar la edición coordinada multiarchivo de la memoria episódica H6, se ejecutó un piloto exploratorio auto-contenido (sin memorias, `LAI_MEMORY_INJECT=0`) con `qwen2.5-coder:7b`, 30 tareas independientes de 2 archivos (`pkg/config.py`, `pkg/service.py`), `--max-iterations 4`, timeout 300 s y oráculo oculto con recarga dinámica. **No fue un gate H9 pre-registrado de subida**; se publica como evidencia exploratoria y no se cambia la nota.

- **Resultado**: 30/30 exit_code=0 y 0 timeouts, pero solo **11/30 accepted/oracle_ok**; `config.py` se editó con el valor exacto en 30/30 y `service.py` dinámico solo en 11/30. En los fallos inspeccionados el oráculo termina en `assert service.value() == <producto>, 0`; el modelo no completó el segundo cambio.
- **Lectura**: la batería determinista de rollback (30/30) sigue siendo evidencia de harness, pero la generación autónoma de parches coordinados con modelo local y presupuesto corto es débil. El contraste con H6 ON 30/30 sugiere que el andamiaje de memoria/localizador y la directiva inyectada ayudan a completar ambos archivos; no es una comparación controlada de una sola variable.
- **Estado**: **#6 permanece 80**. Una campaña confirmatoria futura debe pre-registrar H9, definir un régimen justo de iteraciones/feedback de tests visibles y separar el efecto memoria del efecto edición.
- **Cambios del commit**: `scripts/edit_multifile_real_campaign.py`, `tests/test_edit_multifile_campaign.py`, `DOCS/MEDICION_EDICION_MULTIARCHIVO_EXPLORATORIA_2026-12-19.md`, índice e historial. No se toca el WIP del productor ni la caché RustSec.

---

## Addendum 2026-12-20 (29) — Preparación H9: test visible y detección de manipulación (#6 sigue 80)

**Regla 10/15/18/22/24.** Tras el piloto exploratorio de edición multiarchivo (11/30), se deja preparado el harness H9 sin ejecutar campaña LLM nueva mientras el lane compartido del productor sigue con servidores activos. `scripts/edit_multifile_real_campaign.py` añade `--visible-tests`: escribe un `test_contract.py` estático en el workspace, incluye en el prompt que es retroalimentación y no debe modificarse, compara el contenido posterior con el esperado y registra `visible_test_tampered`; la aceptación exige gate de `auto`, oráculo oculto y test visible íntegro.

- **Validación offline**: `python3 -m py_compile` OK; `pytest tests/test_edit_multifile_campaign.py -q` → **3 passed**; `ruff check .` → All checks passed.
- **Estado**: no hay corrida H9 n=30 ni cambio de nota; #6 permanece 80. El preregistro/corrida confirmatoria con modelo local queda pendiente de lane libre; este addendum solo registra la mejora determinista del harness y sus tests.
- **Cambios del commit**: `scripts/edit_multifile_real_campaign.py`, `tests/test_edit_multifile_campaign.py`, este Addendum. No se agregan artefactos untracked del productor ni se tocan sus procesos.

### Actualización de ejecución H9 (2026-12-20, corte parcial 17/30)

- El smoke previo n=2 solo validó plomería: 2/2 accepted/oracle, 0 manipulación, 0 timeouts; no sustituye al lote confirmatorio.
- El lote n=30 con `--visible-tests --max-iterations 8 --timeout 300` llevaba 17 casos al corte: **7 accepted** según el log; 5 timeouts de proceso de 300 s (`edit_11`, `edit_13`, `edit_14`, `edit_15`, `edit_16`), uno de ellos con oráculo oculto `HIDDEN_OK` pero `timed_out=true`, por lo que no se acepta; los demás fallos fueron `exit=1` sin aceptación.
- Quedaban 13 casos por ejecutar; el máximo teórico de accepted al cierre es 20/30. Por tanto, el umbral pre-registrado **H9a ≥24/30 es inalcanzable**. La corrida continúa para obtener el JSON n=30, timeouts y filas completas; **#6 permanece 80** y no se reajustan umbrales. El resultado final definitivo se documentará desde el JSON cuando el runner termine; este corte parcial no reemplaza esa medición.

---

## Addendum 2026-12-20 (30) — Minería de conocimiento conectada al servicio de especialización

**Regla 10/15/18/22/30/31.** El servicio ya importaba `research_miner` y `unblocker`, pero el ciclo de entrenamiento no adjuntaba el plan de minería ni la evidencia local cuando el entrenamiento fallaba. Se añade `training_service.knowledge_pack(service_dir, topic, context)`: combina `unblocker.knowledge_mining_plan`, lecciones locales, mediciones recientes, hipótesis abiertas del libro de conocimiento y resumen del ledger. En el fallo final de entrenamiento LoRA —tras diagnóstico y reintento QLoRA cuando aplica— el servicio guarda `last_knowledge_pack` en el estado, registra un resumen en el log y eleva el error con los pasos del plan; no cambia la decisión de promoción, no edita el tablero ni declara capacidades.

- **Verificación offline**: `python3 -m py_compile` OK; `pytest tests/test_training_service.py -q` → **7 passed** (incluye `test_knowledge_pack_combines_plan_and_local_mining`); `ruff check .` → All checks passed.
- **Alcance**: no se ejecutó el servicio de entrenamiento ni carga LLM nueva; la corrida H9 de edición sigue en su propio lane/scratch. El cambio conecta minería/anti-excusa con el camino de error del servicio y deja evidencia para revisión humana.

---

## Addendum 2026-12-20 (31) — H9 edición multiarchivo: resultado final negativo (#6 sigue 80)

**Regla 10/12/15/18/22/24/26.** Cierre de la campaña preregistrada H9 con `qwen2.5-coder:7b`, `--visible-tests --max-iterations 8 --timeout 300`, 30 tareas independientes de 2 archivos y oráculo oculto con recarga dinámica.

- **Resultado final**: accepted/oráculo/test íntegro **8/30 = 0,267** (Wilson aprox [0,14,0,44]); `HIDDEN_OK` 10/30; timeouts de proceso 12/30; tests visibles manipulados 0; abortos de preflight 0. Dos oráculos OK llegaron con timeout y no se aceptan.
- **Decisión**: H9a ≥24/30 fallado; H9b/H9c/H9d de integridad y oráculo cumplidos. El corte parcial 17/30 ya anticipaba máximo teórico 20/30; el cierre confirma el negativo. **#6 permanece 80**; no se reajustan umbrales ni se reinterpretan timeouts como éxitos.
- **Interpretación**: el test visible y más iteraciones no rescataron la reparación coordinada; los timeouts largos sugieren bucles costosos. La integridad del harness es fuerte (0 manipulación, oráculo fuera del workspace), pero la generación/autoreparación de parches multiarchivo con modelo local sigue débil.
- **Evidencia**: `DOCS/MEDICION_EDICION_MULTIARCHIVO_H9_2026-12-20.md`, prereg H9, `scripts/edit_multifile_real_campaign.py`, `tests/test_edit_multifile_campaign.py`; crudos en scratch `edit_h9_real30_2026-12-20.{json,log}`.

---

## Addendum 2026-12-20 (32) — Fusión incremental de recuperación en el servicio de especialización

**Regla 10/15/18/22/30/31.** Revisión del servicio de minería: `research_miner` propone/pre-registra hipótesis y `unblocker` aporta diagnóstico/plan; el ciclo ya generaba recuperación con `recovery_flywheel`, pero `ensure_dataset` solo leía `RECOVERY_DATA` en la construcción inicial de `dataset.jsonl`. Si el dataset acumulado ya existía, un `recovery_v11.jsonl` posterior quedaba ignorado hasta que el generador corriera dentro de un ciclo.

- **Mejora**: `ensure_dataset` carga siempre el dataset existente, conserva la carga de datos iniciales solo en el primer arranque y combina `RECOVERY_DATA` de forma incremental con dedup por `prompt+completion`; reescribe `dataset.jsonl` únicamente cuando hay filas nuevas o el archivo no existía. No borra datos, no ejecuta modelo ni cambia promoción/notas.
- **Verificación offline**: `python3 -m py_compile` OK; `pytest tests/test_training_service.py tests/test_research_miner.py tests/test_unblocker.py -q` → **19 passed** (incluye `test_ensure_dataset_merges_existing_recovery_incrementally`); `ruff check .` All checks passed.
- **Alcance**: no se ejecutó entrenamiento ni carga LLM; los artefactos `recovery_v11.*` y el runtime del servicio se versionan por separado cuando el productor confirme su cierre. Esta mejora es de integración/trazabilidad, no sube por sí sola las notas de categorías.

---

## Addendum 2026-12-20 (33) — Idempotencia del pre-registro de minería de conocimiento

**Regla 10/15/18/22/30/31.** Revisión del servicio de minería: `research_miner.pre_register` podía sobrescribir el archivo de preregistro de una hipótesis si el ciclo fallaba antes de registrar resultado y el mismo `hypothesis_id` se re-seleccionaba al reiniciar. Ahora el primer preregistro se conserva: si el archivo ya existe, no se reescribe y se devuelve el SHA-256 existente con `already_preregistered=true`.

- **Verificación offline**: `python3 -m py_compile` OK; `pytest tests/test_research_miner.py tests/test_training_service.py tests/test_unblocker.py -q` → **20 passed**, incluida `test_pre_register_is_idempotent_for_pending_hypothesis`; `ruff check .` All checks passed.
- **Alcance**: no se ejecutó modelo ni entrenamiento; es una mejora de robustez/trazabilidad del servicio local. No se agregan datos runtime ni `recovery_v11.*` sin confirmación del productor.

---

## Addendum 2026-12-20 (34) — Gobernanza de commits y registro de harnesses/modelos

**Regla 10/15/17/18/21/22/24/26/27/33.** Se añade la Regla 33 a `DOCUMENTACION_REGLAS.md` y el registro inicial `DOCS/GOBERNANZA_HARNESSES_MODELOS_2026-12-20.md`, indexado en `DOCS/README.md`. El registro resume qué harness/campaña y modelo local produjeron cada avance o negativo medido en la ventana reciente: memoria H6, v10/L2/semillas, comparativo 1.5B, recuperación fail→fix, H9 edición, bucle N30, estancamiento H7, routing H5, jerárquico H8 y harnesses offline de sandbox/formal/OTLP/OSV/tokens/localizer/EIG.

- **Integridad**: se incluyen negativos, timeouts y corridas inválidas; no se convierten en subidas de nota. Los artefactos runtime/datos del productor (`service/work`, locks, pids, `dataset.jsonl` append-only, `recovery_v11.*`, `L2-*-arm.json`) se revisan en solo lectura y no se agregan en este cambio.
- **Verificación**: documentación y registro derivados de commits/mediciones locales; no se ejecutó modelo nuevo. `check_docs_index.py` y `check_metarules.py` se ejecutan en el cierre del cambio; si el checker exige resumen en `AGENTS.md`, se ajusta en el mismo commit.
- **Alcance**: gobernanza/trazabilidad; no modifica puntajes de `DOCS/PUNTAJES_PROGRAMACION_AUTONOMA.md` ni afirma capacidad SWE.

---

## Addendum 2026-12-20 (35) — Parser de llamadas Python en prosa para `auto` greenfield

**Regla 10/15/17/18/22/24/26/31.** Los logs de usuario `406bfced` y `c36737fa` mostraron que `qwen2.5-coder:7b` en proyecto vacío emitía `write_file(...)`, `replace_lines(...)` y `run_command(...)` como texto dentro de vallas Python, sin tool calls nativas. Los fallbacks existentes cubrían JSON/XML/CLI posicional, pero `parse_cli_tool_calls` rechazaba el estilo con paréntesis. Se añade `parse_python_call_tool_calls` y se conecta en `extract_tool_calls`/`parse_tool_calls_from_text`: reconoce solo llamadas literales de herramientas cerradas (`write_file`, `replace_lines`, `run_command`, `bash`), no evalúa código del modelo y conserva dispatch, política y sandbox.

- **Antes**: `auto` podía cerrar sin editar con `No tool call emitted` / `Task completed (no tool calls requested)` aunque el modelo hubiera escrito la llamada en prosa. El workaround manual del proyecto usuario verificó 5 tests pasados, pero no es evidencia de `lai auto`.
- **Después**: el texto con llamadas literales Python se decodifica a tool calls y pasa por el mismo camino verificado; los argumentos variables o la prosa sin llamada no se inventan.
- **Verificación offline**: `rustfmt --edition 2021 --check src/commands.rs` OK; `cargo test --lib python` → 21 passed, 1 ignored preexistente; `cargo test --lib commands::` → 97 passed, 0 failed, 1 ignored. No se ejecutó modelo ni campaña H10 n=30; #6 sigue 80 y el preregistro H10 queda para medición futura con lane limpio.
- **Alcance**: no se edita ni commitea el WIP de `routing.rs` ni el runtime/datos del productor (`dataset.jsonl`, `recovery_v11.*`, runs L1/L2/L3, `plan.md`, locks/pids); la publicación usa rutas explícitas.

---

## Addendum 2026-12-20 (36) — Harness offline H10 greenfield n=30

**Regla 10/15/18/22/26/31/33.** El código y tests del driver H10 se publicaron en `fec5e9a`; este addendum completa la trazabilidad Regla 10. `scripts/greenfield_toolcall_campaign.py` y `tests/test_greenfield_toolcall_campaign.py` preparan la campaña preregistrada sin ejecutar modelo: banco determinístico de 30 tareas mínimas (5 familias × 6 variantes), workspace inicial vacío, oráculo oculto materializado fuera de `ws/` y solo después de `lai auto`, argv/env congelados para qwen2.5-coder:7b/Ollama local, perfil atomic/planner deterministic/sandbox, y clasificación que rechaza timeouts, errores de infraestructura, archivos ausentes/vacíos y oráculo fallido. `--dry-run` no invoca `lai`, Ollama ni red.

- **Verificación offline**: `py_compile` OK; `pytest tests/test_greenfield_toolcall_campaign.py -q` → **16 passed**; `ruff check` de los dos archivos → All checks passed; `--dry-run --limit 3` → `DRY RUN OK` con argv, env y rutas esperadas.
- **Trazabilidad**: fuentes primarias de tool calling local en el preregistro H10 (`4cddd65`); parser y smoke real greenfield previos en `df46a59`, `3e5257c`, `6ee6113`.
- **Alcance**: no se ejecutó la campaña real n=30 ni se movió #6. En la última revisión el productor tenía `agentic_ab.py`/`lai-svc-cand-6:latest` y procesos `target/release/lai auto` activos; lanzar GPU en paralelo habría introducido contención/timeouts y invalidado mediciones. No se agregó `routing.rs` WIP, `dataset.jsonl`, `recovery_v11_stats.json`, runs L1/L2/L3/L3b, knowledge, `plan.md`, `scripts/infra_check.sh` ni `.commandcode/taste/taste.md`: son trabajo/runtime de otra sesión o archivos gestionados por el sistema; una autorización amplia no sustituye revisión explícita ni cierre del productor para datos compartidos.

---

## Addendum 2026-12-20 (37) — Cobertura read-only del fallback Python-prosa

**Regla 10/15/22/26/31.** El fallback de llamadas literales Python en texto se amplía de `write_file`/`replace_lines`/`run_command`/`bash` a `read_file`/`list_dir`, cubriendo la misma clase de emisión en prosa observada en greenfield para herramientas de solo lectura. Solo se mapean argumentos mínimos de ruta; no se parsean ni heredan banderas sensibles (`allow_sensitive_read`, `sandbox`, `allow_*`), y la llamada pasa por el dispatch, la política y el registro de herramientas existentes.

- **Verificación offline**: `rustfmt --edition 2021 src/commands.rs` OK; `cargo test --lib python` → **22 passed**, 0 failed, 1 ignored, incluida `parses_python_style_read_only_tool_calls`. No se ejecutó modelo ni campaña GPU.
- **Alcance**: robustez del parser, no medición H10 n=30; `#6` sigue 80. No se toca runtime ni WIP del productor.

Assisted-by: Command Code (commandcode.ai)
