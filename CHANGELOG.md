# Changelog

All notable changes to this project will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.0.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

### Added
- **Benchmarks reales y CLI SWE-bench (REQ-043/044)** — sin resultados simulados:
  - `benchmark/llm_adapter.rs`: `LocalLlmAdapter` mide latencia y tokens reales contra `llama.cpp`/Ollama (`LAI_LLAMA_ENDPOINT`, `LAI_BENCH_MODEL`). `lai bench` omite capabilities sin adaptador real en vez de simular. `AggregateMetrics.tokens_per_second` calculado por iteración (suma tokens / suma latencias). Medido: ~237 ms media, ~499 tok/s (Qwen2.5-0.5B Q4_K_M).
  - `swebench_cli.rs`: `lai bench-swe` orquesta `run_eval.py`/`evaluate.py`/`registry.py` reales, con `--predict/--evaluate/--register/--table/--compare/--dry-run/--predictions`. Lee el registro append-only (Regla 13) y compara reportes con aviso PRELIMINAR n<30.
  - Docs: evidencias REQ-001…009/012 marcadas; plan con Fase 5 ✅. (Regla 10: `DOCS/CAMBIOS_2026-12-04_BENCHMARKS_REALES.md`)

### Fixed
- **Revisión de las últimas 48 h** — defectos corregidos tras probar con llama.cpp real:
  - `tokens_per_second` se calculaba mezclando sumas y promedios (inflado ~3x); ahora usa datos por iteración (`compute_tokens_per_second`), valor real ~499 tok/s.
  - El servidor efímero del pipeline ya no muta `LAI_LLAMA_ENDPOINT` globalmente (endpoint explícito).
  - `--calib-path` avisa que `llama-quantize` usa importance matrix, no dataset.
  - `lai bench compare` implementado: carga `BenchmarkBaseline` JSON y compara con el adaptador real.

- **Fase 4 real: entrenamiento/cuantización/validación de especialistas (REQ-015/016/017)** — Sin resultados simulados y **ejecutado end-to-end** con llama.cpp (build 12578) sobre Qwen2.5-0.5B:
  - `training.rs`: `LoRATrainer` delega el entrenamiento CPU en `llama-finetune` (convierte JSONL→texto, args `-m -f -o -ngl 0 -c -b -ub --epochs -lr -wd`, con `-c=-b=-ub`), parsea solo pérdidas reales impresas por el binario y falla explícito si falta binario/modelo/datos. Override con `LAI_FINETUNE_BIN`/`LAI_FINETUNE_EXTRA_ARGS`. 8 tests.
  - `quantization.rs`: `Quantizer` vía `llama-quantize` con tipo GGUF posicional (`Q4_K_M`...), `--quant-type`, `LAI_QUANTIZE_BIN`; medido **5.14x** de compresión. Sin feature `ml`. 7 tests.
  - `specialist.rs`: `train_specialist`, `quantize_specialist`, `validate_specialist_real` (medición real con `MeasurementEngine` contra `llama-server`, endpoint configurable con `LAI_LLAMA_ENDPOINT`), `full_pipeline`; CLI `list/register/validate/quantize/train/pipeline`. 19 tests.
  - Corregidos bugs detectados en ejecución real: flag `-lr` (no `-lr0`), `-c=-b=-ub`, tipo GGUF posicional, etiqueta `LoRA`, `ModelRegistry` no vacío, id de perfil sintético = nombre pedido (arregla `lai measure <model>`).
  - Se elimina la feature `ml` y las dependencias `candle-*`/`rand` que no compilaban; `training`/`quantization` quedan como módulos incondicionales.
  - ADR-0006 enmendado (decisión: delegar en llama.cpp, con fuentes). (Regla 10: `DOCS/CAMBIOS_2026-12-04_FASE4_ENTRENAMIENTO_REAL.md`)

- **Fase 5: Routing adaptativo basado en fallos observados (REQ-014)** — Bucle cerrado de aprendizaje para routing local con:
  - `adaptive_routing.rs`: `AdaptiveRouter` aprende de evidencia real (outcomes + mediciones/verificaciones) → pesos dinámicos por (modelo, task_class) con prior neutro (0.5) + UCB score (`c=0.1`) para exploración controlada. `RoutingHistory` almacena decisions/outcomes/evidence/adaptations/escalations/weights con ventana deslizante (default 1000). `AdaptiveModelRegistry` selecciona por score con fallback explícito y escalado registrado (`escalation_threshold=0.1`). 11 tests unitarios.
  - `adaptation.rs` (nuevo): `MeasurementRecord` (desde `MeasurementResult` con corridas individuales, exige `runs` no vacío, id determinista); `VerificationRecord` (desde `VerificationReport` ejecutado); `AdaptationEngine` ingiere ambos, idempotente, `ingest_measurements_from_dir` lee `measurements/*.json`. 7 tests unitarios.
  - `subagent_executor.rs`: `execute_tree` integra routing adaptativo opcional: si existe `routing_history.json`, carga `AdaptiveModelRegistry` y usa pesos aprendidos para cada hoja; `record_outcome` + `save_history` tras cada hoja para aprendizaje online. Sin historial = routing estático idéntico.
  - CLI: `lai routing adapt --history <path> --measurements-dir <path>` (ciclo real, no simula), `lai routing weights <class>`, `lai routing save-history/load-history`.
  - `measurement.rs`: `MeasurementRecord::from_result` exige corridas reales (no inventa de `success_rate`).
  - `specialist.rs`: `validate_specialist_real` ya no fabrica métricas; devuelve `Err` explicando que falta benchmark real.
  - Higiene: clippy 0 errores, 332 tests pasan, metarules 91 checks OK. Artefactos temporales untracked + `.gitignore`.
  - Documentación: PLAN Fase 5 ✅, REQ-014 checkboxes ✅, lecciones L-2026-011/012. (Regla 10: `DOCS/CAMBIOS_2026-12-04_FASE5_ROUTING_ADAPTATIVO.md`)

- **Fase 2: Descomposición semántica y subagentes por nodo** — Pipeline completo `lai plan decompose/execute --decompose` con:
  - `decomposition.rs`: `DecompositionPolicy` (max_depth=3, max_children=5, max_nodes=50, token_budget=50000, time_budget_secs=1800, split_utilization=0.5), `Decomposer` (LLM + validador + reintentos máx 3), `DeterministicValidator` extendido (policy checks: depth, max_nodes, token_budget, time_budget, DAG validation, reintentos máx 3).
  - `hierarchy.rs`: `decompose_all()`, `decompose_node()`, `decompose_node_internal()` con política pasada por parámetro, validador con policy, descomposición recursiva de nodos `Required`/`DepthLimit`.
  - `subagent_executor.rs`: `execute_tree()` integra `decompose_all()` antes de ejecutar hojas con `SubAgentExecutor` (presupuesto tokens/tiempo, verificador determinista, checkpoint/rollback, escalado).
  - `planner.rs`: `PlanCommands::Decompose` con opciones `--max-depth`, `--max-children`, `--max-nodes`, `--token-budget`, `--time-budget`.
  - `commands.rs`: Handler `PlanCommands::Decompose` carga `PLAN_TREE.json`, crea registry/policy, ejecuta `decompose_all()`, imprime árbol y resumen de coste.
  - CLI: `lai plan decompose plan-<id> [--model] [--max-depth] [--max-children] [--max-nodes] [--token-budget] [--time-budget]` y `lai plan execute --decompose`.
  - Tests: 19 tests en `decomposition::tests` (config, validador, policy checks, DAG, serialización). (Regla 10: `DOCS/CAMBIOS_2026-12-03_FASE2.md`)

- **Fase 4: Entrenamiento LoRA/QLoRA y cuantización en CPU (experimental)** — Pipeline completo `lai specialist train/quantize/validate/list` con:
  - `training.rs` (feature `ml`): `LoRAConfig` (rank, alpha, dropout, target_modules, lr, epochs, qlora, gradient_accumulation), `TrainingConfig`, `LoRATrainer` (stub candle-rs CPU).
  - `quantization.rs` (feature `ml`): `QuantMethod::AWQ|GPTQ`, `QuantizationConfig` (bits, group_size, calibración), `Quantizer` vía `llama-quantize` subprocess.
  - `specialist.rs`: `SpecialistRegistry::train_specialist()` (integra `LoRATrainer`), `quantize_specialist()` (integra `Quantizer`), `validate_specialist_real()` (benchmark con `MeasurementEngine` stub), registro de perfiles con métricas reales.
  - CLI: `lai specialist train --base --data --output --rank --alpha --epochs --qlora --class`, `quantize --model --method --bits --group-size --calib --output`, `validate --adapter --base --class --n`, `list --class`.
  - Tests: 19 tests en `specialist::tests` (config, serialización, registro, validación). (Regla 10: `DOCS/CAMBIOS_2026-12-03_FASE4.md`)

- **Routing local y planificación jerárquica** — `lai_rust/src/routing.rs` (registro de modelos, política local-only, selección por capacidad, coste/energía `None` si falta dato, escalado explícito) y `lai_rust/src/hierarchy.rs` (árbol determinista raíz→fases→pasos, estados `Required`/`DepthLimit`/`RoutingUnavailable`, `PLAN_TREE.json`, resumen de coste). `lai plan generate/show/execute` implementados; `execute_plan_steps` actualiza estado y guarda `PLAN.json`. (Regla 10: `DOCS/CAMBIOS_2026-12-03_SLM_JERARQUICO.md`)
- **Gobernanza de metaproyectos** — Adopción operativa de thinker, better-ai y better-project: ruleset P0/P1/P2 adaptado, checklist pre-entrega, guardarraíles V2 de OpenCode, agentes de solo lectura, requisitos `REQ-XXX`, lecciones YAML, ADR y verificador `scripts/check_metarules.py` en `make check` y pre-commit. (Regla 10: `DOCS/CAMBIOS_2026-12-03_METARREGLAS.md`)

- **Rollback atómico en SubAgentExecutor** — `change_engine.rs` añade `create_checkpoint_from_disk()` para checkpoints post-apply; `subagent_executor.rs` usa el último checkpoint (no el inicial) en todos los puntos de fallo y crea checkpoints post-apply tras `write_file`/`edit`/`replace_lines`/`apply_patch`. Test `test_atomic_rollback_multiple_checkpoints` verifica rollback único al último checkpoint preserva estado correcto. (Regla 10: `DOCS/CAMBIOS_2026-12-03_ROLLBACK_ATOMICO.md`)

