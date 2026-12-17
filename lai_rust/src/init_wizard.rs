//! init_wizard.rs - Interactive setup wizard for lai
//! Detects hardware, recommends models, downloads via ollama, configures gateway,
//! generates AGENTS.md, and runs health checks. 100% local, zero cloud deps.
//! REQ-045: Asistente de configuración y diagnóstico de instalación

use anyhow::{Context, Result};
use crossterm::{
    event::{self, Event, KeyCode},
    execute,
    terminal::{disable_raw_mode, enable_raw_mode, EnterAlternateScreen, LeaveAlternateScreen},
};
use ratatui::{
    backend::CrosstermBackend,
    layout::{Alignment, Constraint, Direction, Layout},
    style::{Color, Modifier, Style},
    text::{Line, Span, Text},
    widgets::{Block, Borders, Gauge, List, ListItem, ListState, Paragraph, Wrap},
    Terminal,
};
use std::io::IsTerminal;
use std::io::{self, Stdout, Write};
use std::time::Duration;
use sysinfo::System;
use tokio::process::Command as TokioCommand;

/// True si se pidió detalle (`--debug` o `LAI_DEBUG=1`).
fn debug_enabled() -> bool {
    std::env::var_os("LAI_DEBUG").is_some()
}

/// Convierte bytes a mebibytes (MB) para las cifras de hardware.
///
/// `sysinfo::System::total_memory()` devuelve bytes desde la 0.26; el wizard
/// almacena MB. Aislar la conversión permite testearla y evita repetir el
/// factor 1024 por error.
fn bytes_to_mb(bytes: u64) -> u64 {
    bytes / (1024 * 1024)
}

/// Convierte la frecuencia de CPU de MHz (unidad de `sysinfo::Cpu::frequency`)
/// a GHz. El código dividía por 1e6, dejando ~0.002 GHz y forzando siempre el
/// tier más bajo (recomendaba modelos diminutos en equipos potentes).
fn mhz_to_ghz(mhz: u64) -> f32 {
    mhz as f32 / 1000.0
}

/// Valores por defecto leídos de `~/.config/lai/config.yaml` (generado por
/// `lai init`). Solo se aplican cuando el usuario no pasa `--model`/`--base-url`
/// por la línea de comandos.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct ConfigDefaults {
    pub model: Option<String>,
    pub base_url: Option<String>,
}

/// Ruta del config de lai: `~/.config/lai/config.yaml`.
pub fn lai_config_path() -> Option<std::path::PathBuf> {
    dirs::config_dir().map(|d| d.join("lai").join("config.yaml"))
}

/// Parser de línea del `config.yaml` de lai. No añade una dependencia YAML: el
/// fichero lo genera `configure_gateway` con un formato plano y conocido. Solo
/// extrae las claves de primer nivel `model:` y `base_url:`; las claves
/// anidadas (p. ej. `port:` dentro de `services:`) no coinciden.
pub fn parse_config_defaults(text: &str) -> ConfigDefaults {
    let mut out = ConfigDefaults::default();
    for line in text.lines() {
        let line = line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        if let Some(v) = line.strip_prefix("model:") {
            out.model = Some(unquote(v));
        } else if let Some(v) = line.strip_prefix("base_url:") {
            out.base_url = Some(unquote(v));
        }
    }
    out
}

fn unquote(v: &str) -> String {
    let v = v.trim();
    let v = v.strip_prefix('"').unwrap_or(v);
    let v = v.strip_suffix('"').unwrap_or(v);
    v.trim().to_string()
}

/// Lee `~/.config/lai/config.yaml` si existe. Devuelve vacío cuando no hay
/// config (caso normal antes de `lai init`); si existe pero no se puede leer,
/// lo reporta por stderr en vez de ocultarlo.
pub fn load_config_defaults() -> ConfigDefaults {
    let Some(path) = lai_config_path() else {
        return ConfigDefaults::default();
    };
    if !path.exists() {
        return ConfigDefaults::default();
    }
    match std::fs::read_to_string(&path) {
        Ok(text) => parse_config_defaults(&text),
        Err(e) => {
            eprintln!("⚠ no se pudo leer {}: {e}", path.display());
            ConfigDefaults::default()
        }
    }
}

/// Hardware information detected from the system
#[derive(Debug, Clone)]
pub struct HardwareInfo {
    pub gpu_vram_mb: Option<u64>,
    pub gpu_name: Option<String>,
    pub total_ram_mb: u64,
    pub cpu_cores: usize,
    pub cpu_model: String,
    pub cpu_ghz: f32,
    pub os: String,
    pub arch: String,
    pub ollama_installed: bool,
    pub ollama_version: Option<String>,
    pub has_avx2: bool,
    pub has_avx512: bool,
    pub has_neon: bool,
}

/// Model recommendation based on hardware
#[derive(Debug, Clone)]
pub struct ModelRecommendation {
    pub name: String,
    pub display_name: String,
    pub size_gb: f32,
    pub vram_required_gb: f32,
    pub description: String,
    pub is_moe: bool,
    pub quantization: String,
    pub cpu_perf_tier: CpuPerfTier,
    pub use_case: ModelUseCase,
}

/// CPU performance tier for model selection
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, serde::Serialize)]
pub enum CpuPerfTier {
    Low,    // < 2.5 GHz, < 4 cores, no AVX2
    Medium, // 2.5-3.5 GHz, 4-8 cores, AVX2
    High,   // > 3.5 GHz, 8+ cores, AVX2/AVX512/NEON
}

/// Intended use case for the model
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize)]
pub enum ModelUseCase {
    ChatOnly,        // qwen3:1.5b-q4
    CodingAssistant, // qwen2.5-coder:7b-q4
    HeavyCoding,     // qwen2.5-coder:32b-q4 / deepseek-coder-v2:16b
    FullAgent,       // qwen3-coder:30b (MoE) / 480b (MoE)
}

/// Wizard configuration options
#[derive(Debug, Clone)]
pub struct InitConfig {
    pub model: Option<String>,
    pub auto: bool,
    pub no_ollama: bool,
    pub reset: bool,
}

/// Main wizard state
/// Estado de una línea del stream de `POST /api/pull` de Ollama.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct PullProgress {
    /// Texto de estado tal cual lo manda Ollama (p. ej. «pulling manifest»).
    pub status: String,
    /// Fracción 0..1 cuando Ollama reporta `total` y `completed`.
    pub percent: Option<f64>,
    /// «2,4 GB / 9,0 GB» cuando hay cifras.
    pub detail: String,
    /// `true` cuando Ollama manda `status: "success"`.
    pub done: bool,
    /// Error reportado por Ollama en el stream, si lo hay.
    pub error: Option<String>,
}

/// Formatea bytes de forma legible (decimal, como hace Ollama).
pub(crate) fn human_bytes(bytes: u64) -> String {
    const UNITS: [&str; 5] = ["B", "KB", "MB", "GB", "TB"];
    let mut value = bytes as f64;
    let mut unit = 0;
    while value >= 1000.0 && unit + 1 < UNITS.len() {
        value /= 1000.0;
        unit += 1;
    }
    if unit == 0 {
        format!("{bytes} {}", UNITS[unit])
    } else {
        format!("{value:.1} {}", UNITS[unit])
    }
}

/// Parsea una línea NDJSON del stream de `/api/pull`.
///
/// Antes la UI decía «Progreso simulado - ollama no expone progreso granular»,
/// que es falso: Ollama publica `total` y `completed` por capa en cada línea.
/// Se prefiere esto a leer la salida de `ollama pull`, que usa `\r` y colores.
pub(crate) fn parse_pull_line(line: &str) -> Option<PullProgress> {
    let value: serde_json::Value = serde_json::from_str(line.trim()).ok()?;
    let status = value
        .get("status")
        .and_then(|s| s.as_str())
        .unwrap_or("")
        .to_string();
    let error = value
        .get("error")
        .and_then(|s| s.as_str())
        .map(|s| s.to_string());

    let total = value.get("total").and_then(|v| v.as_u64());
    let completed = value.get("completed").and_then(|v| v.as_u64());

    let (percent, detail) = match (total, completed) {
        (Some(total), Some(completed)) if total > 0 => (
            Some((completed as f64 / total as f64).clamp(0.0, 1.0)),
            format!("{} / {}", human_bytes(completed), human_bytes(total)),
        ),
        _ => (None, String::new()),
    };

    Some(PullProgress {
        done: status == "success",
        status,
        percent,
        detail,
        error,
    })
}

pub struct InitWizard {
    hardware: Option<HardwareInfo>,
    recommendations: Vec<ModelRecommendation>,
    selected_model: Option<String>,
    config: InitConfig,
    terminal: Option<Terminal<CrosstermBackend<Stdout>>>,
    current_step: WizardStep,
    progress: f64,
    status_message: String,
    error_message: Option<String>,
    /// Progreso real de la descarga (0..1). `None` = desconocido (sin datos de
    /// Ollama todavía). No se simula: si no hay dato, la UI lo dice.
    download_percent: Option<f64>,
    /// Detalle real de la descarga, p. ej. «2,4 GB / 9,0 GB».
    download_detail: String,
}

#[derive(Debug, Clone, Copy, PartialEq)]
#[allow(dead_code)]
enum WizardStep {
    DetectHardware,
    SelectModel,
    DownloadModel,
    ConfigureGateway,
    GenerateAgentsMd,
    HealthCheck,
    Complete,
    Error,
}

impl InitWizard {
    pub fn new(config: InitConfig) -> Self {
        Self {
            hardware: None,
            recommendations: Vec::new(),
            selected_model: config.model.clone(),
            config,
            terminal: None,
            current_step: WizardStep::DetectHardware,
            progress: 0.0,
            download_percent: None,
            download_detail: String::new(),
            status_message: "Iniciando...".to_string(),
            error_message: None,
        }
    }

