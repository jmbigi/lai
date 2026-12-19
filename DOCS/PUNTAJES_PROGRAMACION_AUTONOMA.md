# Puntajes de programación autónoma avanzada — 2026-12-17

**Regla:** 21
**Requisito:** REQ-054
**Última actualización:** 2026-12-19
**Próxima revisión obligatoria:** 2027-01-17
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
| 1 | Comprensión del repositorio y contexto | 80 | `repomap.rs`, `context.rs`, `localizer.rs`, `grep`/`read_file`; evaluador `scripts/evaluate_localizer.py`; **n=30 snapshots reales** (4 repos SWE-bench): hit@5 22/30 = 0,733 [0,556–0,858], MRR 0,433, complete 30/30; cap de prompt 3.500 verificado; `DOCS/MEDICION_LOCALIZADOR_N30_2026-12-17.md` | Muestra de 4 repos pequeños; localización top-5 de archivo, sin embeddings | Ampliar a SWE-bench completo y medir línea/hunk |
| 2 | Comprensión de requisitos y especificación | 80 | `planner.rs` genera `SPEC.md`/`PLAN.json`; `contract.rs`; **lint determinista** `analyze_requirement_text` integrado en SPEC/CLI; batería n=32: recall 1,000 (16/16), FP 0,000, exactitud 1,000; `DOCS/MEDICION_REQUISITOS_AMBIGUEDAD_2026-12-17.md` | Heurística léxica ES/EN; batería escrita por el autor; no comprensión semántica | Validar con especificaciones reales y medir falsos positivos en uso |
| 3 | Planificación y descomposición | 75 | `planner.rs`, `hierarchy.rs`, `decomposition.rs`; **A/B n=30** DAG plano vs jerárquico con presupuesto fijo: 30/30 ambos; jerárquico 240 vs plano 60 peticiones (206,8 s total); 0 fallbacks; `DOCS/MEDICION_PLANIFICACION_AB_2026-12-17.md` | Modelo guionizado; tareas de un archivo, la descomposición semántica con LLM real no está medida | Comparar con modelo real en tareas multiarchivo |
| 4 | Bucle autónomo y control de parada | 79 | `commands.rs` (`cmd_auto`), `stagnation.rs`, `session_budget.rs`; **batería e2e n=20** (16 resolubles 1–5 ediciones: 16/16 verdes; 4 no resolubles: 4/4 parada limpia; 208,7 s); bug real `max_writes_per_file` 3→10 corregido con test; `DOCS/MEDICION_BUCLE_AUTONOMO_2026-12-17.md`; **campaña real n=16 qwen2.5-coder:7b GPU 2026-12-18: 8/16 éxito verdadero = 0,500 [0,280–0,720], 1706 s, 1 timeout 300 s sin edición, 6 exit=1; 9 aceptaciones de arnés pero 1 inválida (agente reescribió test_app.py con prueba anidada vacía que no ejecuta los asserts -999; app.py sin cambio; el guard `edited` la excluyó y el pytest de host corrió el test manipulado); `DOCS/MEDICION_BUCLE_REAL_N16_2026-12-18.md`** | La campaña real ya existe y es negativa para subir: la batería guionizada n=20 (16/16 + 4/4 paradas) mide el arnés, pero el LLM+arnés real se atora en parches d≥2 (replace_lines/indentación), tiene una espera sin edición y una aceptación con test manipulado; el límite no es endpoint ni modelo mayor (14b tampoco limpió el árbol jerárquico), sino fiabilidad de edición y un oráculo de aceptación que no congela los tests | No subir a 80 sin campaña n≥30 con tasa ≥0,80, 0 aceptaciones con tests alterados y paradas medidas; antes: oráculo inmutable con tests congelados/copia limpia (verify_clean/test_manifest), write_file completo para perfiles pequeños, timeout de inactividad y memoria/especialización (Regla 26); `DOCS/PREREGISTRO_BUCLE_REAL_N16_2026-12-18.md` |
| 5 | Tool calling y uso de herramientas | 84 | `tools.rs` (27 herramientas), tool calling nativo y parsers de texto; selección n=105: 100/105 = 95,2 % [89,3–97,9]; argumentos válidos 104/105 = 99,0 % [94,8–99,8]; **ejecución end-to-end n=32: 29/32 = 90,6 % [75,8–96,8]** tras corregir `working_dir` (antes 6/32); nativa 0/105 (Ollama devuelve JSON en `content`); `doctor --strict` distingue nativo/texto/ninguno; `DOCS/CAMBIOS_2026-12-16_TOOLCALL_E2E.md` | Un solo modelo y perfil; fixture de solo lectura; los 3 fallos restantes son de selección (list_dir/find_files); el endpoint no emite tool calls nativas | Repetir con escritura/shell y con un modelo que emita `tool_calls` nativas |
| 6 | Edición y aplicación de parches | 80 | `write_file`, `edit`, `replace_lines`, `apply_patch`; **batería multiarchivo n=30** (2–5 archivos; 5 patrones) con tests y rollback SHA-256 exacto: 30/30 en 15,17 s; `DOCS/MEDICION_MULTIARCHIVO_ROLLBACK_2026-12-17.md` | Evidencia determinista sin LLM real; fixtures Python pequeños; el modelo limita la calidad del parche | Medir parches generados por modelo en 2–5 archivos |
| 7 | Verificación determinista | 87 | `detect_test_command`, `verify_clean`, `test_manifest`, `acceptance`; cascada de 10 niveles con **nivel 10 formal** (Dafny/Z3/TLC) en `VerificationEngine`; e2e 2/2 con `sat`/`unsat` en el gate de `auto`; tests; `cargo test --quiet` 783 + integración OK; **mutación + oráculo independiente en la puerta de aceptación (verificado en main 2026-12-19)**: `oracle_tampered`/`oracle_integrity_ok`/`accepted_but_invalid` en `test_manifest.rs` (detectan bytes de test/oráculo cambiados y archivos extra como `conftest.py`/`test_extra.py`), `AutoEvidence.oracle_integrity_ok` y gate fail-closed en `decide_auto` (`acceptance.rs:277` rechaza `Some(false)`; `commands.rs:4469-4512` calcula la integridad y conserva el veredicto para memoria); el verde con test manipulado de la tarea 11 (prueba vacía/reescrita, campaña real n=16) se clasifica `wrong_but_valid` y se rechaza; `None` = sin framework o puerta fuerte `--verify`/`verify-clean` con oráculo congelado (no se inventa rechazo); tests: 5 oracle + 9 acceptance + 14 Python = 27 verdes (`6ffaa60`, `346381f`, `0591bd2`) | Algunos tests live quedan ignorados por entorno; el fail-closed cubre el modo simple de `auto`; la integración e2e de `verify-clean` en worktree limpio/manifiesto congelado con política `allow_new_tests` sigue en la rama aislada `feat/oracle-integrity-auto` (`ad82727`, PR); las mutaciones cubren manipulación de tests/manifiesto y oráculos extra (una clase de fallo real), no una campaña amplia de mutantes; sin validación externa | Campaña de mutación repetida sobre tareas reales de aceptación con kill rate/supervivientes, integración e2e de verify-clean en `auto` y oráculo independiente a escala; no sube a 90 sin medición repetida de baja varianza, regresión automatizada y validación externa |
| 8 | Auto-reparación y rollback | 85 | `cmd_repair` real con sintaxis, tests y rollback; registro live en `DOCS/CAMBIOS_2026-12-15_AUTO_REPARACION_VERIFICACION_OBSERVABILIDAD.md`; tests | Limitada a fallos locales y al modelo disponible | n≥30 reparaciones con tasa de éxito, regresiones y tiempo |
| 9 | Detección de estancamiento y recuperación | 78 | `stagnation.rs` con identidad de fallo sin parche ni archivos y progreso verificado por tests fallidos; `tool_batch_hash` sin `id`; batería e2e n=30 con modelo guionizado: 10/10 converge sin falso positivo, 10/10 parche idéntico detenido, 10/10 StopBranch en el cuarto intento con el límite por defecto y sin re-verificación redundante; `DOCS/CAMBIOS_2026-12-16_ESTANCAMIENTO_OBSERVABILIDAD.md` | La batería usa modelo guionizado, no un LLM real; un cambio externo al proceso no se ve hasta la verificación final; el guard de edición duplicada actúa antes que el detector | Campaña n≥30 con modelos locales reales y medición de falsos negativos |
| 10 | Gestión de contexto y tokens | 80 | `token_budget`, `token_audit`, prompt nativo compacto; 6 690 vs 10 173 tokens (−34 %) en una tarea; `DOCS/CAMBIOS_2026-12-15_AUTO_REPARACION_VERIFICACION_OBSERVABILIDAD.md` | Sin batería multi-tarea n≥30; una sola tarea no generaliza | Medir tokens y calidad en 30 tareas contra el prompt extenso |
| 11 | Memoria episódica y aprendizaje | 75 | `memory_store` tokenizado, inyección delimitada en `auto`; **bug SQL corregido**; retrieval n=32 Recall@3 0/32→32/32, MRR 0→1,000; **A/B real `auto` v2 n=30** (`answer.txt`, qwen2.5-coder:0.5b, temp 0, max_iter 2): ON 30/30 [0,886–1,000] vs OFF 0/30 [0–0,114], McNemar p=1,86e-9, on_only=30/off_only=0, mecanismo 30/30 vs 0/30, ~23 s/ensayo; reparación de `path`, alias `new_string→new_content` y comillas Windows `cmd /S /C`; `DOCS/MEDICION_MEMORIA_AUTO_V2_2026-12-17.md`, `DOCS/PREREGISTRO_MEMORIA_AUTO_V2_2026-12-17.md` | Una tarea sintética de archivo único y modelo 0.5b en CPU; no cubre memoria semántica multiarchivo ni modelos mayores; OFF falla por diseño de token oculto | Repetir con tareas multiarchivo/modelo mayor y medir recuperación semántica; no subir a 80 sin e2e variado |
| 12 | Routing y selección de modelo | 70 | `routing.rs`, `adaptive_routing.rs`; **tres niveles medidos con el mismo arnés (2026-12-18): 0,5B 9 %, qwen3:1.7b 88 %, 7b 97 %** (compuerta de calidad justificada con datos, no solo H4); batería v2 15/20 empate; routing opt-in; `DOCS/CAMBIOS_2026-12-14_DESPLIEGUE_V2.md`; **benchmark real n=30 por clase**: 0.5b vs 3b Classification 3/30 vs 21/30, CodeReview 15/30 vs 26/30, Extraction 19/30 vs 30/30; **H4** 1.5b vs 3b en extracción disjunta nueva: 29/30 vs 30/30 (Δ0,033 ≤0,05) y latencia 0,90 s vs 2,08 s (0,433× ≤0,65×) confirmada; H1/H2/H3 refutadas; **compuerta `min_measured_success_rate`** en `measured_small_substitute` (default 0.60, `LAI_ROUTE_MIN_SUCCESS_RATE`) con tests; `DOCS/MEDICION_ROUTING_REAL_2026-12-17.md`, `DOCS/CAMBIOS_2026-12-17_ROUTING_CALIDAD_MEDIDA.md` | Una sola clase sintética y dos modelos locales en CPU; la compuerta solo actúa con `LAI_ROUTE_SMALL=1`; sin benchmark de clases abiertas ni modelos mayores | Repetir H4 en clases reales/multilingües y activar la compuerta en el routing por defecto tras auditoría |
| 13 | Especialización con modelos pequeños | 55 | PEFT/LoRA; dominio gana pero agéntico no; **escalera medida con el mismo arnés (2026-12-18)**: 0,5B 2–3/32 · **`qwen3:1.7b` (≤3B) 28/32** [72,0–95,6] · 7b 31/32; canario 0–1/16 · **12/16** [55,6–91,7] · 14/16; el techo es el modelo, no el arnés, y hay base ≤3B viable para especializar (`DOCS/MEDICION_ESCALADA_7B_2026-12-18.md`, `DOCS/MEDICION_BASE_1_7B_2026-12-18.md`); **A/B agéntico n=32 pre-registrado (2026-12-18)**: base 3/32 [3,2–24,2] vs v2 3/32 (repetición instrumentada: 3/32 vs 2/32), McNemar p=1,0, 0 falsos positivos; **sin potencia** para el margen −10 pp (4-5 discordancias; MDE no alcanzable, n*=51, q=0,63); **canario de familias nuevas n=16 PRELIMINAR: base 0/16 vs v2 1/16**; el adaptador **cuadruplica las mutaciones válidas** (66,7 % vs 17,2 % en canario; 47,1 % vs 21,1 % en v1) y su p95 baja 5× (28,8 s vs 144,5 s) **sin cerrar más tareas**; gate de preflight con aborto barato y tests; `DOCS/MEDICION_AGENTICO_AB_N32_2026-12-18.md`, `DOCS/MEDICION_AGENTIC_CANARY_2026-12-18.md`, `scripts/paired_power.py`, `experiments/agentic_ab/` | **Subida 45→50 (2026-12-18)**: mejora de *fiabilidad de acción* replicada — mutaciones válidas del adaptado 47–67 % vs base 14–21 %, Fisher p=0,0032 / 9,2e-07 / 0,0043 / 3,1e-04 / 0,034 en 5 corridas (llamadas agrupadas por tarea: p orientativo, no independiente) y p95 5× menor; **canario v2 (tercer set): 51,2 % vs 30,0 %, Fisher p=0,071 — no cruza α, no se sube a 55** (`DOCS/MEDICION_AGENTIC_CANARY_V2_2026-12-18.md`). **Flywheel (2026-12-19): profesor 7b local genera 58/60 trayectorias verificadas; el alumno 0,5B pasa de 2/32 a 11/32, McNemar p=0,0039, con 64,4 % de mutaciones válidas y p95 30 s vs 180 s** (`DOCS/MEDICION_FLYWHEEL_V7_2026-12-19.md`). **Flywheel amplio v8: 107/120 verificadas; 13/32 (p=0,00098) y canario v2 5/16; canario v3 (familias nuevas) 2/16, McNemar p=0,5 y mutaciones p=0,235 → sin transferencia significativa, la nota no pasa de 55** (`DOCS/MEDICION_FLYWHEEL_V8_2026-12-19.md`). **No** mejora el cierre (0–9 % ambos): **bloqueo** de corrección semántica, no pasa de 60 | Convertir las mutaciones válidas en tareas resueltas: reparación guiada determinista, pareada y con n≥51 (MDE ≤10 pp) 
| 14 | Calidad de resolución SWE | 45 | `DOCS/REGISTRO_SWE.md`: qwen3-8b 8/62 = 12,9 % [6,7–23,4]; qwen3:1.7b 1/30 = 3,3 % [0,6–16,7]; **refinador determinista n=32 (2026-12-18)**: baseline 5/32 vs refinado 5/32, 0 discordancias, rechaza 2/32 parches que tocan tests; un `render()` con marcador de fin de archivo provocó `apply_failed` y se corrigió conservando el original; `DOCS/PREREGISTRO_SWE_REFINADOR_N32_2026-12-18.md`, `DOCS/MEDICION_SWE_REFINADOR_N32_2026-12-18.md` | Bloqueo: capacidad de generación del modelo local y muestra limitada; el refinador es higiene, no resolución; no se extrapola a otros modelos ni benchmarks | Localización + generación guiada por verificador con oráculo auditado (mutation testing) o escalada local mayor registrada |
| 15 | Inferencia activa / selección epistémica | 80 | `active_inference.rs`, `tool_rag.rs` con EIG exacto; gate T-maze en `make check`; **H1 falsada** en dev n=80 (47/80 vs 59/80); **H2 pre-registrada y confirmada en holdout n=80**: top-5 por `relevancia + 0,25·EIG` 75/80=0,938 vs baseline 73/80=0,912, tamaño medio 8,43 vs 8,75, mecanismo activo 80/80; `DOCS/MEDICION_EIG_H2_2026-12-17.md` | Prompts sintéticos; selección sobre 16 herramientas, no tool calling del LLM | Validar con consultas reales y más herramientas |
| 16 | Planificación jerárquica y subagentes | 75 | `hierarchy.rs`, `subagent_executor.rs`; **e2e guionizado n=10**: 10/10 completados sin fallback, tests verdes; hoja fallida sin éxito falso ni corrupción; 30,9 s; `DOCS/MEDICION_JERARQUICO_E2E_2026-12-17.md`; **corrida real 3b**: SPEC/PLAN y árbol 10 nodos/5 hojas activados (`Routing SPEC/PLAN`, `Ejecutando el árbol jerárquico`), detenida a 285,86 s sin completar (app.py sin cambio, archivo placeholder `path/to/your/file.rs`, tests rojos, sin `PLAN_STATUS:`); `DOCS/MEDICION_JERARQUICO_REAL_2026-12-17.md` | Bloqueo CPU: 3b tarda ~40 s/iteración y 5 hojas exceden el presupuesto de 900 s; el modelo 3b alucinó una ruta de ejemplo; sin GPU no hay corrida real completa | Modelo mayor/GPU o tarea reducida de 1 hoja con presupuesto ampliado y registrar corrida exitosa |
| 17 | Sandbox y aislamiento | 80 | `sandbox.rs` con Docker Windows, `landlock.rs`, `sandbox_crossplatform.rs`; tests live; `DOCS/CAMBIOS_2026-12-15_DOCKER_FORMAL_PLANIFICACION.md` | Opt-in; depende de Docker Desktop; no probado en macOS | Matriz Linux/Windows/macOS con fallo cerrado y red bloqueada |
| 18 | Verificación formal externa | 86 | `external_verifiers.rs` Dafny/TLC/Z3/cvc5; `verify_formal_artifacts` en la puerta de aceptación de `auto` (fail-closed); e2e 2/2: acepta `(assert false)` y rechaza `(assert true)` con Z3 real; tests; **batería formal real (2026-12-19)**: 42 invocaciones reales — SMT-LIB 8+8 válidos/inválidos para `z3` y `cvc5`, Dafny 5+5 (`dafny verify`); **0 falsos rechazos, 0 falsos aceptados, 0 errores**; coste z3 n=16 total 348 ms/media 21,8/mediana 21,0/p95 38,0, cvc5 n=16 94 ms/5,9/6,0/7,0, dafny n=10 14 717 ms/1 471,7/1 469,5/1 589,0; malformados SMT-LIB → `unknown` (nunca `Safe`); fail-closed verificado con `tlc`/`crown`/`marabou`/`eran` ausentes (`run_external_verification` → Err) y `LAI_Z3_BIN` inexistente → `BinaryNotFound`; **fix `CrownVerifier`/`EranVerifier::is_available`**: ahora exigen su script (`alpha_beta_crown.py`/`eran.py` vía `CROWN_PATH`/`ERAN_PATH` o búsqueda), antes bastaba `python3`; `tests/formal_verifier_battery.rs` (3 tests: forma, fail-closed, batería 42) y `crown_and_eran_require_their_script_not_just_python3`; `cargo test --lib external_verifiers` 16 passed; `cargo clippy --all-targets -- -D warnings` OK; `cargo fmt --check` OK; `DOCS/MEDICION_VERIFICACION_FORMAL_BATERIA_2026-12-19.md` | TLC/Crown/Marabou/ERAN siguen sin instalarse (solo fail-closed verificado); batería curada de artefactos pequeños (no suites formales externas); la puerta `auto` conserva e2e 2/2 Z3 sin campaña con modelos reales; timings dependientes de máquina; sin validación externa | Instalar TLC/Crown/Marabou/ERAN y repetir sobre tareas/benchmarks formales reales con modelo real midiendo coste y falsos rechazos a escala |
| 19 | Observabilidad y telemetría | 87 | `telemetry.rs` JSONL, `TaskStart`/`ToolCall`/`LlmCall`/`TaskEnd` con `task_id` propagado desde `LlmClient`; duración real; atributos `gen_ai.*`; test e2e sobre `telemetry.jsonl` real; `free_energy_trace`; **OTLP/HTTP JSON de `gen_ai.*`** con span cliente `chat <modelo>` y test contra colector mock (`tests/otlp_export.rs`, `--features otel`); **streaming SSE real en `lai auto --streaming`** con ensamblado de `tool_calls`, `usage` y `LlmCall` verificado en `tests/streaming_telemetry.rs` + `tests/streaming_auto_test.rs`; `DOCS/CAMBIOS_2026-12-17_OTLP_STREAMING.md`; **ACP streaming real (2026-12-19, verificado en main)**: notificaciones `session/update` (`agent_message_chunk`) emitidas desde `LlmClient::chat_with_native_tools_streaming` en `session/prompt` (`acp_server.rs`: `run()` con `mpsc`+`select!`, `session_update_notification`, `handle_session_prompt_with_base_url_and_sink`), `task_id=sessionId` para correlación en `telemetry.jsonl` (`LlmCall`), tests `session_update_notification_has_acp_shape` + `session_prompt_streaming_emits_session_updates_and_returns_real_usage` (mock SSE local: `stream:true`, deltas "Hola mundo", `usage` 42/7/49, `stopReason=end_turn`, sesión actualizada); `cargo test --lib` 813 passed / 0 failed / 15 ignored, `cargo clippy --all-targets -- -D warnings` OK, `cargo fmt --check` OK | Sin correlación de trazas distribuidas (trace/span padre); exportador OTLP síncrono simple validado con colector mock; tokens de streaming desconocidos si el servidor no envía `usage`; sin prueba con clientes ACP externos | Exportación batch/correlación de trazas con colector real e IDs de traza por sesión |
| 20 | Interoperabilidad, salud interna y trazabilidad | 86 | MCP/ACP (ACP streaming `session/update` real en `a8a6b63`); `cargo test --lib` 813 passed / 0 failed / 15 ignored; `cargo clippy --all-targets -- -D warnings` OK; `cargo fmt --check` OK; `ruff check .` limpio; `make vuln-check` OK; `doctor --strict`; `scripts/benchmark_models.py`; `scripts/evaluate_localizer.py`; `scripts/fetch_localizer_corpus.py`; 126 comprobaciones de metarreglas; índice de docs (326 docs indexados / 376 enlaces); **auditoría de dependencias completa y honesta (2026-12-19)**: `scripts/rustsec_audit.py` (semver real patched/unaffected, pre-release, comparadores compuestos; formato TOML real de RustSec) + `scripts/check_vulns.py` (todas las **331** dependencias de `cargo metadata --offline`; RustSec advisory-db local en `.lai/rustsec-advisory-db` gitignored/clonable; salida 0/1/2 sin falso limpio; **0 vulnerabilidades**, **7 avisos informativos**: atty/lru unsound y atty/chrono/difference/paste unmaintained) + `scripts/generate_sbom.py` refrescado (**SBOM CycloneDX 1.5 con 331 componentes**, `cargo-metadata-full.json` 331 paquetes, `vulnerability-findings.json`/`rustsec-advisories.json` con 7 informativos); 36 tests nuevos (`tests/test_rustsec_audit.py`) | Tests live quedan ignorados por entorno; `experiments/` fuera del lint con justificación; auditoría sobre instantánea local de RustSec (sin binario `cargo-audit`), no filtra `[affected]` por SO/arquitectura; 7 avisos informativos en dependencias transitivas; sin validación externa | Añadir `cargo audit`/OSV o refresco programado de la base RustSec en CI; revisar/reemplazar dependencias informativas (atty, chrono, difference, lru, paste); cubrir tests live en CI |