- **Métricas reales por ModelProfile (Regla 11/12)** — `routing.rs` extiende `ModelProfile` con `measured_latency_ms`, `measured_prompt_tokens_avg`, `measured_completion_tokens_avg`, `measured_energy_wh`, `measured_success_rate`, `measured_sample_size`, `measured_timestamp`; nuevo módulo `measurement.rs` con `MeasurementEngine` (benchmark real, persistencia JSON, actualización automática de perfiles, calibración `split_utilization`/`throughput`/`energía`, generación `DOCS/MODELOS_LOCALES.md`); `subagent_executor.rs` integra medición post-paso y agregación final; CLI `lai measure/calibrate/modelos-locales/routing adapt` funcional; 7 tests en `measurement::tests`. (Regla 10: `DOCS/CAMBIOS_2026-12-03_METRICAS_REALES.md`)
- **TUI: Plan/Act mode** — Toggle between planning and execution with `Tab`. Plan panel shows steps with status (Pending/InProgress/Completed/Failed), auto-advance option. (Regla 10: DOCS/CAMBIOS_2026-11-30_TUI_PLAN_ACT.md)
- **TUI: Git panel** — Full git integration: staged/unstaged/both diff views, file staging/unstaging (`Enter`/`x`), commit (`c`), undo last commit soft (`u`), rollback hard (`R`). Status bar shows keybindings. (Regla 10: DOCS/CAMBIOS_2026-11-30_TUI_GIT.md)
- **TUI: Session panel** — List/load/create/delete sessions with metadata (iterations, cost, status). Persists to `.lai/sessions/`. (Regla 10: DOCS/CAMBIOS_2026-11-30_TUI_SESSIONS.md)
- **TUI: Streaming events** — Real-time `AgentEvent` emission: thinking delta, content delta, tool call start/complete/error, iteration start/complete, context condensed, budget warning, cost update. Foundation for live TUI updates.
- **TUI: Context budget visual** — Tracks used/total tokens, reserved tokens, elided count. Updates every second.
- **TUI: Cost tracking** — `ModelCost` per session (prompt/completion/cache tokens, estimated USD). Status bar shows real-time cost.
- **Auto-commit after edits** — After each successful `write_file`/`edit`/`apply_patch`/`replace_lines`, stages the file and commits with message `lai: auto commit after <tool>`. (Regla 10: DOCS/CAMBIOS_2026-11-30_AUTO_COMMIT.md)
- **Git tools implemented** — `git_rollback` (reset --hard) and `git_undo` (reset --soft) now fully implemented (were declared in schema but missing implementation). (Regla 10: DOCS/CAMBIOS_2026-11-30_GIT_TOOLS.md)
- **Bug spec refinement at iteration 1** — Before any editing, model must analyze and declare: exact bug, likely files, root cause hypothesis, minimal fix approach, verification test. Forces hypothesis-before-edit workflow.
- **init_wizard: Intelligent model recommendation** — Detects GPU VRAM, RAM, CPU cores/ghz/SIMD (AVX2/AVX512/NEON). Scores models by: VRAM fit + CPU tier match + coding relevance. Default: `qwen2.5-coder:7b-q4` (63% pass@1 on HumanEval, 245s CPU, runs on 8GB RAM). CPU tier tiers: Low/Medium/High. Use case tags: ChatOnly/CodingAssistant/HeavyCoding/FullAgent. (Regla 10: DOCS/CAMBIOS_2026-11-30_INIT_WIZARD.md)
- **Structured tool responses** — `ToolResponseType` enum (Text/Error/Image with metadata), `ToolContext` (session_id, task_id, message_id, working_dir, iteration). Matches opencode's structured responses for better TUI integration.
- **Benchmark de harness lai vs OpenCode (experimental)** — `benchmarks/harness_compare/`: 6 tareas deterministas con tests que fallan antes de la corrida, runner que mide resolución/tiempo/pasos/tokens, y `audit_runs.py`, que reproduce los tool calls de cada log sobre el fixture y comprueba que el resultado coincide con lo que quedó en disco. `fixtures/SHA256SUMS` + `precheck.py` impiden medir con un fixture alterado. Resultado: n = 12 por harness, PRELIMINAR (Reglas 10/12). (Regla 10: DOCS/CAMBIOS_2026-12-01_BENCHMARK_HARNESS_CLOUD.md)

### Changed
- **TUI keybindings** — Added `u` (undo soft), `R` (rollback hard), `x` (unstage), `s` (diff view toggle) in Git panel. Status bar shows `Git:u/U/R`.
- **ToolRegistry.call_tool** — Now requires `ToolContext`, returns `ToolResponseType`. Legacy `call_tool_string` preserved for compat.
- **cmd_auto** — Now accepts `streaming`, `session_id`, `event_tx` for TUI integration. Cost tracking emits `CostUpdate` events. Context budget emits `ContextCondensed` events.
- **Memory store session persistence** — `persist_session()` writes JSON to `.lai/sessions/` with metadata.

### Improved
- **Tests pass** — 271 Rust tests (lib + integration) + 118 Python tests (4 skipped). All pass.
- **Regla 0 compliance** — 100% local, no cloud dependencies, no API keys required.

### Fixed
- **Auto-commit staging** — Now properly stages file via `git_add` before commit.
- **ToolContext borrow** — Fixed borrow checker in TUI event loop by taking `event_rx` temporarily.
- **Match exhaustiveness** — All `ActivePanel` variants handled in key handlers and render.

### Removed
- **Dead code** — Unused `git_unstage_file` method (now `x` key instead of `u`).

### Documentation
- **DOCS/REGLAS_METAPROYECTOS.md** — ruleset P0/P1/P2 adaptado de better-ai (CC BY-SA 4.0) y checklist de 11 puntos.
- **CHECKLIST_ENTREGA.md** — checklist pre-entrega obligatorio.
- **DOCS/decisions/ADR-0002-adopcion-metarreglas.md** — decisión de adopción y consecuencias.
- **DOCS/CAMBIOS_2026-12-03_METARREGLAS.md** — registro antes/después (Regla 10).
- **CHANGELOG.md** — This entry.
- **DOCS/CAMBIOS_2026-12-01_BENCHMARK_HARNESS_CLOUD.md** — Benchmark experimental de harness: cómo se ejecutó lai con `--allow-remote` (excepción explícita a la Regla 4), resultados, coste en tokens, auditoría de integridad 24/24 y limitaciones. Incluye tres defectos detectados y **no corregidos**: el bucle `auto` acepta un archivo con error de sintaxis sin ejecutar tests, el preámbulo de refinamiento de bug se dispara en tareas que no son bugs, y `Estimated cost` usa precios fijos.
- **DOCS/CAMBIOS_2026-11-30_TUI_PLAN_ACT.md** — Plan/Act TUI feature.
- **DOCS/CAMBIOS_2026-11-30_TUI_GIT.md** — Git panel TUI feature.
- **DOCS/CAMBIOS_2026-11-30_TUI_SESSIONS.md** — Session management TUI feature.
- **DOCS/CAMBIOS_2026-11-30_AUTO_COMMIT.md** — Auto-commit after edits.
- **DOCS/CAMBIOS_2026-11-30_GIT_TOOLS.md** — git_rollback/git_undo implementation.
- **DOCS/CAMBIOS_2026-11-30_INIT_WIZARD.md** — Intelligent model recommendation.
- **DOCS/CAMBIOS_2026-11-30_ANALYSIS.md** — Critical gap analysis vs OpenCode/Aider/Cline.

