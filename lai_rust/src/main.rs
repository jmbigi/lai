//! lai - Local AI Code Assistant
//! v5.0 Architecture: Deterministic engineering, controlled autonomy, supply-chain security, bounded verifiability, measured efficiency.

use clap::{CommandFactory, FromArgMatches};
use lai::baseline::BaselineCommands;
use lai::benchmark::BenchCommands;
use lai::commands;
use lai::commands::{cmd_model_recommend, ModelCommands};
use lai::init_wizard::{cmd_doctor, cmd_init};
use lai::mcp_server::cmd_mcp;
use lai::memory_store::{CheckpointCommands, MemoryCommands};
#[cfg(feature = "otel")]
use lai::otel;
use lai::planner::PlanCommands;
use lai::specialist::{cmd_specialist, SpecialistCommands};
use lai::telemetry;
use lai::tui::TuiApp;
use std::path::PathBuf;

pub const VERSION: &str = env!("CARGO_PKG_VERSION");

#[derive(clap::Parser, Debug)]
#[command(
    author,
    version,
    about = "lai - Local AI Code Assistant",
    long_about = "lai - Local AI Code Assistant\n\nArquitectura v5.0: ingeniería determinista, autonomía controlada, seguridad de cadena de suministro, verificabilidad acotada y eficiencia medida."
)]
struct Cli {
    #[command(subcommand)]
    command: Option<Commands>,

    #[arg(long, default_value = "qwen3-8b", help = "Model to use")]
    model: String,

    #[arg(long, default_value = "http://localhost:8080/v1", help = "Base URL")]
    base_url: String,

    #[arg(long, help = "Allow non-local endpoints")]
    allow_remote: bool,

    #[arg(
        long,
        global = true,
        help = "Model without native tool calling: inject tool descriptions and parse text tool calls (also LAI_NATIVE_TOOLS=0)"
    )]
    no_native_tools: bool,

    #[arg(
        long,
        global = true,
        help = "Require a verified bubblewrap sandbox for shell/Python execution (fail-closed)"
    )]
    sandbox: bool,

    #[arg(
        long,
        help = "KV cache quantization type for llama.cpp (fp16, fp8, q8_0, q4_0, etc.)"
    )]
    kv_cache_type: Option<String>,

    #[arg(
        long,
        short = 'v',
        global = true,
        help = "Verbose output (also enabled by LAI_VERBOSE=1)"
    )]
    verbose: bool,

    #[arg(
        long,
        global = true,
        help = "Debug output: command lines, captured stderr and diagnostics (also enabled by LAI_DEBUG=1)"
    )]
    debug: bool,
}

