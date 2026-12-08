# Documentation Index

This directory contains technical documentation for lai.

## Files

| File | Description |
|------|-------------|
| [REVISION_2026.md](REVISION_2026.md) | Comprehensive technical review, research findings, and roadmap |
| [CHANGELOG.md](CHANGELOG.md) | Detailed version history |
| [quality_comparison.md](quality_comparison.md) | Quality metrics and comparison methodology |
| [INFERENCIA_LOCAL_BAJA_GAMA.md](INFERENCIA_LOCAL_BAJA_GAMA.md) | CPU inference guide for low-end teams (Regla 11) |
| [CAMBIOS_2026-11-26.md](CAMBIOS_2026-11-26.md) | Before/after record of the 2026-11-26 changes (Regla 10) |
| [CAMBIOS_2026-11-26_PENDIENTES.md](CAMBIOS_2026-11-26_PENDIENTES.md) | Before/after record of the Docker-free pending work: offline tests, docs fixes (Regla 10) |
| [CAMBIOS_2026-11-26_MEJORAS2.md](CAMBIOS_2026-11-26_MEJORAS2.md) | Before/after record: Rule 4 guard, tool-call parser fix, fmt/clippy, scripts, measurements (Regla 10) |
| [CAMBIOS_2026-11-26_DOCKER.md](CAMBIOS_2026-11-26_DOCKER.md) | Before/after record: Docker unblocked (Desktop 4.22→4.100), dataset download without dependencies, container networking (Regla 10) |
| [CAMBIOS_2026-11-27.md](CAMBIOS_2026-11-27.md) | Before/after record: LLM client, tools, policy, MCP server and lint review (Regla 10) |
| [CAMBIOS_2026-11-27_MEJORAS.md](CAMBIOS_2026-11-27_MEJORAS.md) | Before/after record: `bash` profile, context budget, `edit`, telemetry deadlock (Regla 10) |
| [CAMBIOS_2026-11-27_SWEBENCH.md](CAMBIOS_2026-11-27_SWEBENCH.md) | Before/after record: llama.cpp GPU run, patch application review and fixes (Regla 10) |
| [CAMBIOS_2026-11-28.md](CAMBIOS_2026-11-28.md) | Before/after record: manifest guard, TUI without TTY, benchmark pending items (Regla 10) |
| [CAMBIOS_2026-11-28_CI_HIGIENE.md](CAMBIOS_2026-11-28_CI_HIGIENE.md) | Before/after record: repository hygiene, Rust in local CI, docs truth pass (Regla 10) |
| [ADR-0001-rama-fase-0-1-harness.md](ADR-0001-rama-fase-0-1-harness.md) | Decision: rescue sandbox + contracts from the old branch, archive the rest |
| [CAMBIOS_2026-11-28_SANDBOX.md](CAMBIOS_2026-11-28_SANDBOX.md) | Before/after record: bubblewrap sandbox, contracts layer, `apply_patch` manifest guard (Regla 10) |
| [PLAN_MEJORAS_2026-11-28.md](PLAN_MEJORAS_2026-11-28.md) | Improvement plan after the sandbox work |
| [CAMBIOS_2026-11-28_MEJORAS2.md](CAMBIOS_2026-11-28_MEJORAS2.md) | Before/after record: sandbox diagnostics, network opt-in, shell manifest guard, command allowlist (Regla 10) |
| [CAMBIOS_2026-11-28_MEJORAS3.md](CAMBIOS_2026-11-28_MEJORAS3.md) | Before/after record: sandbox env scrub, `/run` masking, indentation-tolerant `edit`, submit sentinel (Regla 10) |
| [CAMBIOS_2026-11-28_MEJORAS4.md](CAMBIOS_2026-11-28_MEJORAS4.md) | Before/after record: prompt cache, truncation guard, credential read guard, timings (Regla 10) |
| [CAMBIOS_2026-11-28_LLAMACPP.md](CAMBIOS_2026-11-28_LLAMACPP.md) | Before/after record: llama.cpp enabled locally, GPU/context cascade, measured throughput (Regla 10) |
| [CAMBIOS_2026-11-28_REGLA12.md](CAMBIOS_2026-11-28_REGLA12.md) | Before/after record: Regla 12, SWE estimation with Wilson CI and sample sizes (Regla 10) |
| [CAMBIOS_2026-11-28_MUESTRA62.md](CAMBIOS_2026-11-28_MUESTRA62.md) | Before/after record: reproducible 62-instance sample, ICC and cluster bootstrap (Regla 10) |
| [CAMBIOS_2026-11-28_GATEWAY.md](CAMBIOS_2026-11-28_GATEWAY.md) | Before/after record: gateway reports real upstream context, gateway/serve tests enabled (Regla 10) |
| [AVANCES_2026-11-28.md](AVANCES_2026-11-28.md) | Session summary: what was done, evidence, and explicit pending items |
| [REGISTRO_SWE.md](REGISTRO_SWE.md) | **Generated** historical SWE ledger for local models (Regla 13) |
| [MODELOS_LOCALES.md](MODELOS_LOCALES.md) | Local model inventory: which are measured and which are not (Regla 13) |
| [CAMBIOS_2026-11-29_REGISTRO.md](CAMBIOS_2026-11-29_REGISTRO.md) | Before/after record: Regla 13 and the historical SWE registry (Regla 10) |
| [CAMBIOS_2026-11-29_HARNESS.md](CAMBIOS_2026-11-29_HARNESS.md) | Before/after record: harness fixes after analysing the 27 empty patches (Regla 10) |
| [REVISION_EXTERNA_2026-11-30.md](REVISION_EXTERNA_2026-11-30.md) | What an external review got right, what is unverifiable, and what was measured (Reglas 6/7) |
| [VERIFICACION_REFERENCIAS_2026-12-08.md](VERIFICACION_REFERENCIAS_2026-12-08.md) | References checked against the arXiv API and modules checked against the code; two stale counts reported (Regla 17) |
| [PROPUESTAS_MEJORA_2026-12-08.md](PROPUESTAS_MEJORA_2026-12-08.md) | External improvement proposals (10), in Spanish; figures are third-party and NOT verified by lai (Reglas 12/17) |
| [PREREGISTRO_JERARQUICO_2026-12-08.md](PREREGISTRO_JERARQUICO_2026-12-08.md) | Pre-registered hypothesis and falsification criterion for hierarchical planning, written before measuring (Regla 18) |
| [AGENDA_INVESTIGACION_2026-12-08.md](AGENDA_INVESTIGACION_2026-12-08.md) | Research agenda: six lines grounded in measured gaps and verified references, each with a falsifiable prediction |
| [REVISION_DISENO_JERARQUICO_2026-12-08.md](REVISION_DISENO_JERARQUICO_2026-12-08.md) | Hierarchical mode design review against ReCAP and ROMA; three missing components and one blocking bug |
| [ESTADO_2026-11-30.md](ESTADO_2026-11-30.md) | Project state, verified capabilities and the full pending list (2026-11-30) |
| [ESTADO_2026-12-04.md](ESTADO_2026-12-04.md) | **Current** project state: phases 0–5 done, verified specialist pipeline and real benchmarks, and the explicit pending list (2026-12-04) |
| [CAMBIOS_2026-12-04_FASE4_ENTRENAMIENTO_REAL.md](CAMBIOS_2026-12-04_FASE4_ENTRENAMIENTO_REAL.md) | Before/after record: real specialist train/quantize/validate with llama.cpp, end-to-end evidence (Regla 10) |
| [GPU_ESTADO_2026-12-06.md](GPU_ESTADO_2026-12-06.md) | GPU diagnostic: RTX 3070 Mobile present but unused (kernel module 580.178 vs libs 580.196); why small specialised models do not depend on it |
| [CORRECCIONES_MEDICION_2026-12-06.md](CORRECCIONES_MEDICION_2026-12-06.md) | Two real bugs found by measuring: bare-JSON tool calls (Ollama emits no native tool_calls) and Dafny reporting a rejected program as SAFE |
| [MEDICION_A4_HOLDOUT_2026-12-06.md](MEDICION_A4_HOLDOUT_2026-12-06.md) | Measured synthesis with holdout cases: 18/18 contract, 8/8 hidden, and the verification bug that was fixed |
| [PLAN_MAESTRO_ESTADO.md](PLAN_MAESTRO_ESTADO.md) | **Master plan execution status**: audit of PLAN_SUPERAR_OPENCODE, SLM plan and PLAN_MEJORAS, with evidence per item |
| [PENDIENTES_2026-12-06.md](PENDIENTES_2026-12-06.md) | **Current** pending table: every open item verified against the code, with evidence and corrections to earlier claims |
| [REGLA15_TESTS.md](REGLA15_TESTS.md) | Rule 15: tests must be able to fail; audit of 23 vacuous tests and the deterministic checker |
| [REGLA14_TOKENS.md](REGLA14_TOKENS.md) | Rule 14: measure and minimise tokens; tool profile chosen from the real context window (`lai tokens`) |
| [ENTRENAMIENTO_METODOLOGIA.md](ENTRENAMIENTO_METODOLOGIA.md) | Why quality must come from the method, not the model: contract-gated data synthesis, quality controls and declared limits |
| [ANALISIS_ENTRENAMIENTO_2026-12-06.md](ANALISIS_ENTRENAMIENTO_2026-12-06.md) | Measured analysis: does lai work, is generated code advanced, independent verification of the dataset and contrast with research |
| [CAMBIOS_2026-12-04_BENCHMARKS_REALES.md](CAMBIOS_2026-12-04_BENCHMARKS_REALES.md) | Before/after record: real LLM benchmark adapter and SWE-bench CLI wired to the harness (Regla 10) |
| [CAMBIOS_2026-12-01_BENCHMARK_HARNESS_CLOUD.md](CAMBIOS_2026-12-01_BENCHMARK_HARNESS_CLOUD.md) | Experimental harness comparison lai vs OpenCode with the same cloud model: how lai was run with `--allow-remote` (Rule 4 exception), results, token cost and limitations (Reglas 10/12) |
| [REGLAS_METAPROYECTOS.md](REGLAS_METAPROYECTOS.md) | Adapted P0/P1/P2 ruleset from thinker, better-ai and better-project (Rules 1–3) |
| [CAMBIOS_2026-12-03_METARREGLAS.md](CAMBIOS_2026-12-03_METARREGLAS.md) | Before/after record of the metarules adoption (Rule 10) |
| [decisions/ADR-0002-adopcion-metarreglas.md](decisions/ADR-0002-adopcion-metarreglas.md) | Decision: adopt the adapted ruleset, guardrails and traceability |
| [ARQUITECTURA_SLM_JERARQUICA.md](ARQUITECTURA_SLM_JERARQUICA.md) | SLM evidence, routing and hierarchy design |
| [PLAN_2026-12-03_SLM_JERARQUICO.md](PLAN_2026-12-03_SLM_JERARQUICO.md) | Phased plan for routing and hierarchy |
| [CAMBIOS_2026-12-03_SLM_JERARQUICO.md](CAMBIOS_2026-12-03_SLM_JERARQUICO.md) | Before/after record for SLM/hierarchy (Rule 10) |
| [decisions/ADR-0003-routing-jerarquico.md](decisions/ADR-0003-routing-jerarquico.md) | Routing and hierarchy decision |
| [.docs/requirements/README.md](../.docs/requirements/README.md) | Requirement schema, index and traceability (`REQ-XXX`) |

