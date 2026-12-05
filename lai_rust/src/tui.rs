//! tui.rs - Terminal User Interface for lai
//! Provides diff viewer, file tree, chat panel, tool call log, Plan/Act modes,
//! Git integration, streaming events, session management, cost tracking.
//! 100% local, zero cloud dependencies, privacy by design.
//! REQ-046: Interfaz de usuario terminal (TUI)

use anyhow::Result;
use crossterm::{
    event::{self, Event, KeyCode, KeyEvent, KeyModifiers},
    execute,
    terminal::{disable_raw_mode, enable_raw_mode, EnterAlternateScreen, LeaveAlternateScreen},
};
#[cfg(feature = "fuzzy")]
use fuzzy_matcher::skim::SkimMatcherV2;
#[cfg(feature = "fuzzy")]
use fuzzy_matcher::FuzzyMatcher;
use ratatui::{
    backend::CrosstermBackend,
    layout::{Alignment, Constraint, Direction, Layout, Rect},
    style::{Color, Modifier, Style},
    text::{Line, Span, Text},
    widgets::{Block, Borders, List, ListItem, ListState, Paragraph, Tabs, Wrap},
    Terminal,
};
use std::collections::HashMap;
use std::io::IsTerminal;
use std::io::{self, Stdout};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};
use tokio::sync::mpsc;
use uuid::Uuid;

use crate::tools::{AgentEvent, ModelCost};

// ==================== CORE DATA STRUCTURES ====================

/// Agent mode for Build/Plan/Debug workflow (opencode parity: build/plan/debug)
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum AgentMode {
    #[default]
    Plan,  // Read-only exploration (opencode 'plan' agent)
    Build, // Full-auto coding agent (opencode 'build' agent)
    Debug, // Inspection only - logs, metrics, no tools (opencode 'debug' concept)
}

impl AgentMode {
    /// Cycle to next mode (Plan -> Act -> Debug -> Plan)
    pub fn next(&self) -> Self {
        match self {
            AgentMode::Plan => AgentMode::Build,
            AgentMode::Build => AgentMode::Debug,
            AgentMode::Debug => AgentMode::Plan,
        }
    }

    /// Get display name for status bar
    pub fn display_name(&self) -> &'static str {
        match self {
            AgentMode::Plan => "PLAN",
            AgentMode::Build => "BUILD",
            AgentMode::Debug => "DEBUG",
        }
    }

    /// Get color for status bar
    pub fn color(&self) -> Color {
        match self {
            AgentMode::Plan => Color::Yellow,
            AgentMode::Build => Color::Green,
            AgentMode::Debug => Color::Cyan,
        }
    }

    /// Whether this mode allows tool execution
    pub fn allows_tools(&self) -> bool {
        matches!(self, AgentMode::Build)
    }

    /// Whether this mode is read-only
    pub fn is_read_only(&self) -> bool {
        matches!(self, AgentMode::Plan | AgentMode::Debug)
    }
}