### Added
- **`DOCS/ESTADO_2026-11-30.md`**: estado del proyecto, curva de las 6 corridas SWE, capacidades verificadas y lista completa de 18 pendientes con su coste.
- **Deploy del binario**: `~/.local/bin/lai` estaba en una build del 23-nov con 14 subcomandos; se desplegó el release actual con 21 y se verificó con `lai status`.
- **Corrida `qwen3-8b-n62-editproto` (2026-11-30)**: con `replace_lines`, `read_file numbered` y KV `q8_0` a 32 768 de contexto. Parches 45 → **52**, vacíos 17 → **10**, errores de edición 16 → **3**, y **resolución 7/62 sin cambio** (McNemar p = 1.000: 3 solo A, 3 solo B, 4 ambas). Conclusión medida: la edición ya no es el cuello; el cuello es la corrección semántica del parche.
- **Protocolo de edición determinista**: `read_file` acepta `numbered: true` y se añade `replace_lines` (rango 1-based inclusivo, inserción con `end_line = start_line-1`, borrado con contenido vacío, error explícito si el rango se sale, guarda de manifiestos, devuelve el resultado numerado). El prompt del agente lo usa como vía principal. Ataca los 16 de 17 parches vacíos que eran `edit` mal formulado. 8 tests.
- **McNemar en `compare.py`**: comparación pareada sobre instancias compartidas (exacto binomial con <25 pares, chi-cuadrado con corrección por encima). 6 tests.
- **`LAI_KV_CACHE_TYPE` + `scripts/bench-llama-config.sh`**: medido en este equipo que `q8_0`/`q4_0` en la caché KV duplican el contexto que cabe (16 384 → 32 768) con ~2 % menos de velocidad; `q4_0` deja ~1 GB de VRAM libre. La calidad **no** se midió.
- **`DOCS/REVISION_EXTERNA_2026-11-30.md`**: separa lo verificable de lo no verificable de una revisión externa; no se incorporan nombres de modelos ni cifras sin medición propia (Reglas 6 y 7).
- **Corrida limpia n=62 con el binario final (2026-11-29)**: 45 parches (antes 35), 17 vacíos (antes 27), **7 resueltas (antes 8)**. `compare.py`: −1.6 pp, p = 0.688. Resultado negativo publicado: los arreglos del harness aumentan la producción de parches pero **no** la resolución.
- **`classify_empty_reason()` + `--backfill-reasons`**: clasifica automáticamente por qué una instancia quedó sin parche (edit_not_found, repeat_identical, already_applied, loop_stopped, truncated, finished_without_edit…) y rellena el meta desde los logs ya guardados. El registro agrega los motivos en `DOCS/REGISTRO_SWE.md`. 10 tests de clasificación + 6 de agregación.
- **Diagnóstico de los 17 vacíos restantes**: 16 son el modelo formulando mal el `edit`; solo 1 es «terminó sin editar». El cuello de botella es capacidad del modelo, no herramienta.
- **Arreglos del harness tras analizar los 27 parches vacíos (2026-11-29)**: `edit` distingue «ya aplicado» de «idénticos»; detección de repeticiones con JSON canónico (orden de claves); pista con la región más parecida y sus líneas cuando `edit` falla; condensación de contexto que conserva 1 200 caracteres en lugar de una línea; resolución tolerante de rutas `testbed/...`; doble escalada (50 % y 75 %) y 3 nudges. Resultado medido en las mismas 62 instancias: **parches vacíos 27 → 19**, resueltas 8 → 8 (`compare.py`: +0.0 pp, p=1.000). Demuestra que el resto del gap es capacidad del modelo, no herramienta.
- **`run_eval.py --force` ya no borra parches en silencio**: copia de seguridad en `data/archive/` y aviso cuando una corrida pierde un parche previo.
- **DOCS/CAMBIOS_2026-11-29_HARNESS.md** (Regla 10).
- **Regla 13: registro histórico obligatorio de SWE** (`DOCUMENTACION_REGLAS.md`): toda corrida se inscribe en `swebench/data/registry.jsonl`; `DOCS/REGISTRO_SWE.md` se genera desde ahí y no se edita a mano. Fila inmutable por `run_id`, contexto completo, `null` para lo desconocido, progreso con deltas solo si las corridas son comparables.
- **`swebench/registry.py`**: `--register` (con contexto, hardware, build, muestra), `--table`, `--progress <modelo>`, `--doc`, `--json`; `--force` reemplaza dejando copia en `data/archive/`. 14 tests.
- **`DOCS/REGISTRO_SWE.md`** (generado) y **`DOCS/MODELOS_LOCALES.md`** (inventario: qué modelos hay, cuáles medidos y cuáles no).
- **`make swe-register` / `make swe-registry`** y registro automático al final de `swebench/run_pilot.sh`.
- **`scripts/gateway_load_test.py`**: prueba de carga del gateway (p50/p95, throughput, tasa de error).
- **Primera tasa SWE reportable (n=62, 2026-11-28)**: 8/62 = **12.9 %** extremo a extremo [6.7 – 23.4] Wilson, 22.9 % sobre evaluables [12.1 – 39.0], IC por clusters [4.2 – 17.5], 0 errores de infraestructura. Muestra aleatoria reproducible (`swebench/data/sample62.txt`, semilla 20261128). Ya no es preliminar (n ≥ 30) y el intervalo es la mitad de ancho que con n=10. Tabla en `BENCHMARKS.md`.
- **`DOCS/AVANCES_2026-11-28.md`**: resumen de la sesión y lista explícita de pendientes (comparar dos modelos con el mismo n, 27 parches vacíos, `-c 16384` vs `18432`, seccomp/Landlock, Windows/macOS, Ollama, carga concurrente).
- **El gateway anuncia el contexto real del upstream**: al arrancar consulta `{llama_cpp}/props` y usa `n_ctx` en lugar del `max_tokens` del YAML (que decía 32768 mientras llama.cpp corría a 16384). Lo registra en el log.
- **Timeout configurable en los tests de modelo** (`LAI_TEST_TIMEOUT`, por defecto 180 s): el valor fijo de 30 s hacía fallar los tests de integración cuando la GPU estaba ocupada.
- **Correlación intra-repositorio en la estimación SWE**: ICC (ANOVA de una vía), efecto de diseño `1+(m̄−1)·ICC`, n efectivo y **bootstrap remuestreando repositorios** (10 000 iteraciones, semilla fija). El IC por clusters es más ancho que Wilson cuando las instancias se agrupan por repo, y es el que debe citarse. Implementado en `swebench/estimate.py` y `lai_rust/src/estimate.rs`; 8 tests nuevos en cada uno.
- **Muestra reproducible de 62 instancias** (`swebench/data/sample62.txt`, semilla 20261128) en lugar de 10 elegidas a mano.
- **`swebench/run_ready.sh` y `run_until_done.sh`**: ejecutan el agente solo sobre instancias con imagen lista y encadenan pasadas mientras `prepare.py` descarga, sin registrar errores de infraestructura por imágenes ausentes.
- **`swebench/compare.py`**: compara dos corridas solo si comparten instancias y harness; con `--allow-harness-diff` compara configuraciones del mismo modelo. Diferencia en pp con error estándar agrupado por repositorio, `z` y valor `p`; sale con código 2 si no son comparables. 18 tests.
- **DOCS/CAMBIOS_2026-11-28_MUESTRA62.md** (Regla 10).
- **Regla 12: estimación SWE de modelos locales** (`DOCUMENTACION_REGLAS.md`): toda cifra SWE debe ser una estimación medida con denominador explícito, intervalo de Wilson 95 %, tamaño de muestra y contexto de corrida. `n < 30` se etiqueta PRELIMINAR; cero resueltas se publica como cota superior (≈ 3/n), no como 0 %; la extrapolación a 500 solo se permite si se declara.
- **`swebench/estimate.py`**: estimación desde un `report.json` — tasas, Wilson 95 %, regla de tres, desglose por repo y muestra necesaria; salidas texto/`--json`/`--md`. 19 tests.
- **`lai swe-estimate <report.json>`**: la misma estimación en el CLI Rust (`estimate.rs`), con `--json` y `--extrapolate`. 10 tests.
- **BENCHMARKS.md**: sección de estimación SWE con la corrida real y la lectura honesta del intervalo.
- **Segunda corrida SWE medida (2026-11-28, contexto 16384)**: 1/10 resueltas [1.8 – 40.4], 5 parches vacíos. Los intervalos se solapan con la corrida de 18432, así que **no se declara ganador**; los logs sugieren que 16384 tokens provoca condensaciones y parches vacíos. Detalle en `BENCHMARKS.md`.
- **`run_pilot.sh` encadena `estimate.py`** y `make swe-estimate` expone la estimación de la última corrida.
- **DOCS/CAMBIOS_2026-11-28_REGLA12.md** (Regla 10).
- **llama.cpp habilitado en local (2026-11-28)**: `scripts/start-llama.sh` encuentra el binario en `~/llama.cpp-bin/*/llama-server` y el modelo en `$HOME/models`, ignora `.gguf` incompletos y prueba una cascada de configuraciones GPU/contexto (`99:32768 → 99:16384 → 50:18432 → auto:16384 → auto:8192 → 0:4096`) hasta que una arranca. Medido: `-ngl 99 -c 16384` da 72 t/s de generación y 642 t/s de prompt en una RTX 3070 Laptop de 8 GB; `-ngl 99 -c 32768` es OOM.
- **`lai auto` detecta la ventana real del servidor** (`/props`) cuando `LAI_CONTEXT_WINDOW` no está definido, en lugar de suponer 32768.
- **Medición real de `cache_prompt`**: turno 2 de una tarea con 5211 de 5214 tokens de prompt servidos desde el KV cache (98.8 %); 78.5 % en una corrida de 5 iteraciones. Tabla en `BENCHMARKS.md`.
- **La detección de tool calling en tests deja de ser un stub**: `_check_tool_calling_support` devolvía siempre `False` y desactivaba tres tests de integración con el motivo falso «model does not support native tool calling». Ahora hace una petición real (con `enable_thinking: false`, necesario en Qwen3). `test_automode_multi_tool` queda tras `LAI_MODEL_TESTS=1` porque tarda ~8 min, con el motivo real en el skip.
- **DOCS/CAMBIOS_2026-11-28_LLAMACPP.md** (Regla 10).
- **`lai auto --verify`**: al terminar ejecuta sintaxis + tests unitarios y emite un veredicto acotado; sale con código 2 si no pasa. Si no hay tests, avisa de que solo se verificó la sintaxis.
- **pre-commit cubre Rust**: hooks `cargo fmt --check` y `cargo clippy --all-targets -- -D warnings` además de los de Python.
- **`ci_local.sh` ejecuta `scripts/check_docs.py`** (paso opcional) para detectar inconsistencias documentales.
- **`cache_prompt` en cada petición (2026-11-28)**: el bucle de agente reutiliza el KV cache del prefijo estable (sistema + esquemas de herramientas) en lugar de reprocesarlo cada turno. Desactivable con `LAI_CACHE_PROMPT=0`. Test de serialización.
- **Guarda de truncación**: `auto` no ejecuta tool calls de una respuesta con `finish_reason == "length"` (pueden estar incompletas); avisa y pide una acción más corta. `ChatOutcome` expone `finish_reason`.
- **Guarda de credenciales en `read_file`/`grep`**: se rechazan `~/.ssh`, `~/.aws`, `~/.gnupg`, `~/.kube`, `.netrc`, `.npmrc`, `.pypirc`, `id_rsa`, `*.pem`/`*.key` (salvo `.pub`), con override `allow_sensitive_read`. 4 tests.
- **`LAI_DEBUG_TIMINGS=1`**: imprime `prompt_n`, `cache_n`, `predicted_n` y `predicted_per_second` de llama.cpp para medir una variable a la vez (Regla 11).
- **`make sandbox-check`**: ejecuta las pruebas de aislamiento si `bwrap` está instalado.
- **Herramienta `todo`** (técnica de Warp): lista de tareas de sesión (`set`/`add`/`done`/`list`/`clear`, máx. 20) para tareas de varios pasos; el perfil `bash` sigue exponiendo solo `bash`. 3 tests.
- **Prompt de flujo en `auto`**: leer → reproducir → cambio mínimo → ejecutar el test → reportar el resultado real; prohíbe afirmar que un test pasó sin ejecutarlo.
- **`scripts/start-llama.sh`**: añade `--jinja` (tool calling nativo con la plantilla del modelo), `--cache-reuse` y `-np` si el binario los soporta, con aviso si falta `--jinja`.
- **`/tmp` privado en el sandbox**: `--tmpfs /tmp` en lugar de compartir el del host; el script de `run_python` se monta como archivo de solo lectura. 2 tests.
- **Herramientas `git_*` honestas**: `run_git()` falla en voz alta con `stderr` en lugar de devolver una cadena vacía; `git_add`/`git_commit`/`git_rollback` pasan por el `PolicyEngine` en `auto` (frontera del workspace). 3 tests.
- **Resumen de consumo en `auto`**: al terminar imprime prompt/completion tokens y, si el servidor lo informa, tokens reutilizados del KV cache.
- **Fix de orden de montajes**: `--tmpfs /tmp` se aplica antes del bind del workspace; un proyecto dentro de `/tmp` ya no queda tapado (bwrap `Can't chdir`).
- **`lai verify --external`**: conecta la capa de contratos con un verificador externo; mapea `safe|unsafe|timeout|unknown` al veredicto acotado y sale con código 2 si no es éxito. `--required` hace fail-closed.
- **DOCS/CAMBIOS_2026-11-28_MEJORAS4.md** (Regla 10).
- **Diagnóstico del sandbox (2026-11-28)**: `lai doctor` y `lai status` informan bwrap, preflight, modo (opt-in/obligatorio) y si la red está permitida. Con `LAI_REQUIRE_SANDBOX=1` y sin sandbox, `doctor` lo marca como error.
- **Red opcional dentro del sandbox**: `LAI_SANDBOX_ALLOW_NET=1` o `"sandbox_network": true` añade `--share-net` manteniendo el aislamiento de PID/mount/IPC. Por defecto sigue bloqueada.
- **Guarda de manifiestos en `run_command`/`bash`**: rechaza redirecciones (`> Cargo.toml`), heredocs, `rm`, `tee`, `truncate`, `dd of=` y `mv`/`cp` sobre manifiestos, salvo `allow_manifest_overwrite: true`. Mejor esfuerzo; la ofuscación puede saltarla y el sandbox es el control fuerte.
- **Allowlist de comandos opt-in en `auto`**: `LAI_COMMAND_ALLOWLIST=1` enruta `run_command`/`bash`/`run_python` por el `PolicyEngine`; `LAI_ALLOW_COMMANDS=make,sed` amplía la lista y `LAI_PROTECTED_PATHS` las rutas protegidas. Por defecto desactivada.
- **DOCS/PLAN_MEJORAS_2026-11-28.md** y **DOCS/CAMBIOS_2026-11-28_MEJORAS2.md** (Regla 10).
- **Sandbox con entorno limpio y `/run` oculto**: `--clearenv` + solo `PATH`, `HOME`, `TERM`, `LANG`, `CARGO_HOME`, `RUSTUP_HOME`; ya no se filtran `GITHUB_TOKEN`, `AWS_SECRET_ACCESS_KEY` ni `SSH_AUTH_SOCK`. `--tmpfs /run` oculta los sockets de Docker/systemd. 4 tests.
- **`edit` tolerante a indentación**: si `old_string` no coincide byte a byte, busca una ventana única ignorando espacios y reaplica la indentación real del archivo. 4 tests.
- **Sentinel de entrega en el perfil `bash`**: `echo COMPLETE_TASK_AND_SUBMIT_FINAL_OUTPUT` termina el bucle (técnica de mini-SWE-agent).
- **Parser XML de tool calls**: si el modelo emite `<tool_call><function=…>` en lugar de JSON (algunos locales cambian de formato a mitad de corrida), se recupera en vez de interpretarlo como "tarea terminada". 4 tests.
- **Coherencia registro/esquemas de herramientas**: test que exige que toda herramienta registrada tenga esquema y viceversa; el perfil bash expone exactamente una. Pruebas de ataque del sandbox (escritura fuera del workspace, `/run` vacío).
- **DOCS/CAMBIOS_2026-11-28_MEJORAS3.md** (Regla 10).
- **Sandbox bubblewrap en el CLI Rust (2026-11-28)**: portado de la rama `feat/fase-0-1-harness` según `DOCS/ADR-0001-rama-fase-0-1-harness.md`. `run_command`, `bash` y `run_python` aceptan `"sandbox": true` (workspace rw, `/tmp`, sin red, `--cap-drop ALL`). `lai --sandbox` / `LAI_REQUIRE_SANDBOX=1` lo hacen obligatorio y **fail-closed**: si bwrap no está disponible, la llamada falla en vez de ejecutar sin aislamiento. Preflight con sonda real de namespaces (detecta restricciones AppArmor). 5 tests de sandbox.
- **Capa de contratos para verificadores externos** (`lai_rust/src/contracts.rs`): `ExternalVerdict` (safe/unsafe/timeout/unknown) mapeado al `VerificationVerdict` acotado y `AdmissionGate` para exigir medición antes de adoptar una herramienta. Portado y adaptado; todavía no conectado a un verificador real. 8 tests.
- **`apply_patch` pasa por la guarda de manifiestos**: rechaza parches que eliminen ≥75 % de un `Cargo.toml`, `package.json`, etc. o que lo borren, salvo `allow_manifest_overwrite: true`. Cierra el límite declarado en `CAMBIOS_2026-11-28.md`. 4 tests.
- **DOCS/ADR-0001-rama-fase-0-1-harness.md**: decisión de rescatar sandbox y contratos y archivar el resto de la rama (13 commits, 10.210 líneas).