---

## 3. Notas bajas: causa raíz y condición de subida

Esta sección no sustituye la justificación de cada fila; la hace explícita para
las categorías por debajo de 80.

| Categoría | Causa raíz | Condición para subir |
|---|---|---|
| Planificación y descomposición (75) | A/B guionizado OK; falta descomposición semántica con LLM real en tareas multiarchivo | Corrida con modelo real y registrar n/tiempo/calidad |
| Bucle autónomo (79) | Campaña real n=16 con 7b (2026-12-18): 8/16=0,500 [0,280–0,720], lejos del 0,80 pre-registrado; 1 timeout sin edición, 6 parches no convergentes y 1 aceptación inválida por test reescrito a prueba vacía; el límite es fiabilidad de edición y oráculo, no endpoint ni tamaño | Campaña n≥30 con oráculo de tests congelados/copia limpia, write_file completo, timeout de inactividad y tasa ≥0,80; sin eso no sube a 80 |
| Estancamiento y recuperación (78) | La evidencia e2e usa un modelo guionizado; un cambio externo al proceso no se ve hasta la verificación final | Campaña n≥30 con modelos locales reales y falsos negativos medidos |
| Memoria episódica (75) | A/B v2 n=30 cumplido: ON 30/30 vs OFF 0/30; límite: tarea sintética de archivo único y 0.5b en CPU | Multiarchivo, memoria semántica y modelo mayor; no subir a 80 sin e2e variado |
| Routing (70) | H4 confirma 1.5b vs 3b en extracción (29/30 vs 30/30; 0,433× latencia) y hay compuerta de calidad medida, pero una sola clase sintética en CPU y compuerta opt-in | Repetir en clases reales/multilingües y activar compuerta por defecto tras auditoría |
| Especialización pequeña (55) | El flywheel local (profesor 7b → alumno 0,5B, solo trayectorias verificadas) sube el cierre 2/32 → 11/32 (p=0,0039) con 6,4× menos coste, pero **no transfiere** a familias nuevas (canario v2 0/16) | Repetir el flywheel con familias diversas y medir transferencia (MDE ≤10 pp, n≥51); sin transferencia no se pasa de 60 |
| Calidad SWE (45) | Capacidad de generación del modelo local y muestra limitada; el refinador determinista n=32 empata 5/32 y solo aporta higiene (rechaza 2/32 que tocan tests) | Localización + generación guiada por verificador con oráculo auditado, o escalada local mayor registrada |
| Planificación jerárquica (75) | E2E guionizado OK (n=10); corrida real 3b CPU sin completar (285,86 s) y reintentos 7b/14b en GPU (2026-12-18): el árbol activa pero la hoja de edición agota tool calls y el fallback clásico recupera; el cuello es el mecanismo (sobre-descomposición, presupuesto, protocolo de parche), no el tamaño | Corrida limpia del árbol (sin fallback) con tarea reducida/1 hoja y oráculo de tests congelados, o mejora determinista del mecanismo validada con modelo real; registrar n/tiempo |