## External References

- [DOCUMENTACION_REGLAS.md](../DOCUMENTACION_REGLAS.md) — Single source of truth for project rules
- [REGLAS_METAPROYECTOS.md](REGLAS_METAPROYECTOS.md) — Adapted ruleset P0/P1/P2
- [CHECKLIST_ENTREGA.md](../CHECKLIST_ENTREGA.md) — Mandatory pre-delivery checklist
- [README.md](../README.md) — User-facing project overview
- [AGENTS.md](../AGENTS.md) — Agent/developer reference
- [CONTRIBUTING.md](../CONTRIBUTING.md) — Contribution guidelines
- [BENCHMARKS.md](../BENCHMARKS.md) — Measured results and declared limitations

## Architecture (current)

The primary implementation is the Rust CLI. The Python CLI is legacy and is
kept in maintenance mode; the Go gateway is optional.

```
User → lai (Rust CLI) ──────────────────────▶ llama.cpp (8080)
                    └──▶ gateway-go (8081) ──▶ llama.cpp (8080)

Legacy: lai.py (CLI) ──▶ ToolRegistry ──▶ llama.cpp (8080)
        lai.py serve (8082) ──▶ OpenCode / [OI]-compatible clients
```

> The Rust CLI does **not** include `serve`, `review`, `fix`, `search` or
> `project`; those remain in the legacy Python CLI. Do not assume parity.

