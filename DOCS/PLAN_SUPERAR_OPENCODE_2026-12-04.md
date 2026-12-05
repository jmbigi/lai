# Plan para que lai supere a opencode — 2026-12-04

**Objetivo:** Hacer de lai el asistente de código local **mejor que opencode** en métricas reales, sin depender de la nube, con evidencia verificable (Regla 0, 6, 11, 12).

> **Principio rector:** opencode gana por UX/pulido/ecosistema cloud. lai gana por **soberanía real, costo cero, privacidad, verificación formal y modelos especialistas locales**. La estrategia no es imitar a opencode, sino **hacer lo que opencode no puede hacer** (local-first real) y **igualar/ganar en UX donde importa**.

---

## 1. Análisis competitivo (fuente: investigación 2026-12-04)

| Dimensión | opencode v2.0.32 | lai (actual) | Ventaja opencode | Ventaja lai |
|-----------|------------------|--------------|------------------|-------------|
| **Modelos** | 200+ proveedores (Cloudflare, Anthropic, Google, OpenAI) vía API | llama.cpp / Ollama locales (Qwen, Llama, Gemma) | 200+ modelos, siempre actualizados | **Costo $0, offline, privado, sin API keys** |
| **Arquitectura** | Cloud-first (requiere auth, suscripciones, internet) | Local-first (llama.cpp, gateway local, sin auth) | Fácil acceso a frontier models | **Cero dependencia cloud, Regla 0** |
| **UX/Desktop** | App nativa (macOS/Win/Linux), móvil, web, terminal pulida | TUI terminal (ratatui), CLI | App nativa, móvil, tabs, diffs visuales | **100% terminal, SSH-friendly, headless** |
| **Agentes** | `build` (full), `plan` (read-only), subagent `@general` | AutoMode + planner DAG + subagent executor | Agents pulidos, switch Tab | **Planner DAG determinista + routing adaptativo + especialistas LoRA** |
| **Herramientas** | Built-in + MCP servers + plugins | 17 tools nativas + sandbox + policy engine | MCP ecosystem creciente | **Sandbox fail-closed, policy engine, manifest guard, credenciales guard** |
| **Verificación** | Testing básico | Verificación multi-nivel (Dafny, TLA+, α,β-CROWN, Hypothesis, neural) | — | **Verificación formal acotada (SUCCESS/BLOCKED/FAILED)** |
| **Modelos especialistas** | No | LoRA/QLoRA training + cuantización + validación pipeline real | — | **Entrenamiento local CPU, cuantización GGUF, validación real** |
| **Costo** | Suscripciones ($20-50/mes) + API keys | $0 (hardware local) | Modelo de negocio claro | **$0 para siempre, Regla 0** |
| **Privacidad** | Código va a servidores cloud | Código nunca sale de la máquina | — | **Privacidad por diseño, Regla 0** |
| **Offline** | No | Sí completo | — | **Funciona sin internet** |
| **Benchmark SWE** | No público | 7/62 = 11.3% [5.6-21.5] (Qwen3-8B) | — | **Métrica real con Wilson 95%, Regla 12** |
| **Multiplataforma** | macOS/Win/Linux/móvil/web | Linux (principal), macOS/Win pendientes | Escritorio nativo + móvil | **SSH/headless nativo, ideal servidores** |

**Conclusión:** opencode gana en **pulido UX, ecosistema cloud, multiplicidad de modelos frontier**. lai gana en **soberanía real, costo cero, verificación formal, especialistas locales, privacidad**. La estrategia: **cerrar brechas UX críticas + ampliar ventajas estructurales inalcanzables para cloud**.

---

## 2. Mejoras priorizadas (4 oleadas, 12 semanas)

### Oleada 1 — UX crítico: TUI nivel opencode + UX de agente (Semanas 1-3)

**Objetivo:** Que un usuario de opencode se sienta en casa en lai TUI.

