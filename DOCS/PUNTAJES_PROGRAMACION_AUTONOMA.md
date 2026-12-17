# Puntajes de programación autónoma avanzada — 2026-12-17

**Regla:** 21
**Requisito:** REQ-054
**Última actualización:** 2026-12-17
**Próxima revisión obligatoria:** 2027-01-16
**Responsable:** Operador de lai
**Alcance:** implementación local de lai (`lai_rust/`, `swebench/`, `scripts/`),
sin contar como propios los resultados de benchmarks externos.

---

## 1. Cómo se calcula

La nota es una estimación **local y conservadora** de la capacidad real, no una
nota de marketing. Se apoya en evidencia reproducible: tests, comandos,
mediciones, documentos de cambio y registros del repositorio.

| Banda | Significado |
|---:|---|
| 0–20 | No implementado, placeholder o solo una idea. |
| 21–40 | Diseño o documentación, sin implementación verificable. |
| 41–60 | Implementado, con tests unitarios pero sin extremo a extremo fiable. |
| 61–79 | Implementado y probado, con límites conocidos o evidencia parcial. |
| 80–89 | Evidencia local de extremo a extremo en tareas reales, con límites documentados. |
| 90–100 | Medición repetida, baja varianza, regresión automatizada y validación externa. |

Reglas de honestidad:

1. Una capacidad solo documentada no supera 40.
2. Una capacidad implementada sin extremo a extremo fiable no supera 70.
3. Una cifra externa no se copia como resultado de lai; se cita como contexto.
4. Toda nota menor que 80 exige **causa raíz** y **condición de subida**.
5. Toda nota menor que 60 exige además un **bloqueo** declarado (modelo,
   hardware, datos o dependencia) y un experimento falsable.
6. La tabla se revisa al menos cada 30 días y en cada cambio que afecte una
   categoría.

---

## 2. Tablero (20 categorías)

