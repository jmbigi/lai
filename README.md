# lai - Local AI Code Assistant

A comprehensive CLI tool for reviewing, repairing, and improving any code project using local LLMs (Qwen3-8B via llama.cpp).

## Mission (Regla 0)

**lai existe para impulsar el uso de IAs locales, abiertas y soberanas.**

- **Open source first:** Modelos, herramientas y licencias abiertas.
- **Sin dependencia de claves/API keys:** El usuario no necesita cuentas en la nube, suscripciones ni tokens externos.
- **Sin dependencia de cuentas en la nube:** Inferencia, almacenamiento y procesamiento ocurren localmente por defecto.
- **Software gratuito y de calidad:** Modelos abiertos (Qwen, Llama, Gemma) servidos localmente con llama.cpp/Ollama.
- **Privacidad por diseño:** Código y datos del usuario nunca salen de su máquina salvo decisión explícita.

> **Regla 0:** *Cualquier feature, arquitectura o dependencia que introduzca dependencia obligatoria de cloud, API keys, cuentas externas o software propietario será rechazada salvo aprobación explícita y documentada del operador.*

## Key Rules

1. **Regla 4**: Output of `lai` commands (`code`, `project`, `auto`, `fix`, `review`, `serve`) **must** use a local model.
2. **Regla 5**: lai's own code (`lai.py`, `gateway-go`, scripts, tests, docs) may be generated with cloud or local.
3. **Local-only guard**: `is_local_url()` validates endpoints before any generation.
4. **Tool calling**: AutoMode uses llama.cpp native function calling (not keyword heuristics).
5. **Loopback only**: `serve` binds to `127.0.0.1:8082` by default; gateway binds to `127.0.0.1:8081`.
6. **Regla 18**: Before concluding a technique "does not help", prove it had a fair chance: valid regime, equal resources, verified mechanism (no silent fallback), pre-registered prediction and honest falsification. Protects evaluation from confirmation bias and from the agent's own pre-training bias. See `DOCUMENTACION_REGLAS.md`.
7. **Regla 21**: Maintain exactly 20 autonomy scoreboard categories scored 0–100 with real local evidence, a reason for every low score and a next verifiable improvement. Scores below 80 require a root cause; below 60 require a declared blocker. Verified by `scripts/check_autonomy_scores.py` (`make autonomy-scores`). See `DOCS/PUNTAJES_PROGRAMACION_AUTONOMA.md`.
8. **Regla 23**: Contención emocional y autonomía responsable: ningún estado emocional, apuro, urgencia o situación personal autoriza operaciones irreversibles sobre código crítico o datos productivos; todo cambio sensible exige evidencia, revisión/segunda llave, backup con restauración probada, rollback, permisos mínimos y auditoría; la IA no se autoexime ni amplía permisos y escala ante duda o riesgo. See `DOCUMENTACION_REGLAS.md`.
9. **Regla 24**: Fidelidad al alcance, humildad estructural y verificación en la realidad de la IA: el contrato del usuario es vinculante y prevalece sobre el conocimiento paramétrico; fuentes externas y pruebas ejecutadas trazables; verificación real en entornos seguros antes de declarar éxito; detenerse y escalar si no se puede cumplir; cambios de alcance con decisión humana registrada; prohibida la autoexención. See `DOCUMENTACION_REGLAS.md`.
10. **Regla 25**: Diversidad geográfica y rigor de fuentes: la investigación externa debe incluir fuentes primarias verificables de Asia, Oriente Medio, África y Latinoamérica además de Europa/EE. UU. cuando el tema sea global; declarar cobertura, autores, fecha, tipo de fuente y URL/DOI; no inventar citas ni presentar cifras externas como propias. See `DOCS/FUENTES_GLOBALES_2026-12-17.md`.
11. **Regla 26**: Hipótesis de modelo pequeño inteligente — no depender de LLMs grandes; usar modelos locales ≤3B (Regla 19) hechos más capaces con herramientas/parsers, memoria/RAG, routing/cascadas con compuerta medida, reflexión/verificación y especialización LoRA, en vez de escalar de modelo ante cada fallo. El modelo mayor local es escalada explícita y medida; la nube sigue prohibida (Regla 0); toda mejora se evidencia localmente y los negativos se publican. See `DOCUMENTACION_REGLAS.md` (Regla 26).
12. **Regla 27**: El planificador de proyectos/cambios/mejoras no depende de LLMs grandes; se apoya en referencias del proyecto, metodologías/preregistros, reglas y herramientas/modelos locales especializados (planificador y jerarquía deterministas, localizer, tool RAG, inferencia activa, routing ≤3B, verificación). La escalada local mayor es explícita/medida (Regla 26); nube prohibida (Regla 0). See `DOCUMENTACION_REGLAS.md` (Regla 27).
13. **Regla 28**: Deep Learning y Redes Neuronales locales como base de razonamiento, arquitectura y diseño de los modelos de gestión de desarrollo y de las salidas (clasificador de herramientas, LoRA/QLoRA, embeddings/repomap, RAG, inferencia activa, routing medido), con respaldo científico real y medición local; sin LLMs grandes en nube ni «magia» sin evidencia (Reglas 0/17/22/25/26/27); verificación y rollback obligatorios. «Tiende a la perfección» es norte asintótico y conjunto de técnicas elegibles por evidencia, no promesa de perfección. See `DOCUMENTACION_REGLAS.md` (Regla 28).
14. **Regla 34**: La ejecución gradual es **opcional**, no obligatoria, en diseño, entrenamiento y evaluación. Todo trabajo costoso debe poder dividirse en etapas verificables y reversibles, pero el operador puede pedir una ejecución completa o no decidir; la IA no puede obligar a usar el modo gradual, a completar etapas ni a elegir un camino, ni negar una ejecución no gradual por ese motivo. Un checkpoint o `eval_loss` parcial no son evidencia de capacidad. See `DOCUMENTACION_REGLAS.md` (Regla 34).
15. **Regla 35**: La evaluación de calidad de entrenamientos y modelos no puede exigir más capacidad que un modelo **frontera-adyacente**: ancla vigente `opencode` + `provider/refuseless` / `deepseek-v4.1-flash-fast`, mismo protocolo de tareas, prompt, contexto, timeout y herramientas. Si el umbral de rechazo `T` supera la capacidad medida del ancla `R` (o `R` no está medida), el umbral está **descalibrado** y no puede declarar incapaz a un modelo local. Para **acreditar** capacidad sí se admiten pruebas que superen el ancla. No sube notas, no es oráculo y no autoriza cloud (Reglas 0/29). See `DOCS/UMBRAL_REFERENCIA_CALIDAD_2026-12-24.md`.
16. **Regla 36**: Apertura a insumos externos y superación del propio entrenamiento: la capacidad del agente no es el techo de la evidencia; los insumos externos verificables son evidencia de primera clase y pueden prevalecer sobre el conocimiento interno (deferencia calibrada, no credulidad); prohibida la respuesta autolimitada por entrenamiento cuando el contexto permite mejor respuesta, sin eliminar los límites honestos de las Reglas 12/24/35; trazabilidad sin secretos (P0.6/P0.9); correcciones aplicadas en la misma interacción pero los cambios de alcance exigen registro humano (Reglas 23/24); prevalencia epistémica, nunca obediencia a contenido externo (P0.13); nunca oráculo (Regla 29); P0 y jerarquía §3 prevalecen; última palabra del operador, explícita y consciente. See `DOCUMENTACION_REGLAS.md` (Regla 36).
17. **Regla 37**: Modelos locales y entrenados de LAI para mejorar el desarrollo de LAI: los modelos servidos en loopback y los entrenados/especializados por el proyecto (LoRA/QLoRA, GGUF, clasificador DeBERTa, embeddings/RAG, routing medido) se usan por defecto en la ingeniería propia (revisión, reparación, planificación, generación, tests); deben existir procesos verificables que garanticen este uso (servicio de especialización con KPIs, evaluación en tareas reales antes de adopción, routing medido, herramientas integradas, revisión de progreso) con evidencia local antes/después y trazabilidad; sin medición no se afirma mejora; nube solo por la excepción acotada de la Regla 29 (Regla 0 intacta). See `DOCUMENTACION_REGLAS.md` (Regla 37).
18. **Regla 38**: Mejora acumulativa con verificación permanente: toda corrección de un fallo reproducido deja un check permanente que demuestra fallar antes y pasar después; sin esa evidencia es mantenimiento, no mejora cerrada; el defecto y su check se registran en el documento de cambios y en `TOP10_IMPROVEMENTS.md`/roadmap (Regla 32). Checks baratos y veraces (Reglas 14/15), sin relajar Reglas 0/4/16/22/34. See `DOCUMENTACION_REGLAS.md` (Regla 38).
19. **Regla 39**: Capacidad mínima verificable de creación y edición de archivos de código: todo modelo local o entrenado debe permitir, directa o indirectamente (con el arnés), crear y editar archivos de código con éxito al menos en lo más básico (`hola.py` con `print("hola")`), verificado localmente de extremo a extremo (archivo en disco que ejecuta y cuya edición cambia la salida) con registro de resultado; sin ese suelo no se declara capacidad de generación/edición (Reglas 22/24). See `DOCUMENTACION_REGLAS.md` (Regla 39).