#[derive(clap::Subcommand, Debug)]
enum Commands {
    /// Chat with AI (with tool calling)
    Chat {
        #[arg(default_value = "", help = "Prompt")]
        prompt: Vec<String>,
    },
    /// Generate code with quality cycles
    Code {
        #[arg(help = "Description")]
        description: String,
        #[arg(help = "Output file")]
        filename: String,
        #[arg(long = "yolo", help = "Save without confirmation")]
        yolo: bool,
        #[arg(
            long,
            help = "Show profile, budget and tools, then exit without inference or writes"
        )]
        dry_run: bool,
        #[arg(
            long,
            help = "Hard limit of total tokens for the session (default: LAI_SESSION_MAX_TOKENS or 1_000_000)"
        )]
        max_tokens: Option<u64>,
        #[arg(
            long,
            help = "Hard limit of total wall-clock seconds for the session (default: LAI_SESSION_MAX_SECS or 1800)"
        )]
        max_seconds: Option<u64>,
    },
    /// Check service status
    Status,
    /// Show lai version (legacy parity: `lai <version>`)
    Version,
    /// Run autonomous task with full engineering pipeline
    Auto {
        #[arg(help = "Task description")]
        task: String,
        #[arg(long, default_value = "5", help = "Max iterations")]
        max_iterations: u32,
        #[arg(long, help = "Output directory")]
        output: Option<String>,
        #[arg(
            long,
            default_value = "auto",
            help = "Tool profile: auto (chosen from the context window, Regla 14), full, lazy, atomic (5 tools, no shell), bash (one shell tool), or minimal (read_file + grep only)"
        )]
        profile: String,
        #[arg(
            long,
            help = "After the run, verify syntax and unit tests and print a bounded verdict"
        )]
        verify: bool,
        #[arg(
            long,
            help = "Enable structured planning: generate SPEC.md + Plan DAG, execute steps sequentially"
        )]
        structured_planning: bool,
        #[arg(
            long,
            help = "Plan only: show profile, budget and tools, then exit without inference or writes"
        )]
        dry_run: bool,
        #[arg(
            long,
            help = "Hard limit of total tokens for the session (default: LAI_SESSION_MAX_TOKENS or 1_000_000)"
        )]
        max_tokens: Option<u64>,
        #[arg(
            long,
            help = "Hard limit of total wall-clock seconds for the session (default: LAI_SESSION_MAX_SECS or 1800)"
        )]
        max_seconds: Option<u64>,
        #[arg(
            long,
            default_value = "hybrid",
            help = "Planner mode: deterministic (no LLM decomposition), hybrid (default), or llm (full LLM planning)"
        )]
        planner: String,
        #[arg(
            long,
            help = "Draft model for speculative decoding (EAGLE-3/MTP). Requires llama.cpp with speculative decoding support."
        )]
        draft_model: Option<String>,
        #[arg(
            long,
            help = "KV cache quantization type for llama.cpp (fp16, fp8, q8_0, q4_0, etc.). Requires llama.cpp with KV cache quantization support."
        )]
        kv_cache_type: Option<String>,
        #[arg(
            long,
            help = "LoRA adapter path for hot-swap (llama.cpp --lora). Enables base model + LoRA architecture."
        )]
        lora_adapter: Option<String>,
        #[arg(
            long,
            help = "GBNF grammar for constrained decoding (llama.cpp). Forces valid JSON/structured output."
        )]
        grammar: Option<String>,
        #[arg(
            long,
            help = "JSON Schema for constrained decoding (llama.cpp/Ollama). Alternative to GBNF."
        )]
        json_schema: Option<String>,
        #[arg(
            long,
            default_value = "false",
            help = "Enable Tool RAG + Active Inference for intelligent tool selection (REQ-051, REQ-054, REQ-055)"
        )]
        tool_rag: bool,
        #[arg(
            long,
            help = "Use real SSE streaming for model responses (native tool calling) with LlmCall telemetry"
        )]
        streaming: bool,
    },
    /// Run RepoMap indexer
    RepoMap {
        #[arg(long, help = "Index directory")]
        path: Option<String>,
        #[arg(long, help = "Show symbols for file")]
        file: Option<String>,
    },
    /// Deterministic BM25 localization of likely files/lines for an issue or task
    Locate {
        #[arg(long, help = "Natural-language query (issue/task text)")]
        query: Option<String>,
        #[arg(long = "query-file", help = "Read the query text from a file")]
        query_file: Option<String>,
        #[arg(long, default_value = ".", help = "Repository root to index")]
        root: String,
        #[arg(long, default_value_t = 10, help = "Maximum candidate files")]
        limit: usize,
        #[arg(long, help = "Emit JSON")]
        json: bool,
    },
    /// Run baseline measurement
    Baseline {
        #[command(subcommand)]
        command: BaselineCommands,
    },
    /// Verify code with multi-level verification
    Verify {
        #[arg(help = "File or directory to verify")]
        path: String,
        #[arg(long, help = "Verification level (1-8)")]
        level: Option<u32>,
        #[arg(
            long,
            help = "Map an external verifier result (safe|unsafe|timeout|unknown) instead of running checks"
        )]
        external: Option<String>,
        #[arg(
            long,
            help = "Treat the external result as required (fail-closed on unsafe/timeout/unknown)"
        )]
        required: bool,
    },
    /// Audit token usage per tool profile and suggest the one that fits (Regla 14)
    Tokens {
        #[command(subcommand)]
        command: TokenCommands,
    },
    /// Inspect an executable contract and split it into verifiable sub-goals
    Contract {
        #[arg(help = "File with the spec text containing a CONTRACT: block")]
        spec: String,
        #[arg(long, help = "Print JSON instead of text")]
        json: bool,
    },
    /// Audit a trained adapter for catastrophic forgetting before deploying (REQ-048)
    ForgettingAudit {
        #[arg(help = "JSON array or JSONL of {id, base_correct, adapted_correct} per item")]
        outcomes: String,
        #[arg(
            long,
            default_value = "1.0",
            help = "Maximum acceptable accuracy loss in percentage points (REQ-048)"
        )]
        max_loss_pp: f64,
        #[arg(long, help = "Print JSON instead of text")]
        json: bool,
        #[arg(
            long,
            help = "Outcomes JSONL from running the same model twice (null control); raises the threshold by its noise"
        )]
        null_control: Option<String>,
    },
    /// Validate and freeze a forgetting control set, with its SHA-256 (REQ-048)
    ForgettingBaseline {
        #[arg(help = "Control set in JSONL (id, question, 4 choices, answer)")]
        control: String,
        #[arg(long, help = "Print JSON instead of text")]
        json: bool,
        #[arg(
            long,
            help = "Write a frozen manifest next to the control set (<control>.manifest.json)"
        )]
        write_manifest: bool,
    },
    /// Run a control set against two local models and write per-item outcomes (REQ-048)
    ForgettingRun {
        #[arg(help = "Control set in JSONL")]
        control: String,
        #[arg(long, help = "Model used as the base")]
        base: String,
        #[arg(long, help = "Model used as the adapted/after model")]
        adapted: String,
        #[arg(
            long,
            default_value = "http://localhost:11434/v1",
            help = "Local base URL"
        )]
        base_url: String,
        #[arg(
            long,
            help = "Base URL for the adapted model (default: same as --base-url). Needed when each model runs in its own llama-server"
        )]
        adapted_url: Option<String>,
        #[arg(long, help = "Evaluate only the first N items")]
        limit: Option<usize>,
        #[arg(long, help = "Write outcomes JSONL here (default: stdout)")]
        out: Option<String>,
        #[arg(long, help = "Print JSON summary instead of text")]
        json: bool,
    },
    /// Refine or compare a unified diff deterministically (REQ-049, no model)
    Patch {
        #[command(subcommand)]
        command: PatchCommands,
    },
    /// Verify a patch in a clean worktree (independent verifier, Fase 3)
    VerifyClean {
        #[arg(long, help = "Path to the repository")]
        repo: String,
        #[arg(long, help = "Base commit SHA the patch applies to")]
        base_commit: String,
        #[arg(long, help = "Patch file produced with `git diff --binary`")]
        patch: String,
        #[arg(
            long,
            help = "Expected SHA-256 of the patch (from `lai verify-clean --export`)"
        )]
        patch_sha256: Option<String>,
        #[arg(
            long,
            help = "Verification command (repeatable); defaults to `cargo test` in Rust repos"
        )]
        command: Vec<String>,
        #[arg(long, default_value = "600", help = "Timeout per command in seconds")]
        timeout: u64,
        #[arg(long, default_value = "default", help = "Verification profile name")]
        profile: String,
        #[arg(long, default_value = "1", help = "Verification policy version")]
        policy_version: String,
        #[arg(
            long,
            help = "Export the current diff to --patch and print its SHA-256"
        )]
        export: bool,
        #[arg(long, help = "Write the verification artifact as JSON to this path")]
        output: Option<String>,
    },
    /// Run external formal verifier (Dafny, TLA+/TLC, α,β-CROWN, Marabou, ERAN)
    VerifyExternal {
        #[arg(help = "Verifier to run: dafny, tlc, crown, marabou, eran")]
        verifier: String,
        #[arg(help = "File to verify (.dfy, .tla, .py config, .onnx, .eran)")]
        file: String,
        #[arg(long, default_value = "120", help = "Timeout in seconds")]
        timeout: u64,
        #[arg(
            long,
            help = "Treat as required (fail-closed on unsafe/timeout/unknown)"
        )]
        required: bool,
    },
    /// Diagnose errors
    Diagnose {
        #[arg(help = "Error message or file")]
        input: String,
        #[arg(long, help = "Project root")]
        root: Option<String>,
    },
    /// Repair code with multi-strategy repair
    Repair {
        #[arg(help = "File to repair")]
        file: String,
        #[arg(long, help = "Error context")]
        error: Option<String>,
        #[arg(long, default_value = "3", help = "Max repair attempts")]
        max_attempts: u32,
    },
    /// Propose a world model with a local LLM and refute it against observed evidence (REQ-056)
    #[cfg(feature = "active-inference")]
    Hypothesize {
        #[arg(help = "Task described in natural language")]
        tarea: String,
        #[arg(
            long,
            help = "Observed evidence index (0..num_obs-1) to refute/refine against"
        )]
        observe: Option<usize>,
        #[arg(long, default_value = "3", help = "Max proposal/refutation rounds")]
        max_rounds: u32,
    },
    /// Checkpoint management
    Checkpoint {
        #[command(subcommand)]
        command: CheckpointCommands,
    },
    /// Memory store operations
    Memory {
        #[command(subcommand)]
        command: MemoryCommands,
    },
    /// Planner operations
    Plan {
        #[command(subcommand)]
        command: PlanCommands,
    },
    /// Show telemetry/metrics
    Metrics,
    /// Run capability benchmarks
    Bench {
        #[command(subcommand)]
        command: BenchCommands,
    },
    /// Model recommendations and presets for low-end hardware
    Models {
        #[command(subcommand)]
        command: ModelCommands,
    },
    /// Interactive setup wizard (detect hardware, download model, configure)
    Init {
        #[arg(long, help = "Model to use (skip selection)")]
        model: Option<String>,
        #[arg(long, help = "Non-interactive, use recommended model")]
        auto: bool,
        #[arg(long, help = "Use llama.cpp directly (no ollama)")]
        no_ollama: bool,
        #[arg(long, help = "Reset configuration and start fresh")]
        reset: bool,
    },
    /// Diagnose installation issues
    Doctor {
        #[arg(long, help = "Emit stable JSON (hardware + admission) and exit")]
        json: bool,
        #[arg(
            long,
            help = "Fail if the configured model cannot use tool calling (chat/auto)"
        )]
        strict: bool,
        #[arg(
            long,
            help = "Memory the run needs in MB (weights + KV cache + runtime). \
                    Enables the admission decision against real free RAM."
        )]
        need_mb: Option<u64>,
    },
    /// Manage configuration (./.lai/config.json, ~/.lai/config.json with --global)
    Config {
        /// Action: get, set, list, edit
        action: String,
        /// Config key (required for get/set)
        key: Option<String>,
        /// Value to store (set); parsed as JSON when it starts with '{'
        value: Option<String>,
        #[arg(long, help = "Use the global config (~/.lai/config.json)")]
        global: bool,
    },
    /// Launch Terminal UI (diff viewer, file tree, chat, tool log)
    Tui,
    /// Start MCP server for tool exposure to Cursor/Cline/Claude Code
    Mcp {
        #[arg(long, help = "Port for TCP server (default: 8083)")]
        port: Option<u16>,
        #[arg(long, help = "Use stdio transport (for Claude Code)")]
        stdio: bool,
    },
    /// Specialist management (LoRA/QLoRA training, quantization, validation)
    Specialist {
        #[command(subcommand)]
        command: SpecialistCommands,
    },
    /// Measure model performance (time, tokens, energy) for a task class
    Measure {
        #[arg(help = "Model to measure")]
        model: String,
        #[arg(help = "Task class to measure (CodeEdit, Verification, etc.)")]
        class: String,
        #[arg(long, default_value = "30", help = "Number of measurement runs")]
        n_runs: u32,
        #[arg(long, help = "Output JSON file path")]
        output: Option<String>,
        #[arg(long, default_value = "30", help = "Number of measurement runs")]
        n_runs_config: u32,
        #[arg(long, default_value = "300", help = "Timeout per run (seconds)")]
        timeout_secs: u64,
        #[arg(long, default_value = "3", help = "Warmup runs")]
        warmup_runs: u32,
    },
    /// Calibrate model parameters (split_utilization, max_parameters_b)
    Calibrate {
        #[arg(help = "Model to calibrate")]
        model: String,
        #[arg(help = "Task class to calibrate for")]
        class: String,
        #[arg(long, default_value = "5", help = "Number of calibration runs")]
        n_runs: u32,
        #[arg(long, default_value = "0.5", help = "Target utilization fraction")]
        target_utilization: f32,
    },
    /// Start local API server (OpenAI-compatible)
    Serve {
        #[arg(
            long,
            default_value = "127.0.0.1",
            help = "Bind address (loopback only)"
        )]
        host: String,
        #[arg(long, default_value = "8082", help = "Port (default: 8082)")]
        port: u16,
    },
    /// Code review with local model
    Review {
        #[arg(help = "File or directory to review")]
        path: String,
        #[arg(
            long,
            default_value = "all",
            help = "Focus: security, performance, style, bugs, all"
        )]
        focus: String,
        #[arg(
            long,
            default_value = "text",
            help = "Output format: text, json, markdown, sarif"
        )]
        format: String,
    },
    /// Fix code issues (lint, format, types)
    Fix {
        #[arg(help = "File or directory to fix")]
        path: String,
        #[arg(long, help = "Auto-fix without confirmation")]
        auto: bool,
        #[arg(
            long,
            default_value = "all",
            help = "Type: lint, format, imports, types, all"
        )]
        fix_type: String,
    },
    /// Search code/files in project
    Search {
        #[arg(help = "Pattern to search")]
        pattern: String,
        #[arg(help = "Path to search", default_value = ".")]
        path: String,
        #[arg(long, help = "File type filter (e.g. rs, py, js)")]
        file_type: Option<String>,
        #[arg(short = 'i', long, help = "Case insensitive")]
        ignore_case: bool,
    },
    /// Generate complete project from description
    Project {
        #[arg(help = "Project description")]
        description: Vec<String>,
        #[arg(long, default_value = ".", help = "Target directory")]
        path: String,
        #[arg(long, help = "Initialize git repo")]
        git: bool,
        #[arg(long, help = "Install dependencies after generation")]
        install: bool,
        #[arg(long, short = 'y', help = "Skip confirmation prompt")]
        yes: bool,
    },
    /// Generate DOCS/MODELOS_LOCALES.md from registry (Regla 13)
    ModelosLocales,
    /// Estimate SWE-bench capability from an evaluated report.json (Regla 12)
    SweEstimate {
        #[arg(help = "Path to swebench/data/evaluation/<run>/report.json")]
        report: String,
        #[arg(long, help = "Print JSON instead of text")]
        json: bool,
        #[arg(
            long,
            help = "Also extrapolate to the 500 Verified instances (labelled as extrapolation)"
        )]
        extrapolate: bool,
    },
    /// Run SWE-bench style coding benchmark against local models
    BenchSwe {
        #[arg(long, help = "Model to benchmark")]
        model: String,
        #[arg(
            long,
            default_value = "http://localhost:8081/v1",
            help = "Base URL for the model"
        )]
        base_url: String,
        #[arg(long, help = "Run only easy tasks (quick mode: limit 10)")]
        quick: bool,
        #[arg(long, help = "Compare with previous benchmark result file")]
        compare: Option<String>,
        #[arg(long, help = "Generate predictions (swebench/run_eval.py)")]
        predict: bool,
        #[arg(long, help = "Evaluate predictions (swebench/evaluate.py)")]
        evaluate: bool,
        #[arg(
            long,
            help = "Register the latest report (swebench/registry.py --register)"
        )]
        register: bool,
        #[arg(long, help = "Show the historical registry table")]
        table: bool,
        #[arg(long, help = "Max instances (0 = all available)")]
        limit: Option<usize>,
        #[arg(long, help = "Restrict to a specific instance (repeatable)")]
        instance: Vec<String>,
        #[arg(
            long,
            default_value = "full",
            help = "Agent tool profile: full|lazy|atomic|bash"
        )]
        profile: String,
        #[arg(long, help = "Model context window in tokens (0 = binary default)")]
        context_window: Option<u32>,
        #[arg(long, default_value = "10", help = "Max agent iterations per instance")]
        max_iterations: u32,
        #[arg(long, help = "Evaluate without running Docker (dry run)")]
        dry_run: bool,
        #[arg(long, help = "Python interpreter (default: python3)")]
        python: Option<String>,
        #[arg(long, help = "Run id for evaluation/registration")]
        run_id: Option<String>,
        #[arg(
            long,
            help = "Predictions JSONL (auto-derived from --model if omitted)"
        )]
        predictions: Option<String>,
        #[arg(
            long,
            help = "Scaffolding version for the agent (e.g., 'lai-auto-v1.2')"
        )]
        scaffolding_version: Option<String>,
        /// Ejecutar piloto SWE con n≥30 (repitiendo el piloto varias veces)
        #[arg(long, help = "Run pilot multiple times to reach n>=30 for benchmark")]
        pilot_n30: bool,
        /// Número de repeticiones del piloto para alcanzar n≥30 (default: 6)
        #[arg(long, default_value = "6", help = "Pilot repetitions to reach n>=30")]
        pilot_reps: u32,
        /// Hardware tier para configuración automática (tier0, tier1, tier2)
        #[arg(
            long,
            help = "Hardware tier for auto-configuration: tier0, tier1, tier2"
        )]
        hardware_tier: Option<String>,
        /// Timeout por instancia en segundos
        #[arg(long, help = "Timeout per instance in seconds")]
        timeout_secs: Option<u64>,
    },
    /// Routing adaptativo (Fase 5)
    Routing {
        #[command(subcommand)]
        command: RoutingCommands,
    },
    /// ACP server for editor integration (Zed, VS Code, etc.)
    Acp,
    /// Git worktree management
    Git {
        #[command(subcommand)]
        command: GitCommands,
    },
}