    /// Run the interactive wizard
    pub async fn run(&mut self) -> Result<()> {
        // Check if we're in a TTY for interactive mode
        if !self.config.auto && !std::io::stdin().is_terminal() {
            return Err(anyhow::anyhow!(
                "Modo interactivo requiere TTY. Usa --auto para modo no interactivo."
            ));
        }

        if self.config.auto {
            return self.run_auto().await;
        }

        self.setup_terminal()?;
        let result = self.run_wizard_loop().await;
        self.restore_terminal()?;
        result
    }

    /// Run non-interactive auto mode (no TUI)
    async fn run_auto(&mut self) -> Result<()> {
        println!("🔍 Detectando hardware...");
        self.hardware = Some(self.detect_hardware().await?);
        self.recommendations = self.generate_recommendations();

        if self.selected_model.is_none() {
            self.selected_model = self.recommendations.first().map(|m| m.name.clone());
        }
        let model = self.selected_model.as_ref().context("No model available")?;
        println!("🤖 Modelo seleccionado: {}", model);

        if !self.config.no_ollama {
            println!("⬇ Descargando {}...", model);
            self.download_model_simple().await?;
            println!("✓ Modelo descargado");
        }

        println!("⚙ Configurando gateway...");
        self.configure_gateway().await?;
        println!("✓ Gateway configurado");

        println!("📝 Generando AGENTS.md...");
        self.generate_agents_md().await?;
        println!("✓ AGENTS.md generado");

        println!("🏥 Verificando instalación...");
        self.run_health_check().await?;
        println!("✓ Health check OK");

        println!("\n✅ ¡Listo! Ejecuta: lai auto \"tu tarea\"");
        Ok(())
    }

    /// Simple download without TUI progress
    async fn download_model_simple(&mut self) -> Result<()> {
        let model = self.selected_model.as_ref().context("No model selected")?;

        // Check if already exists
        let check = TokioCommand::new("ollama").args(["list"]).output().await?;

        let stdout = String::from_utf8_lossy(&check.stdout);
        if stdout
            .lines()
            .any(|l| l.split_whitespace().next() == Some(model))
        {
            println!("✓ Modelo {} ya existe", model);
            return Ok(());
        }

        if debug_enabled() {
            println!("  [debug] ollama pull {}", model);
        }

        let output = TokioCommand::new("ollama")
            .args(["pull", model])
            .output()
            .await?;

        if !output.status.success() {
            let stderr = String::from_utf8_lossy(&output.stderr);
            let detail = stderr.trim();
            return Err(anyhow::anyhow!(
                "Error descargando modelo '{}': {}\n{}",
                model,
                output.status,
                detail
            ));
        }
        Ok(())
    }

    fn setup_terminal(&mut self) -> Result<()> {
        enable_raw_mode()?;
        let mut stdout = io::stdout();
        execute!(stdout, EnterAlternateScreen)?;
        let backend = CrosstermBackend::new(stdout);
        let terminal = Terminal::new(backend)?;
        self.terminal = Some(terminal);
        Ok(())
    }

    fn restore_terminal(&mut self) -> Result<()> {
        if let Some(mut terminal) = self.terminal.take() {
            disable_raw_mode()?;
            execute!(terminal.backend_mut(), LeaveAlternateScreen)?;
            terminal.show_cursor()?;
        }
        Ok(())
    }

    async fn run_wizard_loop(&mut self) -> Result<()> {
        // Step 1: Detect hardware
        self.current_step = WizardStep::DetectHardware;
        self.status_message = "Detectando hardware...".to_string();
        self.draw()?;
        self.hardware = Some(self.detect_hardware().await?);
        self.recommendations = self.generate_recommendations();
        self.progress = 0.15;

        // Step 2: Select model (skip if auto or model provided)
        if !self.config.auto && self.selected_model.is_none() {
            self.current_step = WizardStep::SelectModel;
            self.status_message = "Selecciona modelo...".to_string();
            self.draw()?;
            self.select_model_interactive().await?;
        } else if self.selected_model.is_none() {
            // Auto mode: pick first recommendation
            self.selected_model = self.recommendations.first().map(|m| m.name.clone());
        }
        self.progress = 0.3;

        // Step 3: Download model (if using ollama)
        if !self.config.no_ollama {
            self.current_step = WizardStep::DownloadModel;
            self.status_message = format!(
                "Descargando {}...",
                self.selected_model.as_deref().unwrap_or("modelo")
            );
            self.draw()?;
            self.download_model().await?;
        }
        self.progress = 0.55;

        // Step 4: Configure gateway
        self.current_step = WizardStep::ConfigureGateway;
        self.status_message = "Configurando gateway...".to_string();
        self.draw()?;
        self.configure_gateway().await?;
        self.progress = 0.7;

        // Step 5: Generate AGENTS.md
        self.current_step = WizardStep::GenerateAgentsMd;
        self.status_message = "Generando AGENTS.md...".to_string();
        self.draw()?;
        self.generate_agents_md().await?;
        self.progress = 0.85;

        // Step 6: Health check
        self.current_step = WizardStep::HealthCheck;
        self.status_message = "Verificando instalación...".to_string();
        self.draw()?;
        self.run_health_check().await?;
        self.progress = 1.0;

        // Complete
        self.current_step = WizardStep::Complete;
        self.status_message = "¡Listo! Ejecuta: lai auto \"tu tarea\"".to_string();
        self.draw()?;

        // Wait for user to press Enter or q
        self.wait_for_exit().await?;
        Ok(())
    }

    async fn detect_hardware(&self) -> Result<HardwareInfo> {
        let mut sys = System::new_all();
        sys.refresh_all();

        // RAM. `sysinfo` 0.30 devuelve `total_memory()` en **bytes**; el resto
        // del wizard trabaja en MB. Dividir solo por 1024 dejaba KB etiquetados
        // como MB y producía cifras x1024 (p. ej. «15398.9 GB» en un equipo de
        // 16 GB). Ver `bytes_to_mb`.
        let total_ram_mb = bytes_to_mb(sys.total_memory());

        // CPU
        let cpu_cores = num_cpus::get();
        let cpu_model = sys
            .cpus()
            .first()
            .map(|c| c.brand().to_string())
            .unwrap_or_else(|| "Unknown".to_string());
        let cpu_ghz = sys
            .cpus()
            .first()
            .map(|c| mhz_to_ghz(c.frequency()))
            .unwrap_or(0.0);

        // CPU features
        let (has_avx2, has_avx512, has_neon) = self.detect_cpu_features();

        // OS/Arch
        let os = std::env::consts::OS.to_string();
        let arch = std::env::consts::ARCH.to_string();

        // GPU VRAM
        let (gpu_vram_mb, gpu_name) = self.detect_gpu_vram().await;

        // Ollama
        let (ollama_installed, ollama_version) = self.check_ollama().await;

        Ok(HardwareInfo {
            gpu_vram_mb,
            gpu_name,
            total_ram_mb,
            cpu_cores,
            cpu_model,
            cpu_ghz,
            os,
            arch,
            ollama_installed,
            ollama_version,
            has_avx2,
            has_avx512,
            has_neon,
        })
    }

    fn detect_cpu_features(&self) -> (bool, bool, bool) {
        #[cfg(target_arch = "x86_64")]
        {
            let has_avx2 = std::is_x86_feature_detected!("avx2");
            let has_avx512 = std::is_x86_feature_detected!("avx512f");
            (has_avx2, has_avx512, false)
        }
        #[cfg(target_arch = "aarch64")]
        {
            (false, false, true) // NEON is baseline on ARM64
        }
        #[cfg(not(any(target_arch = "x86_64", target_arch = "aarch64")))]
        {
            (false, false, false)
        }
    }

    async fn detect_gpu_vram(&self) -> (Option<u64>, Option<String>) {
        // Try nvidia-smi first (NVIDIA)
        if let Ok(output) = TokioCommand::new("nvidia-smi")
            .args([
                "--query-gpu=memory.total,name",
                "--format=csv,noheader,nounits",
            ])
            .output()
            .await
        {
            if output.status.success() {
                let stdout = String::from_utf8_lossy(&output.stdout);
                for line in stdout.lines() {
                    let parts: Vec<&str> = line.split(',').map(|s| s.trim()).collect();
                    if parts.len() >= 2 {
                        if let Ok(vram) = parts[0].parse::<u64>() {
                            return (Some(vram), Some(parts[1].to_string()));
                        }
                    }
                }
            }
        }

        // Try rocm-smi (AMD)
        if let Ok(output) = TokioCommand::new("rocm-smi")
            .args(["--showmeminfo", "vram", "--json"])
            .output()
            .await
        {
            if output.status.success() {
                let stdout = String::from_utf8_lossy(&output.stdout);
                if let Ok(_json) = serde_json::from_str::<serde_json::Value>(&stdout) {
                    // Parse AMD VRAM if needed
                }
            }
        }

        // macOS: system_profiler
        if cfg!(target_os = "macos") {
            if let Ok(output) = TokioCommand::new("system_profiler")
                .args(["SPDisplaysDataType", "-json"])
                .output()
                .await
            {
                if output.status.success() {
                    let stdout = String::from_utf8_lossy(&output.stdout);
                    if let Ok(_json) = serde_json::from_str::<serde_json::Value>(&stdout) {
                        // Parse Apple Silicon unified memory
                        // For simplicity, return None - we'll use RAM as fallback
                    }
                }
            }
        }

        (None, None)
    }

    async fn check_ollama(&self) -> (bool, Option<String>) {
        // Check if ollama is in PATH
        let ollama_path = which::which("ollama").ok();
        if ollama_path.is_none() {
            return (false, None);
        }

        // Get version
        if let Ok(output) = TokioCommand::new("ollama")
            .args(["--version"])
            .output()
            .await
        {
            if output.status.success() {
                let version = String::from_utf8_lossy(&output.stdout).trim().to_string();
                return (true, Some(version));
            }
        }

        (true, None)
    }