## Service Ports

| Service | Port | Bind | Protocol |
|---------|------|------|----------|
| llama.cpp | 8080 | 127.0.0.1 | HTTP + SSE |
| gateway-go | 8081 | 127.0.0.1 | HTTP + SSE |
| Ollama | 11434 | 127.0.0.1 | HTTP |
| lai serve (legacy) | 8082 | 127.0.0.1 | HTTP + SSE |

## Model Configuration

Defaults in `scripts/start-llama.sh` (override with `LAI_CONTEXT`, `LAI_NGL`):

- **Model**: Qwen3-8B-Q4_K_M
- **Context**: 32768 tokens
- **GPU layers**: `auto` by default. `scripts/start-llama.sh` tries
  `99:32768 → 99:16384 → 50:18432 → auto:16384 → auto:8192 → 0:4096` and uses
  the first that starts. On this 8 GB GPU the winner is `-ngl 99 -c 16384`
  (72 t/s generation); see `BENCHMARKS.md`.
- **Reasoning**: `--reasoning-format deepseek --reasoning-budget 1024`
- **Sampling (agent)**: temp=0.2, top_p=0.95, top_k=20, min_p=0, thinking=false

## Quality Gates

Local CI covers both implementations:

```bash
make check        # Python compile + ruff + pytest + Rust fmt/clippy/test
make ci           # full local pipeline (scripts/ci_local.sh --ci)
make quality      # extended quality gates (coverage, security, complexity)
make gateway-check
```

The Rust steps require `cargo`; in `--ci` mode a missing toolchain is a failure,
because Rust is the primary implementation. `go` is optional and only builds the
gateway.