### Changed
- **CI local cubre Rust (2026-11-28)**: `scripts/ci_local.sh` ejecuta `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings` y `cargo test` como pasos obligatorios; en modo `--ci` la ausencia de `cargo` falla. `make check` incluye `rust-check`; nuevos targets `rust-check` y `gateway-check` (`go build` opcional).
- **`AGENTS.md` deja de afirmar un sandbox inexistente**: el CLI Rust ejecuta `run_command`/`run_python` sin aislamiento; la nota ahora lo dice y remite a `SECURITY.md`.
- **`README.md` etiqueta las secciones del CLI Python legado**: «Tool Registry (50+ tools)» y «AutoMode Intelligence» ya no se atribuyen al Rust, que tiene 15 herramientas y un bucle de herramientas sin Plan/ReAct/Reflection.
- **`DOCS/README.md` al día**: índice completo de registros 27–28, arquitectura con Rust como implementación principal y nota sobre `-ngl` según VRAM.

### Fixed
- **El motor de verificación no medía los tests**: `cargo test --message-format=json` no emite eventos `reason == "test"`; ahora se parsea el resumen real de cargo/libtest y de pytest. 4 tests del parser.
- **Repositorio sin artefactos de build**: se retiraron del índice 345 archivos de `lai_rust/target/` (82 MB) y 6 JSON de `sessions/`, que ya estaban en `.gitignore` pero se habían añadido antes. Los archivos siguen en disco. El índice pasa de ~85 MB a ~3 MB.