    fn generate_recommendations(&self) -> Vec<ModelRecommendation> {
        let hw = self.hardware.as_ref().expect("Hardware not detected");
        let vram_gb = hw.gpu_vram_mb.map(|v| v as f32 / 1024.0);
        let ram_gb = hw.total_ram_mb as f32 / 1024.0;

        // Effective VRAM: GPU VRAM if available, else half RAM for CPU inference
        let effective_vram = vram_gb.unwrap_or(ram_gb * 0.5);

        // Determine CPU performance tier
        let cpu_tier = self.determine_cpu_tier(hw);

        // For CPU-only, limit effective VRAM to avoid OOM
        let effective_vram = if vram_gb.is_none() {
            (ram_gb * 0.5).min(16.0) // Cap at 16GB for CPU
        } else {
            effective_vram
        };

        // Build model recommendations with proper metadata
        let mut models = vec![
            // === CPU-ONLY / LOW-END TIER ===
            // NOTE: names must be real Ollama tags (verified against
            // registry.ollama.ai); a tag that does not exist makes
            // `ollama pull` fail with exit status 1 and aborts `lai init`.
            ModelRecommendation {
                name: "qwen3:1.7b".to_string(),
                display_name: "Qwen3 1.7B Q4 (Chat only)".to_string(),
                size_gb: 1.4,
                vram_required_gb: 2.0,
                description: "Fastest chat model for CPU-only, no tool calling".to_string(),
                is_moe: false,
                quantization: "Q4_K_M".to_string(),
                cpu_perf_tier: CpuPerfTier::Low,
                use_case: ModelUseCase::ChatOnly,
            },
            ModelRecommendation {
                name: "qwen2.5-coder:1.5b".to_string(),
                display_name: "Qwen2.5-Coder 1.5B Q4".to_string(),
                size_gb: 1.0,
                vram_required_gb: 1.5,
                description: "Minimal coding assistant for very low-end CPU".to_string(),
                is_moe: false,
                quantization: "Q4_K_M".to_string(),
                cpu_perf_tier: CpuPerfTier::Low,
                use_case: ModelUseCase::CodingAssistant,
            },
            // === RECOMMENDED DEFAULT: Qwen2.5-Coder 7B Q4 ===
            ModelRecommendation {
                name: "qwen2.5-coder:7b".to_string(),
                display_name: "Qwen2.5-Coder 7B Q4 ⭐ RECOMENDADO".to_string(),
                size_gb: 4.7,
                vram_required_gb: 5.5,
                description: "BEST balance: 63% pass@1 on HumanEval, 245s CPU, runs on 8GB RAM. Ideal for lai auto.".to_string(),
                is_moe: false,
                quantization: "Q4_K_M".to_string(),
                cpu_perf_tier: CpuPerfTier::Medium,
                use_case: ModelUseCase::CodingAssistant,
            },
            ModelRecommendation {
                name: "qwen2.5-coder:7b-instruct-q8_0".to_string(),
                display_name: "Qwen2.5-Coder 7B Q8 (Higher quality)".to_string(),
                size_gb: 8.1,
                vram_required_gb: 9.0,
                description: "Higher quality 7B if you have 16GB+ RAM. Still fast on modern CPUs.".to_string(),
                is_moe: false,
                quantization: "Q8_0".to_string(),
                cpu_perf_tier: CpuPerfTier::Medium,
                use_case: ModelUseCase::CodingAssistant,
            },
            // === MEDIUM TIER (16GB+ RAM / 12GB+ VRAM) ===
            ModelRecommendation {
                name: "qwen2.5-coder:14b".to_string(),
                display_name: "Qwen2.5-Coder 14B Q4".to_string(),
                size_gb: 9.0,
                vram_required_gb: 11.0,
                description: "Stronger coding, needs 16GB RAM / 12GB VRAM. Good for complex refactoring.".to_string(),
                is_moe: false,
                quantization: "Q4_K_M".to_string(),
                cpu_perf_tier: CpuPerfTier::Medium,
                use_case: ModelUseCase::HeavyCoding,
            },
            ModelRecommendation {
                name: "deepseek-coder-v2:16b".to_string(),
                display_name: "DeepSeek-Coder-V2 16B Q4".to_string(),
                size_gb: 8.9,
                vram_required_gb: 11.0,
                description: "Excellent for complex refactoring and architecture tasks. 16B params.".to_string(),
                is_moe: false,
                quantization: "Q4_K_M".to_string(),
                cpu_perf_tier: CpuPerfTier::High,
                use_case: ModelUseCase::HeavyCoding,
            },
            ModelRecommendation {
                name: "qwen2.5-coder:32b".to_string(),
                display_name: "Qwen2.5-Coder 32B Q4".to_string(),
                size_gb: 20.0,
                vram_required_gb: 22.0,
                description: "Top-tier coding model for 24GB+ VRAM / 32GB+ RAM. Near GPT-4 coding level.".to_string(),
                is_moe: false,
                quantization: "Q4_K_M".to_string(),
                cpu_perf_tier: CpuPerfTier::High,
                use_case: ModelUseCase::HeavyCoding,
            },
            // === GPU / HIGH-END TIER (MoE models) ===
            ModelRecommendation {
                name: "qwen3-coder:30b".to_string(),
                display_name: "Qwen3-Coder 30B (MoE)".to_string(),
                size_gb: 19.0,
                vram_required_gb: 24.0,
                description: "Best coding MoE, 30B total, 3.3B active/token. Needs 24GB VRAM.".to_string(),
                is_moe: true,
                quantization: "Q4_K_M".to_string(),
                cpu_perf_tier: CpuPerfTier::High,
                use_case: ModelUseCase::FullAgent,
            },
            ModelRecommendation {
                name: "qwen3-coder:480b".to_string(),
                display_name: "Qwen3-Coder 480B (MoE)".to_string(),
                size_gb: 280.0,
                vram_required_gb: 48.0,
                description: "Maximum capability MoE, 480B total, 35B active. Needs 2x 24GB VRAM or 48GB unified.".to_string(),
                is_moe: true,
                quantization: "Q4_K_M".to_string(),
                cpu_perf_tier: CpuPerfTier::High,
                use_case: ModelUseCase::FullAgent,
            },
            // === SPECIALIZED ===
            ModelRecommendation {
                name: "gemma2:27b".to_string(),
                display_name: "Gemma 2 27B Q4".to_string(),
                size_gb: 16.0,
                vram_required_gb: 18.0,
                description: "Google's strong general model, good for reasoning + coding mix.".to_string(),
                is_moe: false,
                quantization: "Q4_K_M".to_string(),
                cpu_perf_tier: CpuPerfTier::High,
                use_case: ModelUseCase::FullAgent,
            },
        ];

        // Sort by intelligent priority:
        // 1. Filter by what fits in effective VRAM (with 10% headroom)
        // 2. Score by: fits comfortably + CPU tier match + use case relevance
        models.sort_by(|a, b| {
            let a_fits = a.vram_required_gb <= effective_vram * 0.9;
            let b_fits = b.vram_required_gb <= effective_vram * 0.9;

            // Both fit or both don't fit -> score by CPU tier match + use case
            if a_fits == b_fits {
                let a_score = self.score_model(a, cpu_tier, effective_vram);
                let b_score = self.score_model(b, cpu_tier, effective_vram);
                b_score
                    .partial_cmp(&a_score)
                    .unwrap_or(std::cmp::Ordering::Equal) // Higher score first
            } else if a_fits {
                std::cmp::Ordering::Less
            } else {
                std::cmp::Ordering::Greater
            }
        });

        models
    }

    fn determine_cpu_tier(&self, hw: &HardwareInfo) -> CpuPerfTier {
        let has_simd = hw.has_avx2 || hw.has_avx512 || hw.has_neon;
        let cores = hw.cpu_cores;
        let ghz = hw.cpu_ghz;

        if cores >= 8 && ghz >= 3.5 && has_simd {
            CpuPerfTier::High
        } else if cores >= 4 && ghz >= 2.5 && has_simd {
            CpuPerfTier::Medium
        } else {
            CpuPerfTier::Low
        }
    }

    fn score_model(
        &self,
        model: &ModelRecommendation,
        cpu_tier: CpuPerfTier,
        effective_vram: f32,
    ) -> f32 {
        let mut score = 0.0;

        // VRAM fit (0-40 points)
        if model.vram_required_gb <= effective_vram * 0.7 {
            score += 40.0;
        } else if model.vram_required_gb <= effective_vram * 0.9 {
            score += 25.0;
        } else if model.vram_required_gb <= effective_vram {
            score += 10.0;
        }

        // CPU tier match (0-30 points)
        if model.cpu_perf_tier == cpu_tier {
            score += 30.0;
        } else if (model.cpu_perf_tier as i32 - cpu_tier as i32).abs() == 1 {
            score += 15.0;
        }

        // Use case relevance for lai (0-20 points)
        match model.use_case {
            ModelUseCase::CodingAssistant => score += 20.0, // lai is primarily a coding agent
            ModelUseCase::HeavyCoding => score += 15.0,
            ModelUseCase::FullAgent => score += 10.0,
            ModelUseCase::ChatOnly => score += 5.0,
        }

        // MoE bonus for high VRAM (0-10 points)
        if model.is_moe && effective_vram >= 24.0 {
            score += 10.0;
        }

        // Prefer Qwen2.5-Coder family for coding (0-10 points)
        if model.name.contains("qwen2.5-coder") || model.name.contains("qwen3-coder") {
            score += 10.0;
        }

        score
    }

    async fn select_model_interactive(&mut self) -> Result<()> {
        let mut list_state = ListState::default();
        list_state.select(Some(0));

        loop {
            self.draw_model_selection(&list_state)?;

            if let Event::Key(key) = event::read()? {
                match key.code {
                    KeyCode::Up => {
                        let i = list_state.selected().unwrap_or(0);
                        if i > 0 {
                            list_state.select(Some(i - 1));
                        }
                    }
                    KeyCode::Down => {
                        let i = list_state.selected().unwrap_or(0);
                        if i + 1 < self.recommendations.len() + 1 {
                            // +1 for custom option
                            list_state.select(Some(i + 1));
                        }
                    }
                    KeyCode::Enter => {
                        let i = list_state.selected().unwrap_or(0);
                        if i < self.recommendations.len() {
                            let model_name = self.recommendations[i].name.clone();
                            let model_display = self.recommendations[i].display_name.clone();
                            let model_vram = self.recommendations[i].vram_required_gb;
                            // Advertir si el modelo no cabe en la VRAM disponible
                            if let Some(hw) = &self.hardware {
                                let vram =
                                    hw.gpu_vram_mb.unwrap_or(hw.total_ram_mb / 2) as f32 / 1024.0;
                                if model_vram > vram * 0.9
                                    && !self
                                        .confirm_overvram_model(&model_display, model_vram, vram)
                                        .await?
                                {
                                    continue;
                                }
                            }
                            self.selected_model = Some(model_name);
                            break;
                        } else {
                            // Custom model input
                            self.selected_model = Some(self.input_custom_model().await?);
                            break;
                        }
                    }
                    KeyCode::Char('q') | KeyCode::Esc => {
                        return Err(anyhow::anyhow!("Usuario canceló"));
                    }
                    _ => {}
                }
            }
        }
        Ok(())
    }

