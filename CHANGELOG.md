# Changelog

All notable changes to this project will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.0.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased] - 2026-12-05

### Added
- **TUI: Command Palette (Ctrl+P) with fuzzy search** — 30+ actions across git, file ops, terminal, search, sessions, and agent modes using skim matcher (opencode-style UX). Actions: NewSession, OpenFile, OpenFileAtLine, SearchFiles, SearchText, RunTests, TogglePlanAct, ToggleLayout, ShowHelp, ShowGitDiff, ShowGitBlame, ShowGitLog, RunBenchmark, ValidateCode, RepairCode, DiagnoseError, CreateCheckpoint, RollbackCheckpoint, OpenSettings, SessionsList, ForkSession, RunSpecialistPipeline, RunSweBench, MeasureModel, GitCommit, GitPush, GitPull, OpenTerminal, ViewLogs, ToggleSandbox, ViewMetrics, ClearCache, ShowKeyboardShortcuts, Quit.
- **TUI: Agent Switcher (Tab)** — 3 modes: Build (⚡), Plan (📋), Debug (🔍) with visual indicator in status bar.
- **TUI: Session Fork/Preview/List** — Full session management with git worktree integration (fork creates isolated worktree), list with vim keys, status icons, cost/iteration tracking.
- **TUI: Git Blame + Diff Inline** — Git panel with 4 tabs (Unstaged, Staged, Both, Log), inline diff preview with syntax highlighting, blame output in chat.
- **TUI: Resizable Layout (Mouse + Keyboard)** — Drag dividers with mouse, Ctrl+Shift+arrows for keyboard resize, layout ratios persisted, 4 layout modes (ThreePane, TwoPaneMain, TwoPaneRight, FullMain).
- **Gateway-Go: RAPL Energy Measurement** — Real energy monitoring via `/sys/class/powercap/intel-rapl*` with Prometheus metrics (energy_package_joules, energy_core_joules, energy_uncore_joules, energy_dram_joules, energy_per_1k_tokens_joules). Response headers include X-Energy-* for per-request energy.
- **Gateway-Go: Complete SpeculativeDecoder** — Full speculative decoding with draft model (qwen2.5-0.5b), probabilistic token acceptance (threshold configurable), fallback generation on rejection, statistics tracking (accept/reject counts, latency).
- **Tree-sitter RepoMap (context_budget)** — Multi-language symbol extraction (Rust, Python, JS/TS, Go, C/C++) via tree-sitter grammars with regex fallback. RepoMap.build() supports 8 languages, 15+ symbol types.
- **Context Budget: Hybrid RAG** — HybridRagBudget with feature-hashing embeddings (256-dim, 4 hashes), cosine similarity scoring, key entity extraction (file paths, functions, errors), relevance-preserving condense.
- **Subagent Executor with Budget + Verification** — Complete SubAgentExecutor with max_tokens/max_tool_calls/timeout budgets, per-step verification (verify_each_step), checkpoint/rollback after each tool call, MeasurementEngine integration for online learning, cost tracking.
- **CLI Parity Rust/Python: serve, review, fix, search, project** — 5 subcommands ported with Rule 4 local-only guard.
- **Sandbox Hardening (metarreglas REQ-004/REGLAS_METAPROYECTOS)** — Cross-platform abstraction (Linux bubblewrap+Landlock+seccomp, Windows AppContainer, macOS Seatbelt), capability-based IsolationLevel (None/FilesystemOnly/FilesystemNetwork/Full), private /tmp, secret scrubbing, network blocked by default.
- **CLI Parity Rust/Python** — 5 new subcommands ported: `serve` (OpenAI-compatible API server with Rule 4 loopback guard), `review` (code review with focus areas), `fix` (lint/format/types with cargo integration), `search` (grep with glob/case-insensitive), `project` (project generation from description).
- **Sandbox Hardening** — Cross-platform abstraction (Linux bubblewrap+Landlock+seccomp, Windows AppContainer, macOS Seatbelt), capability-based IsolationLevel (None/FilesystemOnly/FilesystemNetwork/Full), private /tmp, secret scrubbing, network blocked by default.