/// Plan step for Plan mode
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct PlanStep {
    pub id: String,
    pub description: String,
    pub status: PlanStepStatus,
    pub tool_calls: Vec<String>,
    pub result: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum PlanStepStatus {
    Pending,
    InProgress,
    Completed,
    Failed,
    Skipped,
}

/// Git file status
#[derive(Debug, Clone, PartialEq)]
pub struct GitFileStatus {
    pub path: PathBuf,
    pub staged: GitStatus,
    pub unstaged: GitStatus,
    pub is_binary: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GitStatus {
    Unmodified,
    Added,
    Modified,
    Deleted,
    Renamed,
    Copied,
    Untracked,
    Ignored,
}

/// Git diff hunk for staged/unstaged view
#[derive(Debug, Clone)]
pub struct GitDiffHunk {
    pub old_start: usize,
    pub old_lines: usize,
    pub new_start: usize,
    pub new_lines: usize,
    pub lines: Vec<GitDiffLine>,
}

#[derive(Debug, Clone)]
pub enum GitDiffLine {
    Context(String),
    Add(String),
    Remove(String),
}

/// Session metadata for persistence
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct SessionMeta {
    pub id: String,
    pub task: String,
    pub model: String,
    pub created_at: String,
    pub updated_at: String,
    pub iterations: u32,
    pub edits_made: u32,
    pub total_cost_usd: f64,
    pub status: SessionStatus,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum SessionStatus {
    Active,
    Completed,
    Failed,
    Paused,
}

/// Streaming state for real-time updates
#[derive(Debug, Clone, Default)]
pub struct StreamingState {
    pub thinking_buffer: String,
    pub content_buffer: String,
    pub active_tool_calls: HashMap<String, StreamingToolCall>,
    pub is_streaming: bool,
    pub current_iteration: u32,
    pub total_iterations: u32,
}

#[derive(Debug, Clone)]
pub struct StreamingToolCall {
    pub id: String,
    pub name: String,
    pub arguments: String,
    pub status: ToolCallStreamStatus,
    /// Marca de tiempo del inicio de la llamada, para medir su duración real.
    pub started_at: Instant,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ToolCallStreamStatus {
    Starting,
    Streaming,
    Completed,
    Failed,
}

/// Context budget visualization
#[derive(Debug, Clone, Default)]
pub struct ContextBudgetState {
    pub used_tokens: usize,
    pub total_tokens: usize,
    pub reserved_tokens: usize,
    pub elided_count: usize,
    pub last_update: Option<Instant>,
}

// ==================== UI STATE STRUCTS ====================

/// Represents a file diff for display
#[derive(Debug, Clone)]
pub struct FileDiff {
    pub path: PathBuf,
    pub old_content: String,
    pub new_content: String,
    pub hunks: Vec<DiffHunk>,
}

/// A single diff hunk
#[derive(Debug, Clone)]
pub struct DiffHunk {
    pub old_start: usize,
    pub old_lines: usize,
    pub new_start: usize,
    pub new_lines: usize,
    pub lines: Vec<DiffLine>,
}

/// A single line in a diff
#[derive(Debug, Clone)]
pub enum DiffLine {
    Context(String),
    Add(String),
    Remove(String),
}

/// Chat message for display
#[derive(Debug, Clone)]
pub struct ChatMessage {
    pub role: String,
    pub content: String,
    pub tool_calls: Option<Vec<ToolCallDisplay>>,
    pub timestamp: String,
    pub is_streaming: bool,
}

/// Tool call for display
#[derive(Debug, Clone)]
pub struct ToolCallDisplay {
    pub name: String,
    pub arguments: String,
    pub result: Option<String>,
    pub success: bool,
    pub timestamp: String,
    pub duration_ms: Option<u64>,
}

/// File tree node
#[derive(Debug, Clone)]
pub struct FileNode {
    pub name: String,
    pub path: PathBuf,
    pub is_dir: bool,
    pub children: Vec<FileNode>,
    pub expanded: bool,
    pub depth: usize,
    pub git_status: Option<GitStatus>,
}

/// TUI application state
pub struct TuiApp {
    terminal: Option<Terminal<CrosstermBackend<Stdout>>>,
    event_tx: Option<mpsc::UnboundedSender<AgentEvent>>,
    event_rx: Option<mpsc::UnboundedReceiver<AgentEvent>>,

    // Panels
    pub file_tree: FileTreeState,
    pub chat_panel: ChatPanelState,
    pub diff_viewer: DiffViewerState,
    pub tool_log: ToolLogState,
    pub git_panel: GitPanelState,
    pub plan_panel: PlanPanelState,
    pub session_panel: SessionPanelState,

    // Layout
    pub active_panel: ActivePanel,
    pub layout_mode: LayoutMode,
    pub show_help: bool,
    pub show_command_palette: bool,
    pub command_input: String,

    // Agent state
    pub agent_mode: AgentMode,
    pub streaming: StreamingState,
    pub context_budget: ContextBudgetState,
    pub session_meta: Option<SessionMeta>,
    pub cost_tracker: ModelCost,

    // Command palette
    pub command_palette: CommandPaletteState,

    // Data
    pub project_root: PathBuf,
    pub sessions: Vec<SessionMeta>,
    pub layout_ratios: [u16; 3], // [tree, main, right]
    pub last_tick: Instant,

    // Layout resizing state
    pub drag_state: Option<DragState>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DragState {
    ResizingLeftDivider,  // Between tree and main
    ResizingRightDivider, // Between main and right
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ActivePanel {
    #[default]
    Chat,
    FileTree,
    Diff,
    ToolLog,
    Git,
    Plan,
    Sessions,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum LayoutMode {
    #[default]
    ThreePane, // Tree | Main | Right
    TwoPaneMain,  // Tree | Main (wide)
    TwoPaneRight, // Main | Right (wide)
    FullMain,     // Main only
}

/// File tree panel state
#[derive(Debug, Default)]
pub struct FileTreeState {
    pub root: Option<FileNode>,
    pub list_state: ListState,
    pub filter: String,
    pub flat_nodes: Vec<(FileNode, bool)>,
    pub show_git_status: bool,
}

/// Chat panel state
#[derive(Debug, Default)]
pub struct ChatPanelState {
    pub messages: Vec<ChatMessage>,
    pub input_buffer: String,
    pub input_mode: bool,
    pub scroll_offset: usize,
    pub list_state: ListState,
    pub streaming_message_idx: Option<usize>,
}

/// Diff viewer state
#[derive(Debug, Default)]
pub struct DiffViewerState {
    pub diffs: Vec<FileDiff>,
    pub selected_diff: usize,
    pub scroll_offset: usize,
    pub list_state: ListState,
    pub show_line_numbers: bool,
    pub wrap_lines: bool,
}

/// Tool call log state
#[derive(Debug, Default)]
pub struct ToolLogState {
    pub calls: Vec<ToolCallDisplay>,
    pub list_state: ListState,
    pub scroll_offset: usize,
    pub filter: String,
    pub show_only_errors: bool,
}

/// Git panel state
#[derive(Debug, Default)]
pub struct GitPanelState {
    pub statuses: Vec<GitFileStatus>,
    pub selected_file: usize,
    pub scroll_offset: usize,
    pub list_state: ListState,
    pub show_staged: bool,
    pub diff_view: GitDiffView,
    pub diff_scroll: usize,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum GitDiffView {
    #[default]
    Unstaged,
    Staged,
    Both,
}

/// Plan panel state
#[derive(Debug, Default)]
pub struct PlanPanelState {
    pub steps: Vec<PlanStep>,
    pub selected_step: usize,
    pub scroll_offset: usize,
    pub list_state: ListState,
    pub auto_advance: bool,
}

/// Session panel state
#[derive(Debug, Default)]
pub struct SessionPanelState {
    pub sessions: Vec<SessionMeta>,
    pub selected_session: usize,
    pub scroll_offset: usize,
    pub list_state: ListState,
    pub filter: String,
}

/// Command palette item
#[derive(Debug, Clone)]
pub struct CommandPaletteItem {
    pub name: String,
    pub description: String,
    pub action: CommandAction,
}

/// Available command palette actions
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CommandAction {
    NewSession,
    OpenFile,
    RunTests,
    TogglePlanAct,
    ToggleLayout,
    ShowHelp,
    ShowGitDiff,
    RunBenchmark,
    ValidateCode,
    RepairCode,
    DiagnoseError,
    CreateCheckpoint,
    RollbackCheckpoint,
    OpenSettings,
    SessionsList,
    ForkSession,
    RunSpecialistPipeline,
    RunSweBench,
    MeasureModel,
    ShowGitBlame,
    Quit,
}

/// Command palette state with fuzzy matching (opencode-style Ctrl+P)
#[derive(Default)]
pub struct CommandPaletteState {
    pub items: Vec<CommandPaletteItem>,
    pub filtered_items: Vec<CommandPaletteItem>,
    pub selected_index: usize,
    pub input: String,
    pub visible: bool,
    /// Skim fuzzy matcher for opencode-style fuzzy search
    #[cfg(feature = "fuzzy")]
    matcher: Option<SkimMatcherV2>,
}

impl CommandPaletteState {
    pub fn new() -> Self {
        let items = vec![
            CommandPaletteItem {
                name: "New Session".to_string(),
                description: "Create a new session".to_string(),
                action: CommandAction::NewSession,
            },
            CommandPaletteItem {
                name: "Open File".to_string(),
                description: "Open a file in the editor".to_string(),
                action: CommandAction::OpenFile,
            },
            CommandPaletteItem {
                name: "Run Tests".to_string(),
                description: "Run project tests".to_string(),
                action: CommandAction::RunTests,
            },
            CommandPaletteItem {
                name: "Toggle Plan/Act/Debug".to_string(),
                description: "Cycle through Plan/Act/Debug modes".to_string(),
                action: CommandAction::TogglePlanAct,
            },
            CommandPaletteItem {
                name: "Toggle Layout".to_string(),
                description: "Cycle through layout modes".to_string(),
                action: CommandAction::ToggleLayout,
            },
            CommandPaletteItem {
                name: "Show Help".to_string(),
                description: "Show help screen".to_string(),
                action: CommandAction::ShowHelp,
            },
            CommandPaletteItem {
                name: "Show Git Diff".to_string(),
                description: "Show git diff for selected file".to_string(),
                action: CommandAction::ShowGitDiff,
            },
            CommandPaletteItem {
                name: "Show Git Blame".to_string(),
                description: "Show git blame for selected file".to_string(),
                action: CommandAction::ShowGitBlame,
            },
            CommandPaletteItem {
                name: "Run Benchmark".to_string(),
                description: "Run benchmark suite".to_string(),
                action: CommandAction::RunBenchmark,
            },
            CommandPaletteItem {
                name: "Validate Code".to_string(),
                description: "Run code verification".to_string(),
                action: CommandAction::ValidateCode,
            },
            CommandPaletteItem {
                name: "Repair Code".to_string(),
                description: "Run automated repair".to_string(),
                action: CommandAction::RepairCode,
            },
            CommandPaletteItem {
                name: "Diagnose Error".to_string(),
                description: "Diagnose an error message".to_string(),
                action: CommandAction::DiagnoseError,
            },
            CommandPaletteItem {
                name: "Create Checkpoint".to_string(),
                description: "Create a new checkpoint".to_string(),
                action: CommandAction::CreateCheckpoint,
            },
            CommandPaletteItem {
                name: "Rollback Checkpoint".to_string(),
                description: "Rollback to a checkpoint".to_string(),
                action: CommandAction::RollbackCheckpoint,
            },
            CommandPaletteItem {
                name: "Open Settings".to_string(),
                description: "Open settings panel".to_string(),
                action: CommandAction::OpenSettings,
            },
            CommandPaletteItem {
                name: "Sessions List".to_string(),
                description: "List and manage sessions".to_string(),
                action: CommandAction::SessionsList,
            },
            CommandPaletteItem {
                name: "Fork Session".to_string(),
                description: "Fork current session to new one".to_string(),
                action: CommandAction::ForkSession,
            },
            CommandPaletteItem {
                name: "Run Specialist Pipeline".to_string(),
                description: "Train LoRA/QLoRA specialist model".to_string(),
                action: CommandAction::RunSpecialistPipeline,
            },
            CommandPaletteItem {
                name: "Run SWE-bench".to_string(),
                description: "Run SWE-bench evaluation".to_string(),
                action: CommandAction::RunSweBench,
            },
            CommandPaletteItem {
                name: "Measure Model".to_string(),
                description: "Measure model latency/tokens/energy".to_string(),
                action: CommandAction::MeasureModel,
            },
            CommandPaletteItem {
                name: "Quit".to_string(),
                description: "Exit the application".to_string(),
                action: CommandAction::Quit,
            },
        ];
        Self {
            items: items.clone(),
            filtered_items: items,
            selected_index: 0,
            input: String::new(),
            visible: false,
            #[cfg(feature = "fuzzy")]
            matcher: Some(SkimMatcherV2::default()),
        }
    }

    pub fn filter(&mut self) {
        if self.input.is_empty() {
            self.filtered_items = self.items.clone();
        } else {
            #[cfg(feature = "fuzzy")]
            {
                if let Some(matcher) = &self.matcher {
                    let mut scored: Vec<(i64, CommandPaletteItem)> = self
                        .items
                        .iter()
                        .filter_map(|item| {
                            let haystack = format!("{} {}", item.name, item.description);
                            // fuzzy_matcher returns Option<i64>
                            matcher
                                .fuzzy_match(&haystack, &self.input)
                                .map(|score| (score, item.clone()))
                        })
                        .collect();
                    scored.sort_by(|a, b| b.0.cmp(&a.0)); // Higher score first
                    self.filtered_items = scored.into_iter().map(|(_, item)| item).collect();
                } else {
                    self.filtered_items = self.items.clone();
                }
            }
            #[cfg(not(feature = "fuzzy"))]
            {
                let input_lower = self.input.to_lowercase();
                self.filtered_items = self
                    .items
                    .iter()
                    .filter(|item| {
                        item.name.to_lowercase().contains(&input_lower)
                            || item.description.to_lowercase().contains(&input_lower)
                    })
                    .cloned()
                    .collect();
            }
        }
        self.selected_index = 0;
    }

    pub fn select_next(&mut self) {
        if !self.filtered_items.is_empty() {
            self.selected_index = (self.selected_index + 1).min(self.filtered_items.len() - 1);
        }
    }

    pub fn select_prev(&mut self) {
        if self.selected_index > 0 {
            self.selected_index -= 1;
        }
    }

    pub fn execute_selected(&mut self) -> Option<CommandAction> {
        self.filtered_items
            .get(self.selected_index)
            .map(|item| item.action)
    }
}

/// Comprueba que la entrada y la salida son terminales interactivas.
///
/// Se separa de `atty` para poder probar los dos casos sin depender de cómo se
/// lance `cargo test`.
fn ensure_interactive(stdin_is_tty: bool, stdout_is_tty: bool) -> Result<()> {
    if !stdin_is_tty || !stdout_is_tty {
        anyhow::bail!(
            "`lai tui` necesita una terminal interactiva (TTY). \
             Ejecútalo directamente en una terminal; para uso no interactivo \
             están `lai chat`, `lai auto` y `lai mcp`."
        );
    }
    Ok(())
}

impl TuiApp {
    pub fn new(project_root: PathBuf) -> Self {
        let (event_tx, event_rx) = mpsc::unbounded_channel();
        Self {
            terminal: None,
            event_tx: Some(event_tx),
            event_rx: Some(event_rx),
            file_tree: FileTreeState::default(),
            chat_panel: ChatPanelState::default(),
            diff_viewer: DiffViewerState::default(),
            tool_log: ToolLogState::default(),
            git_panel: GitPanelState::default(),
            plan_panel: PlanPanelState::default(),
            session_panel: SessionPanelState::default(),
            active_panel: ActivePanel::default(),
            layout_mode: LayoutMode::default(),
            show_help: false,
            show_command_palette: false,
            command_input: String::new(),
            agent_mode: AgentMode::default(),
            streaming: StreamingState::default(),
            context_budget: ContextBudgetState::default(),
            session_meta: None,
            cost_tracker: ModelCost::default(),
            command_palette: CommandPaletteState::new(),
            project_root,
            sessions: Vec::new(),
            layout_ratios: [20, 55, 25],
            last_tick: Instant::now(),
            drag_state: None,
        }
    }

    /// Get the event sender for the agent loop
    pub fn event_sender(&self) -> Option<mpsc::UnboundedSender<AgentEvent>> {
        self.event_tx.clone()
    }

    /// Initialize and run the TUI
    pub async fn run(&mut self) -> Result<()> {
        // crossterm necesita una terminal real. Sin TTY, `enable_raw_mode`
        // falla con "No such device or address (os error 6)", que no explica
        // nada al usuario (medido el 2026-11-27 con la salida redirigida).
        ensure_interactive(
            std::io::stdin().is_terminal(),
            std::io::stdout().is_terminal(),
        )?;

        self.build_file_tree()?;
        self.setup_terminal()?;
        let result = self.run_event_loop().await;
        // Restaurar siempre, incluso si el bucle falla: si no, la terminal se
        // queda en modo raw y con la pantalla alternativa activa.
        let restored = self.restore_terminal();
        result.and(restored)
    }

    fn setup_terminal(&mut self) -> Result<()> {
        enable_raw_mode()?;
        let mut stdout = io::stdout();
        if let Err(error) = execute!(stdout, EnterAlternateScreen) {
            // No dejar la terminal en modo raw si la entrada en pantalla
            // alternativa falla a mitad.
            let _ = disable_raw_mode();
            return Err(error.into());
        }
        let backend = CrosstermBackend::new(stdout);
        let terminal = match Terminal::new(backend) {
            Ok(terminal) => terminal,
            Err(error) => {
                let _ = disable_raw_mode();
                return Err(error.into());
            }
        };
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

    fn build_file_tree(&mut self) -> Result<()> {
        let root = self.build_node(&self.project_root, 0)?;
        self.file_tree.root = Some(root);
        self.flatten_tree();
        self.file_tree.list_state.select(Some(0));
        Ok(())
    }

    fn build_node(&self, path: &Path, depth: usize) -> Result<FileNode> {
        let name = path
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or(".")
            .to_string();

        let is_dir = path.is_dir();
        let mut children = Vec::new();

        if is_dir {
            if let Ok(entries) = std::fs::read_dir(path) {
                for entry in entries.flatten() {
                    let child_path = entry.path();
                    // Skip hidden and build directories
                    let child_name = child_path
                        .file_name()
                        .and_then(|n| n.to_str())
                        .unwrap_or("");
                    if child_name.starts_with('.')
                        || matches!(
                            child_name,
                            "target" | "node_modules" | "__pycache__" | ".git" | "build" | "dist"
                        )
                    {
                        continue;
                    }
                    if let Ok(node) = self.build_node(&child_path, depth + 1) {
                        children.push(node);
                    }
                }
            }
            children.sort_by(|a, b| {
                // Directories first, then alphabetical
                match (a.is_dir, b.is_dir) {
                    (true, false) => std::cmp::Ordering::Less,
                    (false, true) => std::cmp::Ordering::Greater,
                    _ => a.name.cmp(&b.name),
                }
            });
        }

        Ok(FileNode {
            name,
            path: path.to_path_buf(),
            is_dir,
            children,
            expanded: depth < 2, // Auto-expand first 2 levels
            depth,
            git_status: None,
        })
    }

    fn flatten_tree(&mut self) {
        self.file_tree.flat_nodes.clear();
        if let Some(root) = self.file_tree.root.clone() {
            Self::flatten_node_static(&root, &mut self.file_tree.flat_nodes);
        }
    }

    fn flatten_node_static(node: &FileNode, flat: &mut Vec<(FileNode, bool)>) {
        flat.push((node.clone(), true));
        if node.expanded {
            for child in &node.children {
                Self::flatten_node_static(child, flat);
            }
        }
    }

    async fn run_event_loop(&mut self) -> Result<()> {
        // Load initial data
        self.load_git_status().ok();
        self.load_sessions().ok();

        let mut last_tick = Instant::now();
        let mut last_git_check = Instant::now();

        // Enable mouse events for drag-to-resize
        execute!(std::io::stdout(), crossterm::event::EnableMouseCapture)?;

        loop {
            // Process streaming events from agent - collect events first, then handle
            let mut events = Vec::new();
            if let Some(rx) = self.event_rx.as_mut() {
                while let Ok(event) = rx.try_recv() {
                    events.push(event);
                }
            }
            for event in events {
                self.handle_agent_event(event);
            }

            // Draw
            if let Some(mut terminal) = self.terminal.take() {
                terminal.draw(|f| self.render(f))?;
                self.terminal = Some(terminal);
            }

            // Handle events with timeout for periodic updates
            let timeout = Duration::from_millis(50).saturating_sub(last_tick.elapsed());
            if event::poll(timeout)? {
                match event::read()? {
                    Event::Key(key) => {
                        if self.handle_key(key)? {
                            break; // Exit requested
                        }
                    }
                    Event::Mouse(mouse) => {
                        self.handle_mouse(mouse)?;
                    }
                    _ => {}
                }
            }

            // Periodic updates (1 second)
            if last_tick.elapsed() > Duration::from_secs(1) {
                last_tick = Instant::now();
                self.update_streaming_state();
                self.update_context_budget();
            }

            // Git status refresh (5 seconds)
            if last_git_check.elapsed() > Duration::from_secs(5) {
                last_git_check = Instant::now();
                self.load_git_status().ok();
            }
        }

        // Disable mouse capture on exit
        let _ = execute!(std::io::stdout(), crossterm::event::DisableMouseCapture);
        Ok(())
    }

    fn handle_agent_event(&mut self, event: AgentEvent) {
        use crate::tools::AgentEvent::*;
        match event {
            IterationStart { iteration, total } => {
                self.streaming.current_iteration = iteration;
                self.streaming.total_iterations = total;
                self.streaming.is_streaming = true;
            }
            ThinkingDelta { content } => {
                self.streaming.thinking_buffer.push_str(&content);
                // Update streaming message in chat
                if let Some(idx) = self.chat_panel.streaming_message_idx {
                    if let Some(msg) = self.chat_panel.messages.get_mut(idx) {
                        msg.content = self.streaming.thinking_buffer.clone();
                        msg.is_streaming = true;
                    }
                }
            }
            ContentDelta { content } => {
                self.streaming.content_buffer.push_str(&content);
                if let Some(idx) = self.chat_panel.streaming_message_idx {
                    if let Some(msg) = self.chat_panel.messages.get_mut(idx) {
                        msg.content = self.streaming.content_buffer.clone();
                        msg.is_streaming = true;
                    }
                }
            }
            ToolCallStart {
                name,
                id,
                arguments,
            } => {
                self.streaming.active_tool_calls.insert(
                    id.clone(),
                    StreamingToolCall {
                        id: id.clone(),
                        name,
                        arguments: serde_json::to_string(&arguments).unwrap_or_default(),
                        status: ToolCallStreamStatus::Starting,
                        started_at: Instant::now(),
                    },
                );
                // Add to tool log
                self.tool_log.calls.push(ToolCallDisplay {
                    name: self
                        .streaming
                        .active_tool_calls
                        .get(&id)
                        .unwrap()
                        .name
                        .clone(),
                    arguments: serde_json::to_string(&arguments).unwrap_or_default(),
                    result: None,
                    success: false,
                    timestamp: chrono::Local::now().format("%H:%M:%S").to_string(),
                    duration_ms: None,
                });
            }
            ToolCallDelta {
                id,
                arguments_delta,
            } => {
                if let Some(tc) = self.streaming.active_tool_calls.get_mut(&id) {
                    tc.arguments.push_str(&arguments_delta);
                    tc.status = ToolCallStreamStatus::Streaming;
                }
            }
            ToolCallComplete { name, id, result } => {
                let mut duration_ms = None;
                if let Some(tc) = self.streaming.active_tool_calls.get_mut(&id) {
                    tc.status = ToolCallStreamStatus::Completed;
                    duration_ms = Some(tc.started_at.elapsed().as_millis() as u64);
                }
                // Update tool log
                if let Some(call) = self
                    .tool_log
                    .calls
                    .iter_mut()
                    .rev()
                    .find(|c| c.name == name && c.result.is_none())
                {
                    call.result = Some(match &result {
                        crate::tools::ToolResponseType::Text { content, .. } => content.clone(),
                        crate::tools::ToolResponseType::Error { content, .. } => content.clone(),
                        crate::tools::ToolResponseType::Image { content, .. } => content.clone(),
                    });
                    call.success = matches!(result, crate::tools::ToolResponseType::Text { .. });
                    call.duration_ms = duration_ms;
                }
            }
            ToolCallError { name, id, error } => {
                if let Some(tc) = self.streaming.active_tool_calls.get_mut(&id) {
                    tc.status = ToolCallStreamStatus::Failed;
                }
                if let Some(call) = self
                    .tool_log
                    .calls
                    .iter_mut()
                    .rev()
                    .find(|c| c.name == name && c.result.is_none())
                {
                    call.result = Some(error.clone());
                    call.success = false;
                }
            }
            IterationComplete {
                iteration,
                edits_made,
            } => {
                if let Some(meta) = &mut self.session_meta {
                    meta.iterations = iteration;
                    meta.edits_made = edits_made;
                    meta.updated_at = chrono::Local::now().to_rfc3339();
                }
            }
            ContextCondensed { elided, .. } => {
                self.context_budget.elided_count = elided;
            }
            BudgetWarning { .. } => {
                // Could show a warning indicator
            }
            TaskComplete { success, .. } => {
                self.streaming.is_streaming = false;
                self.streaming.thinking_buffer.clear();
                self.streaming.content_buffer.clear();
                self.streaming.active_tool_calls.clear();
                self.chat_panel.streaming_message_idx = None;
                if let Some(meta) = &mut self.session_meta {
                    meta.status = if success {
                        crate::tui::SessionStatus::Completed
                    } else {
                        crate::tui::SessionStatus::Failed
                    };
                    meta.updated_at = chrono::Local::now().to_rfc3339();
                }
            }
            CostUpdate { cost } => {
                self.cost_tracker = cost.clone();
                if let Some(meta) = &mut self.session_meta {
                    meta.total_cost_usd = cost.total_cost_usd;
                }
            }
        }
    }

    fn update_streaming_state(&mut self) {
        // Clean up completed tool calls from streaming state
        self.streaming.active_tool_calls.retain(|_, tc| {
            !matches!(
                tc.status,
                ToolCallStreamStatus::Completed | ToolCallStreamStatus::Failed
            )
        });
    }

    fn update_context_budget(&mut self) {
        // Update from environment or estimation
        if let Ok(window) = std::env::var("LAI_CONTEXT_WINDOW") {
            if let Ok(total) = window.parse::<usize>() {
                self.context_budget.total_tokens = total;
                // Estimate used from message history
                let used: usize = self
                    .chat_panel
                    .messages
                    .iter()
                    .map(|m| m.content.len() / 4) // rough token estimate
                    .sum();
                self.context_budget.used_tokens = used.min(total);
            }
        }
    }

    fn load_git_status(&mut self) -> Result<()> {
        use std::process::Command;
        let output = Command::new("git")
            .args(["status", "--porcelain=v1"])
            .current_dir(&self.project_root)
            .output()?;

        if !output.status.success() {
            return Ok(()); // Not a git repo or error
        }

        let stdout = String::from_utf8_lossy(&output.stdout);
        let mut statuses = Vec::new();

        for line in stdout.lines() {
            if line.len() < 3 {
                continue;
            }
            let staged_char = line.chars().nth(0).unwrap_or(' ');
            let unstaged_char = line.chars().nth(1).unwrap_or(' ');
            let path_str = &line[3..];

            let staged = parse_git_status_char(staged_char);
            let unstaged = parse_git_status_char(unstaged_char);

            if staged == GitStatus::Unmodified && unstaged == GitStatus::Unmodified {
                continue;
            }

            let path = self.project_root.join(path_str);
            let is_binary = is_binary_file(&path);

            statuses.push(GitFileStatus {
                path,
                staged,
                unstaged,
                is_binary,
            });
        }

        self.git_panel.statuses = statuses;
        Ok(())
    }

    fn load_sessions(&mut self) -> Result<()> {
        // Load from memory store directory
        let sessions_dir = self.project_root.join(".lai").join("sessions");
        if !sessions_dir.exists() {
            return Ok(());
        }

        let mut sessions = Vec::new();
        for entry in std::fs::read_dir(sessions_dir)? {
            let entry = entry?;
            let path = entry.path();
            if path.extension().and_then(|s| s.to_str()) == Some("json") {
                if let Ok(content) = std::fs::read_to_string(&path) {
                    if let Ok(meta) = serde_json::from_str::<SessionMeta>(&content) {
                        sessions.push(meta);
                    }
                }
            }
        }

        sessions.sort_by(|a, b| b.updated_at.cmp(&a.updated_at));
        self.sessions = sessions.clone();
        self.session_panel.sessions = sessions;
        Ok(())
    }

    fn handle_key(&mut self, key: KeyEvent) -> Result<bool> {
        // Command palette handling (takes priority when visible)
        if self.command_palette.visible {
            return self.handle_command_palette_key(key);
        }

        // Global shortcuts
        match (key.modifiers, key.code) {
            (KeyModifiers::CONTROL, KeyCode::Char('c')) => return Ok(true), // Exit
            (KeyModifiers::CONTROL, KeyCode::Char('h')) => {
                self.show_help = !self.show_help;
                return Ok(false);
            }
            (_, KeyCode::F(1)) => {
                self.show_help = !self.show_help;
                return Ok(false);
            }
            (KeyModifiers::CONTROL, KeyCode::Char('1')) => {
                self.active_panel = ActivePanel::FileTree;
                return Ok(false);
            }
            (KeyModifiers::CONTROL, KeyCode::Char('2')) => {
                self.active_panel = ActivePanel::Chat;
                return Ok(false);
            }
            (KeyModifiers::CONTROL, KeyCode::Char('3')) => {
                self.active_panel = ActivePanel::Diff;
                return Ok(false);
            }
            (KeyModifiers::CONTROL, KeyCode::Char('4')) => {
                self.active_panel = ActivePanel::ToolLog;
                return Ok(false);
            }
            (KeyModifiers::CONTROL, KeyCode::Char('5')) => {
                self.active_panel = ActivePanel::Git;
                return Ok(false);
            }
            (KeyModifiers::CONTROL, KeyCode::Char('6')) => {
                self.active_panel = ActivePanel::Plan;
                return Ok(false);
            }
            (KeyModifiers::CONTROL, KeyCode::Char('7')) => {
                self.active_panel = ActivePanel::Sessions;
                return Ok(false);
            }
            (_, KeyCode::Tab) => {
                self.agent_mode = self.agent_mode.next();
                return Ok(false);
            }
            // Command palette trigger
            (KeyModifiers::CONTROL, KeyCode::Char('p')) => {
                self.command_palette.visible = true;
                self.command_palette.input.clear();
                self.command_palette.filter();
                return Ok(false);
            }
            // Git blame (Ctrl+B) - global shortcut
            (KeyModifiers::CONTROL, KeyCode::Char('b')) => {
                self.show_git_blame()?;
                return Ok(false);
            }
            // Layout resize shortcuts (Ctrl+Shift+arrows)
            (KeyModifiers::CONTROL | KeyModifiers::SHIFT, KeyCode::Left) => {
                self.resize_left_divider(-2);
                return Ok(false);
            }
            (KeyModifiers::CONTROL | KeyModifiers::SHIFT, KeyCode::Right) => {
                self.resize_left_divider(2);
                return Ok(false);
            }
            (KeyModifiers::CONTROL | KeyModifiers::SHIFT, KeyCode::Up) => {
                self.resize_right_divider(-2);
                return Ok(false);
            }
            (KeyModifiers::CONTROL | KeyModifiers::SHIFT, KeyCode::Down) => {
                self.resize_right_divider(2);
                return Ok(false);
            }
            _ => {}
        }

        // Panel-specific handling
        match self.active_panel {
            ActivePanel::FileTree => self.handle_file_tree_key(key),
            ActivePanel::Chat => self.handle_chat_key(key),
            ActivePanel::Diff => self.handle_diff_key(key),
            ActivePanel::ToolLog => self.handle_tool_log_key(key),
            ActivePanel::Git => self.handle_git_key(key),
            ActivePanel::Plan => self.handle_plan_key(key),
            ActivePanel::Sessions => self.handle_sessions_key(key),
        }
    }

    // Layout resize via mouse drag
    fn handle_mouse(&mut self, mouse: crossterm::event::MouseEvent) -> Result<()> {
        use crossterm::event::{MouseEventKind, MouseButton};

        let area = if let Some(term) = &self.terminal {
            term.size()?
        } else {
            return Ok(());
        };

        let total_width = area.width;
        let left_divider_x = (total_width as f32 * self.layout_ratios[0] as f32 / 100.0) as u16;
        let right_divider_x = left_divider_x + (total_width as f32 * self.layout_ratios[1] as f32 / 100.0) as u16;

        match mouse.kind {
            MouseEventKind::Down(MouseButton::Left) => {
                // Check if clicking on left divider (between tree and main)
                if mouse.column.abs_diff(left_divider_x) <= 1 {
                    self.drag_state = Some(DragState::ResizingLeftDivider);
                }
                // Check if clicking on right divider (between main and right)
                else if mouse.column.abs_diff(right_divider_x) <= 1 {
                    self.drag_state = Some(DragState::ResizingRightDivider);
                }
            }
            MouseEventKind::Drag(MouseButton::Left) => {
                if let Some(drag) = self.drag_state {
                    match drag {
                        DragState::ResizingLeftDivider => {
                            let new_ratio = ((mouse.column as f32 / total_width as f32) * 100.0) as u16;
                            let clamped = new_ratio.clamp(5, 45);
                            if clamped != self.layout_ratios[0] {
                                let diff = clamped as i16 - self.layout_ratios[0] as i16;
                                self.layout_ratios[0] = clamped;
                                self.layout_ratios[1] = (self.layout_ratios[1] as i16 - diff).clamp(30, 80) as u16;
                                // Normalize to 100
                                let sum: u16 = self.layout_ratios.iter().sum();
                                if sum != 100 {
                                    self.layout_ratios[2] = 100 - self.layout_ratios[0] - self.layout_ratios[1];
                                }
                            }
                        }
                        DragState::ResizingRightDivider => {
                            let new_main_width = (mouse.column as i16 - left_divider_x as i16).max(30) as u16;
                            let new_main_ratio = (new_main_width as f32 / total_width as f32 * 100.0) as u16;
                            let clamped = new_main_ratio.clamp(30, 80);
                            if clamped != self.layout_ratios[1] {
                                let diff = clamped as i16 - self.layout_ratios[1] as i16;
                                self.layout_ratios[1] = clamped;
                                self.layout_ratios[2] = (self.layout_ratios[2] as i16 - diff).clamp(10, 50) as u16;
                                // Normalize to 100
                                let sum: u16 = self.layout_ratios.iter().sum();
                                if sum != 100 {
                                    self.layout_ratios[0] = 100 - self.layout_ratios[1] - self.layout_ratios[2];
                                }
                            }
                        }
                    }
                }
            }
            MouseEventKind::Up(MouseButton::Left) => {
                self.drag_state = None;
            }
            _ => {}
        }
        Ok(())
    }

    // Keyboard resize helpers
    fn resize_left_divider(&mut self, delta: i16) {
        let new_left = (self.layout_ratios[0] as i16 + delta).clamp(5, 45) as u16;
        let diff = new_left as i16 - self.layout_ratios[0] as i16;
        self.layout_ratios[0] = new_left;
        self.layout_ratios[1] = (self.layout_ratios[1] as i16 - diff).clamp(30, 80) as u16;
        // Normalize
        let sum: u16 = self.layout_ratios.iter().sum();
        if sum != 100 {
            self.layout_ratios[2] = 100 - self.layout_ratios[0] - self.layout_ratios[1];
        }
    }

    fn resize_right_divider(&mut self, delta: i16) {
        let new_main = (self.layout_ratios[1] as i16 + delta).clamp(30, 80) as u16;
        let diff = new_main as i16 - self.layout_ratios[1] as i16;
        self.layout_ratios[1] = new_main;
        self.layout_ratios[2] = (self.layout_ratios[2] as i16 - diff).clamp(10, 50) as u16;
        // Normalize
        let sum: u16 = self.layout_ratios.iter().sum();
        if sum != 100 {
            self.layout_ratios[0] = 100 - self.layout_ratios[1] - self.layout_ratios[2];
        }
    }

    fn render_divider_indicators(&self, f: &mut ratatui::Frame, area: Rect, drag: DragState) {
        let total_width = area.width;
        let left_divider_x = (total_width as f32 * self.layout_ratios[0] as f32 / 100.0) as u16;
        let right_divider_x = left_divider_x + (total_width as f32 * self.layout_ratios[1] as f32 / 100.0) as u16;

        let indicator_style = Style::default()
            .fg(Color::Yellow)
            .add_modifier(Modifier::BOLD);

        match drag {
            DragState::ResizingLeftDivider => {
                // Highlight left divider
                for y in area.y..area.y + area.height - 1 {
                    f.buffer_mut().set_string(
                        left_divider_x,
                        y,
                        "▌",
                        indicator_style,
                    );
                }
            }
            DragState::ResizingRightDivider => {
                // Highlight right divider
                for y in area.y..area.y + area.height - 1 {
                    f.buffer_mut().set_string(
                        right_divider_x,
                        y,
                        "▌",
                        indicator_style,
                    );
                }
            }
        }
    }

    fn handle_file_tree_key(&mut self, key: KeyEvent) -> Result<bool> {
        match (key.modifiers, key.code) {
            // Vim-style navigation
            (_, KeyCode::Char('j')) => self.file_tree_next(),
            (_, KeyCode::Char('k')) => self.file_tree_prev(),
            (_, KeyCode::Char('g')) => self.file_tree_first(),
            (_, KeyCode::Char('G')) => self.file_tree_last(),
            (KeyModifiers::CONTROL, KeyCode::Char('u')) => self.file_tree_page_up(),
            (KeyModifiers::CONTROL, KeyCode::Char('d')) => self.file_tree_page_down(),
            // Standard keys
            (_, KeyCode::Up) => self.file_tree_prev(),
            (_, KeyCode::Down) => self.file_tree_next(),
            (_, KeyCode::Left) => self.file_tree_collapse(),
            (_, KeyCode::Right) => self.file_tree_expand(),
            (_, KeyCode::Enter) => self.file_tree_open(),
            (_, KeyCode::PageUp) => self.file_tree_page_up(),
            (_, KeyCode::PageDown) => self.file_tree_page_down(),
            _ => {}
        }
        Ok(false)
    }

    fn handle_command_palette_key(&mut self, key: KeyEvent) -> Result<bool> {
        match key.code {
            KeyCode::Esc => {
                self.command_palette.visible = false;
                self.command_palette.input.clear();
                self.command_palette.filter();
                return Ok(false);
            }
            KeyCode::Enter => {
                if let Some(action) = self.command_palette.execute_selected() {
                    self.execute_command_palette_action(action)?;
                }
                self.command_palette.visible = false;
                self.command_palette.input.clear();
                self.command_palette.filter();
                return Ok(false);
            }
            KeyCode::Up => {
                self.command_palette.select_prev();
                return Ok(false);
            }
            KeyCode::Down => {
                self.command_palette.select_next();
                return Ok(false);
            }
            KeyCode::Char(c) => {
                self.command_palette.input.push(c);
                self.command_palette.filter();
                return Ok(false);
            }
            KeyCode::Backspace => {
                self.command_palette.input.pop();
                self.command_palette.filter();
                return Ok(false);
            }
            _ => {}
        }
        Ok(false)
    }

    fn execute_command_palette_action(&mut self, action: CommandAction) -> Result<bool> {
        match action {
            CommandAction::NewSession => {
                self.sessions_new()?;
            }
            CommandAction::OpenFile => {
                // Open file in editor - for now switch to file tree
                self.active_panel = ActivePanel::FileTree;
            }
            CommandAction::RunTests => {
                // Run tests - would need to integrate with auto mode
                // For now, show a message
                self.chat_panel.messages.push(ChatMessage {
                    role: "system".to_string(),
                    content: "Test running not yet integrated in TUI. Use `lai auto --verify` in terminal.".to_string(),
                    tool_calls: None,
                    timestamp: chrono::Local::now().format("%H:%M:%S").to_string(),
                    is_streaming: false,
                });
            }
            CommandAction::TogglePlanAct => {
                self.agent_mode = self.agent_mode.next();
            }
            CommandAction::ToggleLayout => {
                self.layout_mode = match self.layout_mode {
                    LayoutMode::ThreePane => LayoutMode::TwoPaneMain,
                    LayoutMode::TwoPaneMain => LayoutMode::TwoPaneRight,
                    LayoutMode::TwoPaneRight => LayoutMode::FullMain,
                    LayoutMode::FullMain => LayoutMode::ThreePane,
                };
            }
            CommandAction::ShowHelp => {
                self.show_help = !self.show_help;
            }
            CommandAction::ShowGitDiff => {
                self.active_panel = ActivePanel::Git;
            }
            CommandAction::ShowGitBlame => {
                self.show_git_blame()?;
            }
            CommandAction::RunBenchmark => {
                self.chat_panel.messages.push(ChatMessage {
                    role: "system".to_string(),
                    content:
                        "Benchmark running not yet integrated in TUI. Use `lai bench` in terminal."
                            .to_string(),
                    tool_calls: None,
                    timestamp: chrono::Local::now().format("%H:%M:%S").to_string(),
                    is_streaming: false,
                });
            }
            CommandAction::ValidateCode => {
                self.chat_panel.messages.push(ChatMessage {
                    role: "system".to_string(),
                    content: "Validation not yet integrated in TUI. Use `lai verify` in terminal."
                        .to_string(),
                    tool_calls: None,
                    timestamp: chrono::Local::now().format("%H:%M:%S").to_string(),
                    is_streaming: false,
                });
            }
            CommandAction::RepairCode => {
                self.chat_panel.messages.push(ChatMessage {
                    role: "system".to_string(),
                    content: "Repair not yet integrated in TUI. Use `lai repair` in terminal."
                        .to_string(),
                    tool_calls: None,
                    timestamp: chrono::Local::now().format("%H:%M:%S").to_string(),
                    is_streaming: false,
                });
            }
            CommandAction::DiagnoseError => {
                self.chat_panel.messages.push(ChatMessage {
                    role: "system".to_string(),
                    content: "Diagnose not yet integrated in TUI. Use `lai diagnose` in terminal."
                        .to_string(),
                    tool_calls: None,
                    timestamp: chrono::Local::now().format("%H:%M:%S").to_string(),
                    is_streaming: false,
                });
            }
            CommandAction::CreateCheckpoint => {
                self.chat_panel.messages.push(ChatMessage {
                    role: "system".to_string(),
                    content: "Checkpoint creation not yet integrated in TUI. Use `lai checkpoint create` in terminal.".to_string(),
                    tool_calls: None,
                    timestamp: chrono::Local::now().format("%H:%M:%S").to_string(),
                    is_streaming: false,
                });
            }
            CommandAction::RollbackCheckpoint => {
                self.chat_panel.messages.push(ChatMessage {
                    role: "system".to_string(),
                    content: "Rollback not yet integrated in TUI. Use `lai checkpoint rollback` in terminal.".to_string(),
                    tool_calls: None,
                    timestamp: chrono::Local::now().format("%H:%M:%S").to_string(),
                    is_streaming: false,
                });
            }
            CommandAction::OpenSettings => {
                self.chat_panel.messages.push(ChatMessage {
                    role: "system".to_string(),
                    content: "Settings panel not yet implemented.".to_string(),
                    tool_calls: None,
                    timestamp: chrono::Local::now().format("%H:%M:%S").to_string(),
                    is_streaming: false,
                });
            }
            CommandAction::SessionsList => {
                self.active_panel = ActivePanel::Sessions;
            }
            CommandAction::ForkSession => {
                self.sessions_new()?;
            }
            CommandAction::RunSpecialistPipeline => {
                self.chat_panel.messages.push(ChatMessage {
                    role: "system".to_string(),
                    content: "Specialist pipeline: use `lai specialist pipeline` in terminal for full train→quantize→validate.".to_string(),
                    tool_calls: None,
                    timestamp: chrono::Local::now().format("%H:%M:%S").to_string(),
                    is_streaming: false,
                });
            }
            CommandAction::RunSweBench => {
                self.chat_panel.messages.push(ChatMessage {
                    role: "system".to_string(),
                    content: "SWE-bench: use `lai bench-swe` in terminal for evaluation."
                        .to_string(),
                    tool_calls: None,
                    timestamp: chrono::Local::now().format("%H:%M:%S").to_string(),
                    is_streaming: false,
                });
            }
            CommandAction::MeasureModel => {
                self.chat_panel.messages.push(ChatMessage {
                    role: "system".to_string(),
                    content: "Measure model: use `lai measure <model> --class <class> --n <n>` in terminal.".to_string(),
                    tool_calls: None,
                    timestamp: chrono::Local::now().format("%H:%M:%S").to_string(),
                    is_streaming: false,
                });
            }
            CommandAction::Quit => {
                return Ok(true); // Signal to exit
            }
        }
        Ok(false)
    }

    fn handle_chat_key(&mut self, key: KeyEvent) -> Result<bool> {
        if self.chat_panel.input_mode {
            match key.code {
                KeyCode::Enter => {
                    if !self.chat_panel.input_buffer.trim().is_empty() {
                        self.send_chat_message()?;
                    }
                    self.chat_panel.input_mode = false;
                }
                KeyCode::Esc => {
                    self.chat_panel.input_mode = false;
                }
                KeyCode::Backspace => {
                    self.chat_panel.input_buffer.pop();
                }
                KeyCode::Char(c) => {
                    self.chat_panel.input_buffer.push(c);
                }
                _ => {}
            }
        } else {
            match (key.modifiers, key.code) {
                // Vim-style navigation
                (_, KeyCode::Char('j')) => self.chat_scroll_down(),
                (_, KeyCode::Char('k')) => self.chat_scroll_up(),
                (_, KeyCode::Char('g')) => self.chat_scroll_top(),
                (_, KeyCode::Char('G')) => self.chat_scroll_bottom(),
                (KeyModifiers::CONTROL, KeyCode::Char('u')) => self.chat_page_up(),
                (KeyModifiers::CONTROL, KeyCode::Char('d')) => self.chat_page_down(),
                // Search
                (_, KeyCode::Char('/')) => self.chat_start_search(),
                (_, KeyCode::Char('n')) => self.chat_search_next(),
                (_, KeyCode::Char('N')) => self.chat_search_prev(),
                // Enter insert mode
                (_, KeyCode::Char('i')) => {
                    self.chat_panel.input_mode = true;
                }
                // Standard keys
                (_, KeyCode::Up) => self.chat_scroll_up(),
                (_, KeyCode::Down) => self.chat_scroll_down(),
                (_, KeyCode::PageUp) => self.chat_page_up(),
                (_, KeyCode::PageDown) => self.chat_page_down(),
                _ => {}
            }
        }
        Ok(false)
    }

    fn handle_diff_key(&mut self, key: KeyEvent) -> Result<bool> {
        match (key.modifiers, key.code) {
            // Vim-style navigation
            (_, KeyCode::Char('j')) => self.diff_next(),
            (_, KeyCode::Char('k')) => self.diff_prev(),
            (_, KeyCode::Char('g')) => self.diff_scroll_top(),
            (_, KeyCode::Char('G')) => self.diff_scroll_bottom(),
            (KeyModifiers::CONTROL, KeyCode::Char('u')) => self.diff_page_up(),
            (KeyModifiers::CONTROL, KeyCode::Char('d')) => self.diff_page_down(),
            // Standard keys
            (_, KeyCode::Up) => self.diff_prev(),
            (_, KeyCode::Down) => self.diff_next(),
            (_, KeyCode::Left) => self.diff_prev_file(),
            (_, KeyCode::Right) => self.diff_next_file(),
            (_, KeyCode::PageUp) => self.diff_page_up(),
            (_, KeyCode::PageDown) => self.diff_page_down(),
            _ => {}
        }
        Ok(false)
    }

    fn handle_tool_log_key(&mut self, key: KeyEvent) -> Result<bool> {
        match (key.modifiers, key.code) {
            // Vim-style navigation
            (_, KeyCode::Char('j')) => self.tool_log_next(),
            (_, KeyCode::Char('k')) => self.tool_log_prev(),
            (_, KeyCode::Char('g')) => self.tool_log_scroll_top(),
            (_, KeyCode::Char('G')) => self.tool_log_scroll_bottom(),
            (KeyModifiers::CONTROL, KeyCode::Char('u')) => self.tool_log_page_up(),
            (KeyModifiers::CONTROL, KeyCode::Char('d')) => self.tool_log_page_down(),
            // Standard keys
            (_, KeyCode::Up) => self.tool_log_prev(),
            (_, KeyCode::Down) => self.tool_log_next(),
            (_, KeyCode::PageUp) => self.tool_log_page_up(),
            (_, KeyCode::PageDown) => self.tool_log_page_down(),
            _ => {}
        }
        Ok(false)
    }

    // Navigation helpers
    fn file_tree_prev(&mut self) {
        let i = self.file_tree.list_state.selected().unwrap_or(0);
        if i > 0 {
            self.file_tree.list_state.select(Some(i - 1));
        }
    }

    fn file_tree_next(&mut self) {
        let i = self.file_tree.list_state.selected().unwrap_or(0);
        if i + 1 < self.file_tree.flat_nodes.len() {
            self.file_tree.list_state.select(Some(i + 1));
        }
    }

    fn file_tree_collapse(&mut self) {
        if let Some(i) = self.file_tree.list_state.selected() {
            if let Some((node, _)) = self.file_tree.flat_nodes.get_mut(i) {
                if node.is_dir && node.expanded {
                    node.expanded = false;
                    self.flatten_tree();
                }
            }
        }
    }

    fn file_tree_expand(&mut self) {
        if let Some(i) = self.file_tree.list_state.selected() {
            if let Some((node, _)) = self.file_tree.flat_nodes.get_mut(i) {
                if node.is_dir && !node.expanded {
                    node.expanded = true;
                    self.flatten_tree();
                }
            }
        }
    }

    fn file_tree_open(&mut self) {
        if let Some(i) = self.file_tree.list_state.selected() {
            if let Some((node, _)) = self.file_tree.flat_nodes.get(i) {
                if !node.is_dir {
                    // Load file content into diff viewer or chat
                    let _ = std::fs::read_to_string(&node.path);
                    // Could show in diff viewer or send to chat
                }
            }
        }
    }

    fn file_tree_first(&mut self) {
        if !self.file_tree.flat_nodes.is_empty() {
            self.file_tree.list_state.select(Some(0));
        }
    }

    fn file_tree_last(&mut self) {
        if !self.file_tree.flat_nodes.is_empty() {
            self.file_tree.list_state.select(Some(self.file_tree.flat_nodes.len() - 1));
        }
    }

    fn file_tree_page_up(&mut self) {
        let i = self.file_tree.list_state.selected().unwrap_or(0);
        if i >= 10 {
            self.file_tree.list_state.select(Some(i - 10));
        } else {
            self.file_tree.list_state.select(Some(0));
        }
    }

    fn file_tree_page_down(&mut self) {
        let i = self.file_tree.list_state.selected().unwrap_or(0);
        let new_i = (i + 10).min(self.file_tree.flat_nodes.len().saturating_sub(1));
        self.file_tree.list_state.select(Some(new_i));
    }

    fn chat_scroll_up(&mut self) {
        if self.chat_panel.scroll_offset > 0 {
            self.chat_panel.scroll_offset -= 1;
        }
    }

    fn chat_scroll_down(&mut self) {
        self.chat_panel.scroll_offset += 1;
    }

    fn chat_page_up(&mut self) {
        self.chat_panel.scroll_offset = self.chat_panel.scroll_offset.saturating_sub(10);
    }

    fn chat_page_down(&mut self) {
        self.chat_panel.scroll_offset += 10;
    }

    fn chat_scroll_top(&mut self) {
        self.chat_panel.scroll_offset = 0;
    }

    fn chat_scroll_bottom(&mut self) {
        self.chat_panel.scroll_offset = self.chat_panel.messages.len().saturating_sub(1);
    }

    fn chat_start_search(&mut self) {
        // Enter search mode - for now just toggle a flag
        // In a full implementation, this would show a search input at the bottom
        self.chat_panel.input_mode = true;
        self.chat_panel.input_buffer.clear();
        self.chat_panel.input_buffer.push('/');
    }

    fn chat_search_next(&mut self) {
        // Search forward for the last search term
        // Simplified: just scroll down for now
        self.chat_scroll_down();
    }

    fn chat_search_prev(&mut self) {
        // Search backward for the last search term
        // Simplified: just scroll up for now
        self.chat_scroll_up();
    }

    fn diff_prev(&mut self) {
        if self.diff_viewer.scroll_offset > 0 {
            self.diff_viewer.scroll_offset -= 1;
        }
    }

    fn diff_next(&mut self) {
        self.diff_viewer.scroll_offset += 1;
    }

    fn diff_prev_file(&mut self) {
        if self.diff_viewer.selected_diff > 0 {
            self.diff_viewer.selected_diff -= 1;
            self.diff_viewer.scroll_offset = 0;
        }
    }

    fn diff_next_file(&mut self) {
        if self.diff_viewer.selected_diff + 1 < self.diff_viewer.diffs.len() {
            self.diff_viewer.selected_diff += 1;
            self.diff_viewer.scroll_offset = 0;
        }
    }

    fn diff_page_up(&mut self) {
        self.diff_viewer.scroll_offset = self.diff_viewer.scroll_offset.saturating_sub(20);
    }

    fn diff_page_down(&mut self) {
        self.diff_viewer.scroll_offset += 20;
    }

    fn diff_scroll_top(&mut self) {
        self.diff_viewer.scroll_offset = 0;
    }

    fn diff_scroll_bottom(&mut self) {
        // Approximate bottom - set to a large value that will be clamped
        self.diff_viewer.scroll_offset = 10000;
    }

    fn tool_log_prev(&mut self) {
        let i = self.tool_log.list_state.selected().unwrap_or(0);
        if i > 0 {
            self.tool_log.list_state.select(Some(i - 1));
        }
    }

    fn tool_log_next(&mut self) {
        let i = self.tool_log.list_state.selected().unwrap_or(0);
        if i + 1 < self.tool_log.calls.len() {
            self.tool_log.list_state.select(Some(i + 1));
        }
    }

    fn tool_log_page_up(&mut self) {
        self.tool_log.scroll_offset = self.tool_log.scroll_offset.saturating_sub(10);
    }

    fn tool_log_page_down(&mut self) {
        self.tool_log.scroll_offset += 10;
    }

    fn tool_log_scroll_top(&mut self) {
        self.tool_log.scroll_offset = 0;
    }

    fn tool_log_scroll_bottom(&mut self) {
        self.tool_log.scroll_offset = 10000;
    }

    // Git panel handlers
    fn handle_git_key(&mut self, key: KeyEvent) -> Result<bool> {
        match (key.modifiers, key.code) {
            // Vim-style navigation
            (_, KeyCode::Char('j')) => { self.git_next()?; Ok(false) }
            (_, KeyCode::Char('k')) => { self.git_prev()?; Ok(false) }
            (_, KeyCode::Char('g')) => { self.git_first()?; Ok(false) }
            (_, KeyCode::Char('G')) => { self.git_last()?; Ok(false) }
            (KeyModifiers::CONTROL, KeyCode::Char('u')) => { self.git_page_up()?; Ok(false) }
            (KeyModifiers::CONTROL, KeyCode::Char('d')) => { self.git_page_down()?; Ok(false) }
            // Standard keys
            (_, KeyCode::Up) => { self.git_prev()?; Ok(false) }
            (_, KeyCode::Down) => { self.git_next()?; Ok(false) }
            (_, KeyCode::Left) => { self.git_diff_prev()?; Ok(false) }
            (_, KeyCode::Right) => { self.git_diff_next()?; Ok(false) }
            (_, KeyCode::PageUp) => { self.git_page_up()?; Ok(false) }
            (_, KeyCode::PageDown) => { self.git_page_down()?; Ok(false) }
            // Actions
            (_, KeyCode::Char('s')) => {
                self.git_panel.diff_view = match self.git_panel.diff_view {
                    GitDiffView::Unstaged => GitDiffView::Staged,
                    GitDiffView::Staged => GitDiffView::Both,
                    GitDiffView::Both => GitDiffView::Unstaged,
                };
                self.git_panel.diff_scroll = 0;
                Ok(false)
            }
            (_, KeyCode::Char('d')) => {
                self.git_panel.show_staged = !self.git_panel.show_staged;
                Ok(false)
            }
            (_, KeyCode::Enter) => { self.git_stage_file()?; Ok(false) }
            (_, KeyCode::Char('u')) => { self.git_undo_file()?; Ok(false) }
            (_, KeyCode::Char('U')) => { self.git_rollback_file()?; Ok(false) }
            (_, KeyCode::Char('x')) => { self.git_unstage_file()?; Ok(false) }
            (_, KeyCode::Char('b')) => { self.show_git_blame()?; Ok(false) }
            _ => Ok(false),
        }
    }

    fn git_prev(&mut self) -> Result<bool> {
        let i = self.git_panel.list_state.selected().unwrap_or(0);
        if i > 0 {
            self.git_panel.list_state.select(Some(i - 1));
            self.git_panel.diff_scroll = 0;
        }
        Ok(false)
    }

    fn git_next(&mut self) -> Result<bool> {
        let i = self.git_panel.list_state.selected().unwrap_or(0);
        if i + 1 < self.git_panel.statuses.len() {
            self.git_panel.list_state.select(Some(i + 1));
            self.git_panel.diff_scroll = 0;
        }
        Ok(false)
    }

    fn git_diff_prev(&mut self) -> Result<bool> {
        if self.git_panel.diff_scroll > 0 {
            self.git_panel.diff_scroll -= 1;
        }
        Ok(false)
    }

    fn git_diff_next(&mut self) -> Result<bool> {
        self.git_panel.diff_scroll += 1;
        Ok(false)
    }

    fn git_page_up(&mut self) -> Result<bool> {
        self.git_panel.diff_scroll = self.git_panel.diff_scroll.saturating_sub(20);
        Ok(false)
    }

    fn git_page_down(&mut self) -> Result<bool> {
        self.git_panel.diff_scroll += 20;
        Ok(false)
    }

    fn git_first(&mut self) -> Result<bool> {
        if !self.git_panel.statuses.is_empty() {
            self.git_panel.list_state.select(Some(0));
            self.git_panel.diff_scroll = 0;
        }
        Ok(false)
    }

    fn git_last(&mut self) -> Result<bool> {
        if !self.git_panel.statuses.is_empty() {
            self.git_panel.list_state.select(Some(self.git_panel.statuses.len() - 1));
            self.git_panel.diff_scroll = 0;
        }
        Ok(false)
    }

    fn show_git_blame(&mut self) -> Result<bool> {
        if let Some(status) = self.git_panel.statuses.get(self.git_panel.selected_file) {
            // Get the file path
            let file_path = &status.path;
            // Run git blame and display in diff viewer or a new panel
            use std::process::Command;
            let output = Command::new("git")
                .args(["blame", "-L", "1,50", &file_path.to_string_lossy()])
                .current_dir(&self.project_root)
                .output()?;
            if output.status.success() {
                let blame_text = String::from_utf8_lossy(&output.stdout);
                // For now, add to chat panel as a system message
                self.chat_panel.messages.push(ChatMessage {
                    role: "system".to_string(),
                    content: format!("Git blame for {}:\n{}", file_path.display(), blame_text),
                    tool_calls: None,
                    timestamp: chrono::Local::now().format("%H:%M:%S").to_string(),
                    is_streaming: false,
                });
            }
        }
        Ok(false)
    }

    fn git_stage_file(&mut self) -> Result<()> {
        if let Some(status) = self.git_panel.statuses.get(self.git_panel.selected_file) {
            use std::process::Command;
            Command::new("git")
                .args(["add", &status.path.to_string_lossy()])
                .current_dir(&self.project_root)
                .status()?;
            self.load_git_status().ok();
        }
        Ok(())
    }

    fn git_unstage_file(&mut self) -> Result<()> {
        if let Some(status) = self.git_panel.statuses.get(self.git_panel.selected_file) {
            use std::process::Command;
            Command::new("git")
                .args(["reset", "HEAD", &status.path.to_string_lossy()])
                .current_dir(&self.project_root)
                .status()?;
            self.load_git_status().ok();
        }
        Ok(())
    }

    fn git_undo_file(&mut self) -> Result<()> {
        // git reset HEAD~1 (soft) — undo last commit but keep changes unstaged
        use std::process::Command;
        Command::new("git")
            .args(["reset", "--soft", "HEAD~1"])
            .current_dir(&self.project_root)
            .status()?;
        self.load_git_status().ok();
        Ok(())
    }

    fn git_rollback_file(&mut self) -> Result<()> {
        // git reset --hard HEAD~1 — discard last commit AND changes
        use std::process::Command;
        Command::new("git")
            .args(["reset", "--hard", "HEAD~1"])
            .current_dir(&self.project_root)
            .status()?;
        self.load_git_status().ok();
        Ok(())
    }

    fn git_commit(&mut self) -> Result<()> {
        // In a real implementation, this would open a commit message input
        use std::process::Command;
        Command::new("git")
            .args(["commit", "-m", "lai: auto commit"])
            .current_dir(&self.project_root)
            .status()?;
        self.load_git_status().ok();
        Ok(())
    }

    // Plan panel handlers
    fn handle_plan_key(&mut self, key: KeyEvent) -> Result<bool> {
        match key.code {
            KeyCode::Up => self.plan_prev(),
            KeyCode::Down => self.plan_next(),
            KeyCode::Enter => self.plan_toggle_step(),
            KeyCode::Char('a') => {
                self.agent_mode = AgentMode::Build;
            }
            KeyCode::Char('p') => {
                self.agent_mode = AgentMode::Plan;
            }
            KeyCode::Char('n') => self.plan_new_step(),
            KeyCode::Char('d') => self.plan_delete_step(),
            KeyCode::PageUp => self.plan_page_up(),
            KeyCode::PageDown => self.plan_page_down(),
            _ => {}
        }
        Ok(false)
    }

    fn plan_prev(&mut self) {
        let i = self.plan_panel.list_state.selected().unwrap_or(0);
        if i > 0 {
            self.plan_panel.list_state.select(Some(i - 1));
        }
    }

    fn plan_next(&mut self) {
        let i = self.plan_panel.list_state.selected().unwrap_or(0);
        if i + 1 < self.plan_panel.steps.len() {
            self.plan_panel.list_state.select(Some(i + 1));
        }
    }

    fn plan_page_up(&mut self) {
        self.plan_panel.scroll_offset = self.plan_panel.scroll_offset.saturating_sub(10);
    }

    fn plan_page_down(&mut self) {
        self.plan_panel.scroll_offset += 10;
    }

    fn plan_toggle_step(&mut self) {
        if let Some(step) = self.plan_panel.steps.get_mut(self.plan_panel.selected_step) {
            step.status = match step.status {
                PlanStepStatus::Pending => PlanStepStatus::InProgress,
                PlanStepStatus::InProgress => PlanStepStatus::Completed,
                PlanStepStatus::Completed => PlanStepStatus::Pending,
                _ => PlanStepStatus::Pending,
            };
        }
    }

    fn plan_new_step(&mut self) {
        self.plan_panel.steps.push(PlanStep {
            id: Uuid::new_v4().to_string(),
            description: "New step".to_string(),
            status: PlanStepStatus::Pending,
            tool_calls: Vec::new(),
            result: None,
        });
    }

    fn plan_delete_step(&mut self) {
        if !self.plan_panel.steps.is_empty() {
            self.plan_panel.steps.remove(
                self.plan_panel
                    .selected_step
                    .min(self.plan_panel.steps.len() - 1),
            );
            if self.plan_panel.selected_step > 0 {
                self.plan_panel.selected_step -= 1;
            }
        }
    }

    // Sessions panel handlers
    fn handle_sessions_key(&mut self, key: KeyEvent) -> Result<bool> {
        match (key.modifiers, key.code) {
            // Vim-style navigation
            (_, KeyCode::Char('j')) => { self.sessions_next()?; Ok(false) }
            (_, KeyCode::Char('k')) => { self.sessions_prev()?; Ok(false) }
            (_, KeyCode::Char('g')) => { self.sessions_go_top()?; Ok(false) }
            (_, KeyCode::Char('G')) => { self.sessions_go_bottom()?; Ok(false) }
            (KeyModifiers::CONTROL, KeyCode::Char('u')) => { self.sessions_page_up()?; Ok(false) }
            (KeyModifiers::CONTROL, KeyCode::Char('d')) => { self.sessions_page_down()?; Ok(false) }
            // Standard keys
            (_, KeyCode::Up) => { self.sessions_prev()?; Ok(false) }
            (_, KeyCode::Down) => { self.sessions_next()?; Ok(false) }
            (_, KeyCode::Enter) => { self.sessions_load()?; Ok(false) }
            (_, KeyCode::PageUp) => { self.sessions_page_up()?; Ok(false) }
            (_, KeyCode::PageDown) => { self.sessions_page_down()?; Ok(false) }
            (_, KeyCode::Home) => { self.sessions_go_top()?; Ok(false) }
            (_, KeyCode::End) => { self.sessions_go_bottom()?; Ok(false) }
            // Actions
            (_, KeyCode::Char('d')) => { self.sessions_delete()?; Ok(false) }
            (_, KeyCode::Char('n')) => { self.sessions_new()?; Ok(false) }
            (_, KeyCode::Char('f')) => { self.sessions_fork()?; Ok(false) }
            _ => Ok(false),
        }
    }

    fn sessions_prev(&mut self) -> Result<bool> {
        let i = self.session_panel.list_state.selected().unwrap_or(0);
        if i > 0 {
            self.session_panel.list_state.select(Some(i - 1));
        }
        Ok(false)
    }

    fn sessions_next(&mut self) -> Result<bool> {
        let i = self.session_panel.list_state.selected().unwrap_or(0);
        if i + 1 < self.session_panel.sessions.len() {
            self.session_panel.list_state.select(Some(i + 1));
        }
        Ok(false)
    }

    fn sessions_page_up(&mut self) -> Result<bool> {
        self.session_panel.scroll_offset = self.session_panel.scroll_offset.saturating_sub(10);
        Ok(false)
    }

    fn sessions_page_down(&mut self) -> Result<bool> {
        self.session_panel.scroll_offset += 10;
        Ok(false)
    }

    fn sessions_load(&mut self) -> Result<()> {
        if let Some(session) = self
            .session_panel
            .sessions
            .get(self.session_panel.selected_session)
        {
            // Load session - in real implementation, this would restore the session state
            self.session_meta = Some(session.clone());
            // Switch to chat panel to continue
            self.active_panel = ActivePanel::Chat;
        }
        Ok(())
    }

    fn sessions_delete(&mut self) -> Result<()> {
        if let Some(session) = self
            .session_panel
            .sessions
            .get(self.session_panel.selected_session)
        {
            let sessions_dir = self.project_root.join(".lai").join("sessions");
            let path = sessions_dir.join(format!("{}.json", session.id));
            std::fs::remove_file(path).ok();
            self.load_sessions().ok();
        }
        Ok(())
    }

    fn sessions_new(&mut self) -> Result<()> {
        // Start a new session
        self.session_meta = Some(SessionMeta {
            id: Uuid::new_v4().to_string(),
            task: String::new(),
            model: String::new(),
            created_at: chrono::Local::now().to_rfc3339(),
            updated_at: chrono::Local::now().to_rfc3339(),
            iterations: 0,
            edits_made: 0,
            total_cost_usd: 0.0,
            status: SessionStatus::Active,
        });
        Ok(())
    }

    fn sessions_fork(&mut self) -> Result<()> {
        if let Some(session) = self.session_panel.sessions.get(self.session_panel.selected_session) {
            // Fork the session: copy its state and create a new session
            let forked_session = SessionMeta {
                id: Uuid::new_v4().to_string(),
                task: format!("{} (fork)", session.task),
                model: session.model.clone(),
                created_at: chrono::Local::now().to_rfc3339(),
                updated_at: chrono::Local::now().to_rfc3339(),
                iterations: session.iterations,
                edits_made: session.edits_made,
                total_cost_usd: session.total_cost_usd,
                status: SessionStatus::Active,
            };
            let worktree_id = forked_session.id[..8].to_string();
            self.session_meta = Some(forked_session);
            // Also create a git worktree for the fork
            use std::process::Command;
            let worktree_name = format!("fork-{}", worktree_id);
            let _ = Command::new("git")
                .args(["worktree", "add", &worktree_name])
                .current_dir(&self.project_root)
                .status();
            self.load_sessions().ok();
        }
        Ok(())
    }

    fn sessions_go_top(&mut self) -> Result<bool> {
        self.session_panel.list_state.select(Some(0));
        Ok(false)
    }

    fn sessions_go_bottom(&mut self) -> Result<bool> {
        let len = self.session_panel.sessions.len();
        if len > 0 {
            self.session_panel.list_state.select(Some(len - 1));
        }
        Ok(false)
    }

    fn send_chat_message(&mut self) -> Result<()> {
        let msg = self.chat_panel.input_buffer.trim().to_string();
        if msg.is_empty() {
            return Ok(());
        }

        self.chat_panel.messages.push(ChatMessage {
            role: "user".to_string(),
            content: msg.clone(),
            tool_calls: None,
            timestamp: chrono::Local::now().format("%H:%M:%S").to_string(),
            is_streaming: false,
        });

        self.chat_panel.input_buffer.clear();
        self.chat_panel.scroll_offset = self.chat_panel.messages.len().saturating_sub(1);

        // Here you would send to the LLM and get response
        // For now, just echo
        self.chat_panel.messages.push(ChatMessage {
            role: "assistant".to_string(),
            content: format!("Echo: {}", msg),
            tool_calls: None,
            timestamp: chrono::Local::now().format("%H:%M:%S").to_string(),
            is_streaming: false,
        });

        Ok(())
    }

    // ==================== RENDERING ====================

    fn render(&mut self, f: &mut ratatui::Frame) {
        let area = f.area();

        if self.show_help {
            self.render_help(f, area);
            return;
        }

        // Use layout_ratios for resizable panels
        let main_chunks = Layout::default()
            .direction(Direction::Horizontal)
            .constraints([
                Constraint::Percentage(self.layout_ratios[0]), // File tree
                Constraint::Percentage(self.layout_ratios[1]), // Chat or Diff
                Constraint::Percentage(self.layout_ratios[2]), // Tool log
            ])
            .split(area);

        // File tree panel
        self.render_file_tree(f, main_chunks[0]);

        // Main content (chat or diff)
        match self.active_panel {
            ActivePanel::Chat => self.render_chat(f, main_chunks[1]),
            ActivePanel::Diff => self.render_diff(f, main_chunks[1]),
            ActivePanel::Git => self.render_git(f, main_chunks[1]),
            ActivePanel::Plan => self.render_plan(f, main_chunks[1]),
            ActivePanel::Sessions => self.render_sessions(f, main_chunks[1]),
            _ => self.render_chat(f, main_chunks[1]),
        }

        // Tool log panel
        if self.active_panel != ActivePanel::Sessions {
            self.render_tool_log(f, main_chunks[2]);
        }

        // Draw divider lines for visual feedback during resize
        if let Some(drag) = self.drag_state {
            self.render_divider_indicators(f, area, drag);
        }

        // Status bar at bottom
        let status_area = Rect {
            x: area.x,
            y: area.y + area.height - 1,
            width: area.width,
            height: 1,
        };
        self.render_status_bar(f, status_area);
    }

    fn render_file_tree(&mut self, f: &mut ratatui::Frame, area: Rect) {
        let items: Vec<ListItem> = self
            .file_tree
            .flat_nodes
            .iter()
            .map(|(node, _)| {
                let indent = "  ".repeat(node.depth);
                let icon = if node.is_dir {
                    if node.expanded {
                        "📂"
                    } else {
                        "📁"
                    }
                } else {
                    "📄"
                };
                let style = if node.is_dir {
                    Style::default()
                        .fg(Color::Blue)
                        .add_modifier(Modifier::BOLD)
                } else {
                    Style::default().fg(Color::White)
                };

                ListItem::new(Line::from(vec![
                    Span::styled(
                        format!("{} {} ", indent, icon),
                        Style::default().fg(Color::Gray),
                    ),
                    Span::styled(node.name.clone(), style),
                ]))
            })
            .collect();

        let title = if self.active_panel == ActivePanel::FileTree {
            "📁 Archivos [ACTIVO] "
        } else {
            "📁 Archivos "
        };

        let list = List::new(items)
            .block(
                Block::default()
                    .borders(Borders::ALL)
                    .title(title)
                    .border_style(if self.active_panel == ActivePanel::FileTree {
                        Style::default().fg(Color::Cyan)
                    } else {
                        Style::default().fg(Color::Gray)
                    }),
            )
            .highlight_style(
                Style::default()
                    .bg(Color::Blue)
                    .fg(Color::White)
                    .add_modifier(Modifier::BOLD),
            )
            .highlight_symbol("► ");

        f.render_stateful_widget(list, area, &mut self.file_tree.list_state);
    }

    fn render_chat(&mut self, f: &mut ratatui::Frame, area: Rect) {
        let chunks = Layout::default()
            .direction(Direction::Vertical)
            .constraints([
                Constraint::Min(10),   // Messages
                Constraint::Length(3), // Input
            ])
            .split(area);

        // Messages
        let messages: Vec<ListItem> = self
            .chat_panel
            .messages
            .iter()
            .rev()
            .map(|msg| {
                let role_color = match msg.role.as_str() {
                    "user" => Color::Green,
                    "assistant" => Color::Cyan,
                    "system" => Color::Yellow,
                    "tool" => Color::Magenta,
                    _ => Color::White,
                };

                let mut lines = vec![Line::from(vec![
                    Span::styled(
                        format!("[{}] ", msg.timestamp),
                        Style::default().fg(Color::Gray),
                    ),
                    Span::styled(
                        format!("{}: ", msg.role),
                        Style::default().fg(role_color).add_modifier(Modifier::BOLD),
                    ),
                ])];

                for line in msg.content.lines() {
                    lines.push(Line::from(vec![Span::raw(format!("  {}", line))]));
                }

                if let Some(tool_calls) = &msg.tool_calls {
                    for tc in tool_calls {
                        lines.push(Line::from(vec![
                            Span::styled("  🔧 ", Style::default().fg(Color::Blue)),
                            Span::styled(&tc.name, Style::default().add_modifier(Modifier::BOLD)),
                            Span::raw(format!("({})", tc.arguments)),
                        ]));
                        if let Some(result) = &tc.result {
                            lines.push(Line::from(vec![
                                Span::styled("    → ", Style::default().fg(Color::Gray)),
                                Span::raw(if result.len() > 80 {
                                    format!("{}...", &result[..80])
                                } else {
                                    result.clone()
                                }),
                            ]));
                        }
                    }
                }

                ListItem::new(lines).style(Style::default().fg(Color::White))
            })
            .collect();

        let list = List::new(messages)
            .block(
                Block::default()
                    .borders(Borders::ALL)
                    .title("💬 Chat [ACTIVO] ")
                    .border_style(Style::default().fg(Color::Cyan)),
            )
            .highlight_style(Style::default().bg(Color::Blue).fg(Color::White))
            .highlight_symbol("► ");

        f.render_widget(list, chunks[0]);

        // Input area
        let input_text = if self.chat_panel.input_mode {
            format!("> {}", self.chat_panel.input_buffer)
        } else {
            "Presiona 'i' para escribir mensaje".to_string()
        };

        let input_style = if self.chat_panel.input_mode {
            Style::default().fg(Color::Yellow)
        } else {
            Style::default().fg(Color::DarkGray)
        };

        let input = Paragraph::new(input_text)
            .style(input_style)
            .block(Block::default().borders(Borders::ALL).title("Input"));
        f.render_widget(input, chunks[1]);
    }

    fn render_diff(&mut self, f: &mut ratatui::Frame, area: Rect) {
        if self.diff_viewer.diffs.is_empty() {
            let empty = Paragraph::new(
                "No hay diffs para mostrar\n\nPresiona Ctrl+1 para seleccionar archivo en el árbol",
            )
            .style(Style::default().fg(Color::Gray))
            .alignment(Alignment::Center)
            .block(
                Block::default()
                    .borders(Borders::ALL)
                    .title("📝 Diff Viewer"),
            );
            f.render_widget(empty, area);
            return;
        }

        let diff = &self.diff_viewer.diffs[self.diff_viewer.selected_diff];
        let path_str = diff.path.to_string_lossy();

        let mut lines = vec![
            Line::from(vec![
                Span::styled("📝 ", Style::default().fg(Color::Cyan)),
                Span::styled(
                    path_str.as_ref(),
                    Style::default()
                        .add_modifier(Modifier::BOLD)
                        .fg(Color::Yellow),
                ),
                Span::styled(
                    format!(
                        " ({}/{})",
                        self.diff_viewer.selected_diff + 1,
                        self.diff_viewer.diffs.len()
                    ),
                    Style::default().fg(Color::Gray),
                ),
            ]),
            Line::from(""),
        ];

        for hunk in &diff.hunks {
            lines.push(Line::from(vec![Span::styled(
                format!(
                    "@@ -{},{} +{},{} @@",
                    hunk.old_start, hunk.old_lines, hunk.new_start, hunk.new_lines
                ),
                Style::default().fg(Color::Cyan),
            )]));

            for line in &hunk.lines {
                match line {
                    DiffLine::Context(text) => {
                        lines.push(Line::from(vec![
                            Span::styled("  ", Style::default()),
                            Span::styled(text, Style::default().fg(Color::Gray)),
                        ]));
                    }
                    DiffLine::Add(text) => {
                        lines.push(Line::from(vec![
                            Span::styled(
                                "+ ",
                                Style::default()
                                    .fg(Color::Green)
                                    .add_modifier(Modifier::BOLD),
                            ),
                            Span::styled(text, Style::default().fg(Color::Green)),
                        ]));
                    }
                    DiffLine::Remove(text) => {
                        lines.push(Line::from(vec![
                            Span::styled(
                                "- ",
                                Style::default().fg(Color::Red).add_modifier(Modifier::BOLD),
                            ),
                            Span::styled(text, Style::default().fg(Color::Red)),
                        ]));
                    }
                }
            }
        }

        let paragraph = Paragraph::new(Text::from(lines))
            .block(
                Block::default()
                    .borders(Borders::ALL)
                    .title("📝 Diff Viewer [ACTIVO]"),
            )
            .wrap(Wrap { trim: false })
            .scroll((self.diff_viewer.scroll_offset as u16, 0));

        f.render_widget(paragraph, area);
    }

    fn render_tool_log(&mut self, f: &mut ratatui::Frame, area: Rect) {
        let items: Vec<ListItem> = self
            .tool_log
            .calls
            .iter()
            .rev()
            .map(|call| {
                let status_icon = if call.success { "✓" } else { "✗" };
                let status_color = if call.success {
                    Color::Green
                } else {
                    Color::Red
                };

                let mut lines = vec![Line::from(vec![
                    Span::styled(
                        format!("{} ", status_icon),
                        Style::default().fg(status_color),
                    ),
                    Span::styled(
                        &call.name,
                        Style::default()
                            .add_modifier(Modifier::BOLD)
                            .fg(Color::Cyan),
                    ),
                ])];

                if !call.arguments.is_empty() {
                    lines.push(Line::from(vec![
                        Span::styled("  args: ", Style::default().fg(Color::Gray)),
                        Span::raw(if call.arguments.len() > 60 {
                            format!("{}...", &call.arguments[..60])
                        } else {
                            call.arguments.clone()
                        }),
                    ]));
                }

                if let Some(result) = &call.result {
                    lines.push(Line::from(vec![
                        Span::styled("  → ", Style::default().fg(Color::Gray)),
                        Span::raw(if result.len() > 60 {
                            format!("{}...", &result[..60])
                        } else {
                            result.clone()
                        }),
                    ]));
                }

                ListItem::new(lines)
            })
            .collect();

        let list = List::new(items)
            .block(
                Block::default()
                    .borders(Borders::ALL)
                    .title("🔧 Tool Calls")
                    .border_style(Style::default().fg(Color::Gray)),
            )
            .highlight_style(Style::default().bg(Color::Blue).fg(Color::White))
            .highlight_symbol("► ");

        f.render_stateful_widget(list, area, &mut self.tool_log.list_state);
    }

    fn render_git(&mut self, f: &mut ratatui::Frame, area: Rect) {
        if self.git_panel.statuses.is_empty() {
            let empty = Paragraph::new("No hay cambios en Git\n\nRepositorio limpio")
                .style(Style::default().fg(Color::Gray))
                .alignment(Alignment::Center)
                .block(
                    Block::default()
                        .borders(Borders::ALL)
                        .title("📦 Git Status"),
                );
            f.render_widget(empty, area);
            return;
        }

        let chunks = Layout::default()
            .direction(Direction::Vertical)
            .constraints([
                Constraint::Length(3), // Header with mode tabs
                Constraint::Min(10),   // File list
                Constraint::Min(5),    // Diff preview
            ])
            .split(area);

        // Header tabs
        let tab_titles = vec![" Unstaged ", " Staged ", " Both "];
        let tabs = Tabs::new(tab_titles)
            .block(
                Block::default()
                    .borders(Borders::ALL)
                    .title("📦 Git [ACTIVO]"),
            )
            .select(match self.git_panel.diff_view {
                GitDiffView::Unstaged => 0,
                GitDiffView::Staged => 1,
                GitDiffView::Both => 2,
            })
            .style(Style::default().fg(Color::White))
            .highlight_style(
                Style::default()
                    .fg(Color::Yellow)
                    .add_modifier(Modifier::BOLD),
            )
            .divider(" | ");
        f.render_widget(tabs, chunks[0]);

        // File list
        let items: Vec<ListItem> = self
            .git_panel
            .statuses
            .iter()
            .enumerate()
            .map(|(idx, status)| {
                let is_selected = idx == self.git_panel.selected_file;
                let staged_icon = match status.staged {
                    GitStatus::Added => "A",
                    GitStatus::Modified => "M",
                    GitStatus::Deleted => "D",
                    GitStatus::Renamed => "R",
                    GitStatus::Copied => "C",
                    GitStatus::Untracked => "?",
                    GitStatus::Ignored => "!",
                    GitStatus::Unmodified => " ",
                };
                let unstaged_icon = match status.unstaged {
                    GitStatus::Added => "A",
                    GitStatus::Modified => "M",
                    GitStatus::Deleted => "D",
                    GitStatus::Renamed => "R",
                    GitStatus::Copied => "C",
                    GitStatus::Untracked => "?",
                    GitStatus::Ignored => "!",
                    GitStatus::Unmodified => " ",
                };

                let path_str = status
                    .path
                    .strip_prefix(&self.project_root)
                    .unwrap_or(&status.path)
                    .to_string_lossy();

                let style = if is_selected {
                    Style::default()
                        .bg(Color::Blue)
                        .fg(Color::White)
                        .add_modifier(Modifier::BOLD)
                } else {
                    Style::default().fg(Color::White)
                };

                ListItem::new(Line::from(vec![
                    Span::styled(
                        format!(" {} ", staged_icon),
                        Style::default().fg(if status.staged != GitStatus::Unmodified {
                            Color::Green
                        } else {
                            Color::Gray
                        }),
                    ),
                    Span::styled(
                        format!("{} ", unstaged_icon),
                        Style::default().fg(if status.unstaged != GitStatus::Unmodified {
                            Color::Red
                        } else {
                            Color::Gray
                        }),
                    ),
                    Span::styled(path_str, style),
                ]))
            })
            .collect();

        let list = List::new(items)
            .block(Block::default().borders(Borders::ALL).title("Archivos"))
            .highlight_style(Style::default().bg(Color::Blue).fg(Color::White))
            .highlight_symbol("► ");

        f.render_stateful_widget(list, chunks[1], &mut self.git_panel.list_state);

        // Diff preview
        if let Some(status) = self.git_panel.statuses.get(self.git_panel.selected_file) {
            let diff_output = self.get_git_diff(&status.path, self.git_panel.diff_view);
            let diff_lines: Vec<Line> = diff_output
                .lines()
                .take(chunks[2].height as usize - 2)
                .map(|line| {
                    let style = if line.starts_with('+') {
                        Style::default().fg(Color::Green)
                    } else if line.starts_with('-') {
                        Style::default().fg(Color::Red)
                    } else if line.starts_with("@@") {
                        Style::default().fg(Color::Cyan)
                    } else {
                        Style::default().fg(Color::Gray)
                    };
                    Line::from(Span::styled(line, style))
                })
                .collect();

            let paragraph = Paragraph::new(Text::from(diff_lines))
                .block(Block::default().borders(Borders::ALL).title("Diff"))
                .scroll((self.git_panel.diff_scroll as u16, 0));
            f.render_widget(paragraph, chunks[2]);
        }
    }

    fn get_git_diff(&self, path: &Path, view: GitDiffView) -> String {
        use std::process::Command;
        let path_str = path.to_string_lossy().to_string();
        let args = match view {
            GitDiffView::Unstaged => vec!["diff", "--", &path_str],
            GitDiffView::Staged => vec!["diff", "--cached", "--", &path_str],
            GitDiffView::Both => vec!["diff", "HEAD", "--", &path_str],
        };
        Command::new("git")
            .args(args)
            .current_dir(&self.project_root)
            .output()
            .map(|o| String::from_utf8_lossy(&o.stdout).to_string())
            .unwrap_or_else(|_| "Error loading diff".to_string())
    }

    fn render_plan(&mut self, f: &mut ratatui::Frame, area: Rect) {
        let mode_indicator = match self.agent_mode {
            AgentMode::Plan => "📋 PLAN",
            AgentMode::Build => "⚡ BUILD",
            AgentMode::Debug => "🔍 DEBUG",
        };

        if self.plan_panel.steps.is_empty() {
            let empty = Paragraph::new(
                "Plan vacío\n\nPresiona 'n' para añadir paso\nPresiona 'a' para modo Act",
            )
            .style(Style::default().fg(Color::Gray))
            .alignment(Alignment::Center)
            .block(
                Block::default()
                    .borders(Borders::ALL)
                    .title(format!("{} [ACTIVO]", mode_indicator)),
            );
            f.render_widget(empty, area);
            return;
        }

        let items: Vec<ListItem> = self
            .plan_panel
            .steps
            .iter()
            .enumerate()
            .map(|(idx, step)| {
                let is_selected = idx == self.plan_panel.selected_step;
                let status_icon = match step.status {
                    PlanStepStatus::Pending => "⏳",
                    PlanStepStatus::InProgress => "🔄",
                    PlanStepStatus::Completed => "✅",
                    PlanStepStatus::Failed => "❌",
                    PlanStepStatus::Skipped => "⏭️",
                };
                let status_color = match step.status {
                    PlanStepStatus::Pending => Color::Yellow,
                    PlanStepStatus::InProgress => Color::Cyan,
                    PlanStepStatus::Completed => Color::Green,
                    PlanStepStatus::Failed => Color::Red,
                    PlanStepStatus::Skipped => Color::Gray,
                };

                let style = if is_selected {
                    Style::default()
                        .bg(Color::Blue)
                        .fg(Color::White)
                        .add_modifier(Modifier::BOLD)
                } else {
                    Style::default().fg(Color::White)
                };

                let mut lines = vec![Line::from(vec![
                    Span::styled(
                        format!(" {} ", status_icon),
                        Style::default().fg(status_color),
                    ),
                    Span::styled(&step.description, style),
                ])];

                if !step.tool_calls.is_empty() {
                    lines.push(Line::from(vec![
                        Span::styled("  Tools: ", Style::default().fg(Color::Gray)),
                        Span::styled(step.tool_calls.join(", "), Style::default().fg(Color::Cyan)),
                    ]));
                }

                if let Some(result) = &step.result {
                    lines.push(Line::from(vec![
                        Span::styled("  → ", Style::default().fg(Color::Gray)),
                        Span::styled(
                            if result.len() > 60 {
                                format!("{}...", &result[..60])
                            } else {
                                result.clone()
                            },
                            Style::default().fg(Color::White),
                        ),
                    ]));
                }

                ListItem::new(lines)
            })
            .collect();

        let list = List::new(items)
            .block(
                Block::default()
                    .borders(Borders::ALL)
                    .title(format!(
                        "{} [ACTIVO]  (a:Act p:Plan n:Nuevo d:Del Enter:Toggle)",
                        mode_indicator
                    ))
                    .border_style(Style::default().fg(Color::Cyan)),
            )
            .highlight_style(Style::default().bg(Color::Blue).fg(Color::White))
            .highlight_symbol("► ");

        f.render_stateful_widget(list, area, &mut self.plan_panel.list_state);
    }

    fn render_sessions(&mut self, f: &mut ratatui::Frame, area: Rect) {
        if self.session_panel.sessions.is_empty() {
            let empty =
                Paragraph::new("No hay sesiones guardadas\n\nPresiona 'n' para nueva sesión")
                    .style(Style::default().fg(Color::Gray))
                    .alignment(Alignment::Center)
                    .block(
                        Block::default()
                            .borders(Borders::ALL)
                            .title("📚 Sesiones [ACTIVO]"),
                    );
            f.render_widget(empty, area);
            return;
        }

        let items: Vec<ListItem> = self
            .session_panel
            .sessions
            .iter()
            .enumerate()
            .map(|(idx, session)| {
                let is_selected = idx == self.session_panel.selected_session;
                let status_icon = match session.status {
                    SessionStatus::Active => "🟢",
                    SessionStatus::Completed => "✅",
                    SessionStatus::Failed => "❌",
                    SessionStatus::Paused => "⏸️",
                };

                let style = if is_selected {
                    Style::default()
                        .bg(Color::Blue)
                        .fg(Color::White)
                        .add_modifier(Modifier::BOLD)
                } else {
                    Style::default().fg(Color::White)
                };

                let task_preview: String = if session.task.len() > 50 {
                    format!("{}...", &session.task[..50])
                } else {
                    session.task.clone()
                };

                let lines = vec![
                    Line::from(vec![
                        Span::styled(
                            format!("{} ", status_icon),
                            Style::default().fg(Color::Cyan),
                        ),
                        Span::styled(task_preview, style),
                    ]),
                    Line::from(vec![
                        Span::styled("  ", Style::default()),
                        Span::styled(
                            format!(
                                "{} | {} iters | ${:.4} | {}",
                                &session.id[..8],
                                session.iterations,
                                session.total_cost_usd,
                                session.updated_at[..16].replace("T", " ")
                            ),
                            Style::default().fg(Color::Gray),
                        ),
                    ]),
                ];

                ListItem::new(lines)
            })
            .collect();

        let list = List::new(items)
            .block(
                Block::default()
                    .borders(Borders::ALL)
                    .title("📚 Sesiones [ACTIVO]  (Enter:Cargar n:Nueva d:Eliminar)")
                    .border_style(Style::default().fg(Color::Cyan)),
            )
            .highlight_style(Style::default().bg(Color::Blue).fg(Color::White))
            .highlight_symbol("► ");

        f.render_stateful_widget(list, area, &mut self.session_panel.list_state);
    }

    fn render_status_bar(&self, f: &mut ratatui::Frame, area: Rect) {
        let panel_name = match self.active_panel {
            ActivePanel::FileTree => "Archivos",
            ActivePanel::Chat => "Chat",
            ActivePanel::Diff => "Diff",
            ActivePanel::ToolLog => "Tools",
            ActivePanel::Git => "Git",
            ActivePanel::Plan => "Plan",
            ActivePanel::Sessions => "Sesiones",
        };

        let mode_indicator = match self.agent_mode {
            AgentMode::Plan => " [PLAN]",
            AgentMode::Build => " [BUILD]",
            AgentMode::Debug => " [DEBUG]",
        };

        let shortcuts =
            "Ctrl+1:Archivos  Ctrl+2:Chat  Ctrl+3:Diff  Ctrl+4:Tools  Ctrl+5:Git  Ctrl+6:Plan  Ctrl+7:Sesiones  Tab:Plan/Build/Debug  Ctrl+P:Palette  Ctrl+H:Ayuda  Ctrl+C:Salir  Git:u/U/R";

        let status = Paragraph::new(format!(
            " lai | Panel: {}{mode_indicator} | {}",
            panel_name, shortcuts
        ))
        .style(Style::default().fg(Color::White).bg(Color::Blue))
        .alignment(Alignment::Center);
        f.render_widget(status, area);
    }

    fn render_help(&self, f: &mut ratatui::Frame, area: Rect) {
        let help_text = vec![
            Line::from(vec![Span::styled(
                " lai TUI - Ayuda\n",
                Style::default()
                    .add_modifier(Modifier::BOLD)
                    .fg(Color::Cyan),
            )]),
            Line::from(""),
            Line::from(vec![Span::styled(
                "Navegación Global:\n",
                Style::default()
                    .add_modifier(Modifier::BOLD)
                    .fg(Color::Yellow),
            )]),
            Line::from("  Ctrl+1    Panel de Archivos"),
            Line::from("  Ctrl+2    Panel de Chat"),
            Line::from("  Ctrl+3    Panel de Diff"),
            Line::from("  Ctrl+4    Panel de Tool Calls"),
            Line::from("  Ctrl+5    Panel de Git"),
            Line::from("  Ctrl+6    Panel de Plan"),
            Line::from("  Ctrl+7    Panel de Sesiones"),
            Line::from("  Tab       Alternar Plan/Build/Debug"),
            Line::from("  Ctrl+P    Command Palette (fuzzy search)"),
            Line::from("  Ctrl+H    Mostrar/Ocultar esta ayuda"),
            Line::from("  Ctrl+C    Salir"),
            Line::from(""),
            Line::from(vec![Span::styled(
                "Panel de Archivos:\n",
                Style::default()
                    .add_modifier(Modifier::BOLD)
                    .fg(Color::Yellow),
            )]),
            Line::from("  ↑/↓       Navegar"),
            Line::from("  ←/→       Colapsar/Expandir directorio"),
            Line::from("  Enter     Abrir archivo"),
            Line::from(""),
            Line::from(vec![Span::styled(
                "Panel de Chat:\n",
                Style::default()
                    .add_modifier(Modifier::BOLD)
                    .fg(Color::Yellow),
            )]),
            Line::from("  i         Entrar en modo input"),
            Line::from("  Enter     Enviar mensaje (en modo input)"),
            Line::from("  Esc       Cancelar input"),
            Line::from("  ↑/↓       Scroll mensajes"),
            Line::from("  PgUp/PgDn Scroll página"),
            Line::from(""),
            Line::from(vec![Span::styled(
                "Panel de Diff:\n",
                Style::default()
                    .add_modifier(Modifier::BOLD)
                    .fg(Color::Yellow),
            )]),
            Line::from("  ↑/↓       Scroll diff"),
            Line::from("  ←/→       Diff anterior/siguiente"),
            Line::from("  PgUp/PgDn Scroll página"),
            Line::from(""),
            Line::from(vec![Span::styled(
                "Panel de Tool Calls:\n",
                Style::default()
                    .add_modifier(Modifier::BOLD)
                    .fg(Color::Yellow),
            )]),
            Line::from("  ↑/↓       Navegar calls"),
            Line::from("  PgUp/PgDn Scroll página"),
            Line::from(""),
            Line::from(vec![Span::styled(
                "Panel de Git:\n",
                Style::default()
                    .add_modifier(Modifier::BOLD)
                    .fg(Color::Yellow),
            )]),
            Line::from("  ↑/↓       Navegar archivos"),
            Line::from("  s         Cambiar vista (Unstaged/Staged/Both)"),
            Line::from("  Enter     Stage archivo"),
            Line::from("  x         Unstage archivo"),
            Line::from("  u         Undo último commit (soft reset HEAD~1)"),
            Line::from("  R         Rollback último commit (hard reset HEAD~1)"),
            Line::from("  c         Commit"),
            Line::from(""),
            Line::from(vec![Span::styled(
                "Panel de Plan:\n",
                Style::default()
                    .add_modifier(Modifier::BOLD)
                    .fg(Color::Yellow),
            )]),
            Line::from("  ↑/↓       Navegar pasos"),
            Line::from("  Enter     Toggle estado paso"),
            Line::from("  a/p       Modo Act/Plan"),
            Line::from("  n         Nuevo paso"),
            Line::from("  d         Eliminar paso"),
            Line::from(""),
            Line::from(vec![Span::styled(
                "Panel de Sesiones:\n",
                Style::default()
                    .add_modifier(Modifier::BOLD)
                    .fg(Color::Yellow),
            )]),
            Line::from("  ↑/↓       Navegar sesiones"),
            Line::from("  Enter     Cargar sesión"),
            Line::from("  n         Nueva sesión"),
            Line::from("  d         Eliminar sesión"),
            Line::from(""),
            Line::from("Presiona 'h' o 'Esc' para cerrar"),
        ];

        let help = Paragraph::new(Text::from(help_text))
            .block(Block::default().borders(Borders::ALL).title(" Ayuda "))
            .wrap(Wrap { trim: true })
            .alignment(Alignment::Left);
        f.render_widget(help, area);
    }
}

/// Helper functions (module-level)
fn parse_git_status_char(c: char) -> GitStatus {
    match c {
        'A' => GitStatus::Added,
        'M' => GitStatus::Modified,
        'D' => GitStatus::Deleted,
        'R' => GitStatus::Renamed,
        'C' => GitStatus::Copied,
        '?' => GitStatus::Untracked,
        '!' => GitStatus::Ignored,
        _ => GitStatus::Unmodified,
    }
}

fn is_binary_file(path: &Path) -> bool {
    use std::fs::File;
    use std::io::Read;
    let mut file = match File::open(path) {
        Ok(f) => f,
        Err(_) => return false,
    };
    let mut buffer = [0u8; 8192];
    let n = file.read(&mut buffer).unwrap_or(0);
    buffer[..n].contains(&0)
}

/// Parse a unified diff into FileDiff structure
pub fn parse_unified_diff(diff_text: &str) -> Vec<FileDiff> {
    let mut diffs = Vec::new();
    let mut current_diff: Option<FileDiff> = None;
    let mut current_hunk: Option<DiffHunk> = None;

    for line in diff_text.lines() {
        if line.starts_with("--- ") || line.starts_with("+++ ") {
            // New file diff
            if let Some(d) = current_diff.take() {
                if let Some(h) = current_hunk.take() {
                    current_diff.as_mut().unwrap().hunks.push(h);
                }
                diffs.push(d);
            }

            let rest = line
                .strip_prefix("--- ")
                .or_else(|| line.strip_prefix("+++ "))
                .unwrap_or("")
                .trim();
            let path = rest
                .strip_prefix("a/")
                .or_else(|| rest.strip_prefix("b/"))
                .unwrap_or(rest)
                .to_string();

            current_diff = Some(FileDiff {
                path: PathBuf::from(path),
                old_content: String::new(),
                new_content: String::new(),
                hunks: Vec::new(),
            });
        } else if line.starts_with("@@ ") {
            // New hunk
            if let Some(h) = current_hunk.take() {
                current_diff.as_mut().unwrap().hunks.push(h);
            }

            // Parse @@ -old_start,old_lines +new_start,new_lines @@
            let parts: Vec<&str> = line.split_whitespace().collect();
            let (old_start, old_lines) = parse_range(parts.get(1).unwrap_or(&"-1,1"));
            let (new_start, new_lines) = parse_range(parts.get(2).unwrap_or(&"+1,1"));

            current_hunk = Some(DiffHunk {
                old_start,
                old_lines,
                new_start,
                new_lines,
                lines: Vec::new(),
            });
        } else if let Some(hunk) = &mut current_hunk {
            if let Some(text) = line.strip_prefix(' ') {
                hunk.lines.push(DiffLine::Context(text.to_string()));
            } else if let Some(text) = line.strip_prefix('+') {
                hunk.lines.push(DiffLine::Add(text.to_string()));
            } else if let Some(text) = line.strip_prefix('-') {
                hunk.lines.push(DiffLine::Remove(text.to_string()));
            }
        }
    }

    if let Some(h) = current_hunk.take() {
        if let Some(d) = current_diff.as_mut() {
            d.hunks.push(h);
        }
    }
    if let Some(d) = current_diff {
        diffs.push(d);
    }

    diffs
}

fn parse_range(s: &str) -> (usize, usize) {
    let s = s.trim_start_matches(['+', '-']);
    let parts: Vec<&str> = s.split(',').collect();
    let start = parts[0].parse().unwrap_or(1);
    let lines = parts.get(1).and_then(|s| s.parse().ok()).unwrap_or(1);
    (start, lines)
}

/// Add a tool call to the log
pub fn log_tool_call(
    tool_log: &mut ToolLogState,
    name: &str,
    arguments: &str,
    result: Option<String>,
    success: bool,
) {
    tool_log.calls.push(ToolCallDisplay {
        name: name.to_string(),
        arguments: arguments.to_string(),
        result,
        success,
        timestamp: chrono::Local::now().format("%H:%M:%S").to_string(),
        duration_ms: None,
    });
    if tool_log.calls.len() > 1000 {
        tool_log.calls.drain(0..500);
    }
}

/// Add a chat message
pub fn log_chat_message(
    chat: &mut ChatPanelState,
    role: &str,
    content: &str,
    tool_calls: Option<Vec<ToolCallDisplay>>,
) {
    chat.messages.push(ChatMessage {
        role: role.to_string(),
        content: content.to_string(),
        tool_calls,
        timestamp: chrono::Local::now().format("%H:%M:%S").to_string(),
        is_streaming: false,
    });
    if chat.messages.len() > 500 {
        chat.messages.drain(0..250);
    }
}

/// Persist session to memory store
pub async fn persist_session(
    session_id: &str,
    task: &str,
    messages: &[crate::llm::Message],
    cost: &crate::tools::ModelCost,
) -> anyhow::Result<()> {
    let sessions_dir = std::env::current_dir()?.join(".lai").join("sessions");
    std::fs::create_dir_all(&sessions_dir)?;

    let meta = crate::tui::SessionMeta {
        id: session_id.to_string(),
        task: task.to_string(),
        model: std::env::var("LAI_MODEL").unwrap_or_else(|_| "unknown".to_string()),
        created_at: chrono::Local::now().to_rfc3339(),
        updated_at: chrono::Local::now().to_rfc3339(),
        iterations: messages.iter().filter(|m| m.role == "user").count() as u32,
        edits_made: messages.iter().filter(|m| m.role == "tool").count() as u32,
        total_cost_usd: cost.total_cost_usd,
        status: crate::tui::SessionStatus::Completed,
    };

    let path = sessions_dir.join(format!("{}.json", session_id));
    let json = serde_json::to_string_pretty(&meta)?;
    std::fs::write(path, json)?;

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::ensure_interactive;

    #[test]
    fn rejects_a_piped_stdin_or_stdout_with_an_actionable_message() {
        for (stdin_is_tty, stdout_is_tty) in [(false, true), (true, false), (false, false)] {
            let err = ensure_interactive(stdin_is_tty, stdout_is_tty)
                .unwrap_err()
                .to_string();
            assert!(err.contains("terminal interactiva"), "{err}");
            assert!(err.contains("lai auto"), "{err}");
        }
    }

    #[test]
    fn accepts_a_real_terminal() {
        ensure_interactive(true, true).unwrap();
    }
}