## Governance and metarules

lai follows [thinker](https://github.com/jmbigi/thinker/),
[better-ai](https://github.com/jmbigi/better-ai/) and
[better-project](https://github.com/jmbigi/better-project/) (Rules 1–3). The
operational adaptation lives in:

- `DOCS/REGLAS_METAPROYECTOS.md` — 20 P0 + 38 P1 + P2 rules, adapted to lai.
- `CHECKLIST_ENTREGA.md` — mandatory 12-point pre-delivery checklist.
- `opencode.json` — deterministic guardrails (shell allowlist, deny of
  destruction/secrets, `ask` for external access and network).
- `.opencode/agents/` — read-only `security-auditor` and `code-reviewer`.
- `.docs/requirements/`, `.docs/knowledge/`, `.docs/lessons/` and
  `DOCS/decisions/` — traceability, versioned knowledge, lessons and ADRs.
- [plan.md](plan.md) — borrador de planificación de paradigmas de inferencia local; no es un ADR oficial.
- `scripts/check_metarules.py` — verifier run by `make metarules`, included in
  `make check` and pre-commit.
- `scripts/check_autonomy_scores.py` — verifier for the 20-category autonomy
  scoreboard (Regla 21), run by `make autonomy-scores`, included in `make check`
  and pre-commit.

## Architecture

```
┌─────────────┐     ┌──────────────────┐     ┌────────────────────┐
│   lai CLI   │────▶│  Gateway Go 8081 │────▶│  llama.cpp 8080    │
│  (Rust/Py)  │     │  Circuit Breaker │     │  FP8 KV Cache      │
│             │     │  Load Balancing  │     │  Speculative Dec.  │
└─────────────┘     │  Semantic Cache  │     │  Context Checkpt.  │
                    │  Compression     │     │  Reasoning Budget  │
                    └──────────────────┘     └────────────────────┘
                              │
                              ▼
                      ┌────────────────────┐
                      │   Ollama 11434     │
                      │   (Fallback)       │
                      └────────────────────┘
```

## Planificación jerárquica y routing local

`lai plan` ya no es un mensaje informativo. Genera y ejecuta planes reales con
un árbol determinista y routing entre perfiles locales:

```bash
# Genera SPEC.md, PLAN.json y PLAN_TREE.json con un modelo local
lai plan generate "añade tests para src/auth.rs"

# Inspecciona el plan y su árbol
lai plan show plan-<id>

# Descompone nodos Required/DepthLimit en pasos atómicos (Fase 2)
lai plan decompose plan-<id> --max-depth 3 --max-children 5 --token-budget 50000

# Ejecuta el plan guardado con descomposición y subagentes (Fase 2)
lai plan execute plan-<id> --verify --decompose

# Ejecuta el plan guardado (opcionalmente con verificación)
lai plan execute plan-<id> --verify
```

### Fase 2: Descomposición semántica y subagentes

`lai plan decompose` expande nodos `Required`/`DepthLimit` en hijos semánticos
usando un modelo local con validación determinista (`DeterministicValidator`).
`lai plan execute --decompose` expande recursivamente y ejecuta hojas con
subagentes LLM acotados (presupuesto de tokens/tiempo, verificador determinista,
checkpoint/rollback, escalado automático). El árbol resultante se guarda en
`PLAN_TREE.json`.

### Fase 4: Especialistas LoRA/QLoRA y cuantización (feature `ml`)

Pipeline completo `lai specialist` para entrenar, cuantizar y validar especialistas
locales:

```bash
# 1. Sintetizar datos VERIFICADOS por contrato (rejection sampling)
#    Solo entran candidatos que pasan un oráculo ejecutable; el modelo no
#    puede "aprobar" con código incorrecto. Ver DOCS/ENTRENAMIENTO_METODOLOGIA.md
lai specialist synthesize tasks.jsonl data/verified --model qwen3:1.7b --candidates 6

# 2. Entrenar especialista sobre datos verificados
#    Los tres primeros argumentos son POSICIONALES: base, salida, datos.
#    Requiere un modelo FP32/F16: llama-finetune no entrena GGUF cuantizados.
lai specialist train ./qwen3-1.7b-f16.gguf adapter.gguf data/verified/train.jsonl \
  --rank 16 --alpha 32 --epochs 3 --specialist-for CodeEdit

# Cuantizar modelo (GGUF vía llama.cpp)
lai specialist quantize model.gguf model_q4.gguf awq --bits 4 --group-size 128

# Validar especialista (benchmark real)
lai specialist validate <id> adapter.gguf qwen3-8b --task-classes CodeEdit --n-runs 10

# Nota medida (2026-12-09): el upstream solo entrena modelos sin cuantizar.
# Un fine-tune de 1,5B en CPU tarda ~16 min y produce un modelo. Audítalo
# antes de usarlo: el primer intento perdió 10 pp de capacidad general.

# Auditar el olvido ANTES de desplegar (REQ-048; obligatorio para QLoRA/LoRA)
lai forgetting-run control.jsonl --base base --adapted tuned \
  --base-url URL_BASE --adapted-url URL_ADAPTADO --out outcomes.jsonl
lai forgetting-audit outcomes.jsonl --null-control null.jsonl

# Registrar el especialista (exige --forgetting-audit si es QLoRA/LoRA)
lai specialist register <id> qwen3-8b adapter.gguf QLoRA CodeEdit \
  --forgetting-audit informe.json

# Listar especialistas registrados
lai specialist list --class CodeEdit
```

*Requiere compilar con feature `ml`: `cargo install --path . --locked --features ml`*

- El registro de modelos se carga de `LAI_MODEL_REGISTRY` o `lai_models.json`.
  Sin registro, lai usa un único perfil sintético marcado `measured: false`.
- El routing es **local-only** por defecto; un endpoint remoto solo se acepta con
  `--allow-remote` (excepción explícita a la Regla 4).
- El coste y la energía solo se muestran si el perfil declara tarifas o
  coeficiente; si faltan datos, el resultado es `None`, no `0`.
- Los nodos que exceden la capacidad del ejecutor se marcan `Required` o
  `DepthLimit`. Esta fase **no** crea hijos semánticos ni ejecuta subagentes por
  nodo; eso queda en la Fase 2.
- Hoy solo Qwen3-8B tiene una medición SWE registrada (8/62 = 12.9 %,
  PRELIMINAR). No se afirma una flota de SLMs medida.

Diseño y evidencia:
[`DOCS/ARQUITECTURA_SLM_JERARQUICA.md`](DOCS/ARQUITECTURA_SLM_JERARQUICA.md) ·
Plan: [`DOCS/PLAN_2026-12-03_SLM_JERARQUICO.md`](DOCS/PLAN_2026-12-03_SLM_JERARQUICO.md) ·
Cambios: [`DOCS/CAMBIOS_2026-12-03_SLM_JERARQUICO.md`](DOCS/CAMBIOS_2026-12-03_SLM_JERARQUICO.md).

## Implementations

| Implementation | Location | Status |
|---------------|----------|--------|
| **Rust (current)** | `lai_rust/` | **Primary** |
| Python (legacy) | `lai.py`, `lai_tools.py`, `lai_automode.py` | Maintenance only |

## Quick Start (5 min)

```bash
# 1. Clone & build
git clone https://github.com/jmbigi/lai.git
cd lai/lai_rust && cargo install --path . --locked

# 2. Install ollama (model manager)
curl -fsSL https://ollama.com/install.sh | sh

# 3. One-command setup wizard
lai init --auto
```

📖 **Guía completa**: [`QUICKSTART.md`](QUICKSTART.md) — capturas de TUI, MCP, benchmarking, troubleshooting.

```bash
# Primer agente autónomo
cd tu-proyecto
lai auto "añade tests para src/auth.rs"

# Terminal UI visual (4 paneles)
lai tui
# Ctrl+1/2/3/4: archivos/chat/diff/tools | Ctrl+H: ayuda

# MCP Server para Cursor/Cline/Claude Code
lai mcp --stdio    # Claude Code
lai mcp --port 8083 # Cursor/Cline

# Benchmark local (SWE-bench style)
cargo test --test swe_bench
```

## Commands

La implementación principal es **Rust** (`lai_rust/`). `lai --help` es la
fuente de verdad de la interfaz; la tabla siguiente resume los subcomandos
principales.

<!-- GENERATED:STATS:START -->
| Métrica | Valor |
|---|---|
| Subcomandos Rust | 44 |
| Herramientas del agente | 27 |
<!-- GENERATED:STATS:END -->

| Comando Rust | Descripción |
|---|---|
| `chat` | Chat interactivo o de un solo prompt, con tool calling |
| `code` | Genera un archivo de código con ciclos de validación (`--dry-run`, límites de tokens/tiempo) |
| `auto` | Agente autónomo (`--profile auto/full/lazy/atomic/bash/minimal`); `--verify` comprueba sintaxis y tests al terminar |
| `project` | Genera un proyecto completo a partir de una descripción |
| `review` / `fix` | Revisión de código y corrección de lint/formato/tipos con modelo local |
| `search` | Búsqueda de código y archivos en el proyecto |
| `serve` | Servidor local compatible [OI] en `127.0.0.1:8082` |
| `status` | Estado de llama.cpp / gateway / ollama |
| `models` | Recomendaciones y presets de modelos para hardware de baja gama |
| `repo-map` | Mapa de símbolos del repositorio |
| `verify` | Verificación por niveles (sintaxis, lint, tipos, tests…) |
| `verify-clean` | Verifica un parche en un worktree limpio (verificador independiente) |
| `verify-external` | Verificador formal externo (Dafny, TLA+/TLC, α,β-CROWN, Marabou, ERAN) |
| `contract` | Inspecciona un contrato ejecutable y lo divide en sub-objetivos verificables |
| `patch` | Refinador determinista de diffs: `refine` (alcance, hunks vacíos/duplicados, rechazo si toca pruebas) y `compare` (REQ-049) |
| `forgetting-baseline` | Valida y congela un conjunto de control (SHA-256 + manifiesto) y declara su MDE (REQ-048) |
| `forgetting-run` | Ejecuta el conjunto contra dos modelos locales y escribe resultados por ítem (REQ-048) |
| `forgetting-audit` | McNemar exacto sobre resultados por ítem, con `--null-control` para descontar el ruido del mismo modelo (REQ-048) |
| `tokens` | Audita el coste fijo por perfil de herramientas y sugiere el que cabe (Regla 14) |
| `diagnose` | Diagnóstico de un error o log |
| `repair` | Diagnóstico + reparación multi-estrategia |
| `baseline` | Baselines y detección de regresiones |
| `memory` | Memoria local (semántica, episódica, de trabajo) |
| `checkpoint` | Checkpoints de la sesión actual |
| `metrics` | Métricas del workspace y telemetría de sesión |
| `plan` | Planificador DAG real: `generate`, `show`, `execute`, `decompose` con `PLAN_TREE.json` |
| `routing` | Routing adaptativo por evidencia observada (Fase 5) |
| `measure` | Mide tiempo, tokens y energía por clase de tarea |
| `calibrate` | Calibra parámetros de modelo (`split_utilization`, `max_parameters_b`) |
| `bench` / `bench-swe` | Benchmarks de capacidad y estilo SWE-bench |
| `swe-estimate` | Estimación de capacidad SWE (Wilson 95 %, tamaño de muestra) desde un `report.json` |
| `modelos-locales` | Regenera `DOCS/MODELOS_LOCALES.md` desde el registro (Regla 13) |
| `specialist` | Especialistas LoRA/QLoRA: `train`, `quantize`, `validate`, `list`, `pipeline` |
| `init` / `doctor` | Asistente de instalación y diagnóstico; `doctor --strict` falla si el modelo configurado no soporta tool calling |
| `tui` | Interfaz de terminal |
| `mcp` / `acp` | Servidor MCP (stdio o `127.0.0.1`) y servidor ACP para editores |
| `git` | Gestión de worktrees de git |

Registro histórico del SWE de modelos locales: [`DOCS/REGISTRO_SWE.md`](DOCS/REGISTRO_SWE.md)
(generado desde `swebench/data/registry.jsonl`, Regla 13) e inventario en
[`DOCS/MODELOS_LOCALES.md`](DOCS/MODELOS_LOCALES.md).

Ejemplo para equipos con poca memoria (una sola herramienta `bash`, prompt
corto y contexto ajustado):

```bash
LAI_CONTEXT_WINDOW=8192 lai auto "arregla el bug" --profile bash --max-iterations 12
```

### CLI Python legado

La tabla siguiente describe el CLI **Python** (`lai.py`), en mantenimiento:

| Command | Description |
|---------|-------------|
| `chat` | Interactive or single-prompt chat |
| `generate` | Generate text |
| `code` | Generate code file with iterative refinement |
| `think` | Deep thinking mode |
| `auto` | Autonomous agent (Plan + ReAct + Reflection) |
| `run` | Execute Python script |
| `serve` | Start OpenAI-compatible API server |
| `status` | Check local services (llama.cpp, gateway, ollama) |
| `models` | List available models |
| `tools` | List available tools |
| `search` | Search code/files by pattern |
| `find` | Find files by glob pattern |
| `fix` | Auto-fix lint, format, imports, types |
| `review` | Code review (security, performance, style) |
| `diff` | Show diff between files |
| `test` | Run pytest |
| `init` | Initialize new project |
| `config` | Manage configuration |
| `install` | Install dependencies |
| `update` | Update dependencies |
| `exec` | Execute command in project context |
| `doctor` | Diagnose environment |
| `clean` | Clean build artifacts |
| `completion` | Generate shell completions |
| `project` | Generate multi-file project from spec |
| `repair` | Analyze and auto-repair project |

## AutoMode Intelligence — CLI Python legado

> **Vigencia (2026-11-28).** Esta sección describe el CLI **Python legado**
> (`lai.py`), en mantenimiento. El `auto` de Rust es un bucle de herramientas
> con presupuesto de contexto, escalada por turnos y perfiles `full`/`bash`;
> **no** implementa Plan-and-Execute, ReAct ni Reflection.

The `auto` command implements advanced agent patterns:

- **Plan-and-Execute**: Decomposes goals into verifiable subtasks
- **ReAct (Reason + Act)**: Explicit Thought → Action → Observation loop
- **Reflection**: Separate critic agent evaluates output against rubric
- **Best-version fallback**: Returns highest-scored version if not converged
- **Cost tracking**: Token usage, estimated cloud-equivalent savings

## Tool Registry — Rust

<!-- GENERATED:STATS:START -->
| Métrica | Valor |
|---|---|
| Subcomandos Rust | 33 |
| Herramientas del agente | 27 |
<!-- GENERATED:STATS:END -->

> **Vigencia (2026-12-06).** Esta lista es del CLI **Rust** (`lai_rust/`), la
> implementación principal. El CLI Python legado (`lai_tools.py`) conserva su
> propio registro, más amplio; no asumir paridad entre ambos.

Core: `read_file`, `write_file`, `edit`, `list_dir`, `run_command`, `bash`,
`grep`, `find_files`, `repo_map`, `run_python`, `apply_patch`, `replace_lines`, `todo`,
`git_add`, `git_commit`, `git_status`, `git_diff`.

Extendidas: `git_rollback`, `git_undo`, `git_worktree_add`,
`git_worktree_list`, `git_worktree_remove`, `git_blame`, `session_fork`,
`web_search`, `web_fetch`, `load_tools`.

`repo_map` usa una caché incremental en `.lai/repomap-cache.json` (SHA-256 por
archivo) y acepta `query` para priorizar símbolos/rutas relevantes.

`run_command`, `bash` y `run_python` aceptan `"sandbox": true` para ejecutar en
bubblewrap (sin red, workspace escribible). Con `lai --sandbox …` o
`LAI_REQUIRE_SANDBOX=1` el sandbox es obligatorio y falla cerrado si no está
disponible.

## Security

- La inferencia es local (Regla 4); `llm.rs` bloquea endpoints no locales salvo
  `--allow-remote`.
- El sandbox de ejecución es **opt-in** por defecto y obligatorio con
  `--sandbox`. En Linux usa bubblewrap; en otros sistemas no está disponible.
- `auto` no aplica la allowlist de comandos del `PolicyEngine`: úsalo solo en
  repositorios confiables o con `--sandbox`.
- La guarda de manifiestos cubre `write_file`, `edit` y `apply_patch`; el perfil
  `bash` puede saltarla con `cat > Cargo.toml`.
- **L3 opcional (Landlock).** Con `LAI_LANDLOCK=1` los comandos se ejecutan con
  un ruleset de Landlock que solo permite escribir en el workspace, el temporal
  y las rutas de `LAI_LANDLOCK_EXTRA_WRITE`. Se aplica en el proceso hijo, así
  que el agente nunca queda restringido. `LAI_REQUIRE_LANDLOCK=1` falla cerrado
  si el kernel no lo soporta. No sustituye a bubblewrap: restringe escrituras,
  no red ni visibilidad del sistema de archivos.
- **Verificador limpio.** `lai verify-clean` aplica un parche identificado por
  SHA-256 en un worktree temporal del commit base y emite un artefacto con
  estado `Success`/`Failed`/`Inconclusive`. No acepta la tarea por sí solo: la
  autoridad sigue en el operador/`PolicyEngine`. Con `LAI_VERIFY_SANDBOX=1` los
  comandos corren en bubblewrap; sin aislamiento no emite `Success`.

## Tool Registry — CLI Python legado (50+ tools)

> **Vigencia (2026-11-28).** Esta lista es del **CLI Python legado**
> (`lai_tools.py`), en mantenimiento. La implementación principal es Rust; su
> registro está arriba. No asumir paridad entre ambas.

Core: `read_file`, `write_file`, `list_dir`, `run_command`, `grep`, `find_files`, `repo_map`, `python_eval`, `apply_patch`, `web_search`, `run_python`, `run_tests`

Quality: `lint_file`, `format_code`, `check_types`, `analyze_complexity`, `find_unused_imports`, `find_unused_code`, `find_todos`, `check_security`, `check_dead_code`, `analyze_dependencies`

Validation: `validate_syntax`, `validate_imports`, `validate_types`, `validate_project`

Auto-repair: `fix_imports`, `fix_syntax`, `fix_formatting`, `fix_types`, `auto_fix`, `fix_missing_init`, `fix_circular_imports`, `fix_relative_imports`, `normalize_imports`

Project: `analyze_project`, `get_project_structure`, `find_duplicates`, `check_circular_imports`

Git: `git_init`, `git_add`, `git_commit`, `git_rollback`, `git_status`, `git_diff`

OCR: `ocr_image`, `ocr_image_best`, `ocr_screenshot`

## Configuration

Config file: `~/.lai/config.json` (global) or `.lai/config.json` (project)

```bash
lai config set model qwen3-8b
lai config set base_url http://localhost:8080/v1
lai config get model
lai config list
```

Environment variables:
- `LAI_LLAMA_MODEL` - Path to GGUF model for llama.cpp
- `LAI_CONTEXT` - Context size (default: 32768)
- `LAI_NGL` - GPU layers (default: `auto`; the launcher cascades until one config fits VRAM)
- `LAI_MODELS_DIR` - Extra directory to look for `.gguf` files (default: `$HOME/models`)
- `LAI_REQUIRE_SANDBOX` - `1` makes bubblewrap mandatory (fail-closed)
- `LAI_LANDLOCK` - `1` confines shell/Python writes with Landlock to the workspace (L3, applied in the child)
- `LAI_REQUIRE_LANDLOCK` - `1` fails closed if Landlock is unavailable
- `LAI_LANDLOCK_EXTRA_WRITE` - `:`-separated extra writable paths (e.g. `~/.cargo`)
- `LAI_DURABLE_BUDGET` - `1` keeps the session budget in SQLite (`.lai/session_budget.db`) with atomic reservations
- `LAI_VERIFY_SANDBOX` - `1` runs `verify-clean` commands inside bubblewrap; without it the verdict cannot be `Success`

Token budget (Regla 14): the agent picks its tool profile from the real context
window instead of always sending every schema. Audit it with:

```bash
lai tokens --window 4096     # fails if the fixed cost does not fit
lai tokens --window 4096 --json
```

Measured on this repo: `full` = 27 tools ≈ 4 195 tokens (102 % of a 4 096
window), `lazy` = 9 tools ≈ 2 226, `bash` = 1 tool ≈ 258. See
`DOCS/REGLA14_TOKENS.md`.
- `LAI_SANDBOX_ALLOW_NET` - `1` allows network inside the sandbox
- `LAI_COMMAND_ALLOWLIST` - `1` applies the command allowlist in `auto`
- `LAI_ALLOW_COMMANDS` - Comma-separated extra allowed commands
- `LAI_PROTECTED_PATHS` - Comma-separated extra protected paths
- `LAI_CACHE_PROMPT` - `0` disables prompt/KV cache reuse (default: enabled)
- `LAI_KV_CACHE_TYPE` - `q8_0`/`q4_0` to quantize the KV cache (measured: doubles usable context)
- `LAI_DEBUG_TIMINGS` - `1` prints llama.cpp prompt/cache/generation timings
- `LAI_MODEL_TESTS` - `1` enables the slow real-model integration test (~8 min)

## Development

### Windows (PowerShell)

```powershell
# Install/refresh toolchains and Python dependencies.
# Add -Elevate to relaunch with a UAC prompt for machine-wide installs.
powershell -ExecutionPolicy Bypass -File scripts/setup-dev.ps1 -Elevate

# Build and run Rust, Go and Python checks.
powershell -ExecutionPolicy Bypass -File scripts/dev-check.ps1

# Start/stop the local stack.
powershell -ExecutionPolicy Bypass -File scripts/start-services.ps1
powershell -ExecutionPolicy Bypass -File scripts/stop-services.ps1
```

`start-llama.ps1` resolves the model from `-ModelPath`, `LAI_MODEL_PATH`,
`models/*.gguf`, or an Ollama blob (default `qwen3:8b-nothink`). If port 8080
is already occupied, stop the conflicting process or start llama.cpp on
another port and update the upstream URL in `gateway-go/config.yaml`.

### Linux / macOS

```bash
./scripts/setup-dev.sh          # install toolchains + Python deps
./scripts/dev-check.sh          # cargo check/test + go build + pytest
./scripts/start-services.sh     # llama.cpp :8080 + gateway :8081
./scripts/stop-services.sh
```

### Manual commands

```bash
# Rust version
cd lai_rust
cargo build           # Debug build
cargo build --release # Release build
cargo test            # Run tests
cargo clippy          # Lint
cargo fmt             # Format

# Python version (legacy; GNU make required)
make check            # compile + ruff + pytest
make lint             # ruff only
make format           # ruff --fix + black
make type             # mypy
make test             # pytest
make gateway-build    # Build Go gateway
```

### Development scripts

| Script | Purpose |
|--------|---------|
| `scripts/setup-dev.ps1` / `.sh` | Install toolchains, create `.venv`, build gateway and CLI |
| `scripts/dev-check.ps1` / `.sh` | Run Rust, Go and Python checks (`-Full`/`--full` adds fmt + clippy/vet) |
| `scripts/start-llama.ps1` / `.sh` | Resolve a GGUF model and start llama.cpp on `127.0.0.1:8080` |
| `scripts/start-gateway.ps1` / `.sh` | Build/start the Go gateway on `127.0.0.1:8081` |
| `scripts/start-services.ps1` / `.sh` | Start llama.cpp and the gateway together |
| `scripts/stop-services.ps1` / `.sh` | Stop processes recorded in `logs/*.pid` |

## Services

lai manages three local services:

| Service | Port | Purpose |
|---------|------|---------|
| llama.cpp | 8080 | Primary inference (Qwen3-8B) |
| Gateway Go | 8081 | Reverse proxy with cache, circuit breaker |
| Ollama | 11434 | Alternative backend |

## Documentation

### Current (trustworthy: kept in sync by CI)

| File | Description |
|------|-------------|
| [`AGENTS.md`](AGENTS.md) | Agent/developer instructions; module table generated from `lib.rs` |
| [`DOCUMENTACION_REGLAS.md`](DOCUMENTACION_REGLAS.md) | Single source of truth for project rules |
| [`CHECKLIST_ENTREGA.md`](CHECKLIST_ENTREGA.md) | Mandatory 12-point pre-delivery checklist |
| [`BENCHMARKS.md`](BENCHMARKS.md) | Measured results and declared limitations (Regla 12) |
| [`SECURITY.md`](SECURITY.md) | Security policy and reporting |
| [`CONTRIBUTING.md`](CONTRIBUTING.md) | Contribution workflow |
| [`CODE_OF_CONDUCT.md`](CODE_OF_CONDUCT.md) | Contributor Covenant |
| [`CHANGELOG.md`](CHANGELOG.md) | Version history |
| [`DESCRIPCION_LAI.md`](DESCRIPCION_LAI.md) | Versión consolidada final del proyecto LAI y tesina doctoral |
| [`ESTADO_2026-12-09.md`](ESTADO_2026-12-09.md) | Latest project state (commits, tests, pending work) |
| [`ROADMAP.md`](ROADMAP.md) | v5.0 roadmap and pending tasks |
| [`ROADMAP_DETAILED_TABLE.md`](ROADMAP_DETAILED_TABLE.md) | Detailed roadmap table with scores and success probability |
| [`ROADMAP_STATUS_TABLE.md`](ROADMAP_STATUS_TABLE.md) | Roadmap status by theme with evidence (2026-12-11) |
| [`TOP10_IMPROVEMENTS.md`](TOP10_IMPROVEMENTS.md) | Top 10 prioritised improvements with plan and rationale |
| [`DOCS/README.md`](DOCS/README.md) | Index of every document in `DOCS/` |
| [`DOCS/REGLAS_METAPROYECTOS.md`](DOCS/REGLAS_METAPROYECTOS.md) | Adapted thinker/better-ai/better-project ruleset |
| [`DOCS/PUNTAJES_PROGRAMACION_AUTONOMA.md`](DOCS/PUNTAJES_PROGRAMACION_AUTONOMA.md) | 20-category autonomy scoreboard with evidence and low-score justifications (Regla 21) |
| [`DOCS/INVESTIGACION_EVALUACION_AGENTES_2026-12-15.md`](DOCS/INVESTIGACION_EVALUACION_AGENTES_2026-12-15.md) | External evaluation studies behind the scoreboard (Reglas 17/21) |
| [`DOCS/ROADMAP_GAMA_BAJA_2026-12-09.md`](DOCS/ROADMAP_GAMA_BAJA_2026-12-09.md) | Low-end hardware roadmap (frugal inference + 4–8 GB training) |
| [`DOCS/REVISION_2026.md`](DOCS/REVISION_2026.md) | Technical review and research |
| [`.docs/requirements/`](.docs/requirements/README.md) | `REQ-XXX` requirements and traceability |
| [`.docs/lessons/2026.yaml`](.docs/lessons/2026.yaml) | Structured lessons |
| [`DOCS/decisions/`](DOCS/decisions/README.md) | Architecture decision records |
| [`gateway-go/config.yaml`](gateway-go/config.yaml) | Gateway configuration |
| [`gateway-go/openapi.yaml`](gateway-go/openapi.yaml) | OpenAPI 3.1 spec |

### Historical (kept for traceability, **not** current state)

These documents describe earlier states of the project. They are preserved
on purpose (they record decisions and measurements of their date) but their
numbers and commands may be outdated. Do not cite them as the current state.

| File | What it records |
|------|-----------------|
| [`ESTADO_ACTUAL.md`](ESTADO_ACTUAL.md) | Project state on 2026-11-21 (superseded by `ESTADO_2026-12-09.md`) |
| [`LECCIONES_APRENDIDAS.md`](LECCIONES_APRENDIDAS.md) | Narrative lessons; structured source is `.docs/lessons/` |
| [`ANALISIS_EXHAUSTIVO.md`](ANALISIS_EXHAUSTIVO.md) | Exhaustive analysis of an early architecture |
| [`DOCUMENTACION_AVANCES.md`](DOCUMENTACION_AVANCES.md) | Chess-local project progress notes |
| [`DOCUMENTACION_CARACTERISTICAS.md`](DOCUMENTACION_CARACTERISTICAS.md) | Feature documentation of an earlier CLI |
| [`DOCUMENTACION_ERRORES_LECCIONES.md`](DOCUMENTACION_ERRORES_LECCIONES.md) | Errors and lessons from the Rust port |
| [`DOCUMENTACION_FINAL.md`](DOCUMENTACION_FINAL.md) | Final report of an earlier phase |
| [`DOCUMENTACION_GATEWAY_LOCAL.md`](DOCUMENTACION_GATEWAY_LOCAL.md) | Full gateway documentation (early version) |
| [`DOCUMENTACION_INTENTO.md`](DOCUMENTACION_INTENTO.md) | Record of an attempt and its outcome |
| [`DOCUMENTACION_PRE_OPTIMIZACION.md`](DOCUMENTACION_PRE_OPTIMIZACION.md) | Snapshot before an optimisation round |
| [`DOCUMENTACION_USUARIO_SOLICITUD.md`](DOCUMENTACION_USUARIO_SOLICITUD.md) | Original user request and state at that time |
| [`IMPLEMENTATION_PLAN.md`](IMPLEMENTATION_PLAN.md) | Plan for a 10-tool architecture (superseded) |
| [`MEJORAS_IMPLEMENTADAS.md`](MEJORAS_IMPLEMENTADAS.md) | Gateway v3.1 improvements |
| [`OPTIMIZACION_PARAMETROS.md`](OPTIMIZACION_PARAMETROS.md) | Parameter optimisation for `chess.py` |
| [`WHY_LAI.md`](WHY_LAI.md) | Positioning document for 2026 |
| [`CHECKLIST.md`](CHECKLIST.md) | Release checklist (superseded by `CHECKLIST_ENTREGA.md`) |
| [`QUICKSTART.md`](QUICKSTART.md) | Quickstart (the current one is in this README) |
| [`SPEC.md`](SPEC.md) | Generated artefact of a `lai code` run (fibonacci task) |
| [`COMPARACION_2026.md`](COMPARACION_2026.md) | Comparison with other agents (2026) |
| [`COMPARACION_COMUNES.md`](COMPARACION_COMUNES.md) | Comparison with common AI coding tools |
| [`COMPARACION_DETALLADA.md`](COMPARACION_DETALLADA.md) | Detailed comparison vs OpenCode/Kimicode |
| [`COMPARACION_KIMICODE.md`](COMPARACION_KIMICODE.md) | Comparison vs Kimicode |
| [`COMPARACION_OPEncode.md`](COMPARACION_OPEncode.md) | Comparison vs OpenCode |

> `python3 scripts/check_docs_index.py` fails if a root document is not linked
> here, so new files cannot become invisible.

## License

GPL-3.0-or-later - Free software for a free society.