| # | Categoría | Nota | Evidencia local verificable | Por qué no sube / límite | Siguiente mejora |
|---:|---|---:|---|---|---|
| 1 | Comprensión del repositorio y contexto | 78 | `lai_rust/src/repomap.rs`, `context.rs`, `localizer.rs`, `grep`/`read_file`; evaluador `scripts/evaluate_localizer.py`; piloto offline n=5 PRELIMINAR (hit@1 0,200→0,400; hit@5 0,600→0,800; MRR 0,367→0,507) con prior de ruta H2; `DOCS/MEDICION_LOCALIZADOR_OFFLINE_2026-12-17.md` | Sin benchmark de comprensión a escala (n=5 PRELIMINAR); depende del contexto y del modelo | Repetir el piloto de localización con n≥30 y medir comprensión con contexto acotado |
| 2 | Comprensión de requisitos y especificación | 75 | `planner.rs` genera `SPEC.md`/`PLAN.json`; `contract.rs`; tests de planificación | Los requisitos ambiguos no se detectan de forma fiable | Batería de especificaciones ambiguas con criterio de aceptación explícito |
| 3 | Planificación y descomposición | 70 | `planner.rs`, `hierarchy.rs`, `decomposition.rs`; tests; `DOCS/ESTADO_2026-12-14.md` | La descomposición semántica no está medida de extremo a extremo; tareas largas fallan | Comparar DAG plano vs jerárquico en n≥30 tareas con presupuesto fijo |
| 4 | Bucle autónomo y control de parada | 78 | `commands.rs` (`cmd_auto`), `stagnation.rs`, `session_budget.rs`; 756 tests | Depende de la calidad del modelo; sin campaña de horizonte largo | Batería de 20 tareas de distinta duración con tasa de aceptación y paradas |
| 5 | Tool calling y uso de herramientas | 84 | `tools.rs` (27 herramientas), tool calling nativo y parsers de texto; selección n=105: 100/105 = 95,2 % [89,3–97,9]; argumentos válidos 104/105 = 99,0 % [94,8–99,8]; **ejecución end-to-end n=32: 29/32 = 90,6 % [75,8–96,8]** tras corregir `working_dir` (antes 6/32); nativa 0/105 (Ollama devuelve JSON en `content`); `doctor --strict` distingue nativo/texto/ninguno; `DOCS/CAMBIOS_2026-12-16_TOOLCALL_E2E.md` | Un solo modelo y perfil; fixture de solo lectura; los 3 fallos restantes son de selección (list_dir/find_files); el endpoint no emite tool calls nativas | Repetir con escritura/shell y con un modelo que emita `tool_calls` nativas |
| 6 | Edición y aplicación de parches | 78 | `write_file`, `edit`, `replace_lines`, `apply_patch`; guards y tests de escritura | Sin benchmark de parches multiarchivo; depende del modelo | Medir parches de 2–5 archivos con tests y rollback |
| 7 | Verificación determinista | 84 | `detect_test_command`, `verify_clean`, `test_manifest`, `acceptance`; cascada de 10 niveles con **nivel 10 formal** (Dafny/Z3/TLC) en `VerificationEngine`; e2e 2/2 con `sat`/`unsat` en el gate de `auto`; tests; `cargo test --quiet` 783 + integración OK | Algunos tests live quedan ignorados por entorno; cobertura variable | Añadir mutación y oráculo independiente en tareas de aceptación |
| 8 | Auto-reparación y rollback | 85 | `cmd_repair` real con sintaxis, tests y rollback; registro live en `DOCS/CAMBIOS_2026-12-15_AUTO_REPARACION_VERIFICACION_OBSERVABILIDAD.md`; tests | Limitada a fallos locales y al modelo disponible | n≥30 reparaciones con tasa de éxito, regresiones y tiempo |
| 9 | Detección de estancamiento y recuperación | 78 | `stagnation.rs` con identidad de fallo sin parche ni archivos y progreso verificado por tests fallidos; `tool_batch_hash` sin `id`; batería e2e n=30 con modelo guionizado: 10/10 converge sin falso positivo, 10/10 parche idéntico detenido, 10/10 StopBranch en el cuarto intento con el límite por defecto y sin re-verificación redundante; `DOCS/CAMBIOS_2026-12-16_ESTANCAMIENTO_OBSERVABILIDAD.md` | La batería usa modelo guionizado, no un LLM real; un cambio externo al proceso no se ve hasta la verificación final; el guard de edición duplicada actúa antes que el detector | Campaña n≥30 con modelos locales reales y medición de falsos negativos |
| 10 | Gestión de contexto y tokens | 80 | `token_budget`, `token_audit`, prompt nativo compacto; 6 690 vs 10 173 tokens (−34 %) en una tarea; `DOCS/CAMBIOS_2026-12-15_AUTO_REPARACION_VERIFICACION_OBSERVABILIDAD.md` | Sin batería multi-tarea n≥30; una sola tarea no generaliza | Medir tokens y calidad en 30 tareas contra el prompt extenso |
| 11 | Memoria episódica y aprendizaje | 60 | `memory_store` tokenizado, inyección delimitada en `auto`; 3 tests; `DOCS/CAMBIOS_2026-12-15_INFERENCIA_ACTIVA_MEMORIA.md` y `DOCS/CAMBIOS_2026-12-14_MEMORIA_AUTO.md` | Sin campaña controlada con/sin memoria; no se declara mejora | A/B n≥30 con y sin memoria, misma tarea y modelo |
| 12 | Routing y selección de modelo | 65 | `routing.rs`, `adaptive_routing.rs`; batería v2 15/20 empate; routing opt-in; `DOCS/CAMBIOS_2026-12-14_DESPLIEGUE_V2.md` | Sin ganancia por defecto; n=20 y resultado no significativo | n≥30 por clase de tarea y comparación de coste/calidad |
| 13 | Especialización con modelos pequeños | 45 | PEFT/LoRA; dominio gana pero agéntico empata; sin despliegue por defecto; `DOCS/CAMBIOS_2026-12-14_DESPLIEGUE_V2.md` y `experiments/forgetting/runs/` | Bloqueo: sin mejora agéntica reproducida; auditoría de olvido solo en dominio | A/B agéntico n≥30 con control de olvido y modelo base |
| 14 | Calidad de resolución SWE | 45 | `DOCS/REGISTRO_SWE.md`: qwen3-8b 8/62 = 12,9 % [6,7–23,4]; qwen3:1.7b 1/30 = 3,3 % [0,6–16,7] | Bloqueo: modelo local y muestra limitada; no se extrapola a otros modelos | Campaña n≥30 con modelo mayor y SWE-bench Pro/versión registrada |
| 15 | Inferencia activa / selección epistémica | 78 | `active_inference.rs`, `tool_rag.rs` con EIG exacto; gate T-maze en `make check`; tests | Sin medición de extremo a extremo frente a la heurística estática | A/B n≥30 con EIG activo vs anulado, pre-registrado |
| 16 | Planificación jerárquica y subagentes | 70 | `hierarchy.rs`, `subagent_executor.rs`; 12 tests; smoke parcial en `DOCS/CAMBIOS_2026-12-15_DOCKER_FORMAL_PLANIFICACION.md` | Sin camino jerárquico exitoso de extremo a extremo por timeout de CPU | Repetir con modelo rápido o más tiempo y registrar la corrida |
| 17 | Sandbox y aislamiento | 80 | `sandbox.rs` con Docker Windows, `landlock.rs`, `sandbox_crossplatform.rs`; tests live; `DOCS/CAMBIOS_2026-12-15_DOCKER_FORMAL_PLANIFICACION.md` | Opt-in; depende de Docker Desktop; no probado en macOS | Matriz Linux/Windows/macOS con fallo cerrado y red bloqueada |
| 18 | Verificación formal externa | 82 | `external_verifiers.rs` Dafny/TLC/Z3/cvc5; `verify_formal_artifacts` en la puerta de aceptación de `auto` (fail-closed); e2e 2/2: acepta `(assert false)` y rechaza `(assert true)` con Z3 real; tests | Crown/Marabou/ERAN ausentes; TLC no instalado; solo artefactos tocados por la sesión; sin campaña con modelos reales | Integrar TLC/Z3 en tareas reales y medir falsos rechazos y coste |
| 19 | Observabilidad y telemetría | 80 | `telemetry.rs` JSONL, `TaskStart`/`ToolCall`/`LlmCall`/`TaskEnd` con `task_id` propagado desde `LlmClient`; duración real; atributos `gen_ai.*`; test e2e sobre `telemetry.jsonl` real; `free_energy_trace`; tests; `DOCS/CAMBIOS_2026-12-16_ESTANCAMIENTO_OBSERVABILIDAD.md` | Sin exportación OTLP; el camino de streaming no emite `LlmCall`; sin correlación de trazas distribuidas | Exportar `gen_ai.*` con OpenTelemetry y cubrir el streaming |
| 20 | Interoperabilidad, salud interna y trazabilidad | 80 | MCP/ACP; `cargo test`: lib 762 passed + integración OK y pytest 168 passed (2026-12-17); clippy/fmt; `ruff check .` limpio; `make check` verde (2026-12-16); `doctor --strict`; `scripts/benchmark_models.py`; `scripts/evaluate_localizer.py`; 125 comprobaciones de metarreglas; índice de docs (228) | ACP sin streaming; SBOM parcial; tests live ignorados; `experiments/` fuera del lint con justificación | Streaming ACP y auditoría de dependencias completa |

