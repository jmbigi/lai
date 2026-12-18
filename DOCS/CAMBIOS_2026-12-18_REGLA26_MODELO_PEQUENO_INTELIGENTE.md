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

Assisted-by: Command Code (commandcode.ai)