**Bloqueos declarados (notas ≤60):**

- **Especialización (55):** el flywheel con profesor local verificado sí mejora
  el cierre en las familias entrenadas (2/32 → 11/32, McNemar p=0,0039; 64,4 %
  de mutaciones válidas; p95 30 s vs 180 s) y no empeora en el canario. **No
  pasa de 60** porque no hay transferencia a familias nuevas (canario v2 0/16)
  y el techo del 0,5B sigue: el bloqueo es la generalización fuera de familia.
- **Calidad SWE (45):** el bloqueo principal es la capacidad de generación del
  modelo local y el tamaño de muestra; el refinador determinista n=32 empata
  5/32 y solo aporta higiene (rechaza 2/32 que tocan tests). No se sube por
  mejorar el arnés.

**Fase B (2026-12-17):** inicialmente sin Ollama/llama.cpp; después se
inició Ollama local con modelos instalados. Smoke real con
`qwen2.5-coder:1.5b`: 89,2 s, 4 iteraciones y test en rojo en una tarea simple.
Con Ollama caliente se ejecutó el benchmark real de routing n=30 por clase
(0.5b vs 3b): H1 (Classification/CodeReview) y H2 (Extraction) **refutadas**;
el pequeño queda muy por debajo (3/30 y 15/30 vs 21/30 y 26/30; 19/30 vs 30/30)
y no hay ahorro con paridad. El piloto A/B de memoria en `auto` activa el
mecanismo (ON 2/2, OFF 0/2) pero 0/1 aceptación porque 0.5b/1.5b omiten `path`
en `replace_lines`; no se ejecutó el n=30 oficial. Las categorías que exigen
modelo real (9, 11 A/B, 12, 16 real, 13, 14) no cambiaron su nota por modelos
(ver `DOCS/MEDICION_ROUTING_REAL_2026-12-17.md` y
`DOCS/MEDICION_MEMORIA_AUTO_PILOTO_2026-12-17.md`).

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
| 2026-12-17 | `cargo test --quiet` (ronda WP1–WP7) | lib 764 passed, 0 failed, 12 ignored; integración y nuevos targets OK; clippy `-D warnings` OK |
| 2026-12-17 | `python -m pytest tests/ -q` | 168 passed, 9 skipped (incluye arneses Windows portables) |
| 2026-12-17 | `python scripts/check_metarules.py` / `check_docs_index.py` / `check_docs_stats.py` | OK 125 comprobaciones; 228 docs; 42 subcomandos y 27 herramientas |
| 2026-12-17 | `python scripts/evaluate_localizer.py` (n=5 repos SWE-bench) | baseline hit@1 0,200 / hit@5 0,600 / MRR 0,367 → H2 0,400 / 0,800 / 0,507 (PRELIMINAR) |
| 2026-12-17 | `cargo test --test requirements_ambiguity_battery` | n=32: recall 1,000 (16/16), FP 0/16, exactitud 1,000 |
| 2026-12-17 | `cargo test --test multi_file_patch_battery` | n=30: 30/30 aplican, pasan tests y rollback SHA-256 exacto (15,17 s) |
| 2026-12-17 | `cargo test --test active_inference_ab` | n=80: baseline 59/80 vs EIG 47/80; mecanismo activo 80/80; H1 falsada |
| 2026-12-17 | `python scripts/evaluate_localizer.py` (n=30 snapshots) | hit@5 22/30=0,733 [0,556–0,858]; MRR 0,433; complete 30/30 |
| 2026-12-17 | `cargo test --test autonomy_loop_battery -- --ignored` | n=20: 16/16 verdes, 4/4 paradas limpias, 208,7 s |
| 2026-12-17 | `cargo test --test memory_retrieval_battery` | n=32: Recall@3 0/32 → 32/32; MRR 0 → 1,000 |
| 2026-12-17 | `cargo test --test hierarchy_e2e_battery -- --ignored` | n=10: 10/10 sin fallback; hoja fallida sin éxito falso; 30,9 s |
| 2026-12-17 | `cargo test --test planning_ab_battery -- --ignored` | n=30: plano 30/30 (60 req), jerárquico 30/30 (240 req); 0 fallbacks; 206,8 s |
| 2026-12-17 | `cargo test --test active_inference_h2` | holdout n=80: 75/80 (0,938) vs baseline 73/80 (0,912); tamaño 8,43 vs 8,75; mecanismo 80/80 |
| 2026-12-17 | `python scripts/routing_benchmark.py` (H1) | n=30/clase: Classification 0.5b 3/30 vs 3b 21/30; CodeReview 15/30 vs 26/30; rutado = siempre-3b 47/60; H1 refutada |
| 2026-12-17 | `python scripts/routing_benchmark.py --suite extraction` (H2) | n=30: 0.5b 19/30 (0,633) vs 3b 30/30 (1,000); H2 refutada |
| 2026-12-17 | `python scripts/routing_benchmark.py --suite extraction_h3 --models qwen2.5-coder:1.5b qwen2.5-coder:3b` (H3) | n=30: 30/30 vs 30/30; latencia 0,97 s vs 1,75 s (0,554× > 0,5×); H3 refutada por latencia |
| 2026-12-17 | `python scripts/routing_benchmark.py --suite extraction_h4 --models qwen2.5-coder:1.5b qwen2.5-coder:3b --max-latency-ratio 0.65` (H4) | n=30: 29/30 (0,967) vs 30/30 (1,000); latencia 0,90 s vs 2,08 s (0,433× ≤ 0,65×); H4 confirmada |
| 2026-12-17 | `cargo test --lib routing::tests` | 35 passed; compuerta de calidad medida (0.5b 0.10 excluido, 1.5b 0.967 elegido, perfil sin tasa rechazado) |
| 2026-12-17 | `python scripts/memory_auto_ab.py --n 1` (piloto 0.5b y 1.5b) | mecanismo ON 2/2 y OFF 0/2; aceptación 0/1 en ambos brazos; bloqueo por `replace_lines` sin `path`; sin n=30 oficial |
| 2026-12-17 | `python scripts/memory_auto_ab.py --fixture answer --temperature 0 --max-iterations 2 --n 30` (A/B v2 oficial) | ON 30/30 vs OFF 0/30; Wilson [0,886–1] vs [0–0,114]; McNemar p=1,86e-9; on_only=30/off_only=0; mecanismo 30/30 vs 0/30; ~23 s/ensayo |
| 2026-12-17 | `python scripts/hierarchy_real_run.py --model qwen2.5-coder:3b --timeout 900` | v1/v2 fallo de arnés; v3 activa SPEC/PLAN y árbol 10 nodos/5 hojas; detenida a 285,86 s sin completar (tests rojos, sin PLAN_STATUS); nota 16 sin cambio |
| 2026-12-17 | `cargo test --features otel --test otlp_export` | 1 passed: POST `/v1/traces` JSON con span `chat qwen3:8b` y `gen_ai.*` + `lai.task_id` |
| 2026-12-17 | `cargo test --test streaming_telemetry --test streaming_auto_test` | 2 passed: SSE con chunks partidos, tool_calls ensamblados, usage 20/5 en `LlmCall`; `auto --streaming` edita, acepta y registra ≥2 `LlmCall` |
| 2026-12-18 | `python3 scripts/validate_agentic_ab_tasks.py` | 32/32 con solución de referencia; 32/32 fallan sin solución (ningún test vacuo) |
| 2026-12-18 | `python3 scripts/agentic_ab.py` (A/B n=32) | base 3/32 [3,2–24,2] vs v2 3/32; McNemar p=1,0; 4 discordancias → sin potencia para −10 pp; 0 falsos positivos |
| 2026-12-18 | `python3 scripts/agentic_ab.py --only-arm base` (ablación de arnés) | arnés nuevo 3/32 vs anterior 2/32; McNemar p=1,0 (indicio, sin potencia) |
| 2026-12-18 | `python3 swebench/evaluate.py` baseline y tratamiento2 (n=32) | 5/32 vs 5/32; refinador rechaza 2/32 que tocan tests; `apply_failed` por marcador de fin de archivo corregido conservando el original |
| 2026-12-18 | `python3 swebench/registry.py --register` ×3 / `--doc` | 3 filas nuevas; `DOCS/REGISTRO_SWE.md` regenerado (19 corridas) |
| 2026-12-18 | `cargo test --lib` / `cargo fmt --check` / `cargo clippy --all-targets -- -D warnings` | 797 passed, 0 failed, 15 ignored; fmt y clippy OK |
| 2026-12-18 | `python3 scripts/agentic_ab.py --preflight 4` (repetición instrumentada n=32) | base 3/32 vs v2 2/32, McNemar p=1,0; mutaciones válidas 21,1 % vs 47,1 %; p95 144,5 s vs 28,8 s; gate OK 4/16 vs 5/6 |
| 2026-12-18 | `python3 scripts/build_agentic_canary.py` + `validate_agentic_ab_tasks.py --canary` + `agentic_ab.py --tasks canary_v1.json --preflight 3` | 16 tareas nuevas; 16/16 referencia y 16/16 fallan sin solución; ejecución: base 0/16 vs v2 1/16, McNemar p=1,0; mutaciones válidas 17,2 % vs 66,7 %; gate OK 3/6 vs 6/6 |
| 2026-12-18 | `python3 -m pytest tests/test_agentic_ab_gate.py -q` | 6 passed: el gate aborta sin mutaciones, con brazo muerto y con menos pares |
| 2026-12-18 | `python3 scripts/agentic_ab.py --max-iterations 8 --preflight 4` (presupuesto) | base 4/32 vs v2 2/32, McNemar p=0,6875; duplicar turnos no cierra más tareas y sube errores (85→100 / 79→96); MDE 100 pp |
| 2026-12-18 | `cargo test --lib project_verification_tests` + `agentic_ab.py` v1 y canario (reparación guiada) | 12 passed (2 tests nuevos del extracto); v1 v2 2/32→4/32 y 373→182 s por éxito; canario 0/16 vs 0/16: **no replica**; se conserva el cambio sin atribuir mejora |
| 2026-12-18 | `agentic_ab.py --pair-order alternate` (pareado intra-corrida n=32) | 3/32 vs 3/32, 0 discordancias, p=1,0; el efecto entre corridas era ruido; `LAI_REPAIR_EXCERPT` queda apagado por defecto (opt-in) |
| 2026-12-18 | `agentic_ab.py --pair-order alternate` con `LAI_TOOL_NAME_GUARD` (n=32) | 3/32 vs 2/32, p=1,0; la guarda de «herramienta como ruta» no mejora el cierre; apagada por defecto |
| 2026-12-18 | `agentic_ab.py --only-arm base` con `qwen2.5-coder:7b` (Ollama GPU) en `tasks_v1` y canario | **31/32** [84–99,5] % y **14/16** [64–96,5] %; mutaciones válidas 100 % y 90,5 %; 4,1 y 7,5 s por éxito; el techo es el modelo, no el arnés |
| 2026-12-18 | `agentic_ab.py --only-arm base` con `qwen3:1.7b` (≤3B, Ollama GPU) en `tasks_v1` y canario | **28/32** [72,0–95,6] % y **12/16** [55,6–91,7] %; 40/43 y 15/25 mutaciones válidas; 44,7 y 69,2 s por éxito; hay base ≤3B viable para especializar |
| 2026-12-18 | Reintento SWE de las 8 instancias 0/8 con localización determinista (n=8, PRELIMINAR) | 0/8 [0–32,4] % otra vez; el mecanismo mejora (encuentra `separable.py` en vez de inventar `compound.py`) pero el `old_string` no coincide; el fallo se movió aguas abajo |
| 2026-12-18 | Reintento SWE con `LAI_ENFORCE_READ_BEFORE_EDIT=1` (n=8, PRELIMINAR) | 0/8 [0–32,4] %; la guarda rechaza el edit sin lectura y el modelo lee, pero tras la condensación de contexto usa placeholders (`<path>`); el cuello pasa a ser la pérdida de contenido al condensar |
| 2026-12-18 | Reintento SWE con `num_ctx` derivado de `LAI_CONTEXT_WINDOW` (n=8, PRELIMINAR) | 0/8 [0–32,4] %; el cliente declara 16384 (8/8 logs) pero Ollama carga `context_length=4096` vía `/v1/chat/completions`, así que el truncado del servidor persiste; placeholders en 5/8 |
| 2026-12-18 | Reintento SWE con **contexto real 16384** (`OLLAMA_CONTEXT_LENGTH`, verificado en `/api/ps`) (n=8, PRELIMINAR) | **1/8 parches** (sphinx-8595 `evaluated`, 982 B) y **0/8 placeholders** (antes 5/8); 0/8 resueltas; el cuello pasa a corrección del parche (IndentationError, bucles duplicados) |
| 2026-12-18 | Campaña SWE con `qwen3:1.7b` (≤3B) en las 8 instancias, contexto real 16k (PRELIMINAR) | **4/8 parches evaluables** (vs 1/8 del 7b), 0/8 resueltas, 0/8 placeholders; el modelo menor genera más diffs pero no corrige |
| 2026-12-18 | Reversión determinista ante sintaxis inválida (snapshot/restore) + reintento SWE | 0 reversiones en la corrida (no se activó) y 0/8 parches vs 4/8 previos con el mismo modelo: **varianza entre corridas**, no efecto; la salvaguarda se conserva con 2 tests |
| 2026-12-19 | v9: flywheel 49 familias + benchmark OOD de **96 tareas/32 familias disjuntas**, validación por familia y bootstrap agrupado | **0/96 → 7/96** (McNemar p=0,0156; bootstrap +7,3 pp IC95[3,1–12,5]; 7 familias distintas); magnitud <10 pp → **nota 13 sigue en 55** |
| 2026-12-19 | Flywheel amplio v8 (107/120 verificadas, 20 familias) + canario v3 de familias nuevas | `tasks_v1` 13/32 vs 2/32 (p=0,00098); canario v2 5/16 vs 0/16 (p=0,0625); **canario v3 2/16 vs 0/16 (p=0,5; mutaciones p=0,235): sin transferencia significativa**; nota 13 se queda en 55 |
| 2026-12-19 | Data flywheel: profesor 7b local (58/60 verificadas) → alumno 0,5B, `tasks_v1` n=32 | **2/32 → 11/32** (McNemar p=0,0039), mutaciones válidas 10,4 % → 64,4 %, p95 180 → 30 s; canario v2 0/16 (sin transferencia); **nota 13 50→55** |
| 2026-12-19 | Adaptadores v4/v5/v6 (transcripciones, curado de rutas, balance creación/edición) | v4 fija `src/main.rs` (gate aborta); v5 fija `edit`; v6 1/32 vs base 3/32 (p=0,625) pero p95 18 s vs 116 s: **formato y latencia, no cierre**; nota 13 sigue en 50 |
| 2026-12-18 | Adaptador v3 (540 ejemplos de contenido exacto, GPU, loss 0,043) medido en canario v2 | 0/16 cierre y mutaciones válidas 24,3 % (v2: 51,2 %): **el contenido exacto no cierra y degrada el formato**; no se despliega y la nota 13 sigue en 50 |
| 2026-12-18 | `agentic_passk.py --k 3` (pass@k con verificador) + aviso `quality_warning` en `auto` | pass@3 base 0/16 y v2 1/16 (p=1,0): muestrear no rescata al 0,5B; `auto` avisa si el modelo medido está por debajo del umbral (9 % → recomienda 1.7b/7b) |
| 2026-12-18 | `python3 scripts/real_auto_campaign.py --model qwen2.5-coder:7b --n 16` (Ollama GPU) | campaña real de bucle: éxito verdadero 8/16 = 0,500 [0,280–0,720], loop_accepted=9, timeouts=1, 1706 s; 1 aceptación inválida por test reescrito a prueba vacía (tautología `-999` no ejecutada) excluida por el guard `edited`; raise 79→80 pre-registrado (≥13/16, 0 FP) NO cumplido; #4 permanece 79; `DOCS/MEDICION_BUCLE_REAL_N16_2026-12-18.md` |
| 2026-12-18 | `cargo fmt --check`, `cargo clippy --all-targets -D warnings`, `cargo test` | fmt y clippy exit 0; lib 795 passed, 0 failed, 15 ignored; parser CLI posicional de tools y harness jerárquico honesto (`incomplete`/fallback no cuentan como éxito del árbol); `DOCS/CAMBIOS_2026-12-18_REGLA26_MODELO_PEQUENO_INTELIGENTE.md` |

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
| 2026-12-17 | Ronda de mejora de notas bajas (WP1–WP7): 1 78→80; 2 75→80; 4 78→79; 6 78→80; 11 60→65; 15 sin cambio (H1 falsada); 16 70→75; 3/9/12/13/14 sin cambio | `DOCS/CAMBIOS_2026-12-17_MEJORAS_CALIFICACIONES.md`, pre-registros y mediciones `2026-12-17` |
| 2026-12-17 | Reglas 23 y 24 añadidas a la gobernanza (numeración 1–24, checklist y verificador); sin cambio de notas | `DOCUMENTACION_REGLAS.md`, `DOCS/CAMBIOS_2026-12-17_REGLAS_23_24.md`, `scripts/check_metarules.py` |
| 2026-12-17 | Routing real n=30/clase (H1/H2 refutadas) y piloto A/B memoria bloqueado por tool-calling; notas 12 y 11 sin cambio | `DOCS/MEDICION_ROUTING_REAL_2026-12-17.md`, `DOCS/MEDICION_MEMORIA_AUTO_PILOTO_2026-12-17.md` |
| 2026-12-17 | Corrida jerárquica real 3b: mecanismo activado (10 nodos/5 hojas), sin completar en 285,86 s; nota 16 sin cambio (75) | `DOCS/MEDICION_JERARQUICO_REAL_2026-12-17.md`, `scripts/hierarchy_real_run.py` |
| 2026-12-17 | Observabilidad 80→84: exportador OTLP/HTTP JSON de `gen_ai.*` y streaming SSE real en `auto --streaming` con `LlmCall` | `cargo test --features otel --test otlp_export`, `cargo test --test streaming_telemetry --test streaming_auto_test`, `DOCS/CAMBIOS_2026-12-17_OTLP_STREAMING.md` |
| 2026-12-17 | Routing H3 (1.5b vs 3b, extracción disjunta n=30): H3 refutada por latencia (0,554× > 0,5×); nota 12 sin cambio (65) | `python scripts/routing_benchmark.py --suite extraction_h3 ...`, `DOCS/MEDICION_ROUTING_REAL_2026-12-17.md` |
| 2026-12-17 | Regla 25 (diversidad geográfica y rigor de fuentes) y catálogo global verificado; sin cambio de notas | `DOCUMENTACION_REGLAS.md`, `DOCS/FUENTES_GLOBALES_2026-12-17.md`, `DOCS/CAMBIOS_2026-12-17_FUENTES_GLOBALES_REGLA25.md` |
| 2026-12-17 | Routing 65→70: H4 confirmada (1.5b vs 3b extracción 29/30 vs 30/30, 0,433× latencia) + compuerta de calidad medida en `measured_small_substitute` | `python scripts/routing_benchmark.py --suite extraction_h4 ...`, `cargo test --lib routing::tests`, `DOCS/CAMBIOS_2026-12-17_ROUTING_CALIDAD_MEDIDA.md` |
| 2026-12-17 | Memoria 65→75: A/B real `auto` v2 n=30 ON 30/30 vs OFF 0/30; reparación de argumentos y comillas Windows; sin inflar a 80 por tarea/modelo únicos | `DOCS/MEDICION_MEMORIA_AUTO_V2_2026-12-17.md`, `DOCS/PREREGISTRO_MEMORIA_AUTO_V2_2026-12-17.md`, `scripts/memory_auto_ab.py` |
| 2026-12-17 | Cierre de pendientes: WP7b 3 70→75 (plano vs jerárquico n=30) y H2 15 78→80 (política EIG top-5 utilidad confirmada en holdout n=80) | `DOCS/MEDICION_PLANIFICACION_AB_2026-12-17.md`, `DOCS/MEDICION_EIG_H2_2026-12-17.md` |
| 2026-12-18 | A/B agéntico n=32 (3/32 vs 3/32, inconcluso por potencia) y refinador SWE n=32 (5/32 vs 5/32, higiene); notas 13 y 14 sin cambio | `scripts/agentic_ab.py`, `scripts/swe_refine_predictions.py`, `DOCS/MEDICION_AGENTICO_AB_N32_2026-12-18.md`, `DOCS/MEDICION_SWE_REFINADOR_N32_2026-12-18.md` |
| 2026-12-18 | Arnés con indicadores leading, gate de preflight y canario de generalización; nota 13 sigue 45 con causa afinada (brecha mutación válida → tarea resuelta) | `scripts/agentic_ab.py` (`--preflight`), `scripts/paired_power.py`, `scripts/build_agentic_canary.py`, `tests/test_agentic_ab_gate.py`, `DOCS/MEDICION_AGENTIC_CANARY_2026-12-18.md` |