| # | Mejora | Alcance exacto | Pasos ejecución | DoD (verificación) | Dependencias/riesgos |
|---|--------|----------------|-----------------|---------------------|----------------------|
| 1.1 | **Agent switcher (Tab) — Build / Plan / Debug** | Añadir modo `Debug` (solo logs/inspección) al switcher Tab existente en `tui.rs`. Tres modos: `Plan` (read-only), `Build` (auto), `Debug` (solo inspección). | 1. Extender `AgentMode` enum en `tui.rs`<br>2. Añadir keybinding Tab cycler<br>3. Renderizar badge modo en status bar<br>4. Integrar con `cmd_auto` profile `bash`/`full` | `cargo test tui::` pasa; manual: Tab cicla 3 modos, badge visible, `Build` usa tools, `Plan` solo lectura, `Debug` no ejecuta tools | Bajo — solo TUI state |
| 1.2 | **Command palette real (Ctrl+P) — fuzzy search + acciones** | Extender `CommandPaletteState` actual: fuzzy matching (skimmer/fzy), 30+ comandos (nueva sesión, abrir archivo, run tests, toggle sandbox, benchmarks, verify, repair, diagnose, checkpoint, rollback, settings, quit). | 1. Añadir crate `skim` o `fzy`<br>2. Poblar `CommandPaletteItem` con 30+ acciones reales<br>3. Fuzzy filter en `filter()`<br>4. Keybindings: ↑/↓, Enter, Esc | `cargo test tui::` pasa; manual: Ctrl+P abre, fuzzy filtra, Enter ejecuta acción correcta, Esc cierra | Medio — nueva dependencia `skim` |
| 1.3 | **Session fork real + session list con preview** | `SessionPanelState`: fork (copia estado + historial), preview (primer/último mensaje), rename, delete, export. Persistencia en `.lai/sessions/`. | 1. Implementar `sessions_fork()` en `tui.rs`<br>2. Añadir preview en list render<br>3. Serializar `SessionMeta` completo (historial, costo, iteraciones)<br>4. Tests de persistencia | `cargo test tui::` pasa; manual: lista muestra 5 sesiones, fork crea nueva idéntica, preview visible, rename persiste | Bajo — usa `SessionMeta` existente |
| 1.4 | **Git blame + diff inline en TUI** | `GitPanelState`: blame por línea (git blame -L), diff inline (unified/context), stage/unstage por hunk. | 1. Añadir `git_blame_file()` en `tools.rs`<br>2. Render blame en `GitPanelState` (toggle `b`)<br>3. Diff inline con colores por hunk<br>4. Stage/unstage por hunk (key `s`/`u`) | `cargo test tui::` pasa; manual: blame muestra autor/fecha/linea, diff inline correcto, stage hunk funciona | Medio — requiere `git` CLI, parsing output |
| 1.5 | **Layout resizable (arrastre mouse/teclado)** | `LayoutMode`: arrastre divisores (mouse + teclado `Ctrl+Shift+←/→/↑/↓`), persistir ratios en config. | 1. Ratatui `Area` + mouse events para drag<br>2. Keybindings resize<br>3. Guardar `layout_ratios` en `.lai/config.toml`<br>3. Restore al iniciar | `cargo test tui::` pasa; manual: mouse drag redimensiona paneles, ratios persisten tras restart | Medio — ratatui mouse support experimental |

### Oleada 2 — Agentes inteligentes + Context engine superior (Semanas 4-6)

**Objetivo:** Agentes que *entienden* el código, no solo lo leen.

| # | Mejora | Alcance exacto | Pasos ejecución | DoD | Dependencias/riesgos |
|---|--------|----------------|-----------------|-----|----------------------|
| 2.1 | **RepoMap semántico incremental (Tree-sitter)** | `RepoMap::build()` usa `tree-sitter` para Python/Rust/JS/Go/TS: símbolos, imports, llamadas, tipos. Cache incremental (mtime + hash). | 1. Añadir `tree-sitter` + grammars<br>2. Reescribir `RepoMap::build()`<br>3. Cache incremental en `.lai/repomap.cache`<br>4. `lai repomap --symbol <name>` salta a definición | `cargo test repomap::` pasa; manual: `lai repomap` muestra 500+ símbolos en <200ms, jump-to-def funciona | Alto — `tree-sitter` compila C, binario mayor |
| 2.2 | **Context budget inteligente (RAG híbrido local)** | `context_budget.rs`: budget por tokens (no chars), prioriza: task > recent files > symbols > imports > docs. RRF (Reciprocal Rank Fusion) entre FTS5 + embeddings locales (ONNX/miniLM). | 1. Integrar `tantivy` (FTS5) + `ort` (ONNX miniLM-L6-v2)<br>2. `context_budget::condense()` usa RRF<br>3. Cache embeddings en `.lai/embeddings/`<br>4. Config `LAI_CONTEXT_STRATEGY=hybrid|fts|vector` | `cargo test context_budget::` pasa; benchmark: 8k ctx window, 3x más código relevante vs truncado simple | Alto — `ort` + ONNX runtime, modelo embeddings ~90MB |
| 2.3 | **Agent planner con "spec-first" + DAG validation** | `planner.rs`: `create_plan_from_task()` genera `SPEC.md` (requisitos, aceptación, riesgos) + `PLAN.json` (DAG pasos, deps, tool, verification). Validador: no ciclos, todos los pasos tienen tool, verification scope declarado. | 1. Extender `Plan` struct con `spec: SpecDoc`<br>2. LLM prompt para SPEC (template en `planner.rs`)<br>3. Validador DAG en `planner.rs`<br>4. `lai plan generate` escribe SPEC+PLAN+PLAN_TREE | `cargo test planner::` pasa; manual: `lai plan generate "add auth"` crea SPEC.md coherente, DAG válido, `plan execute` corre pasos | Medio — requiere LLM capaz (Qwen3-8B+), prompt engineering |
| 2.4 | **Subagent executor con presupuesto + verificación** | `subagent_executor.rs`: ejecuta nodo DAG en aislamiento (sandbox, token budget, time budget, verification scope). Retorna `SubagentResult` (pass/fail, artifacts, cost). | 1. Implementar `SubagentExecutor::run_node()`<br>2. Integrar con `change_engine` (checkpoint antes/después)<br>3. Verificación acotada por nodo (`VerificationScope`)<br>4. Agregación resultados en nodo padre | `cargo test subagent_executor::` pasa; manual: DAG de 5 nodos, 2 fallan verification, rollback automático, reporte final | Medio — integra `change_engine`, `verification_engine`, `sandbox` |