/// Git worktree management commands
#[derive(clap::Subcommand, Debug)]
pub enum GitCommands {
    /// Create a new worktree
    WorktreeAdd {
        #[arg(help = "Name of the new worktree (branch name or path)")]
        name: String,
        #[arg(long, help = "Path to the repository (default: current directory)")]
        path: Option<String>,
    },
    /// List all worktrees
    WorktreeList {
        #[arg(long, help = "Path to the repository (default: current directory)")]
        path: Option<String>,
    },
    /// Remove a worktree
    WorktreeRemove {
        #[arg(help = "Worktree ID (path or branch name)")]
        worktree_id: String,
        #[arg(long, help = "Force removal even with uncommitted changes")]
        force: bool,
        #[arg(long, help = "Path to the repository (default: current directory)")]
        path: Option<String>,
    },
}

/// Subcomandos para routing adaptativo.
#[derive(clap::Subcommand, Debug)]
pub enum RoutingCommands {
    /// Ejecuta un ciclo de adaptación con evidencia real (REQ-014).
    Adapt {
        #[arg(long, help = "Ruta del historial de routing")]
        history: Option<String>,
        #[arg(long, help = "Directorio de mediciones a ingerir")]
        measurements_dir: Option<String>,
    },
    /// Muestra pesos actuales de routing para una clase de tarea.
    Weights {
        #[arg(help = "Clase de tarea (CodeEdit, Verification, etc.)")]
        class: String,
    },
    /// Guarda historial de routing adaptativo.
    SaveHistory {
        #[arg(long, help = "Ruta del archivo de historial")]
        path: Option<String>,
    },
    /// Carga historial de routing adaptativo.
    LoadHistory {
        #[arg(long, help = "Ruta del archivo de historial")]
        path: Option<String>,
    },
}

