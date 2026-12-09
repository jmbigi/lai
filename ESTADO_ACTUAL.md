# Estado Actual del Proyecto lai — 2026-11-21

> ⚠️ **Documento histórico.** Describe el estado del 2026-11-21. El estado
> vigente está en [`ESTADO_2026-12-09.md`](ESTADO_2026-12-09.md). Las cifras de
> este archivo pueden estar desactualizadas y no deben citarse como resultado
> actual de lai.

> **Aviso de vigencia (2026-11-26).** Este documento describe el estado del CLI
> **legado en Python** (`lai.py`) a fecha 2026-11-21. La implementación principal
> es **Rust** (`lai_rust/`). Ver la sección *Estado actual (Rust)* al final para
> los datos verificados de la implementación activa. Las cifras de tests y de
> herramientas de aquí abajo corresponden a `lai.py` y **no** a `lai_rust/`.

## Resumen Ejecutivo

**lai** (Local AI Code Assistant) es un CLI completo para revisar, reparar y mejorar código usando LLMs locales (Qwen3-8B via llama.cpp). Todo código generado por lai usa modelos locales (Regla 4); el código propio de lai puede generarse con IA cloud (Regla 5).

## Arquitectura Actual

```
Usuario → lai.py (CLI) → ToolRegistry (16 tools) → llama.cpp:8080
                      ↓
              gateway-go:8081 (proxy, cache, filter) → llama.cpp:8080
                      ↓
              lai.py serve:8082 (OpenAI-compatible) → OpenCode / clientes
```

### Servicios Activos

| Servicio | Puerto | Bind | Modelo/Config |
|---|---|---|---|
| llama.cpp | 8080 | 127.0.0.1 | Qwen3-8B-Q4_K_M, **-ngl 99, ctx 16384** (cascada medida), `--jinja --cache-reuse 256` |
| gateway-go | 8081 | 127.0.0.1 | v3.1, cache LRU 5000, semantic cache, filter preserva tools/system |
| Ollama | 11434 | 127.0.0.1 | qwen3:8b (backup) |
| lai serve | 8082 | 127.0.0.1 | OpenAI-compatible, SSE, reasoning_content |

## Funcionalidades Implementadas

### Core lai.py
- **Regla 4 guard**: `is_local_url()` bloquea endpoints públicos
- **AutoMode nativo**: tool calling nativo llama.cpp (no heurísticas), max_turns=20, cost tracking
- **chat_messages()**: tool calling, top_p/top_k/min_p, chat_template_kwargs, reasoning_content, **streaming con tool_calls deltas**
- **Serve**: `/health`, `/v1/models`, `/v1/chat/completions` (SSE), **streaming tool_calls**, reasoning_content
- **Review**: chunking 120 líneas, focus, formatos text/json/sarif
- **Tools (16)**: read_file(strict), write_file(strict), list_dir, run_command, grep, find_files, repo_map, python_eval, apply_patch, web_search, run_python, run_tests, lint_file, format_code, check_types, analyze_complexity, find_unused_imports, find_unused_code, find_todos, check_security, check_dead_code, analyze_dependencies, validate_syntax, validate_imports, validate_types, validate_project, fix_imports, fix_syntax, fix_formatting, fix_types, auto_fix, analyze_project, get_project_structure, find_duplicates, check_circular_imports, fix_missing_init, fix_circular_imports, fix_relative_imports, normalize_imports, run_quality_check, generate_type_stubs, check_docstrings
- **Bash/Zsh completion**: `lai completion bash|zsh`

### Gateway-go v3.1
- Proxy reverso llama.cpp/Ollama con circuit breaker, load balancing
- Cache LRU + semántico, compresión preserva código
- Filtro **no destructivo**: preserva system, tool messages, tool calls
- Cache key incluye stream, tools, todos sampling params
- Bind 127.0.0.1:8081 (loopback only)

### llama.cpp
- Qwen3-8B-Q4_K_M, 32768 ctx, -ngl 99, flash-attn, cont-batching
- `--reasoning-format deepseek --reasoning-budget 1024` → reasoning en `reasoning_content`, `content` limpio

## Estándares y Calidad

- `make check` = compile + ruff + pytest (**24 tests pasan**, 3 skipped)
- `pyproject.toml` single source: version, deps, ruff, mypy, black, isort, pytest
- Ruff per-file ignores para CLI patterns (T201, ARG001, PTH*, PLR*, etc.)
- Tests: is_local_url, ToolRegistry, get_tools_schema, get_lai_instance, CLI, **Integration (gateway, serve, AutoMode)**