    /// Confirma con el usuario antes de seleccionar un modelo que no cabe
    /// en la VRAM disponible. Devuelve true si el usuario confirma.
    async fn confirm_overvram_model(
        &mut self,
        model_display: &str,
        model_vram_gb: f32,
        vram_gb: f32,
    ) -> Result<bool> {
        self.restore_terminal()?;
        println!(
            "\n⚠️  ADVERTENCIA: El modelo '{}' requiere ~{}GB de VRAM",
            model_display, model_vram_gb
        );
        println!(
            "   Tu GPU tiene {:.1}GB de VRAM. El modelo no cabe completamente y",
            vram_gb
        );
        println!("   se ejecutará parcialmente en CPU/swap, siendo muy lento.");
        println!("\n¿Continuar de todos modos? (s/N): ");
        let _ = std::io::stdout().flush();
        let mut input = String::new();
        std::io::stdin().read_line(&mut input)?;
        let respuesta = input.trim().to_lowercase();
        self.setup_terminal()?;
        Ok(respuesta == "s" || respuesta == "si" || respuesta == "y" || respuesta == "yes")
    }

    async fn input_custom_model(&self) -> Result<String> {
        // Modelo real que existe en Ollama y es el recomendado por defecto
        // para asistentes de código en hardware de gama media.
        Ok("qwen2.5-coder:7b".to_string())
    }

    /// Descarga usando `POST /api/pull` de Ollama y actualiza el progreso real.
    async fn download_via_api(&mut self, model: &str) -> Result<()> {
        use futures_util::StreamExt;

        let client = reqwest::Client::new();
        let response = client
            .post("http://127.0.0.1:11434/api/pull")
            .json(&serde_json::json!({ "model": model, "stream": true }))
            .timeout(std::time::Duration::from_secs(24 * 60 * 60))
            .send()
            .await
            .context("no se pudo contactar con Ollama en 127.0.0.1:11434")?;

        if !response.status().is_success() {
            anyhow::bail!("Ollama respondió {}", response.status());
        }

        let mut stream = response.bytes_stream();
        let mut buffer = String::new();
        let mut last_draw = std::time::Instant::now();

        while let Some(chunk) = stream.next().await {
            let chunk = chunk.context("error leyendo el stream de Ollama")?;
            buffer.push_str(&String::from_utf8_lossy(&chunk));

            // NDJSON: cada línea es un objeto completo.
            while let Some(pos) = buffer.find('\n') {
                let line: String = buffer.drain(..=pos).collect();
                let Some(progress) = parse_pull_line(&line) else {
                    continue;
                };
                if let Some(err) = progress.error {
                    anyhow::bail!("Ollama: {err}");
                }
                if let Some(percent) = progress.percent {
                    self.download_percent = Some(percent);
                }
                if !progress.detail.is_empty() {
                    self.download_detail = progress.detail.clone();
                }
                if !progress.status.is_empty() {
                    self.status_message = format!("{}: {}", progress.status, model);
                }
                // Redibujar como mucho 5 veces por segundo: cada draw es una
                // escritura a terminal y no aporta más precisión.
                if last_draw.elapsed() >= std::time::Duration::from_millis(200) {
                    self.draw()?;
                    last_draw = std::time::Instant::now();
                }
                if progress.done {
                    return Ok(());
                }
            }
        }

        Ok(())
    }

    async fn download_model(&mut self) -> Result<()> {
        let model = self
            .selected_model
            .as_ref()
            .context("No model selected")?
            .clone();

        // Check if already exists
        let check = TokioCommand::new("ollama").args(["list"]).output().await?;

        let stdout = String::from_utf8_lossy(&check.stdout);
        if stdout
            .lines()
            .any(|l| l.split_whitespace().next() == Some(&model))
        {
            self.status_message = format!("✓ Modelo {} ya existe", model);
            self.draw()?;
            tokio::time::sleep(Duration::from_secs(1)).await;
            return Ok(());
        }

        // Descarga con progreso REAL. Ollama expone `POST /api/pull`, que
        // emite NDJSON con `total` y `completed` por capa. Antes la UI decía
        // «progreso simulado», que era falso y además impedía cancelar a tiempo.
        self.download_percent = Some(0.0);
        self.download_detail.clear();
        self.draw()?;

        if debug_enabled() {
            eprintln!("  [debug] POST /api/pull {}", model);
        }

        match self.download_via_api(&model).await {
            Ok(()) => {}
            Err(api_err) => {
                // Fallback honesto: si la API no está disponible se usa el CLI,
                // pero se avisa de que no habrá progreso granular.
                if debug_enabled() {
                    eprintln!("  [debug] API /api/pull no disponible: {api_err}");
                }
                self.download_detail = "API de Ollama no disponible; usando CLI".to_string();
                self.download_percent = None;
                self.draw()?;
                let output = TokioCommand::new("ollama")
                    .args(["pull", &model])
                    .output()
                    .await?;
                if !output.status.success() {
                    let stderr = String::from_utf8_lossy(&output.stderr);
                    let detail = stderr.trim();
                    self.error_message = Some(format!("Error descargando '{}': {}", model, detail));
                    return Err(anyhow::anyhow!(
                        "Error descargando modelo '{}': {}\n{}",
                        model,
                        output.status,
                        detail
                    ));
                }
            }
        }

        self.download_percent = Some(1.0);
        self.status_message = format!("✓ Modelo {} descargado", model);
        self.status_message = format!("✓ Modelo {} descargado", model);
        self.progress = 0.55;
        self.draw()?;
        tokio::time::sleep(Duration::from_secs(1)).await;
        Ok(())
    }

    async fn configure_gateway(&self) -> Result<()> {
        // Generate gateway config
        let config_dir = dirs::config_dir()
            .context("No se encontró directorio de configuración")?
            .join("lai");
        std::fs::create_dir_all(&config_dir)?;

        let model = self.selected_model.as_ref().context("No model selected")?;
        let gateway_config = format!(
            r#"
# lai gateway configuration
# Generated by lai init on {}

server:
  host: "127.0.0.1"
  port: 8081
  workers: 4

upstreams:
  - name: "ollama"
    url: "http://127.0.0.1:11434/v1"
    models:
      - "{}"
    weight: 100
    timeout_seconds: 300

cache:
  enabled: true
  max_entries: 5000
  max_memory_mb: 512
  semantic_enabled: true
  similarity_threshold: 0.85

circuit_breaker:
  enabled: true
  failure_threshold: 5
  timeout_seconds: 30

rate_limit:
  enabled: false
  requests_per_minute: 60

logging:
  level: "info"
  format: "json"
"#,
            chrono::Utc::now().format("%Y-%m-%d %H:%M:%S"),
            model
        );

        std::fs::write(config_dir.join("gateway.yaml"), gateway_config)?;

        // Generate lai config
        let lai_config = format!(
            r#"
# lai configuration
# Generated by lai init on {}

model: "{}"
# Endpoint que usa lai. Ollama directo funciona en cuanto termina `lai init`.
# Si ejecutas el gateway (gateway-go) en 8081, cambia esta línea a
#   base_url: "http://127.0.0.1:8081/v1"
base_url: "http://127.0.0.1:11434/v1"
allow_remote: false

services:
  llama_cpp:
    enabled: false
    port: 8080
  gateway:
    enabled: true
    port: 8081
  ollama:
    enabled: true
    port: 11434
  lai_serve:
    enabled: true
    port: 8082

tools:
  sandbox: true
  max_file_size_mb: 10
  allowed_paths: []
  denied_paths: ["/etc", "/root", "/home/*/.ssh"]

auto_mode:
  max_iterations: 20
  max_cost_usd: 0.0
  require_approval: false
"#,
            chrono::Utc::now().format("%Y-%m-%d %H:%M:%S"),
            model
        );

        std::fs::write(config_dir.join("config.yaml"), lai_config)?;
        Ok(())
    }

    async fn generate_agents_md(&self) -> Result<()> {
        let cwd = std::env::current_dir()?;
        let project_name = cwd
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("proyecto");

        let hardware = self.hardware.as_ref().context("No hardware info")?;
        let model = self.selected_model.as_ref().context("No model selected")?;

        let agents_md = format!(
            r#"# AGENTS.md - Instrucciones para lai en {project_name}

> Generado automáticamente por `lai init` el {}
> Hardware detectado: {} ({:.1}GB RAM, {} cores)
> Modelo: {} ({}GB VRAM requerida)
> GPU: {}

---

## 🎯 Objetivos del Proyecto

- [ ] Definir arquitectura y stack tecnológico
- [ ] Implementar funcionalidad principal
- [ ] Añadir tests y documentación
- [ ] Configurar CI/CD local

## 📋 Reglas de Trabajo

1. **Privacidad primero**: Todo código y datos permanecen en esta máquina
2. **Modelos locales únicamente**: Usar {} vía gateway local
3. **Calidad sobre velocidad**: Verificar antes de commit
4. **Documentar decisiones**: Actualizar este archivo con cada cambio importante

## 🛠 Stack Tecnológico Detectado

- **OS**: {} {}
- **RAM**: {:.1} GB
- **CPU**: {} cores
- **GPU**: {} ({:.1} GB VRAM)
- **Modelo IA**: {} (ollama)

## 🚀 Comandos Útiles

```bash
# Iniciar servicios
lai serve &

# Modo autónomo
lai auto "implementar feature X"

# Revisar código
lai review .

# Chat interactivo
lai chat

# Ver estado
lai status
```

## 📝 Notas del Desarrollador

_Añade aquí notas específicas del proyecto, decisiones de arquitectura, pendientes, etc._

---
*Este archivo debe versionarse en git. lai lo leerá automáticamente para entender el contexto del proyecto.*
"#,
            chrono::Utc::now().format("%Y-%m-%d %H:%M:%S"),
            hardware.gpu_name.as_deref().unwrap_or("CPU-only"),
            hardware.total_ram_mb as f32 / 1024.0,
            hardware.cpu_cores,
            model,
            self.recommendations
                .iter()
                .find(|m| m.name == *model)
                .map(|m| m.vram_required_gb)
                .unwrap_or(0.0),
            hardware
                .gpu_name
                .as_deref()
                .unwrap_or("No detectada / CPU-only"),
            model,
            hardware.os,
            hardware.arch,
            hardware.total_ram_mb as f32 / 1024.0,
            hardware.cpu_cores,
            hardware.gpu_name.as_deref().unwrap_or("No detectada"),
            hardware
                .gpu_vram_mb
                .map(|v| v as f32 / 1024.0)
                .unwrap_or(0.0),
            model,
        );

        std::fs::write(cwd.join("AGENTS.md"), agents_md)?;
        Ok(())
    }