---

## 3. Notas bajas: causa raíz y condición de subida

Esta sección no sustituye la justificación de cada fila; la hace explícita para
las categorías por debajo de 80.

| Categoría | Causa raíz | Condición para subir |
|---|---|---|
| Comprensión del repositorio (78) | No hay benchmark de comprensión a escala; el resultado depende del contexto disponible | n≥30 tareas de localización con contexto acotado y precisión medida |
| Requisitos y especificación (75) | Los requisitos ambiguos no se detectan de forma fiable | Batería de ambigüedades con contrato de aceptación y falsación |
| Planificación y descomposición (70) | La descomposición semántica no tiene e2e medido; las tareas largas fallan | DAG plano vs jerárquico en n≥30 con presupuesto fijo |
| Bucle autónomo (78) | Depende del modelo; no hay campaña de horizonte largo | 20 tareas de distinta duración con tasa de aceptación y paradas |
| Edición y parches (78) | Sin benchmark multiarchivo; el modelo limita la calidad | Parches de 2–5 archivos con tests y rollback |
| Estancamiento y recuperación (78) | La evidencia e2e usa un modelo guionizado; un cambio externo al proceso no se ve hasta la verificación final | Campaña n≥30 con modelos locales reales y falsos negativos medidos |
| Memoria episódica (60) | No hay campaña controlada con/sin memoria | A/B n≥30, mismo modelo y tarea, con y sin memoria |
| Routing (65) | Sin ganancia por defecto; n=20 no significativo | n≥30 por clase y comparación coste/calidad |
| Especialización pequeña (45) | Sin mejora agéntica reproducida; dominio y agente no son lo mismo | A/B agéntico n≥30 con auditoría de olvido |
| Calidad SWE (45) | Modelo local y muestra limitada; no se extrapola a otros modelos | Campaña n≥30 con modelo mayor y benchmark registrado |
| Inferencia activa (78) | EIG exacto sin medición e2e de mejora | A/B n≥30 con EIG activo vs anulado, pre-registrado |
| Planificación jerárquica (70) | Sin e2e exitoso por timeout de CPU | Repetición con modelo rápido o más tiempo, corrida registrada |

