# Avances de lai — registro canónico (Regla 22)

**Qué es.** Una fila fechada por avance entregado. Cada fila responde a los tres
ejes de la Regla 22: **tiempo** (antes/después), **roadmap** (qué ítem o nota se
movió) e **investigación** (fuente o experimento que lo sustenta). La columna de
evidencia enlaza el artefacto ejecutable o la medición reproducible.

**Cómo se actualiza.** En cada entrega que cambie capacidades, añade una fila
fechada; no reescribas las anteriores. Si una medición se refuta, se añade la
nueva fila con el resultado y se enlaza la corrección.

| Fecha | Avance | Roadmap (antes → después) | Investigación aplicada | Evidencia |
|---|---|---|---|---|
| 2026-12-16 | Detección de estancamiento con identidad de fallo correcta y progreso verificado | Tablero 9: 75 → 78; plan de agentes §6 | ProD (arXiv:2610.19439) y predicado de progreso de Konishi: medir estado del mundo, no lo que el agente declara | `lai_rust/src/stagnation.rs`, `DOCS/CAMBIOS_2026-12-16_ESTANCAMIENTO_OBSERVABILIDAD.md` |
| 2026-12-16 | Batería e2e de estancamiento con modelo guionizado | Tablero 9: sin campaña → n=30 + n=10 | Pre-registro y falsación (Regla 18); escenarios convergente/idéntico/irrelevante | `lai_rust/tests/stagnation_battery.rs`, `DOCS/PREREGISTRO_ESTANCAMIENTO_2026-12-16.md` |
| 2026-12-16 | Sin re-verificación redundante: StopBranch alcanzable con 4 verificaciones | Tablero 9: límite declarado eliminado; cada intento cuesta 1 suite en vez de 2 | Misma línea de progreso; medición n=30 | `lai_rust/src/commands.rs` (fast path), `DOCS/CAMBIOS_2026-12-16_ESTANCAMIENTO_OBSERVABILIDAD.md` §11 |
| 2026-12-16 | Observabilidad: `task_id` en `LlmCall`, duración real y `gen_ai.*` | Tablero 19: 78 → 80 | OpenTelemetry GenAI semconv: un trace por ejecución, spans de modelo con `gen_ai.*` | `lai_rust/src/telemetry.rs`, `lai_rust/src/llm.rs`, test de traza e2e |
| 2026-12-16 | Cascada formal en la puerta de aceptación de `auto` (fail-closed) | Plan de agentes ítem 6: 🟡 parcial → ✅; tablero 7: 82 → 83; tablero 18: 80 → 82 | SMT-LIB/Z3: `unsat` = propiedad demostrada; BFCL/ejecución no aplica aquí | `lai_rust/src/commands.rs`, `lai_rust/tests/formal_gate_e2e.rs`, e2e 2/2 |
| 2026-12-16 | Medición de tool calling n=105: selección 95,2 %, argumentos 99,0 %, nativa 0/105 | Plan de agentes ítem 2: 🔴 backlog → 🟡 medido; tablero 5: 80 → 83 | BFCL (AST vs ejecución), ToolBench/ToolEval y SEAL (pass rate): separar selección de ejecución | `lai_rust/tests/tool_call_accuracy.rs`, `DOCS/CAMBIOS_2026-12-16_TOOLCALL_MEDICION.md` |
| 2026-12-16 | Ejecución end-to-end n=32 y corrección de `working_dir` en las herramientas de lectura | Tablero 5: 83 → 84; plan de agentes ítem 2 | BFCL ejecución (`exec(A)=exec(GT)`) y SEAL pass rate: la llamada debe ejecutar y resolver | `lai_rust/src/tools.rs`, `lai_rust/tests/tool_e2e_execution.rs`, 6/32 → 29/32 |
| 2026-12-16 | Tool RAG: no lanzar DeBERTa por consulta; degradación a palabras clave con timeout | Tool RAG (opt-in) más viable; sin cambio de nota | TinyAgent (clasificador como servicio), SEAL (Recall@K) y Gorilla (retrieval): el coste de recuperación importa | `lai_rust/src/tool_classifier.rs`, 1595 s → 12,7 s (automático) / 0,00 s (forzado); recall@5 52,4 % medido |
| 2026-12-17 | Dedup real en el pipeline de datos: exacto + SimHash (flags que eran no-ops) | Especialización/datos: `deduplicate_*` declarados → aplicados; tablero sin cambio | Charikar 2002 (SimHash) y Lee et al. 2022 (deduplicar entrenamiento mejora generalización) | `lai_rust/src/dataset_pipeline.rs`, `cargo test --lib dataset_pipeline::tests` 4/4 |
| 2026-12-17 | Nivel 10 formal en `VerificationEngine` (Dafny/Z3/TLC, fail-closed) | Tablero 7: 83 → 84; capa de verificación de 9 → 10 niveles | SMT-LIB (`unsat` = sin contraejemplo) y cascada con cortocircuito | `lai_rust/src/verification_engine.rs`, `cargo test --lib verification_engine::tests` 6/6 |
| 2026-12-17 | Validación de invariantes al cargar `PLAN_TREE.json` (ids, nodos, profundidad) | Jerarquía: artefacto persistido sin revalidar → validado; sin cambio de nota | Un artefacto de plan persistido debe revalidarse antes de usarse (misma disciplina que `acceptance`) | `lai_rust/src/hierarchy.rs`, `cargo test --lib hierarchy::tests` 14/14 |
| 2026-12-16 | `doctor --strict` honesto: exige una llamada real y distingue nativo/texto/ninguno | Diagnóstico de instalación; auditoría de la medición anterior | Ollama: aceptar `tools` no garantiza `tool_calls`; medir la conducta | `lai_rust/src/init_wizard.rs`, test `tool_probe` |
| 2026-12-16 | Roadmap revisado y actualizado con el estado medido | `PLAN_MAESTRO_ESTADO` pilar 3/Oleada 3.2; `ROADMAP_GAMA_BAJA` §13 nuevo; plan de agentes §8–§9 | Evidencia local de las filas anteriores | `DOCS/PLAN_MAESTRO_ESTADO.md`, `DOCS/ROADMAP_GAMA_BAJA_2026-12-09.md`, `DOCS/PLAN_MEJORAS_2026-12-16_AGENTES_LOCALES.md` |