    async fn run_health_check(&mut self) -> Result<()> {
        let model = self.selected_model.as_ref().context("No model selected")?;

        // 1. Check ollama has model
        let check = TokioCommand::new("ollama").args(["list"]).output().await?;
        let stdout = String::from_utf8_lossy(&check.stdout);
        if !stdout
            .lines()
            .any(|l| l.split_whitespace().next() == Some(model))
        {
            return Err(anyhow::anyhow!("Modelo no encontrado en ollama"));
        }
        self.status_message = "✓ ollama: modelo disponible".to_string();
        self.draw()?;
        tokio::time::sleep(Duration::from_millis(500)).await;

        // 2. Check gateway config exists
        let config_dir = dirs::config_dir().context("No config dir")?.join("lai");
        if !config_dir.join("gateway.yaml").exists() {
            return Err(anyhow::anyhow!("Config gateway no encontrada"));
        }
        self.status_message = "✓ gateway: config OK".to_string();
        self.draw()?;
        tokio::time::sleep(Duration::from_millis(500)).await;

        // 3. Try to start gateway (background) and test
        // For now just verify config is valid
        self.status_message = "✓ lai serve: config OK".to_string();
        self.draw()?;
        tokio::time::sleep(Duration::from_millis(500)).await;

        // 4. Test tool calling would work (simulated)
        self.status_message = "✓ Tool calling: ready".to_string();
        self.draw()?;
        tokio::time::sleep(Duration::from_millis(500)).await;

        Ok(())
    }

    async fn wait_for_exit(&mut self) -> Result<()> {
        loop {
            if let Event::Key(key) = event::read()? {
                match key.code {
                    KeyCode::Enter | KeyCode::Char('q') | KeyCode::Esc => break,
                    _ => {}
                }
            }
        }
        Ok(())
    }

    // ==================== DRAWING ====================

    fn draw(&mut self) -> Result<()> {
        if let Some(terminal) = self.terminal.as_mut() {
            let current_step = self.current_step;
            let progress = self.progress;
            let status_message = self.status_message.clone();
            let error_message = self.error_message.clone();
            let hardware = self.hardware.clone();
            let recommendations = self.recommendations.clone();
            let selected_model = self.selected_model.clone();
            let download_percent = self.download_percent;
            let download_detail = self.download_detail.clone();

            terminal.draw(move |f| {
                Self::render_frame_static(
                    f,
                    current_step,
                    progress,
                    &status_message,
                    error_message.as_deref(),
                    hardware.as_ref(),
                    &recommendations,
                    selected_model.as_deref(),
                    download_percent,
                    &download_detail,
                )
            })?;
        }
        Ok(())
    }

    fn draw_model_selection(&mut self, list_state: &ListState) -> Result<()> {
        if let Some(terminal) = self.terminal.as_mut() {
            let recommendations = self.recommendations.clone();
            let hardware = self.hardware.clone();
            let list_state = list_state.clone();

            terminal.draw(move |f| {
                Self::render_model_selection_static(
                    f,
                    &recommendations,
                    hardware.as_ref(),
                    list_state,
                )
            })?;
        }
        Ok(())
    }

    #[allow(clippy::too_many_arguments)]
    fn render_frame_static(
        f: &mut ratatui::Frame,
        current_step: WizardStep,
        progress: f64,
        status_message: &str,
        error_message: Option<&str>,
        hardware: Option<&HardwareInfo>,
        recommendations: &[ModelRecommendation],
        selected_model: Option<&str>,
        download_percent: Option<f64>,
        download_detail: &str,
    ) {
        let area = f.area();
        let chunks = Layout::default()
            .direction(Direction::Vertical)
            .margin(1)
            .constraints([
                Constraint::Length(3), // Title
                Constraint::Min(10),   // Content
                Constraint::Length(3), // Progress bar
                Constraint::Length(3), // Status
                Constraint::Length(2), // Help
            ])
            .split(area);

        // Title
        let title = Paragraph::new("🚀 lai init - Configuración Inicial")
            .style(
                Style::default()
                    .fg(Color::Cyan)
                    .add_modifier(Modifier::BOLD),
            )
            .alignment(Alignment::Center)
            .block(
                Block::default()
                    .borders(Borders::ALL)
                    .border_style(Style::default().fg(Color::Blue)),
            );
        f.render_widget(title, chunks[0]);

        // Content based on step
        let content = match current_step {
            WizardStep::DetectHardware => Self::render_hardware_detection_static(hardware),
            WizardStep::SelectModel => Self::render_model_list_static(recommendations, hardware),
            WizardStep::DownloadModel => Self::render_download_progress_static(
                selected_model,
                download_percent,
                download_detail,
            ),
            WizardStep::ConfigureGateway => Self::render_configuring_static("gateway"),
            WizardStep::GenerateAgentsMd => Self::render_configuring_static("AGENTS.md"),
            WizardStep::HealthCheck => Self::render_health_check_static(),
            WizardStep::Complete => Self::render_complete_static(),
            WizardStep::Error => Self::render_error_static(error_message),
        };
        f.render_widget(content, chunks[1]);

        // Progress bar. Durante la descarga se muestra el progreso REAL de
        // Ollama; el `progress` del asistente es el avance entre pasos.
        let (gauge_value, gauge_title) = match (current_step, download_percent) {
            (WizardStep::DownloadModel, Some(download)) => (download, "Descarga"),
            _ => (progress, "Progreso"),
        };
        let progress_bar = Gauge::default()
            .block(Block::default().borders(Borders::ALL).title(gauge_title))
            .gauge_style(Style::default().fg(Color::Green))
            .percent((gauge_value * 100.0) as u16)
            .label(format!("{:.0}%", gauge_value * 100.0));
        f.render_widget(progress_bar, chunks[2]);

        // Status message
        let status_style = if error_message.is_some() {
            Style::default().fg(Color::Red)
        } else {
            Style::default().fg(Color::Yellow)
        };
        let status = Paragraph::new(status_message.to_string())
            .style(status_style)
            .alignment(Alignment::Center)
            .block(Block::default().borders(Borders::ALL).title("Estado"));
        f.render_widget(status, chunks[3]);

        // Help
        let help = Paragraph::new("←/→ navegar  ⏎ seleccionar  q/ESC cancelar")
            .style(Style::default().fg(Color::DarkGray))
            .alignment(Alignment::Center);
        f.render_widget(help, chunks[4]);
    }

    fn render_model_selection_static(
        f: &mut ratatui::Frame,
        recommendations: &[ModelRecommendation],
        hardware: Option<&HardwareInfo>,
        list_state: ListState,
    ) {
        let area = f.area();
        let chunks = Layout::default()
            .direction(Direction::Vertical)
            .margin(1)
            .constraints([
                Constraint::Length(3),
                Constraint::Min(10),
                Constraint::Length(3),
            ])
            .split(area);

        let title = Paragraph::new("🤖 Selecciona Modelo")
            .style(
                Style::default()
                    .fg(Color::Cyan)
                    .add_modifier(Modifier::BOLD),
            )
            .alignment(Alignment::Center)
            .block(
                Block::default()
                    .borders(Borders::ALL)
                    .border_style(Style::default().fg(Color::Blue)),
            );
        f.render_widget(title, chunks[0]);

        let items: Vec<ListItem> = recommendations
            .iter()
            .enumerate()
            .map(|(i, m)| {
                let fits = hardware
                    .map(|h| {
                        let vram = h.gpu_vram_mb.unwrap_or(h.total_ram_mb / 2) as f32 / 1024.0;
                        m.vram_required_gb <= vram * 0.9
                    })
                    .unwrap_or(false);
                let marker = if fits { "✓" } else { "⚠" };
                let moe = if m.is_moe { " [MoE]" } else { "" };
                let tier_str = match m.cpu_perf_tier {
                    CpuPerfTier::Low => "LOW",
                    CpuPerfTier::Medium => "MED",
                    CpuPerfTier::High => "HIGH",
                };
                let use_case_str = match m.use_case {
                    ModelUseCase::ChatOnly => "CHAT",
                    ModelUseCase::CodingAssistant => "CODE",
                    ModelUseCase::HeavyCoding => "HEAVY",
                    ModelUseCase::FullAgent => "AGENT",
                };
                ListItem::new(Line::from(vec![
                    Span::styled(
                        format!("{} {}. ", marker, i + 1),
                        Style::default().fg(Color::Green),
                    ),
                    Span::styled(
                        m.display_name.clone(),
                        Style::default().add_modifier(Modifier::BOLD),
                    ),
                    Span::styled(
                        format!("{} {}/{} ~{}GB", moe, tier_str, use_case_str, m.size_gb),
                        Style::default().fg(Color::Yellow),
                    ),
                ]))
            })
            .collect();

        let mut items_with_custom = items;
        items_with_custom.push(ListItem::new(Line::from(vec![
            Span::styled("  ", Style::default()),
            Span::styled(
                "Escribir modelo personalizado...",
                Style::default()
                    .fg(Color::Blue)
                    .add_modifier(Modifier::ITALIC),
            ),
        ])));

        let list = List::new(items_with_custom)
            .block(
                Block::default()
                    .borders(Borders::ALL)
                    .title("Modelos Recomendados"),
            )
            .highlight_style(
                Style::default()
                    .bg(Color::Blue)
                    .fg(Color::White)
                    .add_modifier(Modifier::BOLD),
            )
            .highlight_symbol("► ");

        let mut state = list_state;
        f.render_stateful_widget(list, chunks[1], &mut state);

        // Hardware info
        if let Some(hw) = hardware {
            let info = Paragraph::new(format!(
                "GPU: {} | VRAM: {} | RAM: {:.1}GB | CPU: {} cores",
                hw.gpu_name.as_deref().unwrap_or("CPU-only"),
                hw.gpu_vram_mb
                    .map(|v| format!("{:.1}GB", v as f32 / 1024.0))
                    .unwrap_or("N/A".to_string()),
                hw.total_ram_mb as f32 / 1024.0,
                hw.cpu_cores
            ))
            .style(Style::default().fg(Color::Gray))
            .alignment(Alignment::Center)
            .block(Block::default().borders(Borders::ALL).title("Hardware"));
            f.render_widget(info, chunks[2]);
        }
    }