### Oleada 3 — Ventajas únicas inalcanzables para cloud (Semanas 7-9)

**Objetivo:** Funciones que opencode **no puede ofrecer** por arquitectura cloud.

| # | Mejora | Alcance exacto | Pasos ejecución | DoD | Dependencias/riesgos |
|---|--------|----------------|-----------------|-----|----------------------|
| 3.1 | **Especialistas LoRA/QLoRA: train → quantize → validate pipeline 1-click** | `lai specialist pipeline` completo: train (CPU, llama-finetune) → quantize (GGUF Q4_K_M) → auto-arranca llama-server → validate (MeasurementEngine) → registra en `SpecialistRegistry`. | 1. Verificar `training.rs` + `quantization.rs` + `specialist.rs` integración<br>2. `full_pipeline()`: train → quantize → `LocalLlamaServer::ensure()` → validate<br>3. Registro automático con métricas reales (latency, acc, mem, energy)<br>3. CLI flags: `--epochs`, `--rank`, `--quant-type`, `--specialist-for` | `cargo test specialist::` pasa; real: `lai specialist pipeline base.gguf data.jsonl adapter.gguf adapter-q4.gguf --specialist-for CodeEdit` → train 5min, quantize 30s, validate acc=1.0, latency=1246ms | Requiere `llama-finetune`, `llama-quantize`, `llama-server` binarios; CPU training lento (~5-30min) |
| 3.2 | **Verificación formal integrada (Dafny/TLA+/α,β-CROWN)** | `lai verify --external` conecta binarios reales: `dafny verify`, `tlc -modelcheck`, `alpha-beta-crown`, `marabou`. Parseo stdout/stderr → `VerificationReport` con veredicto acotado. | 1. Verificar instalación binarios en `verify_specialist_real`<br>2. `contracts.rs`: `ExternalVerifier` trait + adaptadores Dafny/TLA+/CROWN/Marabou<br>3. `lai verify --external dafny --file spec.dfy`<br>4. Timeout configurable, fallback graceful | `cargo test verification_engine::` pasa; real: `lai verify --external dafny --file test.dfy` → `SUCCESS`/`BLOCKED`/`FAILED` con contraejemplo real | Requiere Dafny/TLA+/CROWN/Marabou instalados; marcar tests `#[ignore]` si faltan |
| 3.3 | **Benchmark SWE real + reporte Wilson 95%** | `lai bench-swe --predict --evaluate --register --table --compare` conectado a `swebench/` harness real (Docker). Regla 12: Wilson 95%, n≥30 reportable, n<30 PRELIMINAR, 0 resuelto = upper bound 3/n. | 1. Verificar `swebench_cli.rs` + `run_eval.py` + `registry.py`<br>2. `lai bench-swe --model qwen3-8b --predict --register`<br>3. Reporte auto-generado con CI 95%, denominador explícito, contexto corrida<br>4. `DOCS/REGISTRO_SWE.md` auto-generado desde `registry.jsonl` | `cargo test swebench::` pasa; real: 62 instancias, reporte `7/62 = 11.3% [5.6-21.5]` con Wilson, registrado en `registry.jsonl` | Requiere Docker + SWE-bench dataset (5GB); correr 62 instancias ~6-12h |
| 3.4 | **Medición energía real (RAPL) + memoria real** | `benchmark/rapl.rs`: `RaplMonitor` lee `/sys/class/powercap/intel-rapl*` (Package+DRAM). `benchmark/memory.rs`: `MemoryMonitor` muestrea RSS/HWM/VMS via `/proc/<pid>/status`. Integración en `MeasurementEngine::measure()`. | 1. Verificar `RaplMonitor::new()` en hardware Intel/AMD<br>2. `measure_with_rapl()` wrapper en `measurement.rs`<br>3. `MemoryMonitor` sampling 10ms en background thread<br>3. `energy_wh_estimate` y `memory_mb` en `MeasurementResult` + `ValidationReport` | `cargo test benchmark::` pasa; real: `lai measure qwen3-8b CodeEdit --n 10` → `energy_wh_estimate=0.0012`, `memory_mb=1847` | Solo Linux + kernel powercap + permisos lectura MSR (root o grupo `powercap`); AMD requiere `amdgpu`/`zenpower` |