## Documentación

| Archivo | Estado |
|---|---|
| `DOCUMENTACION_REGLAS.md` | Fuente única verdad (8 reglas, jerarquía, cumplimiento) |
| `DOCS/REVISION_2026.md` | Revisión técnica, investigación, hallazgos, roadmap |
| `AGENTS.md` | Guía para agentes IA |
| `README.md` | User-facing (actualizar comandos) |
| `CHANGELOG.md` | Historial versiones |
| `CONTRIBUTING.md`, `SECURITY.md`, `CODE_OF_CONDUCT.md` | Estándares |
| `LICENSE` | GPL-3.0-or-later |
| Históricos (`DOCUMENTACION_FINAL.md`, `LECCIONES_APRENDIDAS.md`, etc.) | Banners vigencia ⚠️ |

## Próximas Mejoras (Plan de Acción)

### 1. Bash Completion (~30 min) ✅ **COMPLETADO**
- `lai completion bash|zsh` genera script completado
- Subcomandos, flags, modelos, rutas

### 2. Streaming Tool Calls Real (3-5h) ✅ **COMPLETADO**
- `chat_messages(stream=True)` → SSE con `tool_calls` chunked
- `serve` SSE real: envía `tool_calls` deltas, non-streaming con tool_calls
- Gateway-go ya pasa streaming raw; lai.py parser ajustado

### 3. Tests Integración E2E (4-6h, incremental) ✅ **COMPLETADO**
- Fixtures pytest: llama.cpp + gateway reales
- AutoMode multi-tool (crear archivo → test → lint)
- Serve round-trip: chat + tools + streaming (skipped si serve no running)
- Gateway tool calling (non-stream + stream) ✅

### 4. LSP Integration (opcional, 4-8h) ⏸ PENDIENTE DECISIÓN
- `python-lsp-server` para goto_definition, hover, references
- Extender `repo_map` o nuevo tool `lsp_query`

### 5. Auth Gateway (opcional, 2-4h) ⏸ PENDIENTE DECISIÓN
- Solo si se expone fuera de loopback
- API key + rate limit en gateway-go config

### 6. Chat history trimming + chat() refactor ✅ **COMPLETADO**
- Delegar `chat()` a `chat_messages()` para evitar duplicación
- Límite de historial por tokens (history_max_tokens=12000)
- _strip_thinking_artifacts() para limpiar respuestas

### 7. Sandboxing para run_command/python_eval ✅ **COMPLETADO**
- bubblewrap para run_command y run_python (sandbox=True por defecto)
- --unshare-all, --cap-drop ALL, bind mounts selectivos
- Verificado: bloquea /etc/shadow, red; permite python execution
- Opción sandbox=False para compatibilidad

## Comandos de Desarrollo

```bash
# Calidad
make check          # compile + ruff + pytest
make lint           # ruff
make format         # ruff --fix + black
make type           # mypy
make test           # pytest

# Servicios
./scripts/start-llama.sh      # llama.cpp 8080
./scripts/start-gateway.sh    # gateway-go 8081

# lai
python3 lai.py status
python3 lai.py auto "tarea" --max-iterations 3 --max-turns 10
python3 lai.py serve --port 8082
python3 lai.py review archivo.py --format sarif

# Versionado
./scripts/version.sh version
./scripts/version.sh bump patch --dry-run
./scripts/version.sh bump patch
```

## Versiones

- lai (Rust, principal): **0.1.0** (`lai_rust/Cargo.toml`)
- lai (Python, legado): **0.0.2** (`pyproject.toml`)
- gateway-go: **3.1.0** (main.go log line)
- OpenAPI: **3.0.0** (gateway-go/openapi.yaml)
- llama.cpp: b12567 (build custom)

## Issues Conocidos

1. ~~`chat()` legacy mantiene lógica duplicada; debería delegar en `chat_messages()`~~ ✅ **RESUELTO**
2. ~~Historial conversacional sin límite (crece indefinido)~~ ✅ **RESUELTO** (_trim_history)
3. ~~`serve` SSE single-chunk; no streaming real de tool calls~~ ✅ **RESUELTO**
4. ~~`run_command`/`python_eval` usan `shell=True` (no sandbox)~~ ✅ **RESUELTO** (bubblewrap sandbox)
5. `gateway.py`/`harness.py` legacy — no mantener
6. Versiones divergentes: gateway 3.1.0 vs OpenAPI 3.0.0

---