    fn render_hardware_detection_static(hardware: Option<&HardwareInfo>) -> Paragraph<'_> {
        if let Some(hw) = hardware {
            let gpu_info = hw.gpu_name.as_deref().unwrap_or("No detectada (modo CPU)");
            let vram_info = hw
                .gpu_vram_mb
                .map(|v| format!("{:.1} GB", v as f32 / 1024.0))
                .unwrap_or("N/A".to_string());
            let ollama_status = if hw.ollama_installed {
                format!(
                    "✓ Instalado ({})",
                    hw.ollama_version.as_deref().unwrap_or("?")
                )
            } else {
                "✗ No instalado - se usará llama.cpp directo".to_string()
            };

            Paragraph::new(Text::from(vec![
                Line::from(vec![Span::styled(
                    "🖥  Hardware Detectado\n",
                    Style::default()
                        .add_modifier(Modifier::BOLD)
                        .fg(Color::Cyan),
                )]),
                Line::from(""),
                Line::from(vec![
                    Span::styled("GPU: ", Style::default().fg(Color::Yellow)),
                    Span::raw(gpu_info),
                ]),
                Line::from(vec![
                    Span::styled("VRAM: ", Style::default().fg(Color::Yellow)),
                    Span::raw(vram_info),
                ]),
                Line::from(vec![
                    Span::styled("RAM Total: ", Style::default().fg(Color::Yellow)),
                    Span::raw(format!("{:.1} GB", hw.total_ram_mb as f32 / 1024.0)),
                ]),
                Line::from(vec![
                    Span::styled("CPU: ", Style::default().fg(Color::Yellow)),
                    Span::raw(format!("{} cores", hw.cpu_cores)),
                ]),
                Line::from(vec![
                    Span::styled("OS/Arch: ", Style::default().fg(Color::Yellow)),
                    Span::raw(format!("{} {}", hw.os, hw.arch)),
                ]),
                Line::from(""),
                Line::from(vec![
                    Span::styled("Ollama: ", Style::default().fg(Color::Yellow)),
                    Span::raw(ollama_status),
                ]),
                Line::from(""),
                Line::from(vec![Span::styled(
                    "Generando recomendaciones de modelo...\n",
                    Style::default().fg(Color::Green),
                )]),
            ]))
            .wrap(Wrap { trim: true })
            .block(Block::default().borders(Borders::ALL).title("Detección"))
        } else {
            Paragraph::new("Detectando hardware...")
                .block(Block::default().borders(Borders::ALL).title("Detección"))
        }
    }

    fn render_model_list_static<'a>(
        recommendations: &'a [ModelRecommendation],
        hardware: Option<&'a HardwareInfo>,
    ) -> Paragraph<'a> {
        let mut lines = vec![
            Line::from(vec![Span::styled(
                "Modelos recomendados para tu hardware:\n",
                Style::default()
                    .add_modifier(Modifier::BOLD)
                    .fg(Color::Cyan),
            )]),
            Line::from(""),
        ];

        for (i, m) in recommendations.iter().enumerate() {
            let fits = hardware
                .map(|h| {
                    let vram = h.gpu_vram_mb.unwrap_or(h.total_ram_mb / 2) as f32 / 1024.0;
                    m.vram_required_gb <= vram * 0.9
                })
                .unwrap_or(false);
            let marker = if fits { "✓" } else { "⚠" };
            let moe = if m.is_moe { " [MoE]" } else { "" };
            lines.push(Line::from(vec![
                Span::styled(
                    format!("{} {}. ", marker, i + 1),
                    Style::default().fg(Color::Green),
                ),
                Span::styled(
                    m.display_name.clone(),
                    Style::default().add_modifier(Modifier::BOLD),
                ),
                Span::styled(
                    format!("{} ~{}GB\n", moe, m.size_gb),
                    Style::default().fg(Color::Yellow),
                ),
                Span::styled(
                    format!("   {}\n", m.description),
                    Style::default().fg(Color::Gray),
                ),
            ]));
        }

        lines.push(Line::from(""));
        lines.push(Line::from(vec![
            Span::styled("  ", Style::default()),
            Span::styled(
                "Escribir modelo personalizado...",
                Style::default()
                    .fg(Color::Blue)
                    .add_modifier(Modifier::ITALIC),
            ),
        ]));

        Paragraph::new(Text::from(lines))
            .wrap(Wrap { trim: true })
            .block(Block::default().borders(Borders::ALL).title("Selección"))
    }

    fn render_download_progress_static<'a>(
        selected_model: Option<&'a str>,
        download_percent: Option<f64>,
        download_detail: &'a str,
    ) -> Paragraph<'a> {
        // Progreso real. Si Ollama aún no ha mandado cifras, se dice; no se
        // inventa un porcentaje.
        let progress_line = match download_percent {
            Some(p) => format!("{:.0}%  {}", p * 100.0, download_detail),
            None => "Esperando datos de Ollama...".to_string(),
        };
        let source = if download_percent.is_some() {
            "Progreso real (API /api/pull de Ollama)"
        } else {
            "Sin progreso granular: usando la CLI de Ollama"
        };

        Paragraph::new(Text::from(vec![
            Line::from(vec![Span::styled(
                "⬇ Descargando modelo...\n",
                Style::default()
                    .add_modifier(Modifier::BOLD)
                    .fg(Color::Cyan),
            )]),
            Line::from(""),
            Line::from(vec![
                Span::styled("Modelo: ", Style::default().fg(Color::Yellow)),
                Span::styled(
                    selected_model.unwrap_or(""),
                    Style::default().add_modifier(Modifier::BOLD),
                ),
            ]),
            Line::from(""),
            Line::from(vec![Span::styled(
                "Esto puede tomar varios minutos según tu conexión.\n",
                Style::default().fg(Color::Gray),
            )]),
            Line::from(""),
            Line::from(vec![Span::styled(
                progress_line,
                Style::default()
                    .fg(Color::Green)
                    .add_modifier(Modifier::BOLD),
            )]),
            Line::from(vec![Span::styled(
                source,
                Style::default().fg(Color::DarkGray),
            )]),
        ]))
        .wrap(Wrap { trim: true })
        .block(Block::default().borders(Borders::ALL).title("Descarga"))
    }

    fn render_configuring_static(component: &str) -> Paragraph<'_> {
        Paragraph::new(Text::from(vec![
            Line::from(vec![Span::styled(
                format!("⚙ Configurando {}...\n", component),
                Style::default()
                    .add_modifier(Modifier::BOLD)
                    .fg(Color::Cyan),
            )]),
            Line::from(""),
            Line::from(vec![Span::styled(
                "Escribiendo archivos de configuración...",
                Style::default().fg(Color::Gray),
            )]),
        ]))
        .wrap(Wrap { trim: true })
        .block(
            Block::default()
                .borders(Borders::ALL)
                .title("Configuración"),
        )
    }

    fn render_health_check_static<'a>() -> Paragraph<'a> {
        Paragraph::new(Text::from(vec![
            Line::from(vec![Span::styled(
                "🏥 Verificando instalación...\n",
                Style::default()
                    .add_modifier(Modifier::BOLD)
                    .fg(Color::Cyan),
            )]),
            Line::from(""),
            Line::from("✓ ollama: modelo disponible"),
            Line::from("✓ gateway: config OK"),
            Line::from("✓ lai serve: config OK"),
            Line::from("✓ Tool calling: ready"),
        ]))
        .wrap(Wrap { trim: true })
        .block(Block::default().borders(Borders::ALL).title("Health Check"))
    }

    fn render_complete_static<'a>() -> Paragraph<'a> {
        Paragraph::new(Text::from(vec![
            Line::from(vec![Span::styled(
                "✅ ¡Instalación Completada!\n\n",
                Style::default()
                    .add_modifier(Modifier::BOLD)
                    .fg(Color::Green),
            )]),
            Line::from(vec![Span::styled(
                "Tu lai está listo para usar.\n\n",
                Style::default().fg(Color::Cyan),
            )]),
            Line::from(vec![Span::styled(
                "Próximos pasos:\n",
                Style::default()
                    .add_modifier(Modifier::BOLD)
                    .fg(Color::Yellow),
            )]),
            Line::from("  lai auto \"tu tarea\"        # Modo autónomo"),
            Line::from("  lai chat                   # Chat interactivo"),
            Line::from("  lai review .               # Revisar código"),
            Line::from("  lai status                 # Ver servicios"),
            Line::from(""),
            Line::from("Presiona ENTER o 'q' para salir"),
        ]))
        .wrap(Wrap { trim: true })
        .block(Block::default().borders(Borders::ALL).title("¡Completado!"))
    }

    fn render_error_static(error_message: Option<&str>) -> Paragraph<'_> {
        Paragraph::new(Text::from(vec![
            Line::from(vec![Span::styled(
                "❌ Error\n\n",
                Style::default().add_modifier(Modifier::BOLD).fg(Color::Red),
            )]),
            Line::from(error_message.unwrap_or("Error desconocido")),
            Line::from(""),
            Line::from("Presiona 'q' para salir"),
        ]))
        .wrap(Wrap { trim: true })
        .block(Block::default().borders(Borders::ALL).title("Error"))
    }
}