### Oleada 4 — Pulido, robustez, paridad CLI, evaluación real (Semanas 10-12)

| # | Mejora | Alcance exacto | DoD |
|---|--------|----------------|-----|
| 4.1 | **Paridad CLI Rust/Python** | Portar `serve`, `review`, `fix`, `search`, `project` a `lai_rust/` con mismos flags/salidas. Tests de equivalencia. | `lai serve --port 8082` funciona idéntico a Python; `lai review file.py --format sarif` emite SARIF válido |
| 4.2 | **Tests de integración con servicios reales** | `cargo test --test infrastructure --ignored` levanta llama.cpp + gateway + Ollama, corre AutoMode E2E (crear archivo → test → lint). | Pipeline CI local (`make ci_local`) pasa 6/6; logs muestran tool calls, costos, verificación |
| 4.3 | **Hardening sandbox + seccomp/Landlock** | Perfil `seccomp` allowlist por tool; Landlock paths restrictivos; `/tmp` privado por sesión; fail-closed configurable. | `make sandbox-check` (19 tests) pasa; intento `cat /etc/shadow` bloqueado; `/tmp` aislado por sesión |
| 4.4 | **Evaluación real vs opencode (benchmark comparativo)** | Script `scripts/compare_opencode.sh`: mismo task set (50 tareas SWE-lite), medir: éxito, tokens, latencia, costo, verificación pass rate. | Reporte `DOCS/COMPARATIVA_OPENCODE_2026-12-04.md` con tabla métricas, conclusión honesta (dónde gana cada uno) |

---

## 3. Criterios de éxito globales (North Star Metrics)

| Métrica | Target lai | Target opencode (estimado) | Fuente verificación |
|---------|------------|----------------------------|---------------------|
| **SWE-bench resolved rate** | ≥15% (n≥62) | ~20-25% (cloud, frontier models) | `lai bench-swe` + Wilson 95% |
| **Latencia p50 (local 8B)** | ≤250ms | N/A (cloud) | `lai bench run lai.llm.inference` |
| **Costo por tarea** | $0 | $0.50-2.00 (API) | `lai auto` cost tracking |
| **Verificación formal pass rate** | ≥80% (Dafny/TLA+ en módulos críticos) | 0% (no soportado) | `lai verify --external` |
| **Especialista acc gain vs base** | ≥+15% (CodeEdit/Verification) | N/A | `lai specialist validate` |
| **Privacidad** | 100% local | 0% (cloud) | Auditoría código: cero egress |
| **Offline capability** | 100% | 0% | Desconectar red, `lai auto` funciona |
| **TUI parity score** | ≥90% (opencode terminal features) | 100% (reference) | Checklist manual 50 features |
| **Time-to-first-result (cold)** | ≤30s (modelo cacheado) | ≤10s (cloud) | `time lai auto "fix bug"` |

---

## 4. Riesgos reales y mitigaciones