/// Parsea un string a TaskClass.
fn parse_task_class(s: &str) -> lai::routing::TaskClass {
    match s.to_lowercase().as_str() {
        "codeedit" | "code_edit" => lai::routing::TaskClass::CodeEdit,
        "verification" => lai::routing::TaskClass::Verification,
        "planning" => lai::routing::TaskClass::Planning,
        "decomposition" => lai::routing::TaskClass::Decomposition,
        "codereview" | "code_review" => lai::routing::TaskClass::CodeReview,
        "summarization" => lai::routing::TaskClass::Summarization,
        "extraction" => lai::routing::TaskClass::Extraction,
        "classification" => lai::routing::TaskClass::Classification,
        "toolcalling" | "tool_calling" => lai::routing::TaskClass::ToolCalling,
        "general" => lai::routing::TaskClass::General,
        _ => lai::routing::TaskClass::CodeEdit, // default
    }
}

/// Patch subcommands (REQ-049: deterministic refinement, no model).
#[derive(clap::Subcommand, Debug)]
pub enum PatchCommands {
    /// Refine a unified diff: drop out-of-scope, empty, duplicate or lying hunks
    Refine {
        #[arg(help = "Patch file, or - for stdin")]
        patch: String,
        #[arg(
            long,
            value_delimiter = ',',
            help = "Authorized path prefixes (default: everything). A hunk outside them is dropped"
        )]
        scope: Vec<String>,
        #[arg(long, help = "Print JSON instead of text")]
        json: bool,
        #[arg(long, help = "Write the refined patch to this file instead of stdout")]
        output: Option<String>,
    },
    /// Compare the size of two patches (before/after refinement)
    Compare {
        #[arg(help = "Original patch file, or - for stdin")]
        before: String,
        #[arg(help = "Refined patch file")]
        after: String,
        #[arg(long, help = "Print JSON instead of text")]
        json: bool,
    },
}