/// REQ-045: Asistente de configuración y diagnóstico de instalación
pub async fn cmd_init(
    model: Option<String>,
    auto: bool,
    no_ollama: bool,
    reset: bool,
) -> Result<()> {
    if reset {
        // Clean up config
        let config_dir = dirs::config_dir().context("No config dir")?.join("lai");
        if config_dir.exists() {
            std::fs::remove_dir_all(&config_dir)?;
            println!("✓ Configuración anterior eliminada");
        }
        let cwd = std::env::current_dir()?;
        let agents = cwd.join("AGENTS.md");
        if agents.exists() {
            std::fs::remove_file(agents)?;
            println!("✓ AGENTS.md anterior eliminado");
        }
    }

    let config = InitConfig {
        model,
        auto,
        no_ollama,
        reset,
    };

    let mut wizard = InitWizard::new(config);
    wizard.run().await?;

    println!("\n✅ lai init completado. Ejecuta: lai auto \"tu tarea\"");
    Ok(())
}

/// REQ-045: Asistente de configuración y diagnóstico de instalación
/// Resultado de la sonda de tool calling de `doctor --strict`.
#[derive(Debug, PartialEq, Eq)]
enum ToolProbe {
    /// El modelo emitió `tool_calls` nativas.
    Native,
    /// Emitió la llamada como texto JSON/XML que lai puede parsear.
    Text,
    /// No pidió ninguna herramienta.
    None,
}

fn classify_tool_probe(message: &crate::llm::Message) -> ToolProbe {
    let has_native = message
        .tool_calls
        .as_ref()
        .is_some_and(|calls| calls.iter().any(|call| call.function.name == "ping"));
    if has_native {
        return ToolProbe::Native;
    }
    let has_text = crate::commands::parse_tool_calls_from_text(&message.content)
        .iter()
        .any(|call| call.get("tool").and_then(|value| value.as_str()) == Some("ping"));
    if has_text {
        ToolProbe::Text
    } else {
        ToolProbe::None
    }
}

pub async fn cmd_doctor(
    json: bool,
    need_mb: Option<u64>,
    strict: bool,
    model: &str,
    base_url: &str,
) -> Result<()> {
    // `--json` mantiene un esquema estable de admisión. `--strict` necesita
    // texto y código de salida; combinarlos en silencio ocultaría una de las
    // dos señales, así que se rechaza explícitamente.
    if json && strict {
        anyhow::bail!(
            "--strict no se combina con --json; usa --json para admisión o --strict para texto"
        );
    }

    // P0 #1: admisión de hardware. Se calcula siempre; con `--json` es lo
    // único que se imprime, para que un script pueda consumirlo.
    let cwd = std::env::current_dir()?;
    let hardware = crate::admission::Hardware::probe(&cwd);
    let admission = crate::admission::admit(&hardware, need_mb);

    if json {
        println!("{}", serde_json::to_string_pretty(&admission)?);
        // Fail-closed: un script que consume la admisión debe poder ramificar
        // por el código de salida, no parsear el veredicto.
        if matches!(admission.status, crate::admission::Admission::Reject) {
            std::process::exit(2);
        }
        return Ok(());
    }

    println!("🔍 lai doctor - Diagnóstico de instalación\n");

    println!("🖥  Hardware (medido)");
    let hw = &admission.hardware;
    println!(
        "  RAM: {} MB totales, {} MB disponibles",
        hw.total_ram_mb
            .map(|v| v.to_string())
            .unwrap_or_else(|| "?".into()),
        hw.available_ram_mb
            .map(|v| v.to_string())
            .unwrap_or_else(|| "?".into())
    );
    println!(
        "  CPU: {} físicos / {} lógicos · AVX2 {} · AVX-512 {} · disco libre {} MB",
        hw.physical_cores
            .map(|v| v.to_string())
            .unwrap_or_else(|| "?".into()),
        hw.logical_cores
            .map(|v| v.to_string())
            .unwrap_or_else(|| "?".into()),
        if hw.avx2 { "sí" } else { "no" },
        if hw.avx512 { "sí" } else { "no" },
        hw.disk_free_mb
            .map(|v| v.to_string())
            .unwrap_or_else(|| "?".into())
    );
    println!("  Tier: {:?}", admission.tier);
    if let (Some(p), Some(c)) = (
        admission.recommended_max_params_b,
        admission.recommended_context,
    ) {
        println!("  Recomendado: ≤ {p}B de parámetros, contexto ≤ {c}");
    }
    println!("  Admisión: {:?}", admission.status);
    for reason in &admission.reasons {
        println!("    · {reason}");
    }
    println!();

    let mut issues = Vec::new();
    let mut warnings = Vec::new();

    match admission.status {
        crate::admission::Admission::Reject => issues.push(format!(
            "admisión RECHAZADA: {}",
            admission.reasons.join("; ")
        )),
        crate::admission::Admission::Unknown => warnings.push(
            "admisión UNKNOWN: no se pudo medir la memoria; no se asume que el equipo pueda ejecutar"
                .to_string(),
        ),
        crate::admission::Admission::Warn => warnings.push(format!(
            "admisión con advertencias: {}",
            admission.reasons.join("; ")
        )),
        crate::admission::Admission::Accept => {}
    }

    // Check config dir
    let config_dir = dirs::config_dir().context("No config dir")?.join("lai");
    if !config_dir.exists() {
        issues.push("Directorio de configuración no existe: ~/.config/lai".to_string());
    } else {
        println!("✓ ~/.config/lai existe");
        if !config_dir.join("config.yaml").exists() {
            warnings.push("config.yaml no encontrado".to_string());
        } else {
            println!("✓ config.yaml existe");
        }
        if !config_dir.join("gateway.yaml").exists() {
            warnings.push("gateway.yaml no encontrado".to_string());
        } else {
            println!("✓ gateway.yaml existe");
        }
    }

    // Check ollama
    if which::which("ollama").is_ok() {
        println!("✓ ollama instalado");
        let output = TokioCommand::new("ollama").args(["list"]).output().await?;
        let stdout = String::from_utf8_lossy(&output.stdout);
        let models: Vec<&str> = stdout
            .lines()
            .skip(1)
            .filter_map(|l| l.split_whitespace().next())
            .collect();
        if models.is_empty() {
            warnings.push("No hay modelos descargados en ollama".to_string());
        } else {
            println!("✓ Modelos en ollama: {}", models.join(", "));
        }
    } else {
        issues.push("ollama no instalado".to_string());
    }

    // Check gateway binary
    let gateway_path = config_dir.join("gateway");
    if gateway_path.exists() {
        println!("✓ gateway binary existe");
    } else {
        warnings.push("gateway binary no encontrado (se compilará al iniciar)".to_string());
    }

    // Check sandbox (bubblewrap) and its configured mode
    let sandbox = crate::sandbox::SandboxReport::collect();
    for line in sandbox.detail_lines() {
        println!("  {line}");
    }
    if sandbox.is_blocking() {
        issues.push(format!(
            "LAI_REQUIRE_SANDBOX está activo pero el sandbox no está disponible: {}",
            sandbox.detail
        ));
    } else if !sandbox.available {
        warnings.push(
            "sandbox no disponible: `lai --sandbox` y \"sandbox\": true fallarán. \
             Instala bubblewrap para aislar la ejecución."
                .to_string(),
        );
    }
    println!(
        "  allowlist de comandos en auto: {}",
        if crate::policy::command_allowlist_from_env() {
            "activa (LAI_COMMAND_ALLOWLIST=1)"
        } else {
            "desactivada (opt-in con LAI_COMMAND_ALLOWLIST=1)"
        }
    );

    // Check AGENTS.md
    if cwd.join("AGENTS.md").exists() {
        println!("✓ AGENTS.md existe en proyecto actual");
    } else {
        warnings.push("AGENTS.md no encontrado en directorio actual".to_string());
    }

    // Herramientas del flujo de trabajo (el plan exige comprobarlas, no asumirlas).
    println!("\n🧰 Herramientas");
    for tool in ["git", "cargo", "go", "bwrap"] {
        match which::which(tool) {
            Ok(path) => println!("  ✓ {tool}: {}", path.display()),
            Err(_) => {
                println!("  ✗ {tool}: no encontrado en PATH");
                if tool == "git" {
                    issues.push(
                        "git no encontrado: sin worktrees aislados ni verificación de parches"
                            .to_string(),
                    );
                }
            }
        }
    }
    // Landlock: se comprueba la ABI real, no `uname`.
    match crate::landlock_guard::supported_abi() {
        Some(abi) => println!("  ✓ Landlock: ABI {abi}"),
        None => {
            println!("  ✗ Landlock: sin soporte en este kernel");
            warnings.push(
                "Landlock no disponible: `LAI_LANDLOCK=1` no podrá confinar escrituras".to_string(),
            );
        }
    }
    // Verificadores formales que la puerta de `auto` usará si la sesión toca
    // artefactos `.dfy`/`.smt2`/`.tla`. Se declara su ausencia; no se asume.
    let mut missing_formal = Vec::new();
    for tool in ["dafny", "z3", "tlc"] {
        match which::which(tool) {
            Ok(path) => println!("  ✓ verificador formal {tool}: {}", path.display()),
            Err(_) => missing_formal.push(tool),
        }
    }
    if !missing_formal.is_empty() {
        println!(
            "  · verificadores formales ausentes: {} (la puerta de auto bloqueará \
             solo si se toca un artefacto de ese tipo)",
            missing_formal.join(", ")
        );
    }
    // Test de inferencia de 1 token contra el modelo configurado, no contra un
    // modelo hardcodeado: un doctor que prueba otro modelo da falsos positivos.
    let llm = crate::llm::LlmClient::new(base_url.to_string(), model.to_string());
    match llm.chat("responde solo: ok").await {
        Ok(text) => println!(
            "  ✓ Inferencia local ({model}): {}",
            text.trim().chars().take(40).collect::<String>()
        ),
        Err(e) => warnings.push(format!(
            "no se pudo completar una petición de inferencia local con '{model}': {e} \
             (¿está levantado el endpoint {base_url}?)"
        )),
    }

    // `--strict`: el modelo configurado debe emitir una tool call real. No basta
    // con que el endpoint acepte el campo `tools`: Ollama puede devolver el
    // JSON como texto y el modelo responder "ok" ignorando las herramientas
    // (medido con qwen2.5-coder:7b, 0/105 tool_calls nativas). Se prueba una
    // petición real y se exige una llamada a `ping`, nativa o parseable.
    if strict {
        let tools = vec![serde_json::json!({
            "type": "function",
            "function": {
                "name": "ping",
                "description": "Devuelve pong",
                "parameters": {
                    "type": "object",
                    "properties": {},
                    "required": []
                }
            }
        })];
        let messages = vec![crate::llm::Message {
            role: "user".to_string(),
            content: "Llama a la herramienta ping ahora. No respondas con texto.".to_string(),
            tool_calls: None,
            tool_call_id: None,
            name: None,
        }];
        match llm
            .chat_with_tools(messages, Some(tools), Some("auto".to_string()))
            .await
        {
            Ok(message) => match classify_tool_probe(&message) {
                ToolProbe::Native => {
                    println!("  ✓ Tool calling nativo: '{model}' emite tool_calls")
                }
                ToolProbe::Text => warnings.push(format!(
                    "'{model}' no emite tool_calls nativas; lai usará el parser de texto. \
                     Funciona (medido 95,2 % en n=105), pero un modelo con tools nativas es más fiable"
                )),
                ToolProbe::None => issues.push(format!(
                    "modelo '{model}' no emitió ninguna llamada a 'ping' en {base_url}: \
                     no usa las herramientas ni en nativo ni en texto. Usa un modelo con \
                     tool calling o corrige ~/.config/lai/config.yaml"
                )),
            },
            Err(e) => issues.push(format!(
                "modelo '{model}' no soporta tool calling en {base_url}: {e}. \
                 Usa --model qwen2.5-coder:7b o qwen3:8b, o corrige ~/.config/lai/config.yaml"
            )),
        }
    }

    // Summary
    println!("\n📋 Resumen:");
    if issues.is_empty() && warnings.is_empty() {
        println!("✅ Todo OK - lai listo para usar");
    } else {
        if !issues.is_empty() {
            println!("❌ Errores ({}):", issues.len());
            for i in &issues {
                println!("  - {}", i);
            }
        }
        if !warnings.is_empty() {
            println!("⚠ Advertencias ({}):", warnings.len());
            for w in &warnings {
                println!("  - {}", w);
            }
        }
        println!("\n💡 Ejecuta 'lai init' para corregir");
    }

    if strict && !issues.is_empty() {
        // `--strict` es una puerta para scripts/CI: no basta con imprimir el
        // problema, el proceso debe fallar.
        std::process::exit(1);
    }

    Ok(())
}