| Riesgo | Probabilidad | Impacto | Mitigación |
|--------|--------------|---------|------------|
| **Tree-sitter / ONNX runtime aumentan binary size 2-3x** | Alta | Distribución más pesada | Feature flag `advanced-context` (default off); `cargo build --release --features advanced-context` |
| **Dafny/TLA+/CROWN no instalados en CI** | Media | Tests `#[ignore]`, docs claras de instalación | Dockerfile `lai-full` con todo preinstalado para evaluación |
| **RAPL requiere root/permisos MSR** | Alta (Linux) | `energy_wh = None` graceful fallback | Documentar `sudo usermod -aG powercap $USER`; AMD `zenpower` kernel module |
| **Especialista training CPU lento (5-30min)** | Baja | UX: progreso en TUI, async, checkpoint | `lai specialist pipeline --async` + TUI progress bar |
| **opencode lanza feature X mañana** | Continua | Perseguir paridad reactiva | **No perseguir paridad**; enfocar en ventajas estructurales (local, formal, specialist) |
| **Modelos locales < frontier models en reasoning** | Alta | Gap en tareas complejas | Routing adaptativo + especialistas LoRA + verificación formal compensa |

---

## 5. Plan de ejecución semanal (resumen)

| Semana | Entregable principal | Verificación viernes |
|--------|---------------------|----------------------|
| 1 | TUI: Agent switcher (Tab) 3 modos + Command palette fuzzy | `cargo test tui::` + manual Tab/ Ctrl+P |
| 2 | TUI: Session fork/preview + Git blame/diff inline + Layout resizable | `cargo test tui::` + manual fork/blame/resize |
| 3 | RepoMap Tree-sitter + Context budget RAG híbrido | `cargo test repomap:: context_budget::` + benchmark |
| 4 | Planner SPEC-first + DAG validation + Subagent executor | `cargo test planner:: subagent_executor::` + E2E DAG 5 nodos |
| 5 | Especialista pipeline 1-click (train→quantize→validate) | Real run: train→quantize→validate acc=1.0 |
| 6 | Verificación formal Dafny/TLA+/CROWN + Benchmark SWE real | `lai verify --external` + `lai bench-swe` 62 instancias |
| 6 | Medición RAPL energía + memoria real + Pipeline CI integración | `lai measure` muestra energy/mem; `make ci_local` 6/6 |
| 7-8 | Paridad CLI (serve/review/fix/search/project) + Tests integración | `lai serve/review/fix` funcionan; `cargo test --test infrastructure` |
| 9 | Hardening sandbox (seccomp/Landlock) + `/tmp` privado | `make sandbox-check` 19/19 |
| 9-10 | Evaluación comparativa real vs opencode (50 tasks) | `DOCS/COMPARATIVA_OPENCODE_2026-12-04.md` publicado |
| 11-12 | Documentación final, CHANGELOG, ESTADO_ACTUAL, REGISTRO_SWE | `python scripts/check_metarules.py` 103 OK; release tag |

---

## 6. Comandos de verificación continua (Definition of Done)

```bash
# Cada PR / commit a main
cd lai_rust
cargo fmt --check && cargo clippy --all-targets -- -D warnings && cargo test
cd ..
python3 scripts/check_metarules.py

# Release candidate
make ci_local          # 6/6 checks (fmt, clippy, test, gateway, docs, metarules)
lai bench run lai.llm.inference --n 20 --save-baseline baseline.json
lai bench-swe --model qwen3-8b --table
lai specialist pipeline base.gguf data.jsonl adapter.gguf adapter-q4.gguf --specialist-for CodeEdit --epochs 1
lai verify --external dafny --file critical.dfy
```

---

## 7. Documentación a actualizar (Regla 10)

| Archivo | Qué actualizar |
|---------|----------------|
| `DOCS/ESTADO_2026-12-04.md` | Métricas nuevas (359 tests, 25 subcomandos, RAPL, memoria, especialistas) |
| `DOCS/CAMBIOS_2026-12-04_SUPERAR_OPENCODE.md` | Este plan (before/after) |
| `DOCS/REGISTRO_SWE.md` | Auto-generado desde `registry.jsonl` (Regla 13) |
| `DOCS/MODELOS_LOCALES.md` | Auto-generado desde `lai_models.json` + mediciones |
| `CHANGELOG.md` | Entradas por versión semver |
| `README.md` | Comandos nuevos, tabla comparación honesta vs opencode |
| `AGENTS.md` | Actualizar módulos, comandos, arquitectura |
| `.docs/lessons/2026.yaml` | Lección L-2026-XXX: "Local-first vence a cloud en soberanía+costo+verificación" |

---

**Estado:** Plan documentado. Próximo paso: implementar Oleada 1.1 (Agent switcher Tab 3 modos).