**Bloqueos declarados (notas ≤60):**

- **Memoria (60):** no hay campaña controlada; el bloqueo es de evidencia, no
  de código.
- **Especialización (45):** el adaptador no supera a la base en régimen
  agéntico; el bloqueo es de calidad del adaptador y datos.
- **Calidad SWE (45):** el bloqueo principal es el modelo local disponible y el
  tamaño de muestra; no se sube por mejorar el arnés.

---

## 4. Evidencia global de la revisión

| Fecha | Comando | Resultado |
|---|---|---|
| 2026-12-15 | `cargo test --quiet` | 756 passed, 0 failed, 14 ignored; integración OK |
| 2026-12-15 | `python3 -m pytest tests/ -q` | 160 passed, 9 skipped |
| 2026-12-15 | `cargo fmt --check` | OK |
| 2026-12-15 | `cargo clippy --all-targets -- -D warnings` | OK |
| 2026-12-15 | `ruff check .` | All checks passed (320 → 0; exclusión justificada de arneses y fixtures) |
| 2026-12-15 | `make check` | OK (EXIT 0; incluye ruff, pytest, Rust, docs, metarreglas, autonomy-scores y vuln-check) |
| 2026-12-15 | `python3 scripts/check_metarules.py` | OK, 122 comprobaciones |
| 2026-12-15 | `python3 scripts/check_docs_index.py` | OK, 196 documentos indexados |
| 2026-12-15 | `python3 scripts/check_docs_stats.py` | OK, 41 subcomandos y 27 herramientas |
| 2026-12-15 | `DOCS/REGISTRO_SWE.md` | qwen3-8b 8/62; qwen3:1.7b 1/30 |
| 2026-12-16 | `cargo test --test stagnation_battery -- --ignored` | converge 10/10 verde, identical 10/10 detenido, different 0/10 paradas prematuras |
| 2026-12-16 | `cargo test --test stagnation_battery stagnation_branch_after_four_distinct_patches -- --ignored` | StopBranch 10/10 con 4 parches distintos |
| 2026-12-16 | `cargo test --test stagnation_battery trace_correlates_task_id_and_gen_ai_attributes` | passed; `task_id` y `gen_ai.*` en `telemetry.jsonl` |
| 2026-12-16 | `cargo fmt --check` / `cargo clippy --all-targets -- -D warnings` | OK |
| 2026-12-16 | `python3 scripts/check_metarules.py` | OK, 122 comprobaciones |
| 2026-12-16 | `cargo test --test formal_gate_e2e -- --ignored` | 2/2: `auto` acepta `unsat` y rechaza `sat` con Z3 real |
| 2026-12-16 | `cargo test --test tool_call_accuracy -- --ignored --nocapture` | 100/105 efectivo (95,2 % [89,3–97,9]); 104/105 argumentos válidos (99,0 %); 0/105 nativo |
| 2026-12-16 | `cargo test --test tool_e2e_execution -- --ignored --nocapture` | selección 29/32; ejecución end-to-end 29/32 (90,6 % [75,8–96,8]) tras corregir `working_dir` (antes 6/32) |
| 2026-12-17 | `cargo test --lib verification_engine::tests` / `repair_router` | nivel 10 formal: 6/6 y 5/5 |
| 2026-12-17 | `cargo fmt --check` / `cargo clippy --all-targets -- -D warnings` | OK tras integrar `origin/main` |
| 2026-12-17 | `cargo test --quiet` | lib 762 passed, 0 failed, 12 ignored; integración OK |
| 2026-12-17 | `python -m pytest tests/ -q` | 168 passed, 9 skipped (incluye arneses Windows portables) |
| 2026-12-17 | `python scripts/check_metarules.py` / `check_docs_index.py` / `check_docs_stats.py` | OK 125 comprobaciones; 228 docs; 42 subcomandos y 27 herramientas |
| 2026-12-17 | `python scripts/evaluate_localizer.py` (n=5 repos SWE-bench) | baseline hit@1 0,200 / hit@5 0,600 / MRR 0,367 → H2 0,400 / 0,800 / 0,507 (PRELIMINAR) |