### Added
- **Guarda de manifiestos en `write_file`/`edit` (2026-11-28)**: reemplazar entero un `Cargo.toml`, `package.json`, `pyproject.toml`, `go.mod`, `Gemfile`, etc. se rechaza salvo `allow_manifest_overwrite: true`; el error recomienda `edit` para un cambio puntual. Cierra el hallazgo del benchmark del 2026-11-26 en el que el agente sustituyó `Cargo.toml` por contenido inventado. 5 tests.
- **Los enunciados del benchmark declaran las restricciones**: `run_benchmark.sh`, `run_competition.sh`, `run_stress.sh` y `swebench/run_eval.py` piden no eliminar ni reemplazar APIs públicas existentes ni sustituir `Cargo.toml`. Cierra el segundo hallazgo del benchmark (una firma pública cambiada rompió un test preexistente).
- **DOCS/CAMBIOS_2026-11-28.md**: registro antes/después (Regla 10) de las reparaciones y pendientes cerrados de esta tanda.
- **Corrida SWE-bench con llama.cpp en GPU (2026-11-27)**: 10 instancias, 8 parches, **2 resueltas** (`pytest-dev__pytest-5809`, `matplotlib__matplotlib-13989`), 0 errores de infraestructura. Tasa de extremo a extremo 2/10 (20 %). Tabla completa en `BENCHMARKS.md`; registro antes/después en `DOCS/CAMBIOS_2026-11-27_SWEBENCH.md`.
- **DOCS/CAMBIOS_2026-11-27_SWEBENCH.md**: registro antes/después (Regla 10) de la puesta en marcha de llama.cpp, la revisión de la aplicación y las correcciones que destapó el benchmark.
- **`lai auto`: escalada por presupuesto de turnos**: si pasa la mitad del presupuesto sin ninguna edición, se le indica al modelo cuántos turnos quedan y se le pide aplicar el arreglo. Medido: los parches producidos pasaron de 5/10 a 8/10.
- **`LlmClient::with_temperature` + `LAI_TEMPERATURE`**: `auto` usa 0.2 por defecto en lugar de 0.7 fijo.
- **DOCS/CAMBIOS_2026-11-27_MEJORAS.md**: registro antes/después (Regla 10) de la tanda de eficiencia: perfil `bash`, presupuesto de contexto, `edit`, comandos reales y deadlock de telemetría.
- **Perfil de herramientas `bash`** (`lai auto --profile bash`): expone una sola herramienta y un prompt de ~800 caracteres en lugar de 14 esquemas. Inspirado en mini-SWE-agent (cifra externa, no reproducida por lai): un agente bash-only es competitivo y arranca más rápido. `--profile full` sigue siendo el valor por defecto. Medido contra un servidor [OI] falso: `tools: 1` frente a 14.
- **`context_budget.rs`**: presupuesto de contexto para modelos pequeños. Antes de cada llamada de `auto` se eliden las salidas de herramientas antiguas (conservando sistema, tarea y los 4 turnos recientes), sin borrar mensajes `tool` para no romper el protocolo de function calling. Ventana configurable con `LAI_CONTEXT_WINDOW` (por defecto 32768). 6 tests.
- **Herramienta `edit`** (search/replace): modifica un archivo reemplazando un fragmento exacto, con `replace_all` opcional. Falla en voz alta si el fragmento no aparece, es ambiguo o es idéntico al nuevo, y pasa por el `PolicyEngine`. 5 tests.
- **`lai auto --output <dir>`** escribe `lai-auto-<fecha>.md` con la tarea, cada llamada y su resultado (antes el flag solo imprimía una línea).
- **DOCS/CAMBIOS_2026-11-27.md**: registro antes/después (Regla 10) de la revisión, pruebas y reparación del cliente LLM, las herramientas, la política, el servidor MCP y el lint.
- **Resultados finales del piloto SWE-bench (5 instancias, 2026-11-26)**: 1 patched / 4 timeout; única evaluable `django__django-12209` → no resuelta (0/1). Contexto medido 32768, hardware i7-10510U 15.8 GB sin GPU. 4 timeouts causados por `apply_patch` devolviendo `Ok` al fallar (bug ya corregido en 56d49c2, el binario del piloto no lo incluía). Tabla completa en `BENCHMARKS.md` con contexto real y honestidad explícita.
- **Dependencias muertas eliminadas** (`lai_rust/Cargo.toml`): 27 crates declarados y nunca importados (tree-sitter y sus 7 gramáticas, `blake3`, `indicatif`, `colored`, `dashmap`, `itertools`, `petgraph`, `serde_yaml`, `syn`/`quote`/`proc-macro2`, `nix`, `tokio-tungstenite`, `tungstenite`, `rustls-pemfile`, `webpki-roots`, `mime_guess`, `async-stream`, `tracing-subscriber`, `base64`, `rand`). `cargo check --all-targets` ya no emite avisos `unused dependency`; el árbol de dependencias y el tiempo de compilación se reducen sin tocar código.
- **Guarda anti-destrucción en `write_file`** (`lai_rust/src/tools.rs`): si el archivo existe, tiene 40+ líneas y el contenido nuevo es menos del 25 % del original, la escritura se rechaza con un error que recomienda `apply_patch` o `allow_shrink: true`. Motivada por un caso real: el agente sustituyó las 1911 líneas de `django/db/models/base.py` por las 18 del ejemplo del issue. 5 tests Rust nuevos.
- **Guía de herramientas actualizada** (`commands.rs`): `apply_patch` pasa a ser la vía recomendada para modificar archivos existentes; se avisa de que el código de ejemplo del issue no es la solución.
- **swebench/summarize.py + test_summarize.py**: cruza los metadatos del agente con el informe de evaluación y emite la tabla markdown para `BENCHMARKS.md`. Lo no medido aparece como `—`; sin evaluación avisa en vez de mostrar un cero. Admite `--run-id` y `--md`. 15 tests offline.
- **swebench/run_pilot.sh**: piloto de 5 instancias, una por parser oficial, con `--keep-going` y `--force`; encadena `evaluate.py` y `summarize.py` al terminar (`SKIP_EVAL=1` para saltarlo, `RUN_ID=...` para fijar el informe).
- **Contexto medido en los metadatos**: `run_eval.py` guarda `context_length` leído de `/api/ps` después de cada corrida (nunca un valor supuesto).
- **swebench/docker_env.py + test_docker_env.py**: diagnóstico compartido del motor Docker. Devuelve la causa real del fallo (binario ausente, motor colgado, versión de servidor antigua) y pistas accionables, en lugar de un mensaje genérico tras 30 s de espera. 15 tests offline.
- **swebench/make_oracle_predictions.py**: genera predicciones con el parche oficial del dataset para validar `evaluate.py` sin ejecutar el agente. Si el evaluador es correcto, todas salen `resolved`.
- **swebench/fetch_dataset.py `--via {auto,api,datasets}`**: descarga del dataset por la API pública de HuggingFace con sólo la stdlib (`urllib`, páginas de 100 filas). Ya no es obligatorio `pip install datasets`. Verificado: 500 instancias de `SWE-bench_Verified` con `image`, `eval_script`, `log_parser` y `eval_type`.
- **DOCS/CAMBIOS_2026-11-26_DOCKER.md**: registro antes/después (Regla 10) del desbloqueo de Docker, la descarga del dataset y los arreglos del script de compilación.
- **DOCS/CAMBIOS_2026-11-26_MEJORAS2.md**: registro antes/después (Regla 10) de la tanda de mejoras y pruebas: guarda local, parser de tool calls, formato/lint, rutas configurables, scripts y mediciones.
- **swebench/test_prepare.py, test_run_eval.py, test_harness_offline.py**: 60 tests offline adicionales (75 en total con `test_evaluate.py`) que cubren preparación de imágenes, clasificación de resultados, preflight de Ollama, normalización del dataset, escritura atómica, wrapper del `eval_script` y graduación. No requieren Docker, HuggingFace ni red.
- **DOCS/CAMBIOS_2026-11-26_PENDIENTES.md**: registro antes/después (Regla 10) de la tanda de trabajo sin Docker.
- **swebench/evaluate.py**: etapa 4 del harness — evaluación oficial. Aplica el parche del modelo, ejecuta el `eval_script` oficial de cada instancia, parsea los logs con el parser oficial (pytest, pytest_v2, pytest_options, django, seaborn, sympy, matplotlib) y calcula `FAIL_TO_PASS`/`PASS_TO_PASS` y *resolved* con la semántica oficial. Separa fallos de infraestructura, escribe `report.json`/`report.md` y logs por instancia. Reanudable vía `data/state.json`.
- **swebench/test_evaluate.py**: 15 tests offline (sin Docker) de parsers, graduación, marcadores, inyección del código de salida y saneado de `run_id`.
- **swebench/**: harness incremental para SWE-bench Verified (descarga del dataset, preparación de imágenes Docker reanudable, compilación de un binario compatible con glibc 2.35, ejecución del agente en contenedor y captura de parches en formato oficial). Validado de punta a punta con `astropy__astropy-12907` en la etapa de ejecución.
- **DOCS/INFERENCIA_LOCAL_BAJA_GAMA.md**: guía de inferencia local en CPU para equipos de 8–16 GB sin GPU (ancho de banda, cuantización para código, decodificación especulativa, caché KV, ternarios, MoE, bucle de verificación y metodología de medición). Las cifras citadas son investigación externa, **no reproducida por lai**.
- **Regla 11 (Baja gama: medir antes de recomendar):** exige medir una variable a la vez, calcular el techo de ancho de banda, aplicar la compuerta de contexto completo y marcar las cifras externas como no reproducidas.
- **Regla 0 (Misión Fundacional):** lai existe para impulsar IAs locales, abiertas y soberanas. Open source first, sin dependencia de claves/API keys, sin dependencia de cuentas en la nube, software gratuito y de calidad, privacidad por diseño. Cualquier feature que introduzca dependencia obligatoria de cloud requiere aprobación explícita.
- **Regla 10 (Documentación obligatoria de cambios):** Nueva regla que exige crear documento de cambios propuestos antes de modificar código, documentar estado ANTES y DESPUÉS de cada cambio individual, y mantener trazabilidad para favorecer el trabajo en equipo. Prohíbe cambios silenciosos o en batch sin documentación intermedia.

### Fixed
- **`lai tui` sin TTY daba un error de sistema poco amable y podía dejar la terminal en modo raw**: ahora comprueba que stdin y stdout son terminales y explica cómo usar `lai chat`/`lai auto`/`lai mcp`; además restaura la terminal aunque el bucle de eventos falle. Verificado con PTY: sale con código 0 y emite `LeaveAlternateScreen` + `show_cursor`.
- **`ruff check .` fallaba con `PLC0207`** en `swebench/run_eval.py` (regresión del commit `9f06f7a`): `split(":", maxsplit=1)`.
- **Configuración de Ruff migrada a `[tool.ruff.lint]`**: `select`, `ignore` y `fixable` ya no están en la sección obsoleta; `ruff check .` deja de emitir el aviso de configuración.
- **`lai bench` presentaba resultados mock como éxito**: `bench all` y `bench run` usaban `MockBenchmarkAdapter` y mostraban «✅ Success: true … 100 %» con latencia 0 ms. Ahora avisan de que no miden nada y cada línea lleva `⚠ MOCK` (Regla 6).
- **`edit` podía destruir un archivo**: un `old_string` igual a casi todo el archivo dejaba 5 líneas de 71 (medido en `pytest-5809`). Ahora aplica la misma guarda anti-destrucción que `write_file`.
- **`grep`/`find_files` con una ruta inexistente devolvían «No matches»**, así que el modelo probaba rutas inventadas hasta agotar las iteraciones. Ahora devuelven un error explícito.
- **El bucle de `auto` giraba hasta el final repitiendo la misma llamada**: en `pytest-10081` fueron 9 repeticiones del mismo `read_file`. Ahora se detiene con un mensaje claro.
- **`auto` empujaba al modelo a seguir trabajando después de editar**, repitiendo `write_file` dos veces. Ahora una respuesta en prosa tras una edición se acepta como final.
- **`swebench/run_eval.py` — la traducción del base-url rompía Linux**: se traducía siempre a `host.docker.internal`, que no resuelve con `--network host` en Linux nativo. Ahora depende de la plataforma y del modo de red, y en bridge se añade `--add-host host.docker.internal:host-gateway`.
- **`swebench/run_eval.py` — `extract_patch` corrompía diffs** que terminaban con una línea de contexto vacía (`.strip()` borraba el espacio): `git apply` respondía `corrupt patch at line 12`. Ahora solo se quitan los saltos de línea del delimitador.
- **`swebench/evaluate.py` — el informe ocultaba los parches vacíos**: la «tasa de resolución» se calculaba solo sobre instancias puntuadas. Ahora muestra también la tasa de extremo a extremo.
- **`swebench/run_eval.py` — el enunciado no indicaba los tests**: el agente leía archivos y nunca comprobaba nada. Ahora incluye los nombres de los `FAIL_TO_PASS` y cómo ejecutarlos (no revela el parche).
- **`telemetry.rs` — deadlock en todos los `record_*`**: el guard del `if let` mantenía el mutex y el segundo `lock()` colgaba el proceso. Medido: `lai verify` no terminaba nunca (código 124 a los 20 s). Ahora un helper `with_telemetry` toma el guard una sola vez. Test de regresión incluido; `lai verify --level 1` termina en 156 ms.
- **`verification_engine.rs` — todo proyecto Python reprobaba la sintaxis**: se ejecutaba `python3 -m py_compile .`, que no acepta directorios (`[Errno 21] Is a directory`). Ahora se usa `compileall -q .`. Además, si `ruff`/`mypy`/`eslint` no están instalados, el nivel pasa como omitido en lugar de fallar.
- **`commands.rs` — siete subcomandos eran stubs**: `repo-map`, `verify`, `diagnose`, `metrics`, `baseline`, `memory` y `checkpoint` imprimían «to be implemented» aunque sus motores existían. Ahora ejecutan el motor real (verificado a mano). `repair` diagnostica el `--error` y `plan` explica que necesita modelo local.
- **`baseline.rs` — `lai baseline create` fallaba con «key must be a string»**: `BaselineMetric` derivaba `Serialize`, así que `Custom(String)` se convertía en `{"Custom": "x"}`, que no es una clave JSON válida. Ahora se serializa como cadena (`custom_files`, `custom_lines`…). `show` y `compare` aceptan además el ID corto que imprime `list`.
- **`repomap.rs` — símbolos mutilados y directorios de build recorridos**: la extracción se unificó en `repomap::extract_symbols` (usada también por la herramienta `repo_map`) y el recorrido respeta `is_skipped_dir()`.
- **`lai_rust/llm.rs` — `tool_choice` se enviaba como `null`**: `#[serde(untagged)]` serializaba `None`/`Auto`/`Required` como `null` en vez de `"none"`/`"auto"`/`"required"`. Ahora hay `Serialize`/`Deserialize` manuales, con soporte de `{"type":"function",…}`.
- **`lai_rust/llm.rs` — `content: null` rompía la respuesta**: cuando el turno solo llevaba `tool_calls`, el servidor devuelve `"content": null` y fallaba la deserialización completa. Se lee como cadena vacía. `ToolCall.id`/`call_type` pasan a opcionales y `function.arguments` acepta objeto o string.
- **`lai_rust/llm.rs` — redirecciones saltaban la Regla 4**: `reqwest` seguía redirecciones a cualquier host. Ahora la política de redirecciones comprueba `is_local_url()` en cada salto y solo permite destinos remotos con `--allow-remote`.
- **`lai_rust/tools.rs` — `run_command`/`run_python` sin timeout real**: `Command::output()` no tiene límite y el `timeout` del esquema se ignoraba. `run_with_timeout()` mata el grupo de procesos completo (`process_group(0)` + `SIGKILL`), necesario porque `sh -c` deja hijos vivos con los pipes abiertos. Medido: `sleep 5` con `timeout: 1` termina en 1 s.
- **`lai_rust/tools.rs` — `write_file` vaciaba el archivo si faltaba `content`**: el valor por defecto era `""` y la llamada devolvía éxito. Ahora es un error explícito.
- **`lai_rust/tools.rs` — `apply_patch` caía a `"."` con un `path` que no era directorio**, aplicando el parche en el lugar equivocado. Ahora falla con un mensaje claro; el fallback a `patch` también se usa cuando `git` no está instalado.
- **`lai_rust/tools.rs` — `repo_map` mutilaba los símbolos**: cortaba en el byte 4 (`async fn foo` → `fn c fn foo`), no veía `pub fn`/`pub struct`/`enum`/`trait` y recorría `target/` y `node_modules/`. Nueva `symbols_in_source()` y el mismo filtro de directorios que `grep`.
- **`lai_rust/tools.rs` — carrera al borrar el temporal de `run_python`**: se guardaba solo la ruta y el archivo se borraba antes de escribir. Ahora se usa `into_temp_path()`.
- **`lai_rust/policy.rs` — `../fuera.txt` pasaba la frontera del workspace**: para rutas inexistentes no se colapsaba `..` y el prefijo coincidía. Nueva `resolve_for_policy()` (canonicaliza la ruta, o el padre, o colapsa léxicamente).
- **`lai_rust/policy.rs` — rutas protegidas comparadas por subcadena**: `notsrc/main.rs` y `Cargo.toml.bak` se bloqueaban. Ahora se comparan componentes.
- **`lai_rust/policy.rs` — `src/` estaba protegido en cualquier proyecto**: la guarda de las fuentes de lai se aplicaba también al repositorio del usuario, donde `src/` es justo lo que hay que editar. Ahora solo se activa si el workspace es el propio lai (`is_lai_workspace()`), y se añaden `.env`, `.ssh`, `.netrc`, `.npmrc`, `.pypirc` e `id_rsa`/`id_ed25519` como protegidos siempre.
- **`lai_rust/commands.rs` — `auto` no consultaba el `PolicyEngine`**: llamaba la función de la herramienta directamente. Ahora `write_file` y `apply_patch` pasan por `ToolRegistry::call_tool()`. Comprobado: `.git/config` y `../escape.txt` se rechazan, `ok.txt` se escribe.
- **`lai_rust/commands.rs` — el normalizador borraba `allow_shrink` y `timeout`**: la guarda anti-destrucción pedía reintentar con `allow_shrink: true`, el normalizador lo eliminaba y el reintento fallaba igual. También faltaba `python3` en la detección de comandos de shell.
- **`lai_rust/mcp_server.rs` — `resources/*` roto en Linux nativo**: se anunciaban URIs `file:///workspace/…` y se leían de `/workspace`, ruta que solo existe en los contenedores de SWE-bench. Además, `resources/read` comprobaba `starts_with("/workspace")` sin canonicalizar, así que `file:///workspace/../../etc/passwd` se leía. Ahora se resuelve contra el workspace real y se canonicaliza.
- **`lai_rust/services.rs` — binarios del `PATH` dados por ausentes**: `Path::new("llama-server").exists()` es falso aunque esté instalado. Ahora `resolve_executable()` usa `which`.
- **Lint: `make check` no podía pasar**: `ruff check .` daba 466 errores en archivos generados y demos (`lai_rust/calc.py` contiene C++, `test_project/`, `lai_fixed.py`, `fastapi_server.py`, `lai_self_improve.py`), en los scripts de `swebench/` y en un cuerpo muerto de `tests/test_lai.py`. Se excluyeron los archivos que no son producto, se añadieron `per-file-ignores` documentados para `swebench/**` y se corrigieron los errores reales. `ruff check .` → All checks passed.
- **swebench (progreso invisible)**: `run_eval.py`, `evaluate.py` y `prepare.py` activan `line_buffering` en `stdout`. Con la salida redirigida a un archivo, Python la bufferiza por bloques y un piloto de 22 minutos no mostraba ni una línea de progreso; solo aparecían los avisos de `stderr`, que no se bufferiza.
- **`apply_patch` devolvía éxito cuando el parche fallaba**: terminaba con `Ok("Patch failed...")`, así que el bucle imprimía `✓ Done` y el modelo creía haber aplicado el cambio. Medido en el piloto: `qwen2.5-coder:7b` repitió el mismo parche cuatro veces hasta agotar los 1500 s. Ahora devuelve `Err` con el stderr real y una instrucción concreta.
- **Sin detección de bucles en `auto`**: un modelo pequeño puede repetir indefinidamente la misma llamada. Ahora se cuenta la firma `herramienta + argumentos` y a partir de la cuarta repetición no se ejecuta: se le dice al modelo que cambie de estrategia. 2 tests.
- **`apply_patch` ensuciaba el árbol al fallar (Windows)**: `patch -p1` reescribe el archivo con CRLF y deja `.orig`/`.rej` aunque el hunk no encaje. Ahora se hace `git apply --check` antes de aplicar y `patch` solo se usa (con `--dry-run` previo) si el directorio no es un repositorio. Un parche fallido no escribe nada; verificado con test.
- **swebench/evaluate.py — parches que rompen la importación**: si el parser no encontraba resultados y `SUITE_RAN` no coincidía, la instancia quedaba «no puntuable» y desaparecía del denominador, inflando la tasa de resolución. Ahora, si el wrapper capturó el código de salida de los tests, la instancia se puntúa y los `FAIL_TO_PASS` fallan como corresponde. Detectado con un parche real que rompió `django.db.models`.
- **swebench/summarize.py — slug incompatible con run_eval.py**: `qwen2.5-coder:7b` se convertía en `qwen2_5_coder_7b` en vez de `qwen2.5-coder_7b`, así que no encontraba los metadatos. Ahora usa la misma regex y, si el nombre no existe, escanea todos los `*.meta.json` buscando filas de ese modelo.
- **swebench/build_lai_for_swebench.sh**: el contenedor de compilación fallaba siempre por dos motivos acumulados. (a) Hacía `. /cargo/env`, que no existe cuando el caché de rustup viene de otra versión; ahora exporta `CARGO_HOME`/`RUSTUP_HOME`/`PATH` e instala con `--no-modify-path`, comprobando `command -v cargo`. (b) Git Bash entrega rutas `/c/DESA/...` que Docker Desktop no monta, así que `cp -r /src/.` fallaba; ahora se convierten con `cygpath -m` antes del `docker run -v`. (c) `cp -r /src/. /build/` copiaba los 7.2 GB de `lai_rust/target` para borrarlos inmediatamente después, lo que dejaba el build «colgado» más de 19 minutos; ahora se usa `tar --exclude=./target --exclude=./.git`.
- **swebench/evaluate.py**: acepta `FAIL_TO_PASS`/`PASS_TO_PASS` vacíos, que el dataset oficial trae legítimamente (django y sphinx). Antes abortaba con «datos incompletos». Verificado: 5/5 instancias con parche oficial resueltas.
- **swebench/run_eval.py**: el binario se monta en `/tmp/lai_bin/lai` y se copia con `chmod +x` dentro del contenedor (en Windows el bit de ejecución no viaja con el bind mount; montar el directorio hacía fallar `cp` con «Not a directory»); rutas de `--mount` con `.as_posix()`; rc 90/91 y el rechazo de la Regla 4 clasificados como error de infraestructura en vez de `no_patch`; el aviso de base-url y el de contexto ya no afirman valores por defecto que no se han medido.
- **swebench/build_lai_for_swebench.sh**: `CARGO_TARGET_DIR=/cargo/target` para que el volumen de caché también guarde los artefactos de compilación (antes cada build recompilaba las dependencias, ~25 min).
- **Regla 4**: `is_local_url()` acepta `host.docker.internal` y `gateway.docker.internal`, necesarios para que `lai` alcance un Ollama local desde dentro de un contenedor. Los alias resuelven a la propia máquina, así que no relajan la misión local. 6 tests.
- **Escrituras de estado concurrentes**: `prepare.py`, `evaluate.py`, `run_eval.py` y `fetch_dataset.py` usaban un `.tmp` de nombre fijo, así que dos procesos a la vez morían con `PermissionError`. Ahora el temporal incluye PID y sufijo aleatorio y se limpia en `finally`.
- **swebench/run_eval.py**: el `--base-url` se pasaba al agente sin traducir. Medido con la imagen de django: dentro del contenedor `http://127.0.0.1:11434` no llega a Ollama ni con `--network host` ni con bridge, mientras que `http://host.docker.internal:11434` funciona en ambos. Se añadió `container_base_url()` (traducción automática) y `container_base_url_warning()` (aviso en el preflight). Cuatro tests nuevos.
- **lai_rust/llm.rs**: la Regla 4 no estaba implementada en el código. `LlmClient` enviaba peticiones a cualquier endpoint y los flags `--allow-remote` de `chat`, `code` y `auto` se ignoraban (parámetros con prefijo `_`). Ahora `is_local_url()` valida loopback, rangos privados, link-local y sufijos `.local`/`.localhost`, `check_endpoint()` aborta antes de la petición y el override requiere `--allow-remote`. Cinco tests nuevos.
- **lai_rust/auto**: el parser de tool calls en bloques ```` ```json ```` fallaba con los modelos pequeños y era la causa real del 0 PASS del benchmark en CPU. `serde_json` rechazaba el JSON porque el `content` traía saltos de línea literales; además solo se aceptaba la clave `"tool"` y `arguments` solo como objeto. Ahora se reparan los caracteres de control dentro de cadenas, se aceptan `tool`/`name`/`tool_name`/`function`, `arguments` como objeto o string JSON, fences sin etiqueta o en mayúsculas, y se ignoran bloques de código que no son JSON. Siete tests nuevos.
- **lai_rust/services.rs**: rutas absolutas de la máquina del autor (`/home/kubuntu/...`). Ahora los binarios se resuelven por entorno: `LAI_LLAMA_SERVER`, `LAI_GATEWAY_BIN`, `LAI_GATEWAY_DIR`, `LAI_OLLAMA_BIN`.
- **lai_rust/main.rs, repair_engine.rs**: avisos de compilación (`base_url`, `quick`, `compare_file`, `bench_file` sin usar; locales muertos en `repair_engine`). `bench-swe` ahora usa e imprime esos parámetros.
- **run_competition.sh, run_stress.sh**: rutas del autor, `jq` obligatorio, `set -e` que abortaba al primer fallo del agente y mojibake. Ahora resuelven el binario desde el repo, degradan sin `jq`, capturan `agent_rc` y omiten de verdad los modelos ausentes.
- **lai_rust/fix_main.py**: eliminado. Era un script que reescribía `main.rs` y no formaba parte del build.
- **scripts/check_docs.py**: el script solo informaba y siempre salía con 0, así que `make check` no detectaba regresiones. Ahora clasifica severidades (`ok`/`info`/`warning`), conserva intactos los documentos históricos, deja de tratar `16384` como error (es la recomendación de SWE-bench) y devuelve código 1 solo ante fallos reales como la opción de formato de razonamiento obsoleta.
- **AGENTS.md**: el árbol de `lai_rust/src/` listaba módulos inexistentes (`automode.rs`, `agents.rs`, `session.rs`, `thinking.rs`, `config.rs`) y la tabla de migración prometía paridad total. Ahora refleja `lib.rs`, los 19 subcomandos y las 13 herramientas reales, y advierte de que el CLI Rust no incluye `serve`/`review`/`fix`/`search`.
- **ESTADO_ACTUAL.md**: describía el CLI en Python como principal y fijaba la versión en 0.0.2. Se añadió un aviso de vigencia y una sección con el estado verificado de `lai_rust/` (0.1.0), incluidas las comprobaciones no ejecutadas (`cargo fmt`/`clippy` no instalados).
- **ROADMAP.md**: presentaba como pendientes un stack `docker-compose` (langfuse, joern, mem0, neo4j, Dafny, TLA+, Marabou…) que no forma parte del lai actual. Se marcó como registro histórico y se redirigió a los pendientes reales.
- **run_benchmark.sh**: contenía rutas absolutas de la máquina del autor (`/home/kubuntu/lai/...`), usaba `jq` de forma obligatoria y `set -e` abortaba el benchmark cuando el agente fallaba. Ahora resuelve el binario desde el propio repo (`LAI_BIN`), degrada sin `jq`, registra `agent_rc` por tarea y no aborta ante un fallo del agente.
- **swebench/run_eval.py**: la clasificación de resultados y la extracción del diff estaban embebidas en `run_instance()` y no se podían probar sin Docker; ahora son funciones puras (`classify_result`, `extract_patch`). Los errores de enlazado dinámico se detectan antes que el código de salida genérico, y `slug()` sanea también puntos iniciales.
- **swebench/evaluate.py**: la validación de campos obligatorios se extrajo a `validate_instances()` para poder probarla sin Docker.
- **swebench/run_eval.py**: `set -e` alrededor de `lai` descartaba el diff cuando el agente fallaba; ahora se captura el código de salida y el diff se emite siempre. Los fallos de infraestructura (imagen ausente, CLI no ejecutable, glibc incompatible, timeout) ya no se escriben como predicciones vacías. Preflight solo de las instancias pendientes; nombres de contenedor únicos; limpieza ante timeout; `shlex.quote` en el comando interno.
- **swebench/prepare.py**: un timeout de `docker pull` dejaba la instancia en `pulling`; ahora se registra como `error`. Usa la imagen del dataset, limpia errores antiguos y admite `--platform` y `--min-free-gb`.
- **swebench/fetch_dataset.py**: el dataset por defecto era `princeton-nlp/SWE-bench_Verified`, que no incluye `image`/`eval_script`/`log_parser`/`eval_type`. Ahora usa `SWE-bench/SWE-bench_Verified`, escribe de forma atómica y avisa si los datos existentes no sirven para evaluar.
- **lai_rust/tools.rs**: `find_files` hacía `unwrap()` sobre el glob y entraba en *panic* con un patrón inválido; ahora devuelve un error. `grep` era una comparación literal que recorría `.git`/`target`/`node_modules`; ahora soporta regex, `case_insensitive` y `glob`, omite ruido y binarios, y ordena la salida. `read_file` leía archivos completos; ahora acepta rangos. `list_dir` ordena. `apply_patch` respeta `path` y usa `git apply` con *fallback* a `patch -p1`.
- **lai_rust/auto**: el contexto del proyecto se inyectaba sin límite; ahora se acota a 8 000 caracteres (cabeza+cola) para no desplazar la tarea.
- **lai_rust/auto**: el resultado de cada herramienta se trunca a 6 000 caracteres (cabeza y cola con marcador). Leer un archivo grande desbordaba el contexto del modelo y le hacía olvidar la tarea.
- **lai_rust/auto**: el *nudge* reinyecta ahora la tarea completa y ordena actuar de forma directiva; antes el modelo respondía "no hace falta herramienta" y terminaba sin cambios.
- **lai_rust/Cargo.toml**: `reqwest` con `default-features = false` (solo rustls). Elimina la dependencia de OpenSSL, que rompía la compilación en contenedores limpios.
- **lai_rust/auto**: tool calling arreglado para modelos no optimizados. `lai auto` usa ahora function calling nativo ([OI] `tools`/`tool_choice`) con fallback al protocolo de bloques JSON, y añade un *nudge* cuando el modelo responde en prosa sin llamar herramientas. `qwen3:8b` pasa de 0/3 a 3/3 tareas en el benchmark rápido.
- **lai_rust/auto**: los argumentos con `\n` literales (JSON doble-escapado) se desescapan antes de escribir el archivo; antes el fichero quedaba en una sola línea.
- **lai_rust/context.rs**: El análisis profundo de proyecto ahora completa realmente la estructura de código (módulos, funciones, tipos, imports y entry points); antes `modules` y `patterns` quedaban siempre vacíos.
- **lai_rust/context.rs**: El walker ahora poda `target/`, `node_modules/`, `.git/`, cachés y directorios ocultos, y omite archivos binarios, no-UTF8 o mayores a 512 KB en lugar de fallar o degradar el rendimiento.
- **lai_rust/context.rs**: Detección de entry points ignora código de ejemplo dentro de strings raw/triple-quoted.
- **lai_rust/context.rs**: Los objetivos se extraen solo de secciones de Goals/Objectives/Mission, se deduplican, se limitan a 20 y se limpian de Markdown.

### Improved
- **Benchmarks (CPU sin GPU)**: dos corridas propias en un equipo sin GPU dedicada (`qwen2.5-coder:3b`, i7-10510U, 15.8 GB RAM). La primera (870.5 s) se midió con el parser de tool calls defectuoso; la segunda, con el parser corregido, dio 0 PASS / 1 PARTIAL / 2 FAIL en 1855.5 s y reveló que el modelo reescribe código que funcionaba y sobrescribe `Cargo.toml`. Ambas se registran como mediciones puntuales, no como conclusiones (Regla 11). Detalle en `BENCHMARKS.md`.
- **Medición de contexto**: `scripts/measure_context_throughput.sh` compara dos instancias de Ollama con distinto `OLLAMA_CONTEXT_LENGTH` sobre el mismo prompt. Resultado medido: 7.11 tok/s con 32768 y 7.07 tok/s con 16384, diferencia indistinguible del ruido. Se corrigió la afirmación previa de que el contexto cargado era 4096: `/api/ps` muestra 32768.
- **Benchmarks**: `run_benchmark.sh`, `run_competition.sh` y `run_stress.sh` verifican de forma honesta (hash de archivo antes/después + tests obligatorios), reportan `PARTIAL`/`TIMEOUT`, soportan límite de tareas, timeout por tarea y ejecución en paralelo. Resultados en `BENCHMARKS.md`.
- **lai_rust/context.rs**: Detección de stack en monorepos (manifiestos anidados como `lai_rust/Cargo.toml` o `gateway-go/go.mod`) y clasificación por lenguaje dominante en lugar de solo el manifiesto raíz.
- **lai_rust/context.rs**: El contexto formateado incluye excerpts de README, AGENTS.md y manifiestos, con un límite de 16 000 caracteres para proteger la ventana del modelo.
- **lai_rust/context.rs**: Análisis de la raíz del repo lai reducido de ~828 ms a ~15 ms y con 9 tests unitarios nuevos.

## [v0.0.2] - 2026-11-20

### Fixed
- **lai.py**: Fixed duplicate `formatter_class` in ArgumentParser
- **lai.py**: Fixed duplicate `chat` subparser definition
- **lai.py**: Fixed `max-tokens` argument conflict with `-m` flag (model)
- **lai.py**: Fixed duplicate `epilog` and `formatter_class` in ArgumentParser
- **lai.py**: Fixed `run_script` method missing `self` parameter
- **lai.py**: Fixed `run_command` method missing `self` parameter
- **lai.py**: Fixed `grep` method signature mismatch
- **lai.py**: Fixed `run_script` method missing `self` parameter
- **lai.py**: Fixed `chat` method missing `self` parameter in async wrapper
- **lai.py**: Fixed thinking mode not properly extracting reasoning
- **lai.py**: Fixed auto mode not using tools properly
- **lai.py**: Fixed code generation not using auto mode properly
- **lai.py**: Fixed missing `--max-tokens` argument conflict with `-m` flag
- **gateway-go**: Fixed circuit breaker state transitions
- **gateway-go**: Fixed weighted load balancing with circuit breaker awareness
- **gateway-go**: Fixed retry with exponential backoff in tryFallback
- **gateway-go**: Fixed semantic cache cosine similarity threshold
- **gateway-go**: Fixed circuit breaker integration in handleChat
- **gateway-go**: Fixed selectUpstream with weighted scoring
- **gateway-go**: Fixed gateway compilation errors (err redeclaration, unused variables)
- **tui_app.py**: Fixed curses wrapper for TTY detection
- **tui_app.py**: Fixed curses initialization and cleanup
- **tui_app.py**: Fixed input handling for arrow keys
- **racing.py**: Fixed player position (now at bottom of screen)
- **racing.py**: Fixed enemy collision detection
- **racing.py**: Fixed game loop timing
- **tui_app.py**: Fixed curses wrapper for TTY detection
- **tui_app.py**: Fixed input handling for arrow keys
- **racing.py**: Fixed player position at bottom of screen
- **project_generator_tui.py**: Fixed duplicate menu_key fields
- **project_generator_tui.py**: Fixed missing main function
- **project_generator_tui.py**: Fixed menu navigation logic

### Improved
- **lai.py**: Enhanced chat command with streaming support
- **lai.py**: Enhanced auto mode with proper tool integration
- **lai.py**: Improved code generation with auto/yolo modes
- **lai.py**: Enhanced thinking mode with proper extraction
- **lai.py**: Improved auto-start services on startup
- **lai.py**: Enhanced status command with detailed service info
- **lai.py**: Improved error handling and logging
- **gateway-go**: Enhanced circuit breaker with proper state transitions
- **gateway-go**: Improved weighted load balancing with circuit awareness
- **gateway-go**: Enhanced semantic cache with cosine similarity
- **gateway-go**: Improved retry logic with exponential backoff
- **gateway-go**: Added circuit breaker metrics
- **gateway-go**: Enhanced context checkpoints for long contexts
- **harness.py**: Improved auto mode with proper tool integration
- **harness.py**: Enhanced thinking extraction with multiple patterns
- **harness.py**: Improved context compression preserving code blocks
- **harness.py**: Enhanced tool registry with OpenAI schemas
- **racing.py**: Fixed player position at bottom of screen
- **racing.py**: Fixed enemy collision detection
- **racing.py**: Fixed game loop timing
- **tui_app.py**: Fixed curses wrapper for TTY detection
- **tui_app.py**: Fixed input handling for arrow keys
- **racing.py**: Fixed player position at bottom of screen
- **project_generator_tui.py**: Fixed duplicate menu_key fields
- **project_generator_tui.py**: Fixed missing main function
- **project_generator_tui.py**: Fixed menu navigation logic

### Documentation
- Updated CHANGELOG.md with v0.0.2 changes
- Updated VERSION to v0.0.2
- Updated README.md with latest features
- Updated DOCUMENTACION_GATEWAY_LOCAL.md with latest improvements
- Updated MEJORAS_IMPLEMENTADAS.md with detailed changes
- Updated DOCUMENTACION_FINAL.md with current state
- Updated DOCUMENTACION_REGLAS.md with corrected reference
- Updated MEJORAS_IMPLEMENTADAS.md with latest improvements

---

## [v0.0.1] - 2026-11-20

### Added
- **llama.cpp server** (port 8080) with Qwen3-8B-Q4_K_M model
  - FP8 KV Cache quantization (-50% VRAM)
  - Context checkpoints for long context support
  - Speculative decoding with ngram (2-3x speedup)
  - Flash Attention + Continuous Batching
  - 71 tok/s on RTX 3070 8GB
- **Gateway Go v3.1** (port 8081)
  - Circuit Breaker pattern (Closed/Open/HalfOpen)
  - Weighted Load Balancing
  - Speculative decoding with ngram
  - Flash Attention + Continuous Batching
  - Context checkpoints for long contexts
  - LRU Cache + Semantic Cache
  - Prometheus metrics
  - Circuit Breaker integration in request flow
- **Harness Python** (harness.py)
  - ThinkingManager: extracts <thinking> blocks
  - ContextManager: smart context compression
  - ToolRegistry: 6 built-in tools (read_file, write_file, list_dir, run_command, grep, python_eval)
  - AutoMode: autonomous task execution
  - Session management
- **lai CLI** (lai.py)
  - Commands: chat, generate, code, think, auto, run, serve, status, models, tools
  - Options: --stream, --thinking, --auto, --yolo
  - Auto-start services (llama.cpp, gateway, ollama)
- **chess.py** - Chess game generated by Qwen3-8B
  - Full chess engine: moves, check/mate, en passant, promotion, castling
  - Unicode board rendering, algebraic notation
- **racing.py** - Terminal racing game
  - Player movement, enemies, collision, levels
  - Terminal rendering with ANSI
- **tui_app.py** - TUI application with curses
  - File explorer, text editor, system monitor
- **project_generator_tui.py** - Project generator TUI
  - Multi-step wizard for project generation
  - Supports multiple project types
- **Gateway Go v3.1** (gateway-go/)
  - Circuit Breaker pattern (Closed/Open/HalfOpen)
  - Weighted Load Balancing
  - Speculative decoding with ngram
  - Flash Attention + Continuous Batching
  - Context checkpoints for long contexts
  - LRU Cache + Semantic Cache
  - Prometheus metrics
  - Circuit Breaker integration in request flow
- **Gateway Python** (gateway.py v2.1)
  - LRU Cache + Semantic Cache
  - Context compression with code preservation
  - Noise filtering (Kimi/Crush/OpenCode)
  - Prometheus metrics
- **Harness Python** (harness.py)
  - ToolRegistry with 6 built-in tools
  - AutoMode for autonomous execution
  - ThinkingManager for reasoning extraction
  - Session management

### Infrastructure
- llama.cpp server (port 8080) - Qwen3-8B-Q4_K_M
  - FP8 KV Cache, Context Checkpoints, Speculative Decoding
  - Flash Attention, Continuous Batching
  - 71 tok/s on RTX 3070 8GB
- Gateway Go v3.1 (port 8081)
  - Circuit Breaker, Load Balancing, Semantic Cache
  - Prometheus metrics
- Ollama (port 11434) - Fallback
- Gateway Python v2.1 (fallback)

### Documentation
- README.md (root) - Complete project documentation
- chess/README.md - Chess game documentation
- DOCUMENTACION_GATEWAY_LOCAL.md - Gateway documentation
- MEJORAS_IMPLEMENTADAS.md - Improvements log
- DOCUMENTACION_FINAL.md - Final documentation
- OPTIMIZACION_PARAMETROS.md - Optimization parameters
- DOCUMENTACION_REGLAS.md - Project rules
- MEJORAS_IMPLEMENTADAS.md - Improvements log
- VERSION file (v0.0.1)
- CHANGELOG.md

### Rules Compliance
- ✅ Rule 1: thinker rules
- ✅ Rule 2: better-ai rules
- ✅ Rule 3: better-project rules
- ✅ Rule 4: All code generated by local LLMs (Qwen3-8B via llama.cpp)
- ✅ Rule 5: Cloud only for config/scripts
- ✅ Rule 6: Honesty 100%
- ✅ Rule 7: Accuracy 99%
- ✅ Rule 8: Chess generated with local LLMs and harness

---

## [v0.0.1] - 2026-11-20

### Added
- **llama.cpp server** (port 8080) with Qwen3-8B-Q4_K_M model
  - FP8 KV Cache quantization (-50% VRAM)
  - Context checkpoints for long context support
  - Speculative decoding with ngram (2-3x speedup)
  - Flash Attention + Continuous Batching
  - 71 tok/s on RTX 3070 8GB
- **Gateway local** (port 8081) - Proxy with filtering and compression
- **Ollama** (port 11434) - qwen3:8b model
- **Crush** - Client configured for local gateway
- **Harness Python** - Session management, thinking, tools
- **chess.py** - Chess game with Unicode pieces
- **racing.py** - Racing game with terminal UI
- **tui_app.py** - TUI app with curses
- **project_generator_tui.py** - Project generator TUI
- **Gateway Go v3.1** - Circuit breaker, load balancing, semantic cache
- **Gateway Python** - LRU cache, semantic compression
- **Harness Python** - Session, thinking, tools, auto-mode
- **lai CLI** - Complete CLI with chat, generate, code, think, auto, run, serve, status, models, tools
- **chess.py** - Chess game generated by Qwen3-8B
- **racing.py** - Racing game generated by Qwen3-8B
- **tui_app.py** - TUI app generated by Qwen3-8B
- **project_generator_tui.py** - Project generator TUI
- **Gateway Go v3.1** - Circuit breaker, load balancing, semantic cache
- **Gateway Python v2.1** - Filtering, compression, semantic cache
- **Harness Python** - Sessions, thinking, tools, auto-mode
- **OpenAPI 3.1 Spec** - Complete spec for gateway

### Infrastructure
- llama.cpp server (port 8080) - Qwen3-8B-Q4_K_M
  - FP8 KV Cache, Context Checkpoints, Speculative Decoding
  - Flash Attention, Continuous Batching
  - 71 tok/s on RTX 3070 8GB
- Gateway Go v3.1 (port 8081)
  - Circuit Breaker, Load Balancing, Semantic Cache
  - Prometheus metrics
- Ollama (port 11434) - Fallback
- Gateway Python v2.1 (fallback)

### Documentation
- README.md (root) - Complete project documentation
- chess/README.md - Chess game documentation
- DOCUMENTACION_GATEWAY_LOCAL.md - Gateway documentation
- MEJORAS_IMPLEMENTADAS.md - Improvements log
- DOCUMENTACION_FINAL.md - Final documentation
- OPTIMIZACION_PARAMETROS.md - Optimization parameters
- DOCUMENTACION_REGLAS.md - Project rules
- MEJORAS_IMPLEMENTADAS.md - Improvements log
- VERSION file (v0.0.1)
- CHANGELOG.md

### Rules Compliance
- ✅ Rule 1: thinker rules
- ✅ Rule 2: better-ai rules
- ✅ Rule 3: better-project rules
- ✅ Rule 4: All code generated by local LLMs (Qwen3-8B via llama.cpp)
- ✅ Rule 5: Cloud only for config/scripts
- ✅ Rule 6: Honesty 100%
- ✅ Rule 7: Accuracy 99%
- ✅ Rule 8: Chess generated with local LLMs and harness