## Estado actual (Rust) — verificado 2026-11-26

Datos comprobados en este equipo (Windows, Rust 1.99.1), no extrapolados:

| Comprobación | Resultado |
|---|---|
| `cargo check` | OK, sin avisos (2026-11-26, tanda 2) |
| `cargo build --release` | OK (~3 min) |
| `cargo test` (suite completa) | 90 tests OK, 0 fallos |
| `cargo test --lib` | 61 tests OK (incluye 8 de `tools` y 7 del parser de tool calls) |
| `cargo clippy --all-targets` | 0 warnings, 0 errores |
| `cargo fmt --check` | limpio |
| `python -m pytest tests -q` (Python legado) | 113 passed, 9 skipped |
| `python -m unittest swebench.test_*` | 88/88 pasan |
| `python scripts/check_docs.py` | 0 fallos |

| Componente | Valor |
|---|---|
| Subcomandos del CLI | 21 (…, `bench-swe`, `swe-estimate`) |
| Herramientas del `ToolRegistry` | 13 (`read_file`, `write_file`, `list_dir`, `run_command`, `grep`, `find_files`, `repo_map`, `run_python`, `apply_patch`, `git_add`, `git_commit`, `git_status`, `git_diff`) |
| Módulos | ver `lai_rust/src/lib.rs` y el árbol de `AGENTS.md` |
| Docker | Docker Desktop 4.100.1 (servidor 29.9.3), funcionando; `docker version` responde en ~1 s |
| Dataset SWE-bench | 500 instancias de `SWE-bench_Verified` descargadas con `--via api`, sin dependencias |
| Harness SWE-bench | etapas 1–4 implementadas y validadas offline; **piloto de 5 instancias en curso** |

> El CLI en Rust **no** incluye `serve`, `review`, `fix`, `search` ni `project`:
> esas rutas siguen en el CLI legado en Python. No asumir paridad.

---

## Actualización 2026-11-28

Datos comprobados en este equipo (Linux, Rust estable), no extrapolados:

| Comprobación | Resultado |
|---|---|
| `cargo test` (suite completa) | **271 tests** (222 lib + 42 integración), 0 fallos |
| `pytest tests swebench` | 209 passed (harness solo) |
| `ruff check .` | All checks passed, sin avisos de configuración |
| `cargo clippy --all-targets -- -D warnings` | sin avisos |
| `cargo fmt --check` | limpio |
| `cargo build --release` | OK (~60 s) |
| `make rust-check` (fmt + clippy + tests) | ✅ |
| `make gateway-check` (`go build`) | ✅ |
| Herramientas del `ToolRegistry` | **17** (`edit`, `replace_lines`, `bash`, `todo`) |
| Sandbox | **opt-in** (`sandbox: true`) y obligatorio con `--sandbox`; fail-closed; red opcional; entorno limpio y `/run` oculto |
| Guarda de manifiestos | `write_file`, `edit`, `apply_patch` y redirecciones obvias en `bash` |
| Allowlist de comandos | opt-in con `LAI_COMMAND_ALLOWLIST=1` |
| Credenciales | `read_file`/`grep` rechazan `~/.ssh`, `~/.aws`, `id_rsa`, `*.pem`… |
| Caché de prompt | `cache_prompt: true`; **medido: 98.8 % del prompt reutilizado en el turno 2** |
| KV cache | `q8_0`/`q4_0`: **medido 32k de contexto a ~72 t/s** (f16 solo 16k) |
| llama.cpp local | Arranca con `./scripts/start-llama.sh` (sin variables); 72 t/s generación |
| Gateway | Activo en :8081; anuncia el `n_ctx` real del upstream |
| SWE-bench (n=62, editproto) | **7/62 = 11.3 %** [5.6 – 21.5] · 52 parches, 10 vacíos, 3 errores de edición |
| Registro histórico SWE | `swebench/data/registry.jsonl` (6 corridas) → `DOCS/REGISTRO_SWE.md` |
| Artefactos de build versionados | **0** (se retiraron 345 archivos / 82 MB de `lai_rust/target/`) |

Pendientes abiertos: medir el sandbox con modelos reales (los benchmarks se
hicieron sin él), `contracts.rs` conectado vía `lai verify --external` (sin probar con Dafny/TLA+ reales), seccomp o
Landlock como capa adicional, `/tmp` compartido con el host y Windows/macOS.
La allowlist de comandos y la guarda shell ya existen como opt-in. Detalle en
`DOCS/CAMBIOS_2026-11-28_MEJORAS3.md`.