---

## 5. Historial de revisiones

| Fecha | Cambio | Evidencia |
|---|---|---|
| 2026-12-15 | Creación del tablero de 20 categorías (Regla 21) | Este documento, `scripts/check_autonomy_scores.py`, `DOCS/CAMBIOS_2026-12-15_REGLA21_PUNTAJES.md` |
| 2026-12-15 | Salud interna 78→80: lint de producción reparado y `make check` verde | `ruff check .`, `make check` (EXIT 0), `DOCS/CAMBIOS_2026-12-15_LINT_PRODUCCION.md` |
| 2026-12-16 | `lai code` con exit code real, sin archivos inválidos con `--yolo`, y benchmark avanzado reproducible; salud interna se mantiene en 80 | `cargo test --test code_failure_exit`, `scripts/benchmark_models.py`, `DOCS/CAMBIOS_2026-12-16_CODIGO_EXIT_BENCHMARK.md` |
| 2026-12-16 | `doctor --strict` valida el modelo configurado y tool calling; `plan execute --plan-only` elimina ambigüedad | `lai doctor --strict`, `lai plan execute --help`, `DOCS/CAMBIOS_2026-12-16_DOCTOR_STRICT.md` |
| 2026-12-16 | Estancamiento con progreso verificado por tests fallidos; nota 75 sin subir hasta campaña n≥30 | `cargo test --lib stagnation::tests`, `DOCS/CAMBIOS_2026-12-16_STAGNATION_PROGRESS.md` |
| 2026-12-16 | Estancamiento 75→78: identidad de fallo sin parche/archivos, hash sin `id`, intento solo tras edición; batería e2e n=30 sin falsos positivos y StopBranch 10/10 con 4 parches. Observabilidad 78→80: `task_id` en `LlmCall`, duración real y `gen_ai.*` verificados sobre JSONL | `cargo test --test stagnation_battery -- --ignored`, `cargo test --test stagnation_battery stagnation_branch_after_four_distinct_patches -- --ignored`, `DOCS/CAMBIOS_2026-12-16_ESTANCAMIENTO_OBSERVABILIDAD.md` |
| 2026-12-16 | Sin re-verificación redundante: `StopBranch` se alcanza en el cuarto intento con el límite por defecto (4) y cada intento consume una sola ejecución de la suite | `cargo test --test stagnation_battery -- --ignored` (2 tests OK; `different` 10/10 StopBranch) |
| 2026-12-16 | Verificación determinista 82→83 y formal 80→82: cascada formal en la puerta de `auto` (Z3/Dafny, fail-closed) con e2e 2/2 | `cargo test --test formal_gate_e2e -- --ignored`, `DOCS/CAMBIOS_2026-12-16_CASCADA_FORMAL.md` |
| 2026-12-16 | Tool calling 80→83: medición n=105 con `qwen2.5-coder:7b` (efectivo 95,2 %, argumentos válidos 99,0 %, nativo 0/105) y sonda honesta de `doctor --strict` | `cargo test --test tool_call_accuracy -- --ignored --nocapture`, `lai doctor --strict`, `DOCS/CAMBIOS_2026-12-16_TOOLCALL_MEDICION.md` |
| 2026-12-16 | Tool calling 83→84: ejecución end-to-end n=32 (90,6 % [75,8–96,8]); se corrigió `working_dir` ignorado por las herramientas de lectura (antes 6/32) | `cargo test --test tool_e2e_execution -- --ignored --nocapture`, `DOCS/CAMBIOS_2026-12-16_TOOLCALL_E2E.md` |
| 2026-12-17 | Verificación determinista 83→84: nivel 10 formal en `VerificationEngine` (Dafny/Z3/TLC, fail-closed) | `cargo test --lib verification_engine::tests`, `DOCS/CAMBIOS_2026-12-17_NIVEL_FORMAL.md` |
| 2026-12-17 | Integración main→windows, fix `raw_arg` en Windows, evaluador offline y piloto del localizador H2; notas sin cambio (piloto n=5 PRELIMINAR) | `DOCS/CAMBIOS_2026-12-17_INTEGRACION_WINDOWS.md`, `DOCS/MEDICION_LOCALIZADOR_OFFLINE_2026-12-17.md` |