/// Token audit subcommands
#[derive(clap::Subcommand, Debug)]
pub enum TokenCommands {
    /// Audit token usage per tool profile and suggest the one that fits (Regla 14)
    Audit {
        #[arg(
            long,
            help = "Context window in tokens (default: LAI_CONTEXT_WINDOW or 32768)"
        )]
        window: Option<usize>,
        #[arg(long, help = "Response reserve in tokens (default: window/4)")]
        response: Option<usize>,
        #[arg(long, help = "Print JSON instead of text")]
        json: bool,
        #[arg(
            long,
            help = "Ask the local runtime for exact token counts (/tokenize)"
        )]
        exact: bool,
        #[arg(
            long,
            default_value = "http://localhost:11434/v1",
            help = "Local base URL used by --exact"
        )]
        base_url: String,
        #[arg(long, default_value = "qwen3:8b", help = "Model used by --exact")]
        model: String,
        #[arg(long, help = "Cached prompt tokens reported by the runtime (C2)")]
        cache_cached: Option<u64>,
        #[arg(long, help = "Total prompt tokens reported by the runtime (C2)")]
        cache_prompt: Option<u64>,
    },
    /// Show cache hit-rate statistics from telemetry (Regla 14, C2)
    CacheStats {
        #[arg(long, help = "Print JSON instead of text")]
        json: bool,
    },
}

/// Git worktree commands
async fn cmd_git_worktree_add(name: String, path: Option<String>) {
    let path = path.unwrap_or_else(|| ".".to_string());
    let output = std::process::Command::new("git")
        .args(["worktree", "add", &name])
        .current_dir(&path)
        .output()
        .expect("Failed to execute git worktree add");
    if output.status.success() {
        println!("Worktree created: {}", name);
    } else {
        eprintln!(
            "Failed to create worktree: {}",
            String::from_utf8_lossy(&output.stderr)
        );
        std::process::exit(1);
    }
}

async fn cmd_git_worktree_list(path: Option<String>) {
    let path = path.unwrap_or_else(|| ".".to_string());
    let output = std::process::Command::new("git")
        .args(["worktree", "list", "--porcelain"])
        .current_dir(&path)
        .output()
        .expect("Failed to execute git worktree list");
    if output.status.success() {
        println!("{}", String::from_utf8_lossy(&output.stdout));
    } else {
        eprintln!(
            "Failed to list worktrees: {}",
            String::from_utf8_lossy(&output.stderr)
        );
        std::process::exit(1);
    }
}

async fn cmd_git_worktree_remove(worktree_id: String, force: bool, path: Option<String>) {
    let path = path.unwrap_or_else(|| ".".to_string());
    let mut args = vec!["worktree", "remove"];
    if force {
        args.push("--force");
    }
    args.push(&worktree_id);
    let output = std::process::Command::new("git")
        .args(&args)
        .current_dir(&path)
        .output()
        .expect("Failed to execute git worktree remove");
    if output.status.success() {
        println!("Worktree removed: {}", worktree_id);
    } else {
        eprintln!(
            "Failed to remove worktree: {}",
            String::from_utf8_lossy(&output.stderr)
        );
        std::process::exit(1);
    }
}