### Fixed
- **TUI Clippy Warnings** — Removed duplicate match arms (OpenFile, ShowGitBlame), added #[allow(dead_code)] to show_git_log, fixed GitDiffView::Log exhaustive matching.
- **Tools needless_borrow** — Fixed `&worktree_name` → `worktree_name` in git worktree add.
- **Gateway-Go Build** — Fixed Logprobs/TopLogprobs field names, TokenLogProb structure (token/logprob), ptrBool redeclaration.
- **Subagent Tests** — All 4 unit tests passing (config defaults, serialization, cost addition).
- **Metarules** — 103/103 checks passing.

### Changed
- **RepoMap Language Support** — Extended from 2 (Rust, Python) to 8 languages with tree-sitter.
- **Context Condense** — New `condense_hybrid` and `condense_rag_preserving` functions with semantic relevance.
- **Sandbox Architecture** — Unified cross-platform trait `SandboxBackend` with capability-based guarantees.

---

## [2026-12-04] - Previous Release

### Added
- **Real Benchmarks & SWE-bench CLI (REQ-043/044)** — `LocalLlmAdapter` measures real latency/tokens against llama.cpp/Ollama. `lai bench-swe` orchestrates real evaluation pipeline with `--predict/--evaluate/--register/--table/--compare/--dry-run/--predictions`. Registry append-only (Regla 13).
- **Fase 4 Real: Specialist Training/Quantization/Validation** — `LoRATrainer` delegates to `llama-finetune` (CPU), `Quantizer` via `llama-quantize` (GGUF positional types, 5.14x compression measured), `validate_specialist_real` with MeasurementEngine. CLI: `list/register/validate/quantize/train/pipeline`. No `ml` feature, no `candle-*` deps.
- **Fase 5: Adaptive Routing** — `AdaptiveRouter` learns from evidence (outcomes + measurements/verifications) → dynamic weights per (model, task_class) with UCB exploration. `RoutingHistory` with sliding window. `execute_tree` integrates adaptive registry, online learning with `record_outcome` + `save_history`. CLI: `routing adapt/weights/save-history/load-history`.
- **Fase 2: Semantic Decomposition & Subagents** — `DecompositionPolicy` (max_depth=3, max_children=5, token_budget=50000), `Decomposer` (LLM + validator + retries), `execute_tree` with decomposition + subagent execution + checkpoint/rollback.

### Fixed
- `tokens_per_second` calculation corrected (was inflated ~3x, now ~499 tok/s real).
- Ephemeral server no longer mutates `LAI_LLAMA_ENDPOINT` globally.
- `--calib-path` warns about importance matrix usage.

---

## [2026-12-03] - Earlier Release

### Added
- **Fase 2 Plan & Implementation** — Semantic decomposition, subagent executor, deterministic validation pipeline.
- **ADR-0005** — Fase 2 design decision.

### Fixed
- Various clippy warnings and test improvements.

---

## [2026-11-28] - Earlier Release

### Added
- **Fase 1: Hierarchical Planning** — DAG planner, SPEC.md, PLAN_TREE.json, hierarchy with cost summary.
- **ADR-0003** — Routing jerárquico decision.

---

## [2026-11-27] - Earlier Release

### Added
- **Metarules Integration** — P0/P1/P2 ruleset (REGLAS_METAPROYECTOS.md), check_metarules.py (91 checks), CHECKLIST_ENTREGA.md mandatory.

---

## [2026-11-26] - Base Release

### Added
- **Rust Implementation (Primary)** — lai_rust/ with 21 CLI subcommands, 17 tools, Rule 4 local-only guard, bubblewrap sandbox.
- **Gateway-Go** — Local proxy with semantic cache, circuit breaker, Prometheus metrics.
- **Documentation** — REGLAS_METAPROYECTOS.md, ARQUITECTURA_TECNICA_LAI.md, INFERENCIA_LOCAL_BAJA_GAMA.md.