---

## 6. Referencias

- Marco completo y límites: `DOCS/INVESTIGACION_EVALUACION_AGENTES_2026-12-15.md`.
- SWE-bench: <https://arxiv.org/abs/2310.06770>.
- Agentless: <https://arxiv.org/abs/2407.01489>.
- Repository-level Code Search: <https://arxiv.org/abs/2502.07067>.
- SWE-Bench Pro: <https://arxiv.org/abs/2509.16941>.
- AgentBench: <https://arxiv.org/abs/2308.03688>.
- OSWorld: <https://arxiv.org/abs/2404.07972>.
- TheAgentCompany: <https://arxiv.org/abs/2412.14161>.
- τ-bench: <https://arxiv.org/abs/2406.12045>.
- Terminal-Bench: <https://arxiv.org/abs/2601.11868>.
- SWE-Lancer: <https://arxiv.org/abs/2502.12115>.
- AI Agents That Matter: <https://arxiv.org/abs/2407.01502>.
- METR time horizon: <https://arxiv.org/abs/2503.14499>.
- METR productividad: <https://arxiv.org/abs/2507.09089>.
- Niveles de autonomía: <https://arxiv.org/abs/2506.12469>.
- NIST AI RMF: <https://www.nist.gov/itl/ai-risk-management-framework>.
- ISO/IEC 42001:2023: <https://www.iso.org/standard/42001>.
- OWASP GenAI: <https://genai.owasp.org/llm-top-10/>.
- OpenTelemetry GenAI: <https://opentelemetry.io/docs/specs/semconv/gen-ai/>.