/// Parsea un string a TaskClass.

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    // Restaura el comportamiento por defecto de SIGPIPE: `lai ... | head` debe
    // terminar en silencio, no con un panic de «Broken pipe».
    #[cfg(unix)]
    unsafe {
        libc::signal(libc::SIGPIPE, libc::SIG_DFL);
    }

    // Parseo manual para conocer si el usuario pasó `--model`/`--base-url` en la
    // línea de comandos: solo entonces se respeta el valor del CLI; si no, se
    // usa el `~/.config/lai/config.yaml` generado por `lai init`.
    let matches = Cli::command().get_matches();
    let mut cli = match Cli::from_arg_matches(&matches) {
        Ok(c) => c,
        Err(e) => e.exit(),
    };
    let config_defaults = lai::init_wizard::load_config_defaults();
    if matches.value_source("model") != Some(clap::parser::ValueSource::CommandLine) {
        if let Some(model) = config_defaults.model.clone() {
            cli.model = model;
        }
    }
    if matches.value_source("base_url") != Some(clap::parser::ValueSource::CommandLine) {
        if let Some(base_url) = config_defaults.base_url.clone() {
            cli.base_url = base_url;
        }
    }

    // `--sandbox` es un flag global: se propaga a cualquier ToolRegistry que se
    // cree después (auto, chat, tui, mcp) mediante la variable de entorno.
    if cli.sandbox {
        std::env::set_var("LAI_REQUIRE_SANDBOX", "1");
    }

    // Verbose/debug globales: se exponen como variables de entorno para que los
    // módulos (init, llm, tools) puedan emitir detalle sin cambiar sus firmas.
    if cli.verbose {
        std::env::set_var("LAI_VERBOSE", "1");
    }
    if cli.debug {
        std::env::set_var("LAI_DEBUG", "1");
        std::env::set_var("LAI_VERBOSE", "1");
        eprintln!("[debug] model={} base_url={}", cli.model, cli.base_url);
    }

    // Initialize local telemetry.
    let _ = telemetry::Telemetry::init(telemetry::TelemetryConfig::default());
    // OpenTelemetry is opt-in via env (feature "otel"): only initialize the
    // subscriber/provider when OTel or an OTLP endpoint is requested.
    #[cfg(feature = "otel")]
    let _otel_guard = {
        let enabled =
            std::env::var("LAI_OTEL_ENABLED").is_ok() || otel::otlp_traces_endpoint().is_some();
        if enabled {
            match otel::init_telemetry() {
                Ok(guard) => Some(guard),
                Err(e) => {
                    eprintln!("otel init: {e}");
                    None
                }
            }
        } else {
            None
        }
    };

    match cli.command {
        Some(Commands::Chat { prompt, .. }) => {
            if let Err(e) =
                commands::cmd_chat(&prompt, &cli.model, &cli.base_url, cli.allow_remote).await
            {
                eprintln!("chat error: {e}");
                std::process::exit(1);
            }
        }
        Some(Commands::Code {
            description,
            filename,
            yolo,
            dry_run,
            max_tokens,
            max_seconds,
        }) => {
            commands::cmd_code(
                &description,
                &filename,
                yolo,
                dry_run,
                max_tokens,
                max_seconds,
                &cli.model,
                &cli.base_url,
                cli.allow_remote,
            )
            .await;
        }
        Some(Commands::Status) => {
            commands::cmd_status().await;
        }
        Some(Commands::Version) => {
            // Paridad con `version_cmd` del CLI Python: imprime `lai <version>`.
            println!("lai {VERSION}");
        }
        Some(Commands::Auto {
            task,
            max_iterations,
            output,
            profile,
            verify,
            structured_planning,
            dry_run,
            max_tokens,
            max_seconds,
            planner,
            draft_model,
            kv_cache_type,
            lora_adapter,
            grammar,
            json_schema,
            tool_rag,
            streaming,
        }) => {
            // El perfil puede fijarse por entorno (necesario para ablaciones
            // reproducibles sin cambiar la línea de comandos). `--profile`
            // explícito gana si no es el valor por defecto.
            let profile = if profile == "auto" {
                std::env::var("LAI_TOOL_PROFILE").unwrap_or(profile)
            } else {
                profile
            };
            // Permite ablaciones reproducibles de la planificación jerárquica
            // (una variable por variante) sin cambiar la línea de comandos.
            let structured_planning = structured_planning
                || matches!(
                    std::env::var("LAI_STRUCTURED_PLANNING")
                        .unwrap_or_default()
                        .trim()
                        .to_ascii_lowercase()
                        .as_str(),
                    "1" | "true" | "yes" | "on"
                );
            commands::cmd_auto(commands::AutoOptions {
                task: &task,
                max_iterations,
                output: output.as_deref(),
                model: &cli.model,
                base_url: &cli.base_url,
                allow_remote: cli.allow_remote,
                profile: &profile,
                verify,
                streaming,
                session_id: None,
                event_tx: None,
                structured_planning,
                dry_run,
                max_tokens,
                max_seconds,
                planner,
                draft_model,
                kv_cache_type,
                lora_adapter,
                grammar,
                json_schema,
                no_native_tools: cli.no_native_tools,
                tool_rag,
            })
            .await;
        }
        Some(Commands::RepoMap { path, file }) => {
            commands::cmd_repomap(path.as_deref(), file.as_deref()).await;
        }
        Some(Commands::Locate {
            query,
            query_file,
            root,
            limit,
            json,
        }) => {
            commands::cmd_locate(query.as_deref(), query_file.as_deref(), &root, limit, json).await;
        }
        Some(Commands::Baseline { command }) => {
            commands::cmd_baseline(command).await;
        }
        Some(Commands::Verify {
            path,
            level,
            external,
            required,
        }) => {
            commands::cmd_verify(&path, level, external.as_deref(), required).await;
        }
        Some(Commands::Tokens { command }) => match command {
            TokenCommands::Audit {
                window,
                response,
                json,
                exact,
                base_url,
                model,
                cache_cached,
                cache_prompt,
            } => {
                commands::cmd_tokens(
                    window,
                    response,
                    json,
                    exact,
                    &base_url,
                    &model,
                    cache_cached,
                    cache_prompt,
                )
                .await;
            }
            TokenCommands::CacheStats { json } => {
                commands::cmd_tokens_cache_stats(json).await;
            }
        },
        Some(Commands::Contract { spec, json }) => {
            commands::cmd_contract(&spec, json).await;
        }
        Some(Commands::ForgettingAudit {
            outcomes,
            max_loss_pp,
            json,
            null_control,
        }) => {
            commands::cmd_forgetting_audit(&outcomes, max_loss_pp, json, null_control.as_deref());
        }
        Some(Commands::ForgettingBaseline {
            control,
            json,
            write_manifest,
        }) => {
            commands::cmd_forgetting_baseline(&control, json, write_manifest);
        }
        Some(Commands::ForgettingRun {
            control,
            base,
            adapted,
            base_url,
            adapted_url,
            limit,
            out,
            json,
        }) => {
            commands::cmd_forgetting_run(
                &control,
                &base,
                &adapted,
                &base_url,
                adapted_url.as_deref(),
                limit,
                out.as_deref(),
                json,
            )
            .await;
        }
        Some(Commands::Patch { command }) => match command {
            PatchCommands::Refine {
                patch,
                scope,
                json,
                output,
            } => {
                commands::cmd_patch_refine(&patch, &scope, json, output.as_deref());
            }
            PatchCommands::Compare {
                before,
                after,
                json,
            } => {
                commands::cmd_patch_compare(&before, &after, json);
            }
        },
        Some(Commands::VerifyClean {
            repo,
            base_commit,
            patch,
            patch_sha256,
            command,
            timeout,
            profile,
            policy_version,
            export,
            output,
        }) => {
            commands::cmd_verify_clean(
                &repo,
                &base_commit,
                &patch,
                patch_sha256.as_deref(),
                &command,
                timeout,
                &profile,
                &policy_version,
                export,
                output.as_deref(),
            )
            .await;
        }
        Some(Commands::VerifyExternal {
            verifier,
            file,
            timeout,
            required,
        }) => {
            commands::cmd_verify_external(&verifier, &file, timeout, required).await;
        }
        Some(Commands::Diagnose { input, root }) => {
            commands::cmd_diagnose(&input, root.as_deref()).await;
        }
        Some(Commands::Repair {
            file,
            error,
            max_attempts,
        }) => {
            commands::cmd_repair(
                &file,
                error.as_deref(),
                max_attempts,
                &cli.model,
                &cli.base_url,
                cli.allow_remote,
            )
            .await;
        }
        #[cfg(feature = "active-inference")]
        Some(Commands::Hypothesize {
            tarea,
            observe,
            max_rounds,
        }) => {
            commands::cmd_hypothesize(
                &tarea,
                observe,
                max_rounds,
                &cli.model,
                &cli.base_url,
                cli.allow_remote,
            )
            .await;
        }
        Some(Commands::Checkpoint { command }) => {
            commands::cmd_checkpoint(command).await;
        }
        Some(Commands::Memory { command }) => {
            commands::cmd_memory(command).await;
        }
        Some(Commands::Plan { command }) => {
            commands::cmd_plan(command, &cli.model, &cli.base_url, cli.allow_remote).await;
        }
        Some(Commands::Metrics) => {
            commands::cmd_metrics().await;
        }
        Some(Commands::Bench { command }) => {
            commands::cmd_bench(command).await;
        }
        Some(Commands::Models { command }) => {
            cmd_model_recommend(command).await?;
        }
        // REQ-045: Asistente de configuración y diagnóstico de instalación
        Some(Commands::Init {
            model,
            auto,
            no_ollama,
            reset,
        }) => {
            cmd_init(model, auto, no_ollama, reset).await?;
        }
        Some(Commands::Doctor {
            json,
            strict,
            need_mb,
        }) => {
            cmd_doctor(json, need_mb, strict, &cli.model, &cli.base_url).await?;
        }
        // Paridad CLI con el legado Python (Tema 1 del roadmap)
        Some(Commands::Config {
            action,
            key,
            value,
            global,
        }) => {
            commands::cmd_config(&action, key.as_deref(), value.as_deref(), global)?;
        }
        // REQ-046: Interfaz de usuario terminal (TUI)
        Some(Commands::Tui) => {
            let project_root = std::env::current_dir()?;
            let mut app = TuiApp::new(project_root);
            app.run().await?;
        }
        // REQ-047: Servidor MCP para exposición de herramientas
        Some(Commands::Mcp { port, stdio }) => {
            cmd_mcp(port, stdio).await?;
        }
        Some(Commands::SweEstimate {
            report,
            json,
            extrapolate,
        }) => {
            commands::cmd_swe_estimate(&report, json, extrapolate);
        }
        // REQ-044: Benchmark SWE-bench Verified local
        Some(Commands::BenchSwe {
            model,
            base_url,
            quick,
            compare,
            predict,
            evaluate,
            register,
            table,
            limit,
            instance,
            profile,
            context_window,
            max_iterations,
            dry_run,
            python,
            run_id,
            predictions,
            scaffolding_version,
            pilot_n30,
            pilot_reps,
            hardware_tier,
            timeout_secs,
        }) => {
            let opts = lai::swebench_cli::SweBenchOptions {
                model,
                base_url,
                quick,
                compare,
                predict,
                evaluate,
                register,
                table,
                limit,
                instance,
                profile,
                context_window,
                max_iterations,
                dry_run,
                python,
                run_id,
                predictions,
                scaffolding_version,
                pilot_n30,
                pilot_reps,
                hardware_tier,
                timeout_secs,
            };
            if let Err(e) = lai::swebench_cli::run(opts) {
                eprintln!("bench-swe: {e}");
                std::process::exit(1);
            }
        }
        Some(Commands::Specialist { command }) => {
            cmd_specialist(command).await;
        }
        Some(Commands::Measure {
            model,
            class,
            n_runs,
            output,
            n_runs_config,
            timeout_secs,
            warmup_runs,
        }) => {
            let task_class = parse_task_class(&class);
            let config = lai::measurement::MeasurementConfig {
                model_id: model.clone(),
                task_class,
                n_runs: n_runs_config,
                prompt_template: None,
                timeout_secs,
                output_dir: PathBuf::from("measurements"),
                warmup_runs,
            };
            commands::cmd_measure(model, task_class, n_runs, output, Some(config)).await;
        }
        Some(Commands::Calibrate {
            model,
            class,
            n_runs,
            target_utilization,
        }) => {
            let task_class = parse_task_class(&class);
            let config = lai::measurement::CalibrationConfig {
                n_runs,
                target_utilization: target_utilization as f64,
            };
            commands::cmd_calibrate(model, task_class, n_runs, Some(config)).await;
        }
        Some(Commands::ModelosLocales) => {
            commands::cmd_modelos_locales().await;
        }
        Some(Commands::Serve { host, port }) => {
            commands::cmd_serve(&host, port, &cli.model, &cli.base_url, cli.allow_remote).await;
        }
        Some(Commands::Review {
            path,
            focus,
            format,
        }) => {
            commands::cmd_review(
                &path,
                &focus,
                &format,
                &cli.model,
                &cli.base_url,
                cli.allow_remote,
            )
            .await;
        }
        Some(Commands::Fix {
            path,
            auto,
            fix_type,
        }) => {
            commands::cmd_fix(
                &path,
                auto,
                &fix_type,
                &cli.model,
                &cli.base_url,
                cli.allow_remote,
            )
            .await;
        }
        Some(Commands::Search {
            pattern,
            path,
            file_type,
            ignore_case,
        }) => {
            commands::cmd_search(&pattern, &path, file_type.as_deref(), ignore_case).await;
        }
        Some(Commands::Project {
            description,
            path,
            git,
            install,
            yes,
        }) => {
            commands::cmd_project(
                &description,
                &path,
                git,
                install,
                yes,
                &cli.model,
                &cli.base_url,
                cli.allow_remote,
            )
            .await;
        }
        Some(Commands::Routing { command }) => match command {
            RoutingCommands::Adapt {
                history,
                measurements_dir,
            } => {
                commands::cmd_routing_adapt(history, measurements_dir).await;
            }
            RoutingCommands::Weights { class } => {
                let task_class = parse_task_class(&class);
                commands::cmd_routing_weights(task_class).await;
            }
            RoutingCommands::SaveHistory { path } => {
                commands::cmd_routing_save_history(path).await;
            }
            RoutingCommands::LoadHistory { path } => {
                commands::cmd_routing_load_history(path).await;
            }
        },
        Some(Commands::Git { command }) => match command {
            GitCommands::WorktreeAdd { name, path } => {
                cmd_git_worktree_add(name, path).await;
            }
            GitCommands::WorktreeList { path } => {
                cmd_git_worktree_list(path).await;
            }
            GitCommands::WorktreeRemove {
                worktree_id,
                force,
                path,
            } => {
                cmd_git_worktree_remove(worktree_id, force, path).await;
            }
        },
        Some(Commands::Acp) => {
            let project_root = std::env::current_dir()?;
            let server = lai::acp_server::AcpServer::new(project_root);
            server.run().await?;
        }
        None => {
            println!("lai - Local AI Code Assistant v{}", VERSION);
            println!("Use `lai --help` for usage.");
        }
    }
    Ok(())
}