| 2026-12-18 | Presupuesto de test-time compute medido y falsado (4 vs 8 iteraciones); nota 13 sigue 45 y el siguiente paso pasa a reparación guiada por verificador | `experiments/agentic_ab/runs/ab-n32-it8.json`, `DOCS/MEDICION_AGENTIC_BUDGET_2026-12-18.md` |

| 2026-12-18 | Reparación guiada por el fallo real del test: mejora direccional en v1 pero **no replica** en el canario; nota 13 sigue 45 | `lai_rust/src/commands.rs`, `DOCS/MEDICION_AGENTIC_REPARACION_2026-12-18.md`, `experiments/agentic_ab/runs/canary-n16-repair.json` |
| 2026-12-19 | Verificación determinista 84→87: mutación + oráculo independiente en la puerta de aceptación, derivado de la aceptación inválida real (test reescrito a prueba vacía, tarea 11, campaña n=16); gate fail-closed en modo simple y clasificación wrong_but_valid; 27 tests verdes en main; la puerta fuerte verify-clean en el camino caliente sigue en rama aislada y falta campaña amplia de mutantes/validación externa, por eso no se llega a 90 | `test_manifest.rs` (`oracle_tampered`/`oracle_integrity_ok`/`accepted_but_invalid`), `acceptance.rs:277` (`decide_auto`, `AutoEvidence.oracle_integrity_ok`), `commands.rs:4469-4512`; `tests/test_real_campaign_oracle.py`; `6ffaa60`, `346381f`, `0591bd2`; `cargo test --lib oracle` 5, `--lib acceptance` 9, pytest 14 (2026-12-19) |
| 2026-12-19 | Observabilidad 84→87: ACP streaming real (`session/update`/`agent_message_chunk`) + `task_id=sessionId`; tests de forma y de integración SSE; 813 lib tests, clippy/fmt OK; límites: batch/correlación con colector real, clientes ACP externos, tokens si el servidor no envía usage | `lai_rust/src/acp_server.rs` (`session_update_notification`, `handle_session_prompt_with_base_url_and_sink`, `run()`), tests en `acp_server::tests`; `cargo test --lib` 813 passed / 0 failed / 15 ignored, `cargo clippy --all-targets -- -D warnings`, `cargo fmt --check` (2026-12-19); `DOCS/CAMBIOS_2026-12-18_REGLA26` Addendum 5 |
| 2026-12-19 | Interoperabilidad/salud/trazabilidad 80→86: auditoría de dependencias real y completa (todas las 331 deps, RustSec DB local con semver patched/unaffected, pre-release y comparadores compuestos; 0 vulnerabilidades, 7 informativos) + SBOM/metadata refrescados (331 componentes/paquetes) + `check_vulns.py`/`generate_sbom.py` honestos (salida 0/1/2, sin falso limpio) + ACP streaming ya en main (a8a6b63); 36 tests nuevos | `scripts/rustsec_audit.py`, `scripts/check_vulns.py`, `scripts/generate_sbom.py`, `tests/test_rustsec_audit.py`, `SBOM-cyclonedx.json` (331), `cargo-metadata-full.json` (331), `vulnerability-findings.json`/`rustsec-advisories.json` (7 informativos); `pytest tests/test_rustsec_audit.py -q` 36 passed, `make vuln-check` OK, `cargo test --lib` 813 passed / 0 failed / 15 ignored, clippy/fmt OK (2026-12-19) |
| 2026-12-19 | Verificación formal 82→86: batería real de 42 invocaciones (z3 16, cvc5 16, dafny 10; válidos/inválidos) con 0 falsos rechazos, 0 falsos aceptados y coste medido; malformados → unknown; fail-closed de tlc/crown/marabou/eran ausentes y binario forzado inexistente; fix is_available Crown/ERAN (exigir script) | `lai_rust/tests/formal_verifier_battery.rs`, `lai_rust/src/external_verifiers.rs`, `DOCS/MEDICION_VERIFICACION_FORMAL_BATERIA_2026-12-19.md`; `cargo test --lib external_verifiers` 16 passed, batería real 42/0/0, `cargo clippy --all-targets -- -D warnings`, `cargo fmt --check` (2026-12-19) |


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