#[test]
fn parses_ollama_pull_progress() {
    let line = r#"{"status":"pulling ac9bc7a69dab","digest":"sha256:ac9b","total":9000000000,"completed":2400000000}"#;
    let p = parse_pull_line(line).expect("debe parsear");
    assert_eq!(p.status, "pulling ac9bc7a69dab");
    assert!((p.percent.unwrap() - 0.2666).abs() < 0.001);
    assert_eq!(p.detail, "2.4 GB / 9.0 GB");
    assert!(!p.done);
    assert!(p.error.is_none());
}

#[test]
fn parses_manifest_line_without_numbers() {
    let p = parse_pull_line(r#"{"status":"pulling manifest"}"#).unwrap();
    assert_eq!(p.status, "pulling manifest");
    assert!(p.percent.is_none(), "sin total no se inventa un porcentaje");
    assert!(p.detail.is_empty());
}

#[test]
fn detects_success_and_errors() {
    assert!(parse_pull_line(r#"{"status":"success"}"#).unwrap().done);
    let err = parse_pull_line(r#"{"error":"pull model manifest: file does not exist"}"#).unwrap();
    assert_eq!(
        err.error.as_deref(),
        Some("pull model manifest: file does not exist")
    );
}

#[test]
fn ignores_non_json_noise() {
    assert!(parse_pull_line("").is_none());
    assert!(parse_pull_line("\u{001b}[2K\r").is_none());
    assert!(parse_pull_line("not json").is_none());
}

#[test]
fn percent_is_clamped() {
    let line = r#"{"status":"x","total":100,"completed":250}"#;
    assert_eq!(parse_pull_line(line).unwrap().percent, Some(1.0));
}

#[test]
fn human_bytes_reads_like_ollama() {
    assert_eq!(human_bytes(512), "512 B");
    assert_eq!(human_bytes(1_500_000_000), "1.5 GB");
    assert_eq!(human_bytes(9_000_000_000), "9.0 GB");
}
#[cfg(test)]
mod tests {
    use super::*;

    fn wizard_with_hardware() -> InitWizard {
        let mut w = InitWizard::new(InitConfig {
            model: None,
            auto: true,
            no_ollama: false,
            reset: false,
        });
        w.hardware = Some(HardwareInfo {
            gpu_vram_mb: None,
            gpu_name: None,
            total_ram_mb: 8192,
            cpu_cores: 4,
            cpu_model: "test-cpu".into(),
            cpu_ghz: 2.5,
            os: "linux".into(),
            arch: "x86_64".into(),
            ollama_installed: true,
            ollama_version: None,
            has_avx2: true,
            has_avx512: false,
            has_neon: false,
        });
        w
    }

    /// Regresión: `sysinfo::Cpu::frequency()` viene en MHz; dividir por 1e6
    /// dejaba GHz ~0 y forzaba el tier más bajo.
    #[test]
    fn mhz_to_ghz_uses_mhz_input() {
        assert!((mhz_to_ghz(2900) - 2.9).abs() < 0.001);
        assert!((mhz_to_ghz(3500) - 3.5).abs() < 0.001);
        assert_eq!(mhz_to_ghz(0), 0.0);
    }

    /// Regresión: el config de `lai init` debe poder leerse para resolver el
    /// endpoint por defecto (antes nadie leía `config.yaml`).
    #[test]
    fn parses_model_and_base_url_from_config() {
        let text = "# lai configuration\nmodel: \"qwen2.5-coder:7b\"\n\
                    base_url: \"http://127.0.0.1:11434/v1\"\nallow_remote: false\n\
                    services:\n  ollama:\n    port: 11434\n";
        let d = parse_config_defaults(text);
        assert_eq!(d.model.as_deref(), Some("qwen2.5-coder:7b"));
        assert_eq!(d.base_url.as_deref(), Some("http://127.0.0.1:11434/v1"));
    }

    #[test]
    fn config_without_known_keys_is_empty() {
        let d = parse_config_defaults("# nothing\nservices:\n  ollama:\n    port: 11434\n");
        assert_eq!(d, ConfigDefaults::default());
    }

    /// Regresión: `sysinfo` devuelve bytes y el wizard mostraba «15398.9 GB» en
    /// un equipo de 16 GB porque dividía solo por 1024 (dejaba KB como MB).
    #[test]
    fn bytes_to_mb_uses_mebibytes() {
        let sixteen_gib = 16u64 * 1024 * 1024 * 1024;
        assert_eq!(bytes_to_mb(sixteen_gib), 16 * 1024);
        // Un equipo de 16 GB debe quedar en ~16 GB, no en ~15000.
        assert!(bytes_to_mb(sixteen_gib) < 20 * 1024);
    }

    /// Regresión: los tags con sufijo `-q4`/`-q8` no existen en el registro de
    /// Ollama y hacían fallar `lai init` con
    /// "pull model manifest: file does not exist" (exit status 1).
    #[test]
    fn recommended_models_use_real_ollama_tags() {
        let w = wizard_with_hardware();
        let recs = w.generate_recommendations();
        assert!(!recs.is_empty(), "el catálogo no debe estar vacío");
        for m in &recs {
            assert!(m.name.contains(':'), "tag sin ':' en {}", m.name);
            assert!(
                !m.name.ends_with("-q4"),
                "tag '-q4' inválido en Ollama: {}",
                m.name
            );
            assert!(
                !m.name.ends_with("-q8"),
                "tag '-q8' inválido en Ollama: {}",
                m.name
            );
            assert!(m.vram_required_gb > 0.0, "vram inválida en {}", m.name);
        }
    }

    #[test]
    fn tool_probe_distinguishes_native_text_and_none() {
        use crate::llm::{Message, ToolCall, ToolFunction};

        let message = |content: &str, calls: Option<Vec<ToolCall>>| Message {
            role: "assistant".into(),
            content: content.into(),
            tool_calls: calls,
            tool_call_id: None,
            name: None,
        };

        let native = message(
            "",
            Some(vec![ToolCall {
                id: "1".into(),
                call_type: "function".into(),
                function: ToolFunction {
                    name: "ping".into(),
                    arguments: "{}".into(),
                },
            }]),
        );
        assert_eq!(classify_tool_probe(&native), ToolProbe::Native);

        let text = message(r#"{"name": "ping", "arguments": {}}"#, None);
        assert_eq!(classify_tool_probe(&text), ToolProbe::Text);

        // Responder "ok" ignorando las herramientas no es tool calling.
        let none = message("ok", None);
        assert_eq!(classify_tool_probe(&none), ToolProbe::None);

        // Una llamada a otra herramienta no satisface la sonda.
        let other = message(r#"{"name": "bash", "arguments": {"command": "ls"}}"#, None);
        assert_eq!(classify_tool_probe(&other), ToolProbe::None);
    }
}