#[cfg(test)]
mod docs_consistency {
    use super::*;
    use clap::CommandFactory;

    fn generated_stat(text: &str, label: &str) -> Option<usize> {
        let start = text.find("<!-- GENERATED:STATS:START -->")?;
        let rest = &text[start..];
        let end = rest.find("<!-- GENERATED:STATS:END -->")?;
        let block = &rest[..end];
        block.lines().find_map(|line| {
            if line.contains(label) {
                line.split('|')
                    .filter_map(|cell| cell.trim().parse::<usize>().ok())
                    .next()
            } else {
                None
            }
        })
    }

    #[test]
    fn documented_counts_match_the_real_binary() {
        let subcommands = Cli::command().get_subcommands().count();
        let tools = lai::tools::ToolRegistry::new().get_tools_schema().len();
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .parent()
            .expect("crate is inside the repository");
        for name in ["README.md", "AGENTS.md"] {
            let path = root.join(name);
            let text = std::fs::read_to_string(&path)
                .unwrap_or_else(|e| panic!("no se pudo leer {}: {e}", path.display()));
            assert_eq!(
                generated_stat(&text, "Subcomandos Rust"),
                Some(subcommands),
                "{name}: bloque GENERATED:STATS desactualizado (binario: {subcommands})"
            );
            assert_eq!(
                generated_stat(&text, "Herramientas del agente"),
                Some(tools),
                "{name}: bloque GENERATED:STATS desactualizado (registro: {tools})"
            );
        }
    }
}

#[cfg(test)]
mod version_subcommand {
    use super::*;
    use clap::Parser;

    /// Paridad con `version_cmd` de `lai.py`: el subcomando `lai version`
    /// debe existir y despachar a `Commands::Version`.
    #[test]
    fn parses_version_subcommand_like_the_legacy_cli() {
        let cli = Cli::try_parse_from(["lai", "version"])
            .expect("el subcomando `version` debe parsear (paridad con lai.py)");
        assert!(
            matches!(cli.command, Some(Commands::Version)),
            "la variante Commands::Version debe existir para el dispatch de `lai version`"
        );
    }
}
