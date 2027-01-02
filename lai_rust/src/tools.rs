use crate::policy::{PolicyConfig, PolicyEngine};
use crate::repomap::{extract_symbols, extract_symbols_tree_sitter, is_skipped_dir};
use anyhow::Result;
use once_cell::sync::Lazy;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use sha2::{Digest, Sha256};
use std::collections::HashMap;
use std::fs;
use std::future::Future;
use std::path::Path;
use std::pin::Pin;
use std::process::{Command, Stdio};
use std::sync::{Arc, Mutex, Mutex as SyncMutex};
use std::time::{Duration, Instant};
use walkdir::WalkDir;

/// Registro en memoria de los archivos leídos durante la sesión
/// (ruta canónica → SHA-256). Permite rechazar ediciones basadas en contenido
/// obsoleto cuando `LAI_ENFORCE_READ_BEFORE_EDIT=1`.
struct FileReadTracker {
    reads: Mutex<HashMap<String, String>>,
}

impl FileReadTracker {
    fn new() -> Self {
        Self {
            reads: Mutex::new(HashMap::new()),
        }
    }

    fn compute_hash(path: &Path) -> Result<String> {
        let content = fs::read_to_string(path)?;
        let mut hasher = Sha256::new();
        hasher.update(content.as_bytes());
        Ok(format!("{:x}", hasher.finalize()))
    }

    /// Clave estable: la ruta canónica evita que `read_file("src/x.rs")` y
    /// `edit("src/x.rs")`/`edit("./src/x.rs")` no se reconozcan entre sí.
    fn key(path: &Path) -> String {
        fs::canonicalize(path)
            .map(|p| p.to_string_lossy().into_owned())
            .unwrap_or_else(|_| path.to_string_lossy().into_owned())
    }

    fn lock_reads(&self) -> std::sync::MutexGuard<'_, HashMap<String, String>> {
        self.reads
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
    }

    /// Registra que el archivo se leyó (o que se acaba de escribir).
    fn record_read(&self, path: &Path) -> Result<()> {
        let hash = Self::compute_hash(path)
            .map_err(|e| anyhow::anyhow!("no se pudo hashear '{}': {e}", path.display()))?;
        self.lock_reads().insert(Self::key(path), hash);
        Ok(())
    }

    /// Tras una escritura propia, el contenido en disco es la nueva base:
    /// actualizar el registro evita un falso "archivo modificado" en la
    /// siguiente edición de la misma sesión (patrón de Claude Code).
    fn update_after_write(&self, path: &Path) -> Result<()> {
        self.record_read(path)
    }

    /// Verifica que el archivo no haya cambiado desde que se leyó.
    /// `enforce` lo decide `read_before_edit_enforced()`; los tests pueden
    /// ejercitar la comprobación sin mutar variables de entorno globales.
    fn verify_not_stale(&self, path: &Path, enforce: bool) -> Result<()> {
        if !enforce {
            return Ok(());
        }
        let current_hash = Self::compute_hash(path)
            .map_err(|e| anyhow::anyhow!("no se pudo leer '{}': {e}", path.display()))?;
        let reads = self.lock_reads();
        let key = Self::key(path);
        match reads.get(&key) {
            Some(recorded_hash) if *recorded_hash == current_hash => Ok(()),
            Some(recorded_hash) => Err(anyhow::anyhow!(
                "el archivo '{}' cambió desde que se leyó (hash {} → {}). \
                 Vuelve a leerlo antes de editarlo para no pisar cambios externos.",
                path.display(),
                &recorded_hash[..12.min(recorded_hash.len())],
                &current_hash[..12.min(current_hash.len())]
            )),
            None => Err(anyhow::anyhow!(
                "el archivo '{}' no se ha leído en esta sesión. \
                 Léelo primero con read_file (numbered: true) antes de editarlo.",
                path.display()
            )),
        }
    }
}

/// `LAI_ENFORCE_READ_BEFORE_EDIT=1|true|yes|on` activa read-before-edit.
fn read_before_edit_enforced() -> bool {
    std::env::var("LAI_ENFORCE_READ_BEFORE_EDIT")
        .map(|value| {
            matches!(
                value.trim().to_ascii_lowercase().as_str(),
                "1" | "true" | "yes" | "on"
            )
        })
        .unwrap_or(false)
}

/// Tracker global para la sesión (thread-safe).
static FILE_TRACKER: Lazy<FileReadTracker> = Lazy::new(FileReadTracker::new);

/// Acceso al tracker global.
fn file_tracker() -> &'static FileReadTracker {
    &FILE_TRACKER
}

/// Tool response types matching opencode's structured responses
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum ToolResponseType {
    Text {
        content: String,
        metadata: Option<Value>,
    },
    Error {
        content: String,
        metadata: Option<Value>,
        code: Option<String>,
    },
    Image {
        content: String,
        mime_type: String,
    },
}

/// Context passed to tools for session/task tracking (like opencode's SessionIDContextKey)
#[derive(Debug, Clone, Default)]
pub struct ToolContext {
    pub session_id: Option<String>,
    pub task_id: Option<String>,
    pub message_id: Option<String>,
    pub working_dir: Option<String>,
    pub iteration: Option<u32>,
    /// Exigir sandbox en esta ejecución aunque `LAI_REQUIRE_SANDBOX` no esté
    /// puesta (p. ej. `auto` en un repo no confiable). Se pasa por contexto en
    /// vez de mutar una variable de entorno global: `set_var` afecta a todo el
    /// proceso y contaminaba otros usos y tests en paralelo.
    pub require_sandbox: Option<bool>,
}

impl ToolContext {
    pub fn new() -> Self {
        Self::default()
    }
    pub fn with_session(mut self, session_id: String) -> Self {
        self.session_id = Some(session_id);
        self
    }
    pub fn with_task(mut self, task_id: String) -> Self {
        self.task_id = Some(task_id);
        self
    }
    pub fn with_message(mut self, message_id: String) -> Self {
        self.message_id = Some(message_id);
        self
    }
    pub fn with_working_dir(mut self, working_dir: String) -> Self {
        self.working_dir = Some(working_dir);
        self
    }
    pub fn with_require_sandbox(mut self, require: bool) -> Self {
        self.require_sandbox = Some(require);
        self
    }
    /// Resuelve si esta llamada exige sandbox: el valor del contexto (si se
    /// fijó) gana; si no, se cae a `LAI_REQUIRE_SANDBOX`.
    fn resolve_require_sandbox(&self) -> bool {
        self.require_sandbox
            .unwrap_or_else(crate::sandbox::required_from_env)
    }
    pub fn with_iteration(mut self, iteration: u32) -> Self {
        self.iteration = Some(iteration);
        self
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ToolSchema {
    pub name: String,
    pub description: String,
    pub parameters: Value,
}

type BoxedToolFuture = Pin<Box<dyn Future<Output = Result<ToolResponseType>> + Send>>;
type ToolFunc = Arc<dyn Fn(HashMap<String, Value>, ToolContext) -> BoxedToolFuture + Send + Sync>;

/// Cost tracking per model (like opencode's TrackUsage)
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct ModelCost {
    pub input_tokens: u64,
    pub output_tokens: u64,
    pub cache_creation_tokens: u64,
    pub cache_read_tokens: u64,
    pub total_cost_usd: f64,
}

impl ModelCost {
    pub fn add(&mut self, other: &ModelCost) {
        self.input_tokens += other.input_tokens;
        self.output_tokens += other.output_tokens;
        self.cache_creation_tokens += other.cache_creation_tokens;
        self.cache_read_tokens += other.cache_read_tokens;
        self.total_cost_usd += other.total_cost_usd;
    }
}

/// Streaming events for real-time TUI updates
#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum AgentEvent {
    IterationStart {
        iteration: u32,
        total: u32,
    },
    ThinkingDelta {
        content: String,
    },
    ContentDelta {
        content: String,
    },
    ToolCallStart {
        name: String,
        id: String,
        arguments: Value,
    },
    ToolCallDelta {
        id: String,
        arguments_delta: String,
    },
    ToolCallComplete {
        name: String,
        id: String,
        result: ToolResponseType,
    },
    ToolCallError {
        name: String,
        id: String,
        error: String,
    },
    IterationComplete {
        iteration: u32,
        edits_made: u32,
    },
    ContextCondensed {
        before: usize,
        after: usize,
        elided: usize,
    },
    BudgetWarning {
        remaining_turns: u32,
    },
    TaskComplete {
        success: bool,
        summary: String,
    },
    CostUpdate {
        cost: ModelCost,
    },
}

/// Directories that are never useful for code search and can be huge.
/// (Implementación compartida con `repomap`.)
fn arg_str<'a>(args: &'a HashMap<String, Value>, key: &str, default: &'a str) -> &'a str {
    args.get(key).and_then(|v| v.as_str()).unwrap_or(default)
}

fn arg_usize(args: &HashMap<String, Value>, key: &str, default: usize) -> usize {
    args.get(key)
        .and_then(|v| v.as_u64())
        .map(|v| v as usize)
        .unwrap_or(default)
}

fn arg_u64(args: &HashMap<String, Value>, key: &str, default: u64) -> u64 {
    args.get(key).and_then(|v| v.as_u64()).unwrap_or(default)
}

fn arg_bool(args: &HashMap<String, Value>, key: &str, default: bool) -> bool {
    args.get(key).and_then(|v| v.as_bool()).unwrap_or(default)
}

/// Detecta comandos de shell que reemplazan o borran un manifiesto del
/// proyecto (`> Cargo.toml`, `cat > …`, `tee …`, `rm …`, `mv … Cargo.toml`,
/// `dd of=…`, `truncate …`).
///
/// Es una guarda de mejor esfuerzo: no interpreta el shell. La ofuscación
/// (`cat $VAR > $MANIFEST`, `python -c "..."`, `bash -c "..."`) puede saltarla;
/// se declara como límite en `AGENTS.md` y `SECURITY.md`.
fn shell_manifest_violation(command: &str) -> Option<String> {
    let words = shell_words(command);
    let mut i = 0;
    while i < words.len() {
        let word = &words[i];
        // Redirecciones: > file, >> file, 2> file, >file
        let target = if word == ">" || word == ">>" {
            words.get(i + 1).cloned()
        } else {
            word.strip_prefix(">>")
                .or_else(|| word.strip_prefix('>'))
                .map(|rest| rest.to_string())
        };
        if let Some(target) = target {
            let target = target.trim_matches(|c| c == '"' || c == '\'');
            if !target.starts_with('&') && is_manifest_file(Path::new(target)) {
                return Some(format!("redirección a '{target}'"));
            }
        }

        let destructive = matches!(word.as_str(), "tee" | "rm" | "truncate");
        if destructive {
            let mut j = i + 1;
            while j < words.len() {
                let candidate = words[j].trim_matches(|c| c == '"' || c == '\'');
                if !candidate.starts_with('-') && is_manifest_file(Path::new(candidate)) {
                    return Some(format!("'{word}' sobre '{candidate}'"));
                }
                j += 1;
            }
        }

        if matches!(word.as_str(), "mv" | "cp" | "install") {
            // El destino es el último operando; si es un manifiesto, se
            // sobrescribe (o se crea, que no destruye nada si no existía).
            let operands: Vec<&String> = words[i + 1..]
                .iter()
                .filter(|w| !w.starts_with('-'))
                .collect();
            if let Some(dest) = operands.last() {
                let dest = dest.trim_matches(|c| c == '"' || c == '\'');
                if is_manifest_file(Path::new(dest)) && Path::new(dest).exists() {
                    return Some(format!("'{word}' sobrescribe '{dest}'"));
                }
            }
        }

        if word == "dd" {
            for arg in &words[i + 1..] {
                if let Some(target) = arg.strip_prefix("of=") {
                    if is_manifest_file(Path::new(target)) {
                        return Some(format!("dd of={target}"));
                    }
                }
            }
        }

        i += 1;
    }
    None
}

/// Divide un comando de shell en palabras respetando comillas simples/dobles.
fn shell_words(command: &str) -> Vec<String> {
    let mut words = Vec::new();
    let mut current = String::new();
    let mut quote: Option<char> = None;
    let mut chars = command.chars().peekable();
    while let Some(ch) = chars.next() {
        match quote {
            Some(q) => {
                if ch == q {
                    quote = None;
                } else if ch == '\\' && q == '"' {
                    if let Some(next) = chars.next() {
                        current.push(next);
                    }
                } else {
                    current.push(ch);
                }
            }
            None => {
                if ch == '\'' || ch == '"' {
                    quote = Some(ch);
                } else if ch.is_whitespace() {
                    if !current.is_empty() {
                        words.push(std::mem::take(&mut current));
                    }
                } else {
                    current.push(ch);
                }
            }
        }
    }
    if !current.is_empty() {
        words.push(current);
    }
    words
}

/// Busca una ventana de líneas en `content` que coincida con `old` ignorando
/// los espacios iniciales y finales de cada línea (técnica de Warp).
///
/// Devuelve el texto **real** del archivo (con su indentación) solo si la
/// coincidencia es única. Si hay cero o varias, devuelve `None`: aplicar una
/// coincidencia ambigua sería peor que fallar.
fn indentation_agnostic_span(content: &str, old: &str) -> Option<String> {
    let old_lines: Vec<&str> = old.lines().collect();
    if old_lines.is_empty() {
        return None;
    }
    let content_lines: Vec<&str> = content.split_inclusive('\n').collect();
    if content_lines.len() < old_lines.len() {
        return None;
    }
    let target: Vec<&str> = old_lines.iter().map(|line| line.trim()).collect();

    let mut matches: Vec<String> = Vec::new();
    for start in 0..=(content_lines.len() - old_lines.len()) {
        let window = &content_lines[start..start + old_lines.len()];
        let ok = window
            .iter()
            .zip(target.iter())
            .all(|(line, expected)| line.trim() == *expected);
        if !ok {
            continue;
        }
        let mut span = String::new();
        for (index, line) in window.iter().enumerate() {
            let is_last = index + 1 == window.len();
            if is_last && !old.ends_with('\n') {
                // No arrastrar el salto de línea de la última línea: `old` no lo
                // tenía y sustituirlo cambiaría el resto del archivo.
                span.push_str(line.trim_end_matches('\n').trim_end_matches('\r'));
            } else {
                span.push_str(line);
            }
        }
        matches.push(span);
        if matches.len() > 1 {
            return None; // ambiguo
        }
    }
    matches.pop()
}

/// Similitud de Jaro-Winkler entre dos cadenas (0.0 – 1.0).
///
/// Se usa como último recurso cuando `old_string` no coincide ni exacta ni
/// ignorando indentación: los modelos pequeños suelen cambiar un espacio
/// interno, una coma o una comilla. Técnica descrita por Warp para su
/// herramienta de edición.
fn jaro_winkler(a: &str, b: &str) -> f64 {
    let a: Vec<char> = a.chars().collect();
    let b: Vec<char> = b.chars().collect();
    if a.is_empty() && b.is_empty() {
        return 1.0;
    }
    if a.is_empty() || b.is_empty() {
        return 0.0;
    }
    let window = (a.len().max(b.len()) / 2).saturating_sub(1);
    let mut b_matched = vec![false; b.len()];
    let mut matches = 0usize;
    let mut transpositions = 0usize;
    let mut b_index_last = 0usize;

    for (i, ca) in a.iter().enumerate() {
        let start = i.saturating_sub(window);
        let end = (i + window + 1).min(b.len());
        for j in start..end {
            if !b_matched[j] && b[j] == *ca {
                b_matched[j] = true;
                matches += 1;
                if j < b_index_last {
                    transpositions += 1;
                }
                b_index_last = j;
                break;
            }
        }
    }
    if matches == 0 {
        return 0.0;
    }
    let m = matches as f64;
    let jaro = (m / a.len() as f64 + m / b.len() as f64 + (m - transpositions as f64) / m) / 3.0;
    // Bonificación de prefijo común (hasta 4 caracteres).
    let prefix = a
        .iter()
        .zip(b.iter())
        .take(4)
        .take_while(|(x, y)| x == y)
        .count() as f64;
    jaro + prefix * 0.1 * (1.0 - jaro)
}

/// Describe la región del archivo más parecida a `old`, con números de línea.
///
/// Se añade al error de `edit` para que el modelo pueda copiar el texto exacto
/// en lugar de reintentar a ciegas. Devuelve cadena vacía si no hay nada
/// remotamente parecido (no se inventa una pista).
fn closest_region_hint(content: &str, old: &str) -> String {
    let old_lines: Vec<&str> = old.lines().collect();
    if old_lines.is_empty() {
        return String::new();
    }
    let lines: Vec<&str> = content.split_inclusive('\n').collect();
    if lines.len() < old_lines.len() {
        return String::new();
    }
    let mut best: Option<(f64, usize)> = None;
    for start in 0..=(lines.len() - old_lines.len()) {
        let window = &lines[start..start + old_lines.len()];
        let span: String = window.iter().copied().collect();
        let score = jaro_winkler(&span, old);
        if best.map(|(s, _)| score > s).unwrap_or(true) {
            best = Some((score, start));
        }
    }
    let Some((score, start)) = best else {
        return String::new();
    };
    // Umbral deliberadamente bajo: el objetivo es que el modelo vea texto real
    // del archivo, aunque su old_string esté muy desviado. Se indica la
    // similitud para que sepa cuánto se fía de la pista.
    if score < 0.55 {
        return String::new();
    }
    let end = (start + old_lines.len()).min(lines.len());
    let excerpt: String = lines[start..end].iter().copied().collect();
    format!(
        "\n\nEl fragmento más parecido del archivo está en las líneas {}-{} \
         (similitud {:.0} %). Cópialo EXACTAMENTE de ahí, incluida la indentación:\n\
         -----\n{}\n-----",
        start + 1,
        end,
        score * 100.0,
        excerpt.trim_end_matches('\n')
    )
}

/// Umbral estricto del fallback difuso de `edit` (Reglas 24/38/39).
/// El caso `suma` (v15, 2027-01-02): `print('2 + 2')` vs `print('2 + 2 = 4')`
/// da JW≈0.9556 y sustituía la línea completa perdiendo ` = 4`; el near-miss
/// legítimo de espacio (`valor  + 1` vs `valor + 1`) da JW≈0.986 y se conserva.
const FUZZY_EDIT_THRESHOLD: f64 = 0.97;

/// Busca una ventana de líneas parecida a `old` (Jaro-Winkler ≥ `threshold`).
///
/// Devuelve el texto real del archivo solo si la mejor coincidencia es única y
/// supera el umbral. Es el último recurso de `edit`: nunca se aplica sobre una
/// coincidencia ambigua ni sobre una similitud baja.
fn fuzzy_span(content: &str, old: &str, threshold: f64) -> Option<String> {
    let old_lines: Vec<&str> = old.lines().collect();
    if old_lines.is_empty() {
        return None;
    }
    let content_lines: Vec<&str> = content.split_inclusive('\n').collect();
    if content_lines.len() < old_lines.len() {
        return None;
    }
    let mut best: Option<(f64, String)> = None;
    let mut runner_up = 0.0f64;

    for start in 0..=(content_lines.len() - old_lines.len()) {
        let window = &content_lines[start..start + old_lines.len()];
        let mut span = String::new();
        for (index, line) in window.iter().enumerate() {
            let is_last = index + 1 == window.len();
            if is_last && !old.ends_with('\n') {
                span.push_str(line.trim_end_matches('\n').trim_end_matches('\r'));
            } else {
                span.push_str(line);
            }
        }
        let score = jaro_winkler(&span, old);
        if score >= threshold {
            match &best {
                Some((best_score, _)) if score > *best_score => {
                    runner_up = *best_score;
                    best = Some((score, span));
                }
                Some((best_score, _)) => {
                    runner_up = runner_up.max(score.min(*best_score));
                }
                None => best = Some((score, span)),
            }
        } else {
            runner_up = runner_up.max(score);
        }
    }

    match best {
        // Exigir unicidad: la segunda mejor candidata debe quedar claramente por
        // debajo, o el reemplazo podría ir al sitio equivocado.
        Some((score, span)) if runner_up < threshold || score - runner_up >= 0.02 => Some(span),
        _ => None,
    }
}

/// Reaplica la indentación de `template` a las líneas de `new` cuando ambas
/// tienen el mismo número de líneas. Conservador: no toca líneas vacías ni
/// líneas que ya empiezan con la indentación esperada.
fn reindent_like(template: &str, new: &str) -> String {
    let template_lines: Vec<&str> = template.lines().collect();
    let new_lines: Vec<&str> = new.lines().collect();
    if template_lines.len() != new_lines.len() {
        return new.to_string();
    }
    let mut out = Vec::with_capacity(new_lines.len());
    for (old_line, new_line) in template_lines.iter().zip(new_lines.iter()) {
        let indent: String = old_line
            .chars()
            .take_while(|c| *c == ' ' || *c == '\t')
            .collect();
        if new_line.trim().is_empty() || indent.is_empty() || new_line.starts_with(&indent) {
            out.push((*new_line).to_string());
        } else {
            out.push(format!("{indent}{new_line}"));
        }
    }
    let mut result = out.join("\n");
    if new.ends_with('\n') {
        result.push('\n');
    }
    result
}

/// Mata el proceso y, en Unix, todo su grupo (hijos incluidos).
fn kill_process_tree(child: &mut std::process::Child) {
    #[cfg(unix)]
    unsafe {
        // El hijo se lanzó con process_group(0), así que su PID es el PGID.
        libc::kill(-(child.id() as i32), libc::SIGKILL);
    }
    #[cfg(windows)]
    {
        // `Child::kill` solo termina el `cmd.exe`; el proceso real (por
        // ejemplo `ping`) sigue vivo y mantiene abiertos los pipes. `taskkill
        // /T` termina el árbol completo para que el timeout sea real.
        let pid = child.id().to_string();
        let _ = Command::new("taskkill")
            .args(["/T", "/F", "/PID", pid.as_str()])
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status();
        let _ = child.kill();
    }
    #[cfg(not(any(unix, windows)))]
    {
        let _ = child.kill();
    }
    let _ = child.wait();
}

/// Variante de [`run_with_timeout`] que mantiene vivo un guard (Landlock)
/// hasta que el proceso hijo ha arrancado.
pub(crate) fn run_with_timeout_confined(
    command: Command,
    timeout: Duration,
    guard: Option<crate::landlock_guard::WriteConfiner>,
) -> Result<std::process::Output> {
    let _keep = guard;
    run_with_timeout(command, timeout)
}

/// Construye el comando de shell nativo para una línea de comando.
///
/// En Windows usa `raw_arg` para que `cmd.exe` reciba la línea sin que Rust
/// escape las comillas internas como `\"`, lo que rompía `python -c "..."` y
/// cualquier comando acotado con comillas (p. ej. `LAI_TEST_CMD`).
pub(crate) fn shell_command(command_line: &str) -> Command {
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        let mut cmd = Command::new("cmd");
        // `/S` + una comilla envolvente exterior: cmd.exe quita solo esa capa
        // y conserva las comillas internas. Sin esto, `cmd /C "exe" "arg"`
        // falla con «El nombre de archivo ... no son correctos» (medido en
        // Windows 11 con rutas citadas de Python en LAI_TEST_CMD).
        cmd.arg("/S");
        cmd.arg("/C");
        cmd.raw_arg(format!("\"{command_line}\""));
        cmd
    }
    #[cfg(not(windows))]
    {
        let mut cmd = Command::new("sh");
        cmd.arg("-c").arg(command_line);
        cmd
    }
}

/// Ejecuta un proceso con un límite de tiempo real.
///
/// `Command::output()` no tiene timeout: si un test o un servidor se cuelga,
/// el bucle del agente espera para siempre. El esquema de las herramientas ya
/// anunciaba `timeout`, pero se ignoraba. Los pipes se leen en hilos separados
/// para que un proceso que escribe mucho no bloquee el `wait`.
pub(crate) fn run_with_timeout(
    mut command: Command,
    timeout: Duration,
) -> Result<std::process::Output> {
    use std::io::Read;

    // En Unix, `sh -c "sleep 5"` crea un hijo; matar solo al shell deja vivo
    // al nieto y los pipes abiertos. Un grupo de procesos propio permite
    // matar el árbol completo al agotar el timeout.
    #[cfg(unix)]
    {
        use std::os::unix::process::CommandExt;
        command.process_group(0);
    }

    command.stdout(Stdio::piped()).stderr(Stdio::piped());
    let mut child = command.spawn()?;

    let stdout_reader = child.stdout.take().map(|mut pipe| {
        std::thread::spawn(move || {
            let mut buf = Vec::new();
            let _ = pipe.read_to_end(&mut buf);
            buf
        })
    });
    let stderr_reader = child.stderr.take().map(|mut pipe| {
        std::thread::spawn(move || {
            let mut buf = Vec::new();
            let _ = pipe.read_to_end(&mut buf);
            buf
        })
    });

    let start = Instant::now();
    let status = loop {
        match child.try_wait() {
            Ok(Some(status)) => break status,
            Ok(None) => {}
            Err(e) => {
                kill_process_tree(&mut child);
                if let Some(reader) = stdout_reader {
                    let _ = reader.join();
                }
                if let Some(reader) = stderr_reader {
                    let _ = reader.join();
                }
                return Err(e.into());
            }
        }

        if start.elapsed() >= timeout {
            kill_process_tree(&mut child);
            if let Some(reader) = stdout_reader {
                let _ = reader.join();
            }
            if let Some(reader) = stderr_reader {
                let _ = reader.join();
            }
            anyhow::bail!(
                "command timed out after {}s and was killed",
                timeout.as_secs().max(1)
            );
        }

        std::thread::sleep(Duration::from_millis(20));
    };

    let stdout = stdout_reader
        .and_then(|reader| reader.join().ok())
        .unwrap_or_default();
    let stderr = stderr_reader
        .and_then(|reader| reader.join().ok())
        .unwrap_or_default();

    Ok(std::process::Output {
        status,
        stdout,
        stderr,
    })
}

/// Read a whole file or a 1-based line range.
///
/// Large files are the main way a local model blows its context window, so the
/// default is capped and the header tells the model exactly which lines it saw.
/// Resuelve una ruta de entrada de forma tolerante.
///
/// Si la ruta no existe y es relativa, prueba también `/<ruta>`. En entornos de
/// contenedor (SWE-bench: el repo está en `/testbed`) los modelos escriben
/// `testbed/...` en lugar de `/testbed/...`, y antes eso producía
/// «la ruta no existe» y el agente se quedaba sin avanzar. Medido en la corrida
/// n=62 del 2026-11-28: 9 errores de este tipo.
///
/// Devuelve la ruta utilizable y, si se cambió, una nota para el modelo.
fn resolve_input_path(path: &str) -> (String, Option<String>) {
    if path.is_empty() || path == "." || Path::new(path).exists() {
        return (path.to_string(), None);
    }
    if Path::new(path).is_absolute() {
        return (path.to_string(), None);
    }
    let rooted = format!("/{path}");
    if Path::new(&rooted).exists() {
        return (
            rooted.clone(),
            Some(format!(
                "nota: '{path}' no existe pero '{rooted}' sí; se usó '{rooted}'"
            )),
        );
    }
    (path.to_string(), None)
}

/// Resuelve una ruta relativa contra el workspace del contexto.
///
/// Sin esto, las herramientas de lectura ignoraban `ToolContext::working_dir`
/// y usaban el cwd del proceso: el ejecutor de planes y cualquier consumidor
/// que fije workspace leían el directorio equivocado (medido en la batería e2e
/// 2026-12-16: la ejecución caía a 6/32 por rutas inexistentes).
fn resolve_tool_path(path: &str, working_dir: Option<&str>) -> String {
    if Path::new(path).is_absolute() {
        return path.to_string();
    }
    match working_dir.filter(|dir| !dir.is_empty()) {
        Some(dir) => Path::new(dir).join(path).to_string_lossy().to_string(),
        None => path.to_string(),
    }
}

#[cfg(test)]
fn read_file_tool(args: &HashMap<String, Value>) -> Result<String> {
    read_file_tool_in(args, None)
}

fn read_file_tool_in(args: &HashMap<String, Value>, working_dir: Option<&str>) -> Result<String> {
    const DEFAULT_LINES: usize = 400;
    const MAX_LINES: usize = 2_000;

    let raw_path = arg_str(args, "path", "");
    if raw_path.is_empty() {
        return Err(anyhow::anyhow!("read_file requires a non-empty 'path'"));
    }
    let path = resolve_tool_path(raw_path, working_dir);
    let path = path.as_str();
    if !arg_bool(args, "allow_sensitive_read", false) {
        if let Some(reason) = sensitive_read_violation(path) {
            return Err(anyhow::anyhow!(
                "read_file rechazado: '{path}' parece una credencial ({reason}). \
                 El agente no debe leer claves ni tokens. Si de verdad lo necesitas, \
                 repite con \"allow_sensitive_read\": true."
            ));
        }
    }
    let (path, path_note) = resolve_input_path(path);
    let path = path.as_str();
    if Path::new(path).is_dir() {
        return Err(anyhow::anyhow!(
            "read_file {path}: la ruta es un directorio, no un archivo. \
             Usa list_dir para ver su contenido o find_files para buscar archivos."
        ));
    }
    let bytes = fs::read(path).map_err(|e| anyhow::anyhow!("read_file {path}: {e}"))?;
    if bytes.iter().take(8192).any(|b| *b == 0) {
        return Err(anyhow::anyhow!(
            "read_file {path}: binary file (contains NUL bytes)"
        ));
    }
    let content = String::from_utf8_lossy(&bytes);
    let lines: Vec<&str> = content.lines().collect();
    let total = lines.len();
    if total == 0 {
        return Ok(format!("{path}: empty file"));
    }

    let start = arg_usize(args, "start_line", 1).max(1);
    let end_requested = args
        .get("end_line")
        .and_then(|v| v.as_u64())
        .map(|v| v as usize)
        .filter(|v| *v > 0);
    let max_requested = args
        .get("max_lines")
        .and_then(|v| v.as_u64())
        .map(|v| v as usize)
        .filter(|v| *v > 0);

    let mut end = end_requested.unwrap_or(total).min(total);
    let limit = match max_requested {
        Some(n) => n,
        None if end_requested.is_some() => end.saturating_sub(start) + 1,
        None => DEFAULT_LINES,
    }
    .min(MAX_LINES);
    if end >= start {
        end = end.min(start.saturating_add(limit.saturating_sub(1)));
    }

    if start > total {
        return Ok(format!(
            "{path}: start_line {start} is past end of file ({total} lines)"
        ));
    }
    let end = end.max(start).min(total);

    // Con números de línea el modelo puede razonar por rangos y usar
    // `replace_lines`, que no exige copiar texto exacto. Sin ellos solo puede
    // copiar fragmentos, y ahí falla (16 de 17 parches vacíos el 2026-11-29).
    // Por eso es el valor por defecto; se puede desactivar con numbered=false.
    let numbered = arg_bool(args, "numbered", true);

    let mut out = format!("{path}: lines {start}-{end} of {total}\n");
    if let Some(note) = &path_note {
        out.push_str(&format!("({note})\n"));
    }
    if numbered {
        for (offset, line) in lines[start - 1..end].iter().enumerate() {
            out.push_str(&format!("{:>6}\t{}\n", start + offset, line));
        }
        out.truncate(out.trim_end().len());
        out.push('\n');
    } else {
        out.push_str(&lines[start - 1..end].join("\n"));
    }
    if end < total {
        let next_end = end.saturating_add(DEFAULT_LINES).min(total);
        out.push_str(&format!(
            "\n... ({} more lines; continúa con read_file(path=\"{path}\", start_line={}, end_line={}))",
            total - end,
            end + 1,
            next_end
        ));
    }

    // Registra el hash para detectar ediciones sobre contenido obsoleto
    // (LAI_ENFORCE_READ_BEFORE_EDIT=1). Si no se puede registrar, fallar en
    // voz alta: un tracker vacío daría una falsa sensación de protección.
    file_tracker()
        .record_read(Path::new(path))
        .map_err(|e| anyhow::anyhow!("read_file {path}: {e}"))?;

    Ok(out)
}

/// Search files with a literal or regex matcher, skipping build/VCS noise.
#[cfg(test)]
fn grep_tool(args: &HashMap<String, Value>) -> Result<String> {
    grep_tool_in(args, None)
}

fn grep_tool_in(args: &HashMap<String, Value>, working_dir: Option<&str>) -> Result<String> {
    const MAX_FILE_BYTES: u64 = 2 * 1024 * 1024;

    let pattern = arg_str(args, "pattern", "");
    if pattern.is_empty() {
        return Err(anyhow::anyhow!("grep requires a non-empty 'pattern'"));
    }
    let input = resolve_tool_path(arg_str(args, "path", "."), working_dir);
    let (path, path_note) = resolve_input_path(&input);
    let path = path.as_str();
    if let Some(reason) = sensitive_read_violation(path) {
        return Err(anyhow::anyhow!(
            "grep rechazado: '{path}' parece una ruta de credenciales ({reason})."
        ));
    }
    // Un `path` inexistente devolvía "No matches", y el modelo interpretaba que
    // el patrón no estaba y probaba rutas inventadas (medido el 2026-11-27 en
    // pytest-5809: 10 iteraciones con /testbed/src/_pytest/terminal/pytest/...).
    if !Path::new(path).exists() {
        return Err(anyhow::anyhow!(
            "grep: la ruta '{path}' no existe. Usa una ruta real del proyecto              (por ejemplo '.' o 'src') o find_files para localizar el archivo."
        ));
    }
    let use_regex = arg_bool(args, "regex", false);
    let case_insensitive = arg_bool(args, "case_insensitive", false);
    let glob_filter = {
        let raw = arg_str(args, "glob", "");
        if raw.is_empty() {
            None
        } else {
            Some(
                glob::Pattern::new(raw)
                    .map_err(|e| anyhow::anyhow!("invalid glob {raw:?}: {e}"))?,
            )
        }
    };
    let max_results = arg_usize(args, "max_results", 200).clamp(1, 1_000);

    let regex = if use_regex {
        Some(
            regex::RegexBuilder::new(pattern)
                .case_insensitive(case_insensitive)
                .build()
                .map_err(|e| anyhow::anyhow!("invalid regex {pattern:?}: {e}"))?,
        )
    } else {
        None
    };
    let needle = pattern.to_lowercase();

    let mut matches = Vec::new();
    let walker = WalkDir::new(path)
        .sort_by_file_name()
        .into_iter()
        .filter_entry(|e| {
            !e.file_type().is_dir() || !is_skipped_dir(&e.file_name().to_string_lossy())
        });
    for entry in walker.filter_map(|e| e.ok()) {
        let p = entry.path();
        if !p.is_file() {
            continue;
        }
        if let Some(filter) = &glob_filter {
            let rel = p.strip_prefix(path).unwrap_or(p);
            let name = p.file_name().unwrap_or_default().to_string_lossy();
            if !filter.matches_path(rel) && !filter.matches(&name) {
                continue;
            }
        }
        if let Ok(meta) = entry.metadata() {
            if meta.len() > MAX_FILE_BYTES {
                continue;
            }
        }
        let bytes = match fs::read(p) {
            Ok(b) => b,
            Err(_) => continue,
        };
        if bytes.iter().take(8192).any(|b| *b == 0) {
            continue;
        }
        let content = String::from_utf8_lossy(&bytes);
        for (i, line) in content.lines().enumerate() {
            let hit = match &regex {
                Some(re) => re.is_match(line),
                None if case_insensitive => line.to_lowercase().contains(&needle),
                None => line.contains(pattern),
            };
            if !hit {
                continue;
            }
            let mut shown: String = line.chars().take(300).collect();
            if line.chars().count() > 300 {
                shown.push('…');
            }
            matches.push(format!("{}:{}: {}", p.display(), i + 1, shown));
            if matches.len() >= max_results {
                break;
            }
        }
        if matches.len() >= max_results {
            break;
        }
    }

    let mut out = if matches.is_empty() {
        format!("No matches for {pattern:?} in {path}")
    } else {
        matches.join("\n")
    };
    if let Some(note) = &path_note {
        out.push_str(&format!("\n({note})"));
    }
    Ok(out)
}

/// Find files by glob without panicking on an invalid pattern.
#[cfg(test)]
fn find_files_tool(args: &HashMap<String, Value>) -> Result<String> {
    find_files_tool_in(args, None)
}

fn find_files_tool_in(args: &HashMap<String, Value>, working_dir: Option<&str>) -> Result<String> {
    let pattern = arg_str(args, "pattern", "*");
    let input = resolve_tool_path(arg_str(args, "path", "."), working_dir);
    let (path, path_note) = resolve_input_path(&input);
    let path = path.as_str();
    if !Path::new(path).exists() {
        return Err(anyhow::anyhow!(
            "find_files: la ruta '{path}' no existe. Usa una ruta real del proyecto              (por ejemplo '.') o list_dir para ver qué hay."
        ));
    }
    let max_results = arg_usize(args, "max_results", 200).clamp(1, 1_000);
    let glob_pattern = glob::Pattern::new(pattern)
        .map_err(|e| anyhow::anyhow!("invalid glob {pattern:?}: {e}"))?;

    let mut matches = Vec::new();
    let walker = WalkDir::new(path)
        .sort_by_file_name()
        .into_iter()
        .filter_entry(|e| {
            !e.file_type().is_dir() || !is_skipped_dir(&e.file_name().to_string_lossy())
        });
    for entry in walker.filter_map(|e| e.ok()) {
        let p = entry.path();
        if !p.is_file() {
            continue;
        }
        let rel = p.strip_prefix(path).unwrap_or(p);
        let name = p.file_name().unwrap_or_default().to_string_lossy();
        if glob_pattern.matches_path(rel) || glob_pattern.matches(&name) {
            matches.push(p.display().to_string());
            if matches.len() >= max_results {
                break;
            }
        }
    }
    if let Some(note) = &path_note {
        eprintln!("find_files: {note}");
    }
    if matches.is_empty() {
        // Sin coincidencias, el vacío no enseña nada al modelo: se sugiere el
        // siguiente paso verificable (patrón más amplio con el nombre base).
        let stem = Path::new(pattern)
            .file_stem()
            .map(|s| s.to_string_lossy().to_string())
            .unwrap_or_default();
        let suggestion = if stem.is_empty() || stem == "*" {
            format!("Prueba list_dir en '{path}' para ver la estructura real.")
        } else {
            format!(
                "No se encontró '{pattern}'. Prueba un patrón más amplio, p. ej. '*{stem}*' \
                 (o list_dir en '{path}' para ver la estructura real)."
            )
        };
        return Ok(format!("[]\n{suggestion}"));
    }
    Ok(serde_json::to_string(&matches)?)
}

/// Umbral de la guarda anti-destrucción de `write_file`.
///
/// Medido en el piloto SWE-bench del 2026-11-26: con `qwen2.5-coder:7b`, el
/// agente reemplazó `django/db/models/base.py` (1911 líneas) por las 18 líneas
/// del ejemplo del issue, rompiendo la importación de todo el paquete. Sin esta
/// guarda el error no se detecta hasta que fallan los tests.
const SHRINK_MIN_ORIGINAL_LINES: usize = 40;
const SHRINK_RATIO_PERCENT: usize = 25;

/// Manifiestos y archivos de bloqueo del proyecto.
///
/// Reemplazarlos enteros casi siempre rompe la build: en el benchmark del
/// 2026-11-26 el agente sustituyó `Cargo.toml` por uno inventado. Los cambios
/// legítimos (añadir una dependencia) se hacen con `edit`, que conserva el
/// resto del archivo.
fn is_manifest_file(path: &Path) -> bool {
    let name = path.file_name().and_then(|n| n.to_str()).unwrap_or("");
    matches!(
        name,
        "Cargo.toml"
            | "Cargo.lock"
            | "package.json"
            | "package-lock.json"
            | "yarn.lock"
            | "pnpm-lock.yaml"
            | "pyproject.toml"
            | "setup.py"
            | "setup.cfg"
            | "requirements.txt"
            | "go.mod"
            | "go.sum"
            | "Gemfile"
            | "Gemfile.lock"
            | "composer.json"
            | "composer.lock"
            | "pom.xml"
            | "build.gradle"
            | "build.gradle.kts"
    )
}

/// Devuelve la razón por la que un parche sobre un manifiesto debe rechazarse,
/// o `None` si es un cambio acotado (o no toca manifiestos).
///
/// Se considera destructivo cuando el parche elimina al menos el 75 % de las
/// líneas actuales del manifiesto (reemplazo encubierto) o cuando lo borra
/// (`+++ /dev/null`). Añadir una dependencia o cambiar una línea queda
/// permitido.
fn manifest_patch_violation(patch: &str, cwd: &Path) -> Option<String> {
    let mut current: Option<String> = None;
    let mut in_hunk = false;
    let mut removed = 0usize;
    let mut added = 0usize;
    let mut deletes_manifest = false;

    fn evaluate(path: &Option<String>, cwd: &Path, removed: usize, added: usize) -> Option<String> {
        let path = path.as_deref()?;
        if !is_manifest_file(Path::new(path)) || removed == 0 {
            return None;
        }
        let existing = fs::read_to_string(cwd.join(path))
            .map(|content| content.lines().count())
            .unwrap_or(0);
        if existing > 0 && removed * 100 >= existing * 75 {
            return Some(format!(
                "el parche elimina {removed} de {existing} líneas del manifiesto \
                 '{path}' ({added} añadidas): es un reemplazo encubierto"
            ));
        }
        None
    }

    for line in patch.lines() {
        if line.starts_with("diff --git ") {
            if in_hunk {
                if let Some(reason) = evaluate(&current, cwd, removed, added) {
                    return Some(reason);
                }
            }
            in_hunk = false;
            current = None;
            continue;
        }
        if !in_hunk && line.starts_with("--- ") {
            let path = line[4..].trim();
            current = if path == "/dev/null" {
                None
            } else {
                Some(path.trim_start_matches("a/").to_string())
            };
            continue;
        }
        if !in_hunk && line.starts_with("+++ ") {
            let path = line[4..].trim();
            if path == "/dev/null" {
                if let Some(old) = &current {
                    if is_manifest_file(Path::new(old)) {
                        deletes_manifest = true;
                    }
                }
            }
            continue;
        }
        if line.starts_with("@@ ") {
            if in_hunk {
                if let Some(reason) = evaluate(&current, cwd, removed, added) {
                    return Some(reason);
                }
            }
            in_hunk = true;
            removed = 0;
            added = 0;
            continue;
        }
        if in_hunk {
            if line.starts_with('-') {
                removed += 1;
            } else if line.starts_with('+') {
                added += 1;
            } else if !line.starts_with(' ') && !line.starts_with('\\') {
                // Fin del hunk (cabecera de otro archivo, texto libre…).
                if let Some(reason) = evaluate(&current, cwd, removed, added) {
                    return Some(reason);
                }
                in_hunk = false;
            }
        }
    }

    if in_hunk {
        if let Some(reason) = evaluate(&current, cwd, removed, added) {
            return Some(reason);
        }
    }
    if deletes_manifest {
        Some("el parche elimina un manifiesto del proyecto".to_string())
    } else {
        None
    }
}

/// Detecta lecturas de credenciales del usuario.
///
/// El sandbox protege la ejecución de comandos, pero `read_file` es una
/// herramienta del proceso lai y lee con los permisos del usuario. Un README
/// con prompt injection podría pedir `~/.ssh/id_ed25519` y el modelo verter el
/// contenido al contexto. Esta guarda bloquea las rutas de credenciales más
/// comunes; es una lista de nombres, no un análisis del contenido.
fn sensitive_read_violation(path: &str) -> Option<String> {
    let normalized = path.replace('\\', "/");
    let lower = normalized.to_ascii_lowercase();
    let components: Vec<&str> = lower.split('/').filter(|c| !c.is_empty()).collect();

    // Componentes de directorio que nunca se leen desde el agente.
    const SENSITIVE_DIRS: &[&str] = &[".ssh", ".aws", ".gnupg", ".azure", ".kube"];
    for dir in SENSITIVE_DIRS {
        if components.contains(dir) {
            return Some(format!("directorio {dir}"));
        }
    }
    if components.contains(&".docker") && components.last() == Some(&"config.json") {
        return Some("credenciales de Docker".to_string());
    }

    // Archivos de credenciales por nombre.
    const SENSITIVE_FILES: &[&str] = &[
        ".netrc",
        ".npmrc",
        ".pypirc",
        ".git-credentials",
        ".env.local",
        "id_rsa",
        "id_ed25519",
        "id_ecdsa",
        "id_dsa",
    ];
    if let Some(name) = components.last() {
        if SENSITIVE_FILES.contains(name) {
            return Some(format!("archivo {name}"));
        }
    }

    // Claves privadas por extensión, pero no certificados públicos.
    if let Some(name) = components.last() {
        if (name.ends_with(".pem") || name.ends_with(".key")) && !name.ends_with(".pub") {
            return Some(format!("posible clave privada {name}"));
        }
    }
    None
}

/// Lenguaje con parser tree-sitter disponible para verificar reescrituras.
#[derive(Clone, Copy)]
enum RewriteLang {
    Rust,
    Python,
    JavaScript,
    TypeScript,
    Tsx,
    Go,
    C,
    Cpp,
}

impl RewriteLang {
    fn parser_language(self) -> tree_sitter::Language {
        match self {
            Self::Rust => tree_sitter_rust::LANGUAGE.into(),
            Self::Python => tree_sitter_python::LANGUAGE.into(),
            Self::JavaScript => tree_sitter_javascript::LANGUAGE.into(),
            Self::TypeScript => tree_sitter_typescript::LANGUAGE_TYPESCRIPT.into(),
            Self::Tsx => tree_sitter_typescript::LANGUAGE_TSX.into(),
            Self::Go => tree_sitter_go::LANGUAGE.into(),
            Self::C => tree_sitter_c::LANGUAGE.into(),
            Self::Cpp => tree_sitter_cpp::LANGUAGE.into(),
        }
    }
}

fn rewrite_language(path: &str) -> Option<RewriteLang> {
    let ext = Path::new(path)
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("");
    match ext.to_ascii_lowercase().as_str() {
        "rs" => Some(RewriteLang::Rust),
        "py" => Some(RewriteLang::Python),
        "js" | "jsx" => Some(RewriteLang::JavaScript),
        "ts" => Some(RewriteLang::TypeScript),
        "tsx" => Some(RewriteLang::Tsx),
        "go" => Some(RewriteLang::Go),
        "c" | "h" => Some(RewriteLang::C),
        "cc" | "cpp" | "cxx" | "hpp" | "hh" | "hxx" => Some(RewriteLang::Cpp),
        _ => None,
    }
}

/// ¿El contenido tiene nodos ERROR/MISSING de tree-sitter?
fn parse_has_errors(content: &str, lang: RewriteLang) -> Result<bool> {
    let mut parser = tree_sitter::Parser::new();
    parser
        .set_language(&lang.parser_language())
        .map_err(|e| anyhow::anyhow!("no se pudo cargar el parser: {e}"))?;
    let tree = parser
        .parse(content, None)
        .ok_or_else(|| anyhow::anyhow!("el parser no devolvió un árbol de sintaxis"))?;
    Ok(tree.root_node().has_error())
}

fn symbol_counts(content: &str, lang: RewriteLang) -> HashMap<(String, String), usize> {
    let mut counts = HashMap::new();
    for symbol in extract_symbols_tree_sitter(content, lang.parser_language()) {
        if symbol.name.is_empty() {
            continue;
        }
        *counts.entry((symbol.kind, symbol.name)).or_insert(0) += 1;
    }
    counts
}

/// Verificación estructural de una reescritura whole-file.
///
/// No exige que los cuerpos de funciones existentes sean idénticos: cambiar el
/// cuerpo de la función objetivo **es** la tarea. Lo que bloquea es la
/// destrucción estructural: introducir errores de sintaxis o hacer desaparecer
/// funciones/clases existentes. `allow_shrink` autoriza explícitamente una
/// eliminación intencional.
///
/// Evidencia: el benchmark de Aider muestra que "whole file" es el formato más
/// fiable para modelos pequeños; CODESTRUCT y NeuroAST muestran que la
/// validación AST detecta símbolos perdidos y errores de sintaxis, pero no
/// cambios semánticos de cuerpo (por eso no se bloquean).
fn verify_rewrite_structure(
    original: &str,
    new: &str,
    path: &str,
    allow_shrink: bool,
) -> Result<String> {
    let Some(lang) = rewrite_language(path) else {
        return Ok(String::new());
    };

    let original_had_errors = parse_has_errors(original, lang)?;
    if parse_has_errors(new, lang)? && !original_had_errors {
        return Err(anyhow::anyhow!(
            "write_file rechazado: la reescritura introduce errores de sintaxis en '{path}'. \
             Corrige el contenido (o usa edit/replace_lines) y vuelve a intentarlo; \
             el archivo no se modificó."
        ));
    }
    if original_had_errors {
        return Ok(" (el original ya tenía errores de sintaxis; no se compararon símbolos)".into());
    }

    let original_symbols = symbol_counts(original, lang);
    let new_symbols = symbol_counts(new, lang);
    let mut missing = Vec::new();
    for ((kind, name), count) in &original_symbols {
        let found = new_symbols
            .get(&(kind.clone(), name.clone()))
            .copied()
            .unwrap_or(0);
        if found < *count {
            missing.push(format!("{kind} {name}"));
        }
    }
    if !missing.is_empty() {
        missing.sort();
        if !allow_shrink {
            return Err(anyhow::anyhow!(
                "write_file rechazado: la reescritura elimina símbolos existentes ({}). \
                 Reescribe el archivo conservando las funciones/clases que no cambian, \
                 usa edit/replace_lines para una edición dirigida, o repite con \
                 \"allow_shrink\": true si la eliminación es intencional. \
                 El archivo no se modificó.",
                missing.join(", ")
            ));
        }
        return Ok(format!(
            ", {} símbolos eliminados con allow_shrink",
            missing.len()
        ));
    }

    let total: usize = original_symbols.values().sum();
    if total == 0 {
        Ok(String::new())
    } else {
        Ok(format!(", {total} símbolos conservados"))
    }
}

#[cfg(test)]
fn write_file_tool(args: &HashMap<String, Value>) -> Result<String> {
    write_file_tool_in(args, None)
}

fn write_file_tool_in(args: &HashMap<String, Value>, working_dir: Option<&str>) -> Result<String> {
    let path = resolve_tool_path(arg_str(args, "path", ""), working_dir);
    let path = path.as_str();
    if path.is_empty() {
        return Err(anyhow::anyhow!("write_file requiere 'path'"));
    }
    // No usar "" por defecto: un modelo que olvida `content` borraría el
    // archivo (o crearía uno vacío) y el resultado parecería correcto.
    let content = args
        .get("content")
        .and_then(|v| v.as_str())
        .ok_or_else(|| anyhow::anyhow!("write_file requiere 'content'"))?;
    let target = Path::new(path);
    if target.is_dir() {
        return Err(anyhow::anyhow!(
            "write_file {path}: la ruta es un directorio, no un archivo. \
             Usa una ruta de archivo concreta (p. ej. \"nota.txt\") para escribir."
        ));
    }
    if let Some(parent) = target.parent() {
        if !parent.as_os_str().is_empty() {
            fs::create_dir_all(parent)?;
        }
    }

    let allow_shrink = arg_bool(args, "allow_shrink", false);

    // Guarda anti-destrucción para archivos existentes: se permite la
    // reescritura "whole file" (el formato más fiable para modelos pequeños,
    // según el benchmark de Aider), pero con verificación previa. Si la
    // reescritura pierde la mayor parte del archivo o elimina funciones/clases
    // existentes, se rechaza salvo autorización explícita (allow_shrink).
    if target.is_file() {
        let existing = fs::read_to_string(target).map_err(|e| {
            anyhow::anyhow!(
                "write_file {path}: no se pudo leer el archivo existente para verificarlo: {e}"
            )
        })?;

        // Para manifiestos, seguimos exigiendo edit dirigido.
        if is_manifest_file(target)
            && existing != content
            && !arg_bool(args, "allow_manifest_overwrite", false)
        {
            return Err(anyhow::anyhow!(
                "write_file rechazado: '{path}' es un manifiesto del proyecto. \
                 Reemplazarlo entero suele romper la build. Usa `edit` para cambiar \
                 solo la línea necesaria (por ejemplo, añadir una dependencia), o \
                 repite con \"allow_manifest_overwrite\": true si de verdad quieres \
                 sustituirlo."
            ));
        }

        // El caso real del piloto (1911 líneas de Django reemplazadas por 18)
        // se sigue bloqueando aunque el archivo no tenga funciones.
        let old_lines = existing.lines().count();
        let new_lines = content.lines().count();
        let shrunk = old_lines >= SHRINK_MIN_ORIGINAL_LINES
            && new_lines * 100 < old_lines * SHRINK_RATIO_PERCENT;
        if shrunk && !allow_shrink {
            return Err(anyhow::anyhow!(
                "write_file rechazado: '{}' tiene {} líneas y el contenido nuevo solo {} \
                 ({:.0}% del original). Esto normalmente destruye el archivo. \
                 Si de verdad quieres reemplazarlo, repite la llamada con \
                 \"allow_shrink\": true, o usa apply_patch/edit para cambiar solo lo necesario.",
                path,
                old_lines,
                new_lines,
                (new_lines as f64 / old_lines as f64) * 100.0
            ));
        }

        // Verificar ANTES de escribir: si algo falla, el archivo original
        // permanece intacto y no hay ventana con contenido roto.
        let verification = verify_rewrite_structure(&existing, content, path, allow_shrink)?;

        fs::write(target, content)?;
        file_tracker().update_after_write(target)?;
        return Ok(format!(
            "Written to {} ({} chars, verificado{})",
            path,
            content.len(),
            verification
        ));
    }

    fs::write(target, content)?;
    file_tracker().update_after_write(target)?;
    Ok(format!("Written to {} ({} chars)", path, content.len()))
}

/// Reemplaza un rango de líneas por contenido nuevo.
///
/// Protocolo de edición **determinista**: el modelo indica qué líneas cambiar
/// (que ya vio numeradas con `read_file` + `numbered: true`) y el sistema
/// aplica el reemplazo sin exigir que copie texto exacto. Es la respuesta a los
/// 16 de 17 parches vacíos del 2026-11-29, todos por `old_string` mal formado.
///
/// Reglas:
/// - `start_line`/`end_line` son 1-based e inclusivos.
/// - `end_line` puede ser igual a `start_line - 1` para **insertar** sin borrar.
/// - Un rango fuera del archivo es un error explícito, nunca un ajuste silencioso.
/// - Devuelve el fragmento resultante para que el modelo verifique.
#[cfg(test)]
fn replace_lines_tool(args: &HashMap<String, Value>) -> Result<String> {
    replace_lines_tool_in(args, None)
}

fn replace_lines_tool_in(
    args: &HashMap<String, Value>,
    working_dir: Option<&str>,
) -> Result<String> {
    let path = resolve_tool_path(arg_str(args, "path", ""), working_dir);
    let path = path.as_str();
    if path.is_empty() {
        return Err(anyhow::anyhow!("replace_lines requiere 'path'"));
    }
    let (path, path_note) = resolve_input_path(path);
    let path = path.as_str();

    // Read-before-edit (opt-in): rechaza editar contenido obsoleto. La ruta se
    // canonicaliza dentro del tracker, así read_file y edit coinciden.
    file_tracker()
        .verify_not_stale(Path::new(path), read_before_edit_enforced())
        .map_err(|e| {
            anyhow::anyhow!(
                "{}\n\nSOLUCIÓN: lee el archivo primero con:\n  read_file(path=\"{path}\", numbered: true, start_line=1, end_line=N)",
                e
            )
        })?;

    let new_content = args
        .get("new_content")
        .and_then(|v| v.as_str())
        .ok_or_else(|| anyhow::anyhow!("replace_lines requiere 'new_content'"))?;
    let start_line = args
        .get("start_line")
        .and_then(|v| v.as_u64())
        .ok_or_else(|| anyhow::anyhow!("replace_lines requiere 'start_line' (1-based)"))?
        as usize;
    let end_line = args
        .get("end_line")
        .and_then(|v| v.as_u64())
        .ok_or_else(|| anyhow::anyhow!("replace_lines requiere 'end_line' (inclusive)"))?
        as usize;

    if start_line == 0 {
        return Err(anyhow::anyhow!(
            "replace_lines: 'start_line' es 1-based, no puede ser 0"
        ));
    }
    // Inserción pura: end_line = start_line - 1.
    let is_insertion = end_line + 1 == start_line;
    if !is_insertion && end_line < start_line {
        return Err(anyhow::anyhow!(
            "replace_lines: 'end_line' ({end_line}) es menor que 'start_line' \
             ({start_line}). Para insertar antes de la línea {start_line}, usa \
             end_line = {}.",
            start_line - 1
        ));
    }

    let original =
        fs::read_to_string(path).map_err(|e| anyhow::anyhow!("replace_lines {path}: {e}"))?;
    let mut lines: Vec<String> = original.lines().map(|l| l.to_string()).collect();
    let total = lines.len();

    if start_line > total + 1 {
        return Err(anyhow::anyhow!(
            "replace_lines: 'start_line' {start_line} está más allá del final del \
             archivo ({total} líneas). Lee el archivo con read_file (numbered: true) \
             para ver los números reales."
        ));
    }
    if !is_insertion && end_line > total {
        return Err(anyhow::anyhow!(
            "replace_lines: 'end_line' {end_line} excede el archivo ({total} líneas)."
        ));
    }

    let replacement: Vec<String> = if new_content.is_empty() {
        Vec::new()
    } else {
        new_content.lines().map(|l| l.to_string()).collect()
    };

    // Guarda de manifiestos: reemplazar casi todo un manifiesto es destructivo.
    if is_manifest_file(Path::new(path))
        && !arg_bool(args, "allow_manifest_overwrite", false)
        && total > 0
    {
        let removed = if is_insertion {
            0
        } else {
            end_line - start_line + 1
        };
        if removed * 100 >= total * 75 {
            return Err(anyhow::anyhow!(
                "replace_lines rechazado: reemplazaría {removed} de {total} líneas del \
                 manifiesto '{path}'. Cambia solo el rango necesario o repite con \
                 \"allow_manifest_overwrite\": true."
            ));
        }
    }

    let before = lines.len();
    let from = start_line - 1;
    let to = if is_insertion { from } else { end_line };
    lines.splice(from..to, replacement.iter().cloned());
    let after = lines.len();

    let mut updated = lines.join("\n");
    if original.ends_with('\n') {
        updated.push('\n');
    }
    fs::write(path, &updated)?;
    file_tracker().update_after_write(Path::new(path))?;

    // Devolver el resultado real para que el modelo lo verifique sin releer todo.
    let show_from = from + 1;
    let show_to = (from + replacement.len()).max(show_from).min(lines.len());
    let target = if is_insertion {
        format!("insertar en línea {start_line}")
    } else {
        format!("líneas {start_line}-{end_line}")
    };
    let mut out = format!(
        "replace_lines {path}: {target} → {} líneas nuevas (archivo {before} → {after}).\n",
        replacement.len()
    );
    if !replacement.is_empty() && show_to >= show_from {
        out.push_str("Resultado:\n");
        for (offset, line) in lines[show_from - 1..show_to].iter().enumerate() {
            out.push_str(&format!("{:>6}\t{}\n", show_from + offset, line));
        }
    }
    if let Some(note) = &path_note {
        out.push_str(&format!("({note})\n"));
    }
    Ok(out.trim_end().to_string())
}

/// Edita un archivo reemplazando un fragmento exacto por otro.
///
/// Es la vía más fiable para modelos pequeños: no tienen que reproducir el
/// archivo completo (`write_file`) ni generar un diff con números de línea
/// (`apply_patch`), solo copiar el texto que acaban de leer. Si el fragmento no
/// existe o es ambiguo, falla en voz alta y no escribe nada.
#[cfg(test)]
fn edit_file_tool(args: &HashMap<String, Value>) -> Result<String> {
    edit_file_tool_in(args, None)
}

fn edit_file_tool_in(args: &HashMap<String, Value>, working_dir: Option<&str>) -> Result<String> {
    let path = resolve_tool_path(arg_str(args, "path", ""), working_dir);
    let path = path.as_str();
    if path.is_empty() {
        return Err(anyhow::anyhow!("edit requiere 'path'"));
    }

    // Read-before-edit (opt-in): rechaza editar contenido obsoleto. La ruta se
    // canonicaliza dentro del tracker, así read_file y edit coinciden.
    file_tracker()
        .verify_not_stale(Path::new(path), read_before_edit_enforced())
        .map_err(|e| {
            anyhow::anyhow!(
                "{}\n\nSOLUCIÓN: lee el archivo primero con:\n  read_file(path=\"{path}\", numbered: true, start_line=1, end_line=N)",
                e
            )
        })?;

    let old = args
        .get("old_string")
        .and_then(|v| v.as_str())
        .ok_or_else(|| anyhow::anyhow!("edit requiere 'old_string'"))?;
    let new = args
        .get("new_string")
        .and_then(|v| v.as_str())
        .ok_or_else(|| anyhow::anyhow!("edit requiere 'new_string'"))?;
    if old.is_empty() {
        return Err(anyhow::anyhow!(
            "edit: 'old_string' no puede estar vacío; usa write_file para crear un archivo"
        ));
    }
    if old == new {
        // Distinguir dos casos cambia el comportamiento del agente. Si el texto
        // YA está en el archivo, el cambio está aplicado: hay que verificar y
        // terminar, no reescribir. Medido en la corrida n=62 del 2026-11-28:
        // 75 llamadas repetidas con old_string == new_string, la causa número
        // uno de parches vacíos.
        let already_present = fs::read_to_string(path)
            .map(|content| content.contains(old))
            .unwrap_or(false);
        if already_present {
            return Err(anyhow::anyhow!(concat!(
                "edit: el archivo YA contiene exactamente ese texto, así que el cambio ",
                "está aplicado y no hay nada que editar. No repitas esta llamada. ",
                "Verifica con la herramienta correspondiente (run_tests, `pytest -q`, ",
                "`cargo test`, `python -m py_compile`) y, si pasa, responde con un ",
                "resumen y sin más tool calls."
            )));
        }
        // Tercer caso: son idénticos y el texto NO está en el archivo. El modelo
        // está confundido sobre el contenido real. Se le da la región más
        // parecida para que pueda copiar texto verdadero y cambiar algo.
        let hint = fs::read_to_string(path)
            .map(|content| closest_region_hint(&content, old))
            .unwrap_or_default();
        return Err(anyhow::anyhow!(
            "edit: 'old_string' y 'new_string' son idénticos, así que el archivo no \
             cambiaría. Reescribe SOLO las líneas del arreglo: cambia el valor, la \
             condición o la llamada concreta que causa el bug y deja el resto igual.{}",
            if hint.is_empty() {
                "\n\nSi no sabes qué línea cambiar, lee el rango exacto con read_file \
                 (start_line/end_line) antes de volver a editar."
                    .to_string()
            } else {
                hint
            }
        ));
    }

    let content = fs::read_to_string(path).map_err(|e| anyhow::anyhow!("edit {path}: {e}"))?;
    let replace_all = arg_bool(args, "replace_all", false);
    // Fallback tolerante a indentación (técnica de Warp): si el fragmento no
    // aparece literalmente, se busca una ventana de líneas que coincida
    // ignorando espacios iniciales y finales. Solo se acepta si es única; así
    // un modelo pequeño que copia mal la indentación no queda bloqueado.
    let mut effective_old: String = old.to_string();
    let occurrences = if content.matches(old).count() == 0 {
        match indentation_agnostic_span(&content, old)
            .or_else(|| fuzzy_span(&content, old, FUZZY_EDIT_THRESHOLD))
        {
            Some(span) => {
                effective_old = span;
                content.matches(effective_old.as_str()).count()
            }
            None => 0,
        }
    } else {
        content.matches(old).count()
    };
    if occurrences == 0 {
        // Devolver la región más parecida con sus números de línea. Sin esto el
        // modelo repite el mismo `edit` fallido (medido: 5 veces seguidas en
        // astropy-14096 el 2026-11-29) porque no sabe cómo es el texto real.
        return Err(anyhow::anyhow!(
            "edit: el texto no aparece en '{path}', ni siquiera ignorando la \
             indentación.{}",
            closest_region_hint(&content, old)
        ));
    }
    if occurrences > 1 && !replace_all {
        return Err(anyhow::anyhow!(
            "edit: el texto aparece {occurrences} veces en '{path}'. Añade más contexto \
             para que sea único o pasa \"replace_all\": true."
        ));
    }

    // Un `edit` que abarca el manifiesto completo es un reemplazo encubierto:
    // se aplica la misma guarda que `write_file`.
    if is_manifest_file(Path::new(path))
        && effective_old.trim() == content.trim()
        && !arg_bool(args, "allow_manifest_overwrite", false)
    {
        return Err(anyhow::anyhow!(
            "edit rechazado: 'old_string' abarca todo el manifiesto '{path}'. \
             Cambia solo el fragmento necesario (por ejemplo, la línea de una \
             dependencia) o repite con \"allow_manifest_overwrite\": true si de \
             verdad quieres sustituirlo entero."
        ));
    }

    let replacement = if effective_old != old {
        // El fallback encontró el fragmento con otra indentación: aplicar la
        // indentación real del archivo a las líneas nuevas para no romper el
        // código (Python depende de ella).
        reindent_like(&effective_old, new)
    } else {
        new.to_string()
    };
    let updated = if replace_all {
        content.replace(effective_old.as_str(), &replacement)
    } else {
        content.replacen(effective_old.as_str(), &replacement, 1)
    };

    // Misma guarda anti-destrucción que `write_file`: con `old_string` igual a
    // casi todo el archivo, `edit` puede borrarlo igual que un write_file.
    // Medido el 2026-11-27: qwen3-8b redujo src/_pytest/pastebin.py de 71 a 5
    // líneas con un único `edit`, y el parche resultante no podía pasar nada.
    let old_lines = content.lines().count();
    let new_lines = updated.lines().count();
    let shrunk = old_lines >= SHRINK_MIN_ORIGINAL_LINES
        && new_lines * 100 < old_lines * SHRINK_RATIO_PERCENT;
    if shrunk && !arg_bool(args, "allow_shrink", false) {
        return Err(anyhow::anyhow!(
            "edit rechazado: el reemplazo dejaría '{path}' con {new_lines} líneas de {old_lines}              ({:.0}% del original). Eso casi siempre destruye el archivo. Cambia solo el              fragmento necesario, o repite con \"allow_shrink\": true si de verdad quieres              borrar la mayor parte del archivo.",
            (new_lines as f64 / old_lines as f64) * 100.0
        ));
    }

    fs::write(path, &updated)?;
    file_tracker().update_after_write(Path::new(path))?;
    Ok(format!(
        "Edited {path}: {} reemplazo(s), {} → {} líneas",
        if replace_all { occurrences } else { 1 },
        content.lines().count(),
        updated.lines().count()
    ))
}

#[cfg(test)]
fn list_dir_tool(args: &HashMap<String, Value>) -> Result<String> {
    list_dir_tool_in(args, None)
}

fn list_dir_tool_in(args: &HashMap<String, Value>, working_dir: Option<&str>) -> Result<String> {
    let input = resolve_tool_path(arg_str(args, "path", "."), working_dir);
    let (path, _note) = resolve_input_path(&input);
    let path = path.as_str();
    let mut entries: Vec<String> = fs::read_dir(path)
        .map_err(|e| anyhow::anyhow!("list_dir {path}: {e}"))?
        .filter_map(|e| e.ok())
        .map(|e| {
            let name = e.file_name().to_string_lossy().to_string();
            if e.file_type().map(|t| t.is_dir()).unwrap_or(false) {
                format!("{name}/")
            } else {
                name
            }
        })
        .collect();
    entries.sort();
    Ok(serde_json::to_string(&entries)?)
}

/// Apply a unified diff, preferring `git apply` and falling back to `patch`.
fn apply_patch_tool(args: &HashMap<String, Value>) -> Result<String> {
    let path = arg_str(args, "path", ".");
    let patch = arg_str(args, "patch", "");
    if patch.trim().is_empty() {
        return Err(anyhow::anyhow!("apply_patch requires a non-empty 'patch'"));
    }
    // Antes, una ruta que no fuese un directorio caía silenciosamente a ".",
    // así que un modelo que pasaba el archivo en vez del repositorio podía
    // aplicar el parche en el directorio equivocado. Fallar en voz alta.
    if !Path::new(path).is_dir() {
        return Err(anyhow::anyhow!(
            "apply_patch: 'path' debe ser un directorio existente (la raíz del \
             repositorio), no '{}'. Usa el directorio del proyecto.",
            path
        ));
    }
    if !arg_bool(args, "allow_manifest_overwrite", false) {
        if let Some(reason) = manifest_patch_violation(patch, Path::new(path)) {
            return Err(anyhow::anyhow!(
                "apply_patch rechazado: {reason}. Reemplazar o borrar un manifiesto \
                 entero suele romper la build. Cambia solo la línea necesaria con \
                 `edit` (por ejemplo, añadir una dependencia), o repite con \
                 \"allow_manifest_overwrite\": true si de verdad quieres sustituirlo."
            ));
        }
    }
    let cwd = path;

    let run = |program: &str, extra: &[&str]| -> Result<std::process::Output> {
        let mut child = Command::new(program)
            .args(extra)
            .current_dir(cwd)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .map_err(|e| anyhow::anyhow!("could not run {program}: {e}"))?;
        if let Some(mut stdin) = child.stdin.take() {
            use std::io::Write;
            stdin.write_all(patch.as_bytes())?;
        }
        Ok(child.wait_with_output()?)
    };

    // Dos pasos siempre: primero comprobar, después aplicar. Un parche que no
    // encaja debe dejar el árbol EXACTAMENTE como estaba. Medido en Windows:
    // `patch` reescribe el archivo con CRLF y deja .orig/.rej incluso cuando el
    // hunk falla, así que un intento fallido contaminaba el diff del agente.
    let git_check = run("git", &["apply", "--check", "--whitespace=nowarn", "-"]);
    if let Ok(output) = &git_check {
        if output.status.success() {
            let applied = run("git", &["apply", "--whitespace=nowarn", "-"])?;
            if applied.status.success() {
                return Ok("Patch applied with git apply".into());
            }
            return Err(anyhow::anyhow!(
                "Patch passed the check but git apply failed:\n{}",
                String::from_utf8_lossy(&applied.stderr).trim()
            ));
        }
    }

    let git_stderr = match &git_check {
        Ok(output) => String::from_utf8_lossy(&output.stderr).trim().to_string(),
        Err(e) => e.to_string(),
    };

    // Solo se recurre a `patch` si git no está instalado o no puede trabajar
    // aquí (directorio que no es un repositorio). En ese caso se usa
    // --dry-run para no escribir nada.
    let git_unavailable = git_check.is_err();
    let not_a_repo = git_stderr.contains("not a git repository");
    if git_unavailable || not_a_repo {
        let dry = run(
            "patch",
            &["-p1", "--forward", "--dry-run", "--no-backup-if-mismatch"],
        );
        if let Ok(output) = &dry {
            if output.status.success() {
                let applied = run("patch", &["-p1", "--forward", "--no-backup-if-mismatch"])?;
                if applied.status.success() {
                    return Ok("Patch applied with patch -p1".into());
                }
            }
            return Err(anyhow::anyhow!(
                "Patch did NOT apply (nothing was written).\npatch -p1 said:\n{}\n\
                 Read the real file first with read_file (start_line/end_line) and build the \
                 diff against the content you actually saw.",
                String::from_utf8_lossy(&output.stdout).trim()
            ));
        }
    }

    Err(anyhow::anyhow!(
        "Patch did NOT apply (nothing was written).\ngit apply said:\n{git_stderr}\n\
         Read the real file first with read_file (start_line/end_line) and build the diff \
         against the content you actually saw."
    ))
}

/// Ejecuta `git` y falla en voz alta si el comando no tuvo éxito.
///
/// Antes solo se devolvía `stdout`: un `git commit` sin nada que commitear (o
/// con un error) devolvía una cadena vacía y el modelo lo interpretaba como
/// éxito, igual que ocurría con `apply_patch`.
fn run_git(path: &str, args: &[&str]) -> Result<String> {
    let output = Command::new("git")
        .args(args)
        .current_dir(path)
        .output()
        .map_err(|e| anyhow::anyhow!("no se pudo ejecutar git {}: {e}", args.join(" ")))?;
    let stdout = String::from_utf8_lossy(&output.stdout).trim().to_string();
    let stderr = String::from_utf8_lossy(&output.stderr).trim().to_string();
    if !output.status.success() {
        return Err(anyhow::anyhow!(
            "git {} falló (código {}): {}{}",
            args.join(" "),
            output.status.code().unwrap_or(-1),
            stderr,
            if stdout.is_empty() {
                String::new()
            } else {
                format!("\n{stdout}")
            }
        ));
    }
    if stdout.is_empty() {
        return Ok(format!(
            "git {} completado sin salida{}",
            args.join(" "),
            if stderr.is_empty() {
                String::new()
            } else {
                format!(": {stderr}")
            }
        ));
    }
    Ok(stdout)
}

/// Run a web search using a search engine API.
/// Uses DuckDuckGo HTML scraping as a simple fallback.
async fn run_web_search(query: &str, num_results: u64) -> Result<String> {
    use reqwest::Client;
    use urlencoding::encode;

    let client = Client::new();
    let url = format!("https://html.duckduckgo.com/html/?q={}", encode(query));

    let response = client
        .get(&url)
        .header("User-Agent", "Mozilla/5.0 (compatible; lai-web-search/1.0)")
        .timeout(std::time::Duration::from_secs(10))
        .send()
        .await
        .map_err(|e| anyhow::anyhow!("Web search request failed: {}", e))?;

    let html = response
        .text()
        .await
        .map_err(|e| anyhow::anyhow!("Failed to read response: {}", e))?;

    // Parse HTML to extract search results
    let mut results = Vec::new();
    let mut in_result = false;
    let mut current_result = String::new();

    // Simple HTML parsing for DuckDuckGo results
    for line in html.lines() {
        if line.contains("class=\"result__snippet\"") || line.contains("class=\"result__title\"") {
            in_result = true;
        }
        if in_result {
            current_result.push_str(line);
            current_result.push('\n');
            if line.contains("</a>") && line.contains("class=\"result__snippet\"") {
                in_result = false;
                // Clean up HTML tags
                let clean = current_result
                    .replace("<a class=\"result__snippet\" href=\"", "")
                    .replace("<a class=\"result__snippet\"", "")
                    .replace("</a>", "")
                    .replace("<a class=\"result__title\"", "")
                    .replace("<a rel=\"nofollow\" class=\"result__url\"", "")
                    .replace("<span class=\"result__url__domain\">", "")
                    .replace("<span class=\"result__url__full\">", "")
                    .replace("</span>", "")
                    .replace("<b>", "")
                    .replace("</b>", "");
                let clean = clean.trim();
                if !clean.is_empty() && clean.len() > 20 {
                    results.push(clean.to_string());
                }
                current_result.clear();
                if results.len() >= num_results as usize {
                    break;
                }
            }
        }
    }

    if results.is_empty() {
        Ok("No search results found".to_string())
    } else {
        Ok(results.join("\n---\n"))
    }
}

/// Fetch content from a URL.
async fn fetch_url(url: &str) -> Result<String> {
    use reqwest::Client;

    let client = Client::new();
    let response = client
        .get(url)
        .header("User-Agent", "Mozilla/5.0 (compatible; lai-web-fetch/1.0)")
        .timeout(std::time::Duration::from_secs(30))
        .send()
        .await
        .map_err(|e| anyhow::anyhow!("Fetch failed: {}", e))?;

    let content_type = response
        .headers()
        .get("content-type")
        .and_then(|v| v.to_str().ok())
        .unwrap_or("unknown")
        .to_string();

    let text = response
        .text()
        .await
        .map_err(|e| anyhow::anyhow!("Failed to read response: {}", e))?;

    Ok(format!(
        "URL: {}\nContent-Type: {}\n\n{}",
        url, content_type, text
    ))
}
///
/// Delega en `repomap::extract_symbols` para que `lai repo-map` y la
/// herramienta `repo_map` del agente no diverjan.
#[allow(dead_code)]
fn symbols_in_source(content: &str) -> Vec<String> {
    // Detect language from content or use regex fallback
    extract_symbols(content, None)
        .into_iter()
        .map(|symbol| format!("  {} {}", symbol.kind, symbol.name))
        .collect()
}

/// Ejecuta código Python en un archivo temporal (aislado si se pide sandbox).
fn run_python_tool_with(args: &HashMap<String, Value>, require_sandbox: bool) -> Result<String> {
    let code = args.get("code").and_then(|v| v.as_str()).unwrap_or("");
    if code.trim().is_empty() {
        return Err(anyhow::anyhow!("run_python requiere 'code'"));
    }
    let timeout_secs = arg_usize(args, "timeout", 60).clamp(1, 600);
    // `into_temp_path()` cierra el handle antes de ejecutar (en Windows
    // un NamedTempFile abierto puede impedir que Python lo lea) y sigue
    // borrando el archivo al salir del ámbito.
    let temp_path = tempfile::NamedTempFile::new()?.into_temp_path();
    fs::write(&temp_path, code)?;
    let explicit_sandbox = args.get("sandbox").and_then(|v| v.as_bool());
    if require_sandbox && explicit_sandbox == Some(false) {
        return Err(anyhow::anyhow!(
            "sandbox requerido por LAI_REQUIRE_SANDBOX/--sandbox: no se puede \
                     desactivar con \"sandbox\": false."
        ));
    }
    let want_sandbox = require_sandbox || explicit_sandbox.unwrap_or(true);
    // El guard de Landlock debe vivir hasta que el hijo arranque, así que se
    // devuelve junto al comando y se pasa a `run_with_timeout_confined`.
    let (cmd, confiner) = if want_sandbox {
        let workspace = std::env::current_dir()?;
        let allow_net =
            arg_bool(args, "sandbox_network", false) || crate::sandbox::allow_net_from_env();
        // El script se monta como archivo de solo lectura sobre un /tmp
        // privado, en lugar de compartir el /tmp del host.
        let binds = vec![(
            std::path::PathBuf::from(&temp_path),
            "/tmp/lai_script.py".to_string(),
        )];
        let cmd = crate::sandbox::build_command_with_binds(
            "python3 /tmp/lai_script.py",
            &workspace,
            require_sandbox,
            allow_net,
            crate::sandbox::preflight(),
            &binds,
        )?
        .ok_or_else(|| {
            anyhow::anyhow!(
                "sandbox solicitado pero no disponible: {}",
                crate::sandbox::preflight().detail
            )
        })?;
        (cmd, None)
    } else {
        let mut cmd = Command::new("python3");
        cmd.arg(&temp_path);
        let workspace = std::env::current_dir()?;
        let confiner = maybe_confine(&mut cmd, &workspace)?;
        (cmd, confiner)
    };
    let output =
        run_with_timeout_confined(cmd, Duration::from_secs(timeout_secs as u64), confiner)?;
    let stdout = String::from_utf8_lossy(&output.stdout);
    let stderr = String::from_utf8_lossy(&output.stderr);
    let mut result = stdout.to_string();
    if !stderr.is_empty() {
        result.push_str("\nSTDERR:\n");
        result.push_str(&stderr);
    }
    if !output.status.success() {
        result.push_str(&format!(
            "\nEXIT CODE: {}",
            output.status.code().unwrap_or(-1)
        ));
    }
    if result.trim().is_empty() {
        result = format!(
            "(no output, exit code {})",
            output.status.code().unwrap_or(-1)
        );
    }
    Ok(result)
}

/// Lista de tareas del agente (scratchpad ligero, técnica de Warp).
///
/// Los modelos pequeños pierden el hilo en tareas de varios pasos. Una lista
/// corta y explícita —que el propio modelo mantiene— mejora la continuidad sin
/// añadir un planificador rígido. Es estado de sesión, no del proyecto.
static TODOS: std::sync::Mutex<Vec<TodoItem>> = std::sync::Mutex::new(Vec::new());

#[derive(Debug, Clone)]
struct TodoItem {
    text: String,
    done: bool,
}

fn todo_tool(args: &HashMap<String, Value>) -> Result<String> {
    let action = arg_str(args, "action", "list");
    let mut todos = TODOS
        .lock()
        .map_err(|_| anyhow::anyhow!("todo: lock poisoned"))?;

    match action {
        "set" => {
            let items = args
                .get("items")
                .and_then(|v| v.as_array())
                .ok_or_else(|| anyhow::anyhow!("todo con action=set requiere 'items' (array)"))?;
            if items.len() > 20 {
                return Err(anyhow::anyhow!(
                    "todo: máximo 20 elementos; agrupa los pasos relacionados"
                ));
            }
            todos.clear();
            for item in items {
                let text = item.as_str().unwrap_or("").trim().to_string();
                if !text.is_empty() {
                    todos.push(TodoItem { text, done: false });
                }
            }
        }
        "done" => {
            let index =
                args.get("index").and_then(|v| v.as_u64()).ok_or_else(|| {
                    anyhow::anyhow!("todo con action=done requiere 'index' (1-based)")
                })? as usize;
            let item = todos
                .get_mut(index.saturating_sub(1))
                .ok_or_else(|| anyhow::anyhow!("todo: no existe el índice {index}"))?;
            item.done = true;
        }
        "add" => {
            let text = arg_str(args, "text", "").trim().to_string();
            if text.is_empty() {
                return Err(anyhow::anyhow!("todo con action=add requiere 'text'"));
            }
            if todos.len() >= 20 {
                return Err(anyhow::anyhow!("todo: máximo 20 elementos"));
            }
            todos.push(TodoItem { text, done: false });
        }
        "clear" => todos.clear(),
        "list" => {}
        other => {
            return Err(anyhow::anyhow!(
                "todo: acción desconocida '{other}' (usa set, add, done, list o clear)"
            ));
        }
    }

    if todos.is_empty() {
        return Ok("Lista de tareas vacía.".to_string());
    }
    let lines: Vec<String> = todos
        .iter()
        .enumerate()
        .map(|(i, item)| {
            format!(
                "{}. [{}] {}",
                i + 1,
                if item.done { "x" } else { " " },
                item.text
            )
        })
        .collect();
    let pending = todos.iter().filter(|t| !t.done).count();
    Ok(format!(
        "Tareas ({pending} pendientes):\n{}",
        lines.join("\n")
    ))
}

/// Perfil de herramientas que se anuncia al modelo.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ToolProfile {
    /// Todas las herramientas especializadas (lectura por rangos, grep, patch…).
    Full,
    /// Solo `bash`, para modelos pequeños y contextos ajustados.
    BashOnly,
    /// Carga perezosa: empieza con herramientas básicas y permite cargar más bajo demanda.
    Lazy,
    /// Cinco herramientas atómicas sin shell, para modelos con ventanas muy
    /// pequeñas (1–2K) que fallan al generar comandos `bash` correctos. El plan
    /// v2.0 pide exactamente esto: «máximo 4–5 herramientas atómicas».
    Atomic,
    /// Solo `read_file` y `grep`: perfil ultra-mínimo para ventanas ≤ 1K tokens
    /// o modelos ultra-compactos (0.5B–1.5B). Sin shell, sin escritura.
    Minimal,
}

impl ToolProfile {
    #[allow(clippy::should_implement_trait)]
    pub fn from_str(value: &str) -> Option<Self> {
        match value.trim().to_ascii_lowercase().as_str() {
            "full" => Some(ToolProfile::Full),
            "bash" | "bash-only" | "bash_only" => Some(ToolProfile::BashOnly),
            "lazy" | "ondemand" | "on-demand" => Some(ToolProfile::Lazy),
            "atomic" => Some(ToolProfile::Atomic),
            "minimal" | "read_grep" => Some(ToolProfile::Minimal),
            _ => None,
        }
    }
}

/// Aplica el confinamiento de escritura con Landlock (L3) al comando.
///
/// El guard devuelto debe seguir vivo hasta que el proceso hijo haya arrancado
/// (`pre_exec` necesita el fd del ruleset). Se usa solo cuando **no** hay
/// bubblewrap: restringir el propio `bwrap` rompería su montaje.
fn maybe_confine(
    cmd: &mut Command,
    workspace: &std::path::Path,
) -> Result<Option<crate::landlock_guard::WriteConfiner>> {
    #[cfg(target_os = "linux")]
    {
        if !crate::landlock_guard::enabled_from_env() && !crate::landlock_guard::required_from_env()
        {
            return Ok(None);
        }
        let required = crate::landlock_guard::required_from_env();
        match crate::landlock_guard::WriteConfiner::new(&[workspace.to_path_buf()]) {
            Ok(Some(confiner)) => {
                confiner.attach(cmd)?;
                Ok(Some(confiner))
            }
            Ok(None) => {
                if required {
                    anyhow::bail!(
                        "LAI_REQUIRE_LANDLOCK=1 pero Landlock no está disponible en este kernel; \
                         se niega a ejecutar sin confinamiento de escritura"
                    );
                }
                eprintln!(
                    "⚠ LAI_LANDLOCK=1 pero Landlock no está disponible; \
                     se ejecuta sin confinamiento de escritura"
                );
                Ok(None)
            }
            Err(e) => {
                if required {
                    return Err(anyhow::anyhow!(
                        "LAI_REQUIRE_LANDLOCK=1 y Landlock falló: {e}"
                    ));
                }
                eprintln!("⚠ Landlock falló ({e}); se ejecuta sin confinamiento de escritura");
                Ok(None)
            }
        }
    }
    #[cfg(not(target_os = "linux"))]
    {
        let _ = (cmd, workspace);
        Ok(None)
    }
}

/// Ejecuta un comando de shell con timeout. Compartido por `run_command` y
/// `bash` (perfil mínimo).
///
/// El sandbox es obligatorio por defecto (`"sandbox": true` implícito).
/// Usa `"sandbox": false` para desactivar (solo si no hay LAI_REQUIRE_SANDBOX/--sandbox).
fn run_shell_tool_with(args: &HashMap<String, Value>, require_sandbox: bool) -> Result<String> {
    let command = arg_str(args, "command", "");
    if command.trim().is_empty() {
        return Err(anyhow::anyhow!("bash requiere 'command'"));
    }
    let cwd = args.get("cwd").and_then(|v| v.as_str());
    let timeout_secs = arg_usize(args, "timeout", 300).clamp(1, 3_600);
    let explicit_sandbox = args.get("sandbox").and_then(|v| v.as_bool());
    if require_sandbox && explicit_sandbox == Some(false) {
        return Err(anyhow::anyhow!(
            "sandbox requerido por LAI_REQUIRE_SANDBOX/--sandbox: no se puede \
             desactivar con \"sandbox\": false. Quita la variable o el flag para \
             ejecutar sin aislamiento."
        ));
    }
    let want_sandbox = require_sandbox || explicit_sandbox.unwrap_or(true);
    let allow_net =
        arg_bool(args, "sandbox_network", false) || crate::sandbox::allow_net_from_env();
    if !arg_bool(args, "allow_manifest_overwrite", false) {
        if let Some(reason) = shell_manifest_violation(command) {
            return Err(anyhow::anyhow!(
                "bash rechazado: {reason} (manifiesto del proyecto). Reemplazar o \
                 borrar un manifiesto entero suele romper la build. Cambia solo la \
                 línea necesaria con `edit`, o repite con \
                 \"allow_manifest_overwrite\": true si de verdad quieres sustituirlo."
            ));
        }
    }

    let output = if want_sandbox {
        let workspace = match cwd {
            Some(dir) => std::path::PathBuf::from(dir),
            None => std::env::current_dir()?,
        };
        let cmd = crate::sandbox::build_command_full(
            command,
            &workspace,
            require_sandbox,
            allow_net,
            crate::sandbox::preflight(),
        )?
        .ok_or_else(|| {
            anyhow::anyhow!(
                "sandbox solicitado pero no disponible: {}. Ejecuta sin \
                 \"sandbox\": true o instala bubblewrap.",
                crate::sandbox::preflight().detail
            )
        })?;
        run_with_timeout(cmd, Duration::from_secs(timeout_secs as u64))?
    } else {
        // Use appropriate shell for the OS
        let mut cmd = shell_command(command);
        if let Some(cwd) = cwd {
            cmd.current_dir(cwd);
        }
        // L3: Landlock en el hijo, solo si no hay bubblewrap.
        let workspace = match cwd {
            Some(dir) => std::path::PathBuf::from(dir),
            None => std::env::current_dir()?,
        };
        let _confiner = maybe_confine(&mut cmd, &workspace)?;
        run_with_timeout(cmd, Duration::from_secs(timeout_secs as u64))?
    };
    let stdout = String::from_utf8_lossy(&output.stdout);
    let stderr = String::from_utf8_lossy(&output.stderr);
    let mut result = stdout.to_string();
    if !stderr.is_empty() {
        result.push_str("\nSTDERR:\n");
        result.push_str(&stderr);
    }
    if !output.status.success() {
        result.push_str(&format!(
            "\nEXIT CODE: {}",
            output.status.code().unwrap_or(-1)
        ));
    }
    if result.trim().is_empty() {
        result = format!(
            "(no output, exit code {})",
            output.status.code().unwrap_or(-1)
        );
    }
    Ok(result)
}

#[derive(Clone)]
pub struct ToolRegistry {
    pub tools: HashMap<String, ToolFunc>,
    pub require_approval: bool,
    pub sensitive_tools: Vec<String>,
    pub policy_engine: Arc<SyncMutex<PolicyEngine>>,
}
impl ToolRegistry {
    pub fn new() -> Self {
        let policy_engine = Arc::new(SyncMutex::new(PolicyEngine::new(PolicyConfig::from_env())));
        let mut registry = Self {
            tools: HashMap::new(),
            require_approval: false,
            sensitive_tools: vec![
                "write_file".into(),
                "run_command".into(),
                "apply_patch".into(),
                "run_python".into(),
                "git_add".into(),
                "git_commit".into(),
                "git_rollback".into(),
            ],
            policy_engine,
        };
        registry.register_core_tools();
        registry
    }

    /// Fija la raíz del workspace que valida `PolicyEngine` (tests/ejecutores
    /// aislados sobre directorios temporales).
    pub fn set_workspace_root(&self, root: std::path::PathBuf) {
        self.policy_engine.lock().unwrap().set_workspace_root(root);
    }

    /// Acota las escrituras de esta sesión a `paths` (relativos al workspace).
    /// `None` quita el scope. Lo usa el ejecutor de planes por nodo DAG.
    pub fn set_write_scope(&self, paths: Option<Vec<String>>) {
        self.policy_engine.lock().unwrap().set_write_scope(paths);
    }

    /// Protege tests durante una ejecución acotada.
    pub fn set_protect_tests(&self, protect: bool) {
        self.policy_engine
            .lock()
            .unwrap()
            .set_protect_tests(protect);
    }
    fn register_tool<F, Fut>(&mut self, name: &str, func: F)
    where
        F: Fn(HashMap<String, Value>, ToolContext) -> Fut + Send + Sync + 'static,
        Fut: std::future::Future<Output = Result<ToolResponseType>> + Send + 'static,
    {
        let func = Arc::new(func);
        let wrapped: ToolFunc = Arc::new(move |args: HashMap<String, Value>, ctx: ToolContext| {
            let func = Arc::clone(&func);
            Box::pin(async move { func(args, ctx).await })
        });
        self.tools.insert(name.to_string(), wrapped);
    }
    fn register_core_tools(&mut self) {
        self.register_tool("read_file", |args, ctx| async move {
            read_file_tool_in(&args, ctx.working_dir.as_deref()).map(|s| ToolResponseType::Text {
                content: s,
                metadata: None,
            })
        });
        self.register_tool("write_file", |args, ctx| async move {
            // `working_dir` debe aplicarse: con path relativo y cwd distinto del
            // workspace, el archivo se escribía fuera del proyecto (medido en el
            // piloto SWE 2026-12-21: `edit` reportaba éxito y `git status` vacío).
            write_file_tool_in(&args, ctx.working_dir.as_deref()).map(|s| ToolResponseType::Text {
                content: s,
                metadata: None,
            })
        });
        self.register_tool("edit", |args, ctx| async move {
            edit_file_tool_in(&args, ctx.working_dir.as_deref()).map(|s| ToolResponseType::Text {
                content: s,
                metadata: None,
            })
        });
        self.register_tool("replace_lines", |args, ctx| async move {
            replace_lines_tool_in(&args, ctx.working_dir.as_deref()).map(|s| {
                ToolResponseType::Text {
                    content: s,
                    metadata: None,
                }
            })
        });
        self.register_tool("list_dir", |args, ctx| async move {
            list_dir_tool_in(&args, ctx.working_dir.as_deref()).map(|s| ToolResponseType::Text {
                content: s,
                metadata: None,
            })
        });
        self.register_tool("run_command", |args, ctx| async move {
            run_shell_tool_with(&args, ctx.resolve_require_sandbox()).map(|s| {
                ToolResponseType::Text {
                    content: s,
                    metadata: None,
                }
            })
        });
        // Perfil mínimo (inspirado en mini-SWE-agent): una sola herramienta de
        // shell reduce el prompt de 13 esquemas a 1, que es lo que más pesa en
        // modelos de 8k-32k tokens.
        self.register_tool("bash", |args, ctx| async move {
            run_shell_tool_with(&args, ctx.resolve_require_sandbox()).map(|s| {
                ToolResponseType::Text {
                    content: s,
                    metadata: None,
                }
            })
        });
        self.register_tool("grep", |args, ctx| async move {
            grep_tool_in(&args, ctx.working_dir.as_deref()).map(|s| ToolResponseType::Text {
                content: s,
                metadata: None,
            })
        });
        self.register_tool("find_files", |args, ctx| async move {
            find_files_tool_in(&args, ctx.working_dir.as_deref()).map(|s| ToolResponseType::Text {
                content: s,
                metadata: None,
            })
        });
        self.register_tool("repo_map", |args, _ctx| async move {
            let path = args.get("path").and_then(|v| v.as_str()).unwrap_or(".");
            let max_chars = args
                .get("max_chars")
                .and_then(|v| v.as_u64())
                .unwrap_or(8000) as usize;
            let query = args.get("query").and_then(|v| v.as_str());
            let root = std::path::Path::new(path);
            let cache = crate::repomap::RepoMap::cache_path(root);
            let map = crate::repomap::RepoMap::build_with_cache(root, Some(&cache));
            Ok(ToolResponseType::Text {
                content: map.to_text_with_query(max_chars, query),
                metadata: None,
            })
        });
        self.register_tool("run_python", |args, ctx| async move {
            run_python_tool_with(&args, ctx.resolve_require_sandbox()).map(|s| {
                ToolResponseType::Text {
                    content: s,
                    metadata: None,
                }
            })
        });
        self.register_tool("todo", |args, _ctx| async move {
            todo_tool(&args).map(|s| ToolResponseType::Text {
                content: s,
                metadata: None,
            })
        });
        self.register_tool("apply_patch", |args, _ctx| async move {
            apply_patch_tool(&args).map(|s| ToolResponseType::Text {
                content: s,
                metadata: None,
            })
        });
        self.register_tool("git_add", |args, _ctx| async move {
            let path = arg_str(&args, "path", ".");
            let files = arg_str(&args, "files", ".");
            run_git(path, &["add", files]).map(|s| ToolResponseType::Text {
                content: s,
                metadata: None,
            })
        });
        self.register_tool("git_commit", |args, _ctx| async move {
            let path = arg_str(&args, "path", ".");
            let message = arg_str(&args, "message", "Auto commit");
            run_git(path, &["commit", "-m", message]).map(|s| ToolResponseType::Text {
                content: s,
                metadata: None,
            })
        });
        self.register_tool("git_status", |args, _ctx| async move {
            let path = arg_str(&args, "path", ".");
            run_git(path, &["status"]).map(|s| ToolResponseType::Text {
                content: s,
                metadata: None,
            })
        });
        self.register_tool("git_diff", |args, _ctx| async move {
            let path = arg_str(&args, "path", ".");
            run_git(path, &["diff"]).map(|s| ToolResponseType::Text {
                content: s,
                metadata: None,
            })
        });
        self.register_tool("git_rollback", |args, _ctx| async move {
            let path = arg_str(&args, "path", ".");
            let target = arg_str(&args, "target", "HEAD~1");
            run_git(path, &["reset", "--hard", target]).map(|s| ToolResponseType::Text {
                content: s,
                metadata: None,
            })
        });
        self.register_tool("git_undo", |args, _ctx| async move {
            let path = arg_str(&args, "path", ".");
            run_git(path, &["reset", "HEAD~1"]).map(|s| ToolResponseType::Text {
                content: s,
                metadata: None,
            })
        });
        self.register_tool("git_worktree_add", |args, _ctx| async move {
            let path = arg_str(&args, "path", ".");
            let name = arg_str(&args, "name", "");
            if name.is_empty() {
                return Err(anyhow::anyhow!(
                    "git_worktree_add requires a 'name' argument"
                ));
            }
            run_git(path, &["worktree", "add", name]).map(|s| ToolResponseType::Text {
                content: s,
                metadata: None,
            })
        });
        self.register_tool("git_worktree_list", |args, _ctx| async move {
            let path = arg_str(&args, "path", ".");
            run_git(path, &["worktree", "list", "--porcelain"]).map(|s| ToolResponseType::Text {
                content: s,
                metadata: None,
            })
        });
        self.register_tool("git_worktree_remove", |args, _ctx| async move {
            let path = arg_str(&args, "path", ".");
            let worktree_id = arg_str(&args, "worktree_id", "");
            let force = arg_bool(&args, "force", false);
            if worktree_id.is_empty() {
                return Err(anyhow::anyhow!(
                    "git_worktree_remove requires a 'worktree_id' argument"
                ));
            }
            let mut args_vec = vec!["worktree", "remove"];
            if force {
                args_vec.push("--force");
            }
            args_vec.push(worktree_id);
            run_git(path, &args_vec).map(|s| ToolResponseType::Text {
                content: s,
                metadata: None,
            })
        });
        self.register_tool("git_blame", |args, _ctx| async move {
            let path = arg_str(&args, "path", ".");
            let file = arg_str(&args, "file", "");
            if file.is_empty() {
                return Err(anyhow::anyhow!("git_blame requires a 'file' argument"));
            }
            let start_line = arg_u64(&args, "start_line", 1);
            let end_line = arg_u64(&args, "end_line", 0);
            let range = if end_line > 0 {
                format!("{},{}", start_line, end_line)
            } else {
                format!("{},$", start_line)
            };
            let args_vec = vec!["blame", "-L", range.as_str(), &file];
            run_git(path, &args_vec).map(|s| ToolResponseType::Text {
                content: s,
                metadata: None,
            })
        });
        self.register_tool("session_fork", |args, _ctx| async move {
            let session_id = arg_str(&args, "session_id", "");
            if session_id.is_empty() {
                return Err(anyhow::anyhow!(
                    "session_fork requires a 'session_id' argument"
                ));
            }
            let _new_task = arg_str(&args, "new_task", "");
            let worktree_name_default = format!("fork-{}", &session_id[..8.min(session_id.len())]);
            let worktree_name = arg_str(&args, "worktree_name", &worktree_name_default);

            // Create git worktree
            use std::process::Command;
            let output = Command::new("git")
                .args(["worktree", "add", worktree_name])
                .output()?;
            if !output.status.success() {
                return Err(anyhow::anyhow!(
                    "Failed to create worktree: {}",
                    String::from_utf8_lossy(&output.stderr)
                ));
            }

            // Return success with worktree path
            Ok(ToolResponseType::Text {
                content: format!(
                    "Session forked successfully. Worktree created at: {}. Session ID: {}",
                    worktree_name, session_id
                ),
                metadata: None,
            })
        });
        self.register_tool("web_search", |args, _ctx| async move {
            let query = arg_str(&args, "query", "");
            if query.is_empty() {
                return Err(anyhow::anyhow!("web_search requires a 'query' argument"));
            }
            let num_results = arg_u64(&args, "num_results", 10).min(50);
            let output =
                run_web_search(query, num_results)
                    .await
                    .map(|s| ToolResponseType::Text {
                        content: s,
                        metadata: None,
                    })?;
            Ok(output)
        });
        self.register_tool("web_fetch", |args, _ctx| async move {
            let url = arg_str(&args, "url", "");
            if url.is_empty() {
                return Err(anyhow::anyhow!("web_fetch requires a 'url' argument"));
            }
            let output = fetch_url(url).await.map(|s| ToolResponseType::Text {
                content: s,
                metadata: None,
            })?;
            Ok(output)
        });
        // Lazy loading: load additional tool schemas on demand
        self.register_tool("load_tools", |args, _ctx| async move {
            let tools: Vec<String> = args
                .get("tools")
                .and_then(|v| v.as_array())
                .map(|arr| {
                    arr.iter()
                        .filter_map(|v| v.as_str().map(|s| s.to_string()))
                        .collect()
                })
                .unwrap_or_default();

            let registry = ToolRegistry::new();
            let all_lazy = registry.get_lazy_tools();
            let loaded: Vec<ToolSchema> = all_lazy
                .into_iter()
                .filter(|t| tools.contains(&t.name))
                .collect();

            let schemas_json = serde_json::to_value(&loaded).unwrap_or(serde_json::Value::Null);
            Ok(ToolResponseType::Text {
                content: format!(
                    "Loaded {} tool(s):\n{}",
                    loaded.len(),
                    serde_json::to_string_pretty(&schemas_json).unwrap_or_default()
                ),
                metadata: None,
            })
        });
    }
    /// Call a tool with context and return structured response
    pub async fn call_tool(
        &self,
        name: &str,
        args: HashMap<String, Value>,
        ctx: ToolContext,
    ) -> Result<ToolResponseType> {
        let decision = {
            let mut policy = self.policy_engine.lock().unwrap();
            policy.check_tool(name, &args)
        };
        if !decision.allowed {
            return Ok(ToolResponseType::Error {
                content: format!("PolicyEngine blocked tool '{}': {}", name, decision.reason),
                metadata: None,
                code: Some("POLICY_DENIED".into()),
            });
        }
        if let Some(func) = self.tools.get(name) {
            func(args, ctx).await
        } else {
            Ok(ToolResponseType::Error {
                content: format!("Tool not found: {}", name),
                metadata: None,
                code: Some("TOOL_NOT_FOUND".into()),
            })
        }
    }

    /// Legacy compatibility: call tool and return string
    pub async fn call_tool_string(
        &self,
        name: &str,
        args: HashMap<String, Value>,
    ) -> Result<String> {
        let ctx = ToolContext::new();
        let result = self.call_tool(name, args, ctx).await?;
        match result {
            ToolResponseType::Text { content, .. } => Ok(content),
            ToolResponseType::Error { content, .. } => Err(anyhow::anyhow!(content)),
            ToolResponseType::Image { content, .. } => Ok(content),
        }
    }
    /// Perfil de herramientas expuesto al modelo.
    ///
    /// `Full` son las 14 herramientas especializadas. `BashOnly` expone solo
    /// `bash`: el prompt pesa mucho menos y los modelos pequeños no tienen que
    /// elegir entre 14 esquemas (mini-SWE-agent demuestra que un agente
    /// bash-only es competitivo y arranca más rápido).
    /// `Lazy` empieza con herramientas core y permite cargar más bajo demanda via `load_tools`.
    pub fn get_tools_schema_for(&self, profile: ToolProfile) -> Vec<ToolSchema> {
        let all = self.get_tools_schema();
        match profile {
            ToolProfile::Full => all,
            ToolProfile::BashOnly => all.into_iter().filter(|tool| tool.name == "bash").collect(),
            // Atomic: solo lectura y edición estructurada, sin shell. Cinco
            // esquemas cortos que caben en ventanas de 1–2K.
            ToolProfile::Atomic => all
                .into_iter()
                .filter(|tool| {
                    matches!(
                        tool.name.as_str(),
                        "read_file" | "list_dir" | "grep" | "write_file" | "edit"
                    )
                })
                .collect(),
            ToolProfile::Lazy => all
                .into_iter()
                .filter(|tool| {
                    matches!(
                        tool.name.as_str(),
                        "read_file"
                            | "write_file"
                            | "edit"
                            | "replace_lines"
                            | "list_dir"
                            | "bash"
                            | "run_command"
                            | "todo"
                            | "load_tools"
                    )
                })
                .collect(),
            // Minimal: solo read_file y grep (2 herramientas). Perfil ultra-ligero
            // para ventanas ≤ 1K tokens o modelos ultra-compactos (0.5B–1.5B).
            ToolProfile::Minimal => all
                .into_iter()
                .filter(|tool| matches!(tool.name.as_str(), "read_file" | "grep"))
                .collect(),
        }
    }

    /// Returns the additional tools available for lazy loading (not in initial schema)
    pub fn get_lazy_tools(&self) -> Vec<ToolSchema> {
        let all = self.get_tools_schema();
        all.into_iter()
            .filter(|tool| {
                matches!(
                    tool.name.as_str(),
                    "grep"
                        | "find_files"
                        | "repo_map"
                        | "run_python"
                        | "apply_patch"
                        | "git_add"
                        | "git_commit"
                        | "git_status"
                        | "git_diff"
                        | "git_rollback"
                        | "git_undo"
                        | "git_blame"
                )
            })
            .collect()
    }

    pub fn get_tools_schema(&self) -> Vec<ToolSchema> {
        vec![
            ToolSchema {
                name: "read_file".into(),
                description: "Read a file or a 1-based line range. Large files are capped at 400 lines by default; use start_line/end_line/max_lines for precise reads. Lines are prefixed with their 1-based number by default (numbered=false disables it); replace_lines needs those numbers. Refuses to read credential files (~/.ssh, ~/.aws, *.pem, id_rsa, ...) unless allow_sensitive_read is true.".into(),
                parameters: serde_json::json!({"type":"object","properties":{"path":{"type":"string"},"start_line":{"type":"integer","description":"First line, 1-based (default 1)"},"end_line":{"type":"integer","description":"Last line, inclusive"},"max_lines":{"type":"integer","description":"Maximum lines to return (default 400, max 2000)"},"numbered":{"type":"boolean","description":"Prefix each line with its 1-based number (default true; needed before replace_lines)"},"allow_sensitive_read":{"type":"boolean","description":"Permit reading a credential-like path"}},"required":["path"]}),
            },
            ToolSchema {
                name: "write_file".into(),
                description: "Write a file (create or replace). Args: path, content (both required; include path or the call fails). For EXISTING files, whole-file rewrites are allowed and checked BEFORE writing with tree-sitter: syntax errors and deletion of existing functions/classes are rejected (the file is left untouched); changing a function body is allowed. Refuses to shrink a 40+ line file below 25% unless allow_shrink is true. Project manifests require allow_manifest_overwrite. Creates parent directories automatically.".into(),
                parameters: serde_json::json!({"type":"object","properties":{"path":{"type":"string"},"content":{"type":"string"},"allow_shrink":{"type":"boolean","description":"Authorise a rewrite that deletes most of the file or existing functions/classes"},"allow_manifest_overwrite":{"type":"boolean","description":"Authorise replacing an existing project manifest (Cargo.toml, package.json, ...)"}},"required":["path","content"]}),
            },
            ToolSchema {
                name: "edit".into(),
                description: "Edit an existing file by replacing an exact fragment. Args: path, old_string (copied exactly from read_file), new_string. Fails if old_string is missing or appears more than once (use replace_all or more context). Refuses to shrink a 40+ line file below 25% of its length unless allow_shrink is true, and refuses to replace a whole project manifest unless allow_manifest_overwrite is true. If you cannot reproduce the exact text, use replace_lines instead. Do NOT stop at reading: when the request asks to change, fix, correct or edit text, this is the tool that performs the change.".into(),
                parameters: serde_json::json!({"type":"object","properties":{"path":{"type":"string"},"old_string":{"type":"string"},"new_string":{"type":"string"},"replace_all":{"type":"boolean","description":"Replace every occurrence (default false)"},"allow_shrink":{"type":"boolean","description":"Permit a replacement that removes most of the file"},"allow_manifest_overwrite":{"type":"boolean","description":"Permit replacing a whole project manifest (Cargo.toml, package.json, ...)"}},"required":["path","old_string","new_string"]}),
            },
            ToolSchema {
                name: "replace_lines".into(),
                description: "Replace a 1-based inclusive line range with new content. Args: path, start_line, end_line, new_content (all required; include path or the call fails; new_content is NOT new_string). Deterministic: no need to reproduce existing text. Use end_line = start_line - 1 to insert without deleting. Read the file first with read_file (numbered: true) to get the real line numbers. Returns the resulting lines so you can verify. Do NOT stop at reading: when the request asks to change a range of lines, this is the tool that performs the change.".into(),
                parameters: serde_json::json!({"type":"object","properties":{"path":{"type":"string"},"start_line":{"type":"integer","description":"First line to replace (1-based)"},"end_line":{"type":"integer","description":"Last line to replace, inclusive; start_line-1 inserts"},"new_content":{"type":"string","description":"Replacement text (empty string deletes the range)"},"allow_manifest_overwrite":{"type":"boolean","description":"Permit replacing most of a project manifest"}},"required":["path","start_line","end_line","new_content"]}),
            },
            ToolSchema {
                name: "list_dir".into(),
                description: "List a directory (sorted; directories end with '/')".into(),
                parameters: serde_json::json!({"type":"object","properties":{"path":{"type":"string"}},"required":["path"]}),
            },
            ToolSchema {
                name: "run_command".into(),
                description: "Run a shell command. The process is killed if it exceeds the timeout. Set sandbox=true to run inside bubblewrap (no network by default, workspace writable); with LAI_REQUIRE_SANDBOX=1 the sandbox is mandatory and fails closed. Refuses obvious manifest destruction (redirect/rm/tee over Cargo.toml, package.json, ...) unless allow_manifest_overwrite is true.".into(),
                parameters: serde_json::json!({"type":"object","properties":{"command":{"type":"string"},"cwd":{"type":"string"},"timeout":{"type":"integer","description":"Seconds before the command is killed (default 300, max 3600)"},"sandbox":{"type":"boolean","description":"Run inside bubblewrap (default true; set false to disable unless LAI_REQUIRE_SANDBOX is set)"},"sandbox_network":{"type":"boolean","description":"Allow network inside the sandbox (default false)"},"allow_manifest_overwrite":{"type":"boolean","description":"Permit a command that overwrites or deletes a project manifest"}},"required":["command"]}),
            },
            ToolSchema {
                name: "bash".into(),
                description: "Run one shell command (same as run_command). Use it to inspect the repo and edit files with heredocs. Honors the same sandbox and manifest rules.".into(),
                parameters: serde_json::json!({"type":"object","properties":{"command":{"type":"string"},"cwd":{"type":"string"},"timeout":{"type":"integer","description":"Seconds before the command is killed (default 300, max 3600)"},"sandbox":{"type":"boolean","description":"Run inside bubblewrap (default true; set false to disable unless LAI_REQUIRE_SANDBOX is set)"},"sandbox_network":{"type":"boolean","description":"Allow network inside the sandbox (default false)"},"allow_manifest_overwrite":{"type":"boolean","description":"Permit a command that overwrites or deletes a project manifest"}},"required":["command"]}),
            },
            ToolSchema {
                name: "grep".into(),
                description: "Search files for a literal or regex pattern. Skips .git, target, node_modules and similar build/VCS directories. Returns 'path:line: text'.".into(),
                parameters: serde_json::json!({"type":"object","properties":{"pattern":{"type":"string"},"path":{"type":"string","description":"File or directory (default '.')"},"regex":{"type":"boolean","description":"Treat pattern as a regular expression"},"case_insensitive":{"type":"boolean"},"glob":{"type":"string","description":"Only search files matching this glob, e.g. '*.rs'"},"max_results":{"type":"integer","description":"Default 200, max 1000"}},"required":["pattern"]}),
            },
            ToolSchema {
                name: "find_files".into(),
                description: "Find files by glob pattern (supports 'src/**/*.rs'). Skips build/VCS directories.".into(),
                parameters: serde_json::json!({"type":"object","properties":{"pattern":{"type":"string"},"path":{"type":"string","description":"Directory (default '.')"},"max_results":{"type":"integer","description":"Default 200, max 1000"}},"required":["pattern"]}),
            },
            ToolSchema {
                name: "repo_map".into(),
                description: "Repo symbol map for Python/Rust/JS/TS/Go/C/C++ files (skips build/VCS directories). Uses a SHA-256 incremental cache in .lai/repomap-cache.json and ranks files by query relevance plus approximate incoming references.".into(),
                parameters: serde_json::json!({"type":"object","properties":{"path":{"type":"string"},"max_chars":{"type":"integer","description":"Maximum output size (default 8000)"},"query":{"type":"string","description":"Optional terms (symbol/path) used to prioritize the map"}},"required":["path"]}),
            },
            ToolSchema {
                name: "run_python".into(),
                description: "Run Python code in a temporary file. The process is killed if it exceeds the timeout. Set sandbox=true to run inside bubblewrap; with LAI_REQUIRE_SANDBOX=1 the sandbox is mandatory and fails closed.".into(),
                parameters: serde_json::json!({"type":"object","properties":{"code":{"type":"string"},"timeout":{"type":"integer","description":"Seconds before the process is killed (default 60, max 600)"},"sandbox":{"type":"boolean","description":"Run inside bubblewrap (default true; set false to disable unless LAI_REQUIRE_SANDBOX is set)"},"sandbox_network":{"type":"boolean","description":"Allow network inside the sandbox (default false)"}},"required":["code"]}),
            },
            ToolSchema {
                name: "todo".into(),
                description: "Maintain a short task list for multi-step work (max 20). Args: action (set|add|done|list|clear), items (array of strings for set), text (for add), index (1-based, for done). Keep it short and update it as you go.".into(),
                parameters: serde_json::json!({"type":"object","properties":{"action":{"type":"string","enum":["set","add","done","list","clear"]},"items":{"type":"array","items":{"type":"string"}},"text":{"type":"string"},"index":{"type":"integer"}},"required":["action"]}),
            },
            ToolSchema {
                name: "apply_patch".into(),
                description: "Apply a unified diff to an existing file (git apply --check first, then apply). 'path' is the repository root. Returns an ERROR if the hunk does not match: nothing is written in that case, so read the file with read_file before retrying. Refuses to replace or delete a whole project manifest unless allow_manifest_overwrite is true.".into(),
                parameters: serde_json::json!({"type":"object","properties":{"path":{"type":"string"},"patch":{"type":"string"},"allow_manifest_overwrite":{"type":"boolean","description":"Permit a patch that replaces or deletes a whole project manifest"}},"required":["path","patch"]}),
            },
            ToolSchema {
                name: "git_add".into(),
                description: "Stage files so they are included in the NEXT commit (git add). Run this BEFORE git_commit. It does not create a commit and does not show the status.".into(),
                parameters: serde_json::json!({"type":"object","properties":{"path":{"type":"string"},"files":{"type":"string"}},"required":["path"]}),
            },
            ToolSchema {
                name: "git_commit".into(),
                description: "Create a commit from what is already staged (git commit -m). Staging is a separate step: use git_add first. Use it when the request says commit or save the changes in git. It does not stage anything itself.".into(),
                parameters: serde_json::json!({"type":"object","properties":{"path":{"type":"string"},"message":{"type":"string"}},"required":["path"]}),
            },
            ToolSchema {
                name: "git_status".into(),
                description: "Show the working tree status (git status): which files are modified, staged or untracked. It only reports; it does not stage, commit or revert. Use it when the request asks what changed or the state of the repository.".into(),
                parameters: serde_json::json!({"type":"object","properties":{"path":{"type":"string"}},"required":["path"]}),
            },
            ToolSchema {
                name: "git_diff".into(),
                description: "Show the changes themselves as a unified diff (git diff). Use it when the request asks to see the diff or the actual lines that changed; use git_status when only the list/state of files is needed.".into(),
                parameters: serde_json::json!({"type":"object","properties":{"path":{"type":"string"}},"required":["path"]}),
            },
            ToolSchema {
                name: "git_rollback".into(),
                description: "Git reset --hard to a target (default HEAD~1). Use with caution: discards uncommitted changes.".into(),
                parameters: serde_json::json!({"type":"object","properties":{"path":{"type":"string"},"target":{"type":"string","default":"HEAD~1"}},"required":["path"]}),
            },
            ToolSchema {
                name: "git_undo".into(),
                description: "Git reset HEAD~1 (soft) — undo last commit but keep changes unstaged. Safer than rollback.".into(),
                parameters: serde_json::json!({"type":"object","properties":{"path":{"type":"string"}},"required":["path"]}),
            },
            ToolSchema {
                name: "git_worktree_add".into(),
                description: "Git worktree add — create a new working tree linked to the repo".into(),
                parameters: serde_json::json!({"type":"object","properties":{"path":{"type":"string"},"name":{"type":"string"}},"required":["path","name"]}),
            },
            ToolSchema {
                name: "git_worktree_list".into(),
                description: "Git worktree list — list all working trees linked to the repo".into(),
                parameters: serde_json::json!({"type":"object","properties":{"path":{"type":"string"}},"required":["path"]}),
            },
            ToolSchema {
                name: "git_worktree_remove".into(),
                description: "Git worktree remove — remove a working tree linked to the repo".into(),
                parameters: serde_json::json!({"type":"object","properties":{"path":{"type":"string"},"worktree_id":{"type":"string"},"force":{"type":"boolean"}},"required":["path","worktree_id"]}),
            },
            ToolSchema {
                name: "git_blame".into(),
                description: "Git blame — show author and revision per line for a file. Optional start_line and end_line to limit range.".into(),
                parameters: serde_json::json!({"type":"object","properties":{"path":{"type":"string"},"file":{"type":"string"},"start_line":{"type":"integer","default":1},"end_line":{"type":"integer","default":0}},"required":["path","file"]}),
            },
            ToolSchema {
                name: "session_fork".into(),
                description: "Fork a session by creating a git worktree. Creates a new working tree linked to the repo with the session's state. Args: session_id (string, required), new_task (string, optional), worktree_name (string, optional).".into(),
                parameters: serde_json::json!({"type":"object","properties":{"session_id":{"type":"string"},"new_task":{"type":"string"},"worktree_name":{"type":"string"}},"required":["session_id"]}),
            },
            ToolSchema {
                name: "web_search".into(),
                description: "Search the web using a search engine and return formatted results".into(),
                parameters: serde_json::json!({"type":"object","properties":{"query":{"type":"string","description":"Search query"},"num_results":{"type":"integer","description":"Number of results to return (default 10, max 50)"}},"required":["query"]}),
            },
            ToolSchema {
                name: "web_fetch".into(),
                description: "Fetch content from a URL and return the page content as text".into(),
                parameters: serde_json::json!({"type":"object","properties":{"url":{"type":"string","description":"URL to fetch"}},"required":["url"]}),
            },
            ToolSchema {
                name: "load_tools".into(),
                description: "Load additional tool schemas on demand. Use when you need capabilities not in the initial toolset (grep, find_files, repo_map, run_python, apply_patch, git_*). Args: tools (array of tool names to load). Returns the loaded tool schemas.".into(),
                parameters: serde_json::json!({"type":"object","properties":{"tools":{"type":"array","items":{"type":"string"},"description":"Names of tools to load: grep, find_files, repo_map, run_python, apply_patch, git_add, git_commit, git_status, git_diff, git_rollback, git_undo, git_worktree_add, git_worktree_list, git_worktree_remove, git_blame, session_fork"}},"required":["tools"]}),
            },
        ]
    }
}
impl Default for ToolRegistry {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn args(value: Value) -> HashMap<String, Value> {
        serde_json::from_value(value).expect("test arguments must be an object")
    }

    fn text(value: &str) -> String {
        value.to_string()
    }

    #[tokio::test]
    async fn read_tools_resolve_paths_against_context_working_dir() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(dir.path().join("hello.txt"), "hola working dir\n").unwrap();
        std::fs::create_dir_all(dir.path().join("sub")).unwrap();
        std::fs::write(dir.path().join("sub/x.py"), "def x():\n    return 1\n").unwrap();

        let registry = ToolRegistry::new();
        let ctx = ToolContext::new().with_working_dir(dir.path().to_string_lossy().to_string());

        let read = registry
            .call_tool("read_file", args(json!({"path": "hello.txt"})), ctx.clone())
            .await
            .unwrap();
        match read {
            ToolResponseType::Text { content, .. } => {
                assert!(content.contains("hola working dir"), "{content}")
            }
            other => panic!("read_file devolvió {other:?}"),
        }

        let list = registry
            .call_tool("list_dir", args(json!({"path": "sub"})), ctx.clone())
            .await
            .unwrap();
        match list {
            ToolResponseType::Text { content, .. } => {
                assert!(content.contains("x.py"), "{content}")
            }
            other => panic!("list_dir devolvió {other:?}"),
        }

        let grep = registry
            .call_tool(
                "grep",
                args(json!({"pattern": "return 1", "path": "sub"})),
                ctx.clone(),
            )
            .await
            .unwrap();
        match grep {
            ToolResponseType::Text { content, .. } => {
                assert!(content.contains("x.py"), "{content}")
            }
            other => panic!("grep devolvió {other:?}"),
        }

        let find = registry
            .call_tool(
                "find_files",
                args(json!({"pattern": "*.py", "path": "."})),
                ctx,
            )
            .await
            .unwrap();
        match find {
            ToolResponseType::Text { content, .. } => {
                assert!(content.contains("x.py"), "{content}")
            }
            other => panic!("find_files devolvió {other:?}"),
        }
    }

    #[test]
    fn read_file_honours_line_range() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("sample.txt");
        fs::write(&file, "one\ntwo\nthree\nfour\n").unwrap();

        let out = read_file_tool(&args(json!({
            "path": file.to_string_lossy(),
            "start_line": 2,
            "end_line": 3
        })))
        .unwrap();

        assert!(out.contains("lines 2-3 of 4"), "{out}");
        // Con numbered:true, las líneas vienen con número y tab: "2\ttwo"
        assert!(out.contains("2\t") && out.contains("\tthree"), "{out}");
        assert!(!out.contains("one"), "{out}");
    }

    #[test]
    fn read_file_caps_large_files_by_default() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("large.txt");
        let content: String = (1..=500).map(|i| format!("line {i}\n")).collect();
        fs::write(&file, content).unwrap();

        let out = read_file_tool(&args(json!({"path": file.to_string_lossy()}))).unwrap();

        assert!(out.contains("lines 1-400 of 500"), "{out}");
        assert!(out.contains("100 more lines"), "{out}");
    }

    #[test]
    fn read_file_rejects_binary_files() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("binary.bin");
        fs::write(&file, [0xff, 0x00, 0x41]).unwrap();

        let err = read_file_tool(&args(json!({"path": file.to_string_lossy()}))).unwrap_err();
        assert!(err.to_string().contains("binary file"), "{err}");
    }

    #[test]
    fn read_file_rejects_directories_with_an_actionable_error() {
        let dir = tempfile::tempdir().unwrap();
        let subdir = dir.path().join("src");
        fs::create_dir(&subdir).unwrap();
        fs::write(subdir.join("main.rs"), "fn main() {}\n").unwrap();

        let err = read_file_tool(&args(json!({"path": subdir.to_string_lossy()})))
            .unwrap_err()
            .to_string();
        assert!(err.contains("es un directorio"), "{err}");
        assert!(err.contains("list_dir"), "{err}");
        assert!(subdir.is_dir());

        // La misma guarda debe aplicar cuando la ruta relativa se resuelve
        // contra el working_dir del contexto.
        let working_dir = dir.path().to_string_lossy().to_string();
        let err = read_file_tool_in(&args(json!({"path": "src"})), Some(&working_dir))
            .unwrap_err()
            .to_string();
        assert!(err.contains("es un directorio"), "{err}");
    }

    #[test]
    fn grep_supports_regex_case_and_glob_and_skips_noise() {
        let dir = tempfile::tempdir().unwrap();
        fs::create_dir_all(dir.path().join("src")).unwrap();
        fs::create_dir_all(dir.path().join("target")).unwrap();
        fs::create_dir_all(dir.path().join("node_modules")).unwrap();
        fs::write(dir.path().join("src/a.rs"), "Hello world\nsecond HELLO\n").unwrap();
        fs::write(dir.path().join("target/b.rs"), "Hello target\n").unwrap();
        fs::write(dir.path().join("node_modules/c.rs"), "Hello node\n").unwrap();

        let out = grep_tool(&args(json!({
            "pattern": "h.llo",
            "path": dir.path().to_string_lossy(),
            "regex": true,
            "case_insensitive": true,
            "glob": "*.rs"
        })))
        .unwrap();

        assert!(out.contains("a.rs:1:"), "{out}");
        assert!(out.contains("a.rs:2:"), "{out}");
        assert!(!out.contains("target"), "{out}");
        assert!(!out.contains("node_modules"), "{out}");
    }

    #[test]
    fn grep_reports_missing_path_instead_of_no_matches() {
        let dir = tempfile::tempdir().unwrap();
        let missing = dir.path().join("no-existe");
        let err = grep_tool(&args(json!({
            "pattern": "x",
            "path": missing.to_string_lossy()
        })))
        .unwrap_err()
        .to_string();
        assert!(err.contains("no existe"), "{err}");
    }

    #[test]
    fn find_files_reports_missing_path() {
        let dir = tempfile::tempdir().unwrap();
        let missing = dir.path().join("no-existe");
        let err = find_files_tool(&args(json!({
            "pattern": "*.rs",
            "path": missing.to_string_lossy()
        })))
        .unwrap_err()
        .to_string();
        assert!(err.contains("no existe"), "{err}");
    }

    #[test]
    fn grep_reports_invalid_regex_instead_of_panicking() {
        let dir = tempfile::tempdir().unwrap();
        let err = grep_tool(&args(json!({
            "pattern": "(",
            "path": dir.path().to_string_lossy(),
            "regex": true
        })))
        .unwrap_err();
        assert!(err.to_string().contains("invalid regex"), "{err}");
    }

    #[test]
    fn find_files_reports_invalid_glob_instead_of_panicking() {
        let dir = tempfile::tempdir().unwrap();
        let err = find_files_tool(&args(json!({
            "pattern": "[",
            "path": dir.path().to_string_lossy()
        })))
        .unwrap_err();
        assert!(err.to_string().contains("invalid glob"), "{err}");
    }

    #[test]
    fn find_files_matches_relative_paths() {
        let dir = tempfile::tempdir().unwrap();
        fs::create_dir_all(dir.path().join("src/nested")).unwrap();
        fs::write(dir.path().join("src/nested/a.rs"), "fn main() {}\n").unwrap();
        fs::write(dir.path().join("src/ignored.txt"), "x\n").unwrap();

        let out = find_files_tool(&args(json!({
            "pattern": "src/**/*.rs",
            "path": dir.path().to_string_lossy()
        })))
        .unwrap();

        assert!(out.contains("a.rs"), "{out}");
        assert!(!out.contains("ignored.txt"), "{out}");
    }

    /// Sin coincidencias no se devuelve un vacío mudo: se sugiere el
    /// siguiente paso verificable con un patrón más amplio.
    #[test]
    fn find_files_suggests_wider_pattern_when_empty() {
        let dir = tempfile::tempdir().unwrap();
        let out = find_files_tool(&args(json!({
            "pattern": "pprint.py",
            "path": dir.path().to_string_lossy()
        })))
        .unwrap();
        assert!(out.starts_with("[]"), "{out}");
        assert!(
            out.contains("*pprint*"),
            "debe sugerir patrón amplio: {out}"
        );
        assert!(out.contains("list_dir"), "{out}");
    }

    #[test]
    fn list_dir_is_sorted_and_marks_directories() {
        let dir = tempfile::tempdir().unwrap();
        fs::create_dir(dir.path().join("beta")).unwrap();
        fs::create_dir(dir.path().join("alpha")).unwrap();
        fs::write(dir.path().join("z.txt"), "z").unwrap();

        let out = list_dir_tool(&args(json!({"path": dir.path().to_string_lossy()}))).unwrap();
        let entries: Vec<String> = serde_json::from_str(&out).unwrap();

        assert_eq!(entries, vec!["alpha/", "beta/", "z.txt"]);
        assert!(text(&out).contains("alpha/"));
    }

    /// El caso real del piloto: 1911 líneas del core de Django reemplazadas por
    /// las 18 líneas de un ejemplo. Sin `allow_shrink`, write_file debe
    /// bloquearlo aunque el archivo no tenga funciones: la guarda de tamaño no
    /// depende del lenguaje.
    #[test]
    fn write_file_refuses_to_destroy_a_large_file() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("base.py");
        let original: String = (0..1911).map(|i| format!("line {i}\n")).collect();
        fs::write(&path, &original).unwrap();

        let err = write_file_tool(&args(json!({
            "path": path.to_string_lossy(),
            "content": "from uuid import uuid4\nfrom django.db import models\n"
        })))
        .unwrap_err()
        .to_string();

        assert!(err.contains("allow_shrink"), "{err}");
        assert!(err.contains("1911"), "{err}");
        // El archivo original sigue intacto.
        assert_eq!(fs::read_to_string(&path).unwrap(), original);
    }

    #[test]
    fn write_file_allows_shrink_with_explicit_flag() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("big.py");
        let original: String = (0..40).map(|i| format!("line {i}\n")).collect();
        fs::write(&path, &original).unwrap();

        // Con autorización explícita se permite la reescritura destructiva.
        let out = write_file_tool(&args(json!({
            "path": path.to_string_lossy(),
            "content": "short\n",
            "allow_shrink": true
        })))
        .unwrap();

        assert!(out.contains("verificado"), "{out}");
        assert_eq!(fs::read_to_string(&path).unwrap(), "short\n");
    }

    #[test]
    fn write_file_allows_growing_and_moderate_edits() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("mod.rs");
        fs::write(&path, "a\nb\nc\n").unwrap();

        // write_file PERMITIDO para archivos existentes con verificación.
        let out = write_file_tool(&args(json!({
            "path": path.to_string_lossy(),
            "content": "a\nb\nc\nd\ne\n"
        })))
        .unwrap();
        assert!(out.contains("verificado"), "{out}");
        assert_eq!(fs::read_to_string(&path).unwrap(), "a\nb\nc\nd\ne\n");

        // Archivo nuevo: write_file debe funcionar.
        let new_file = dir.path().join("new.rs");
        write_file_tool(&args(json!({
            "path": new_file.to_string_lossy(),
            "content": "new content\n"
        })))
        .unwrap();
        assert_eq!(fs::read_to_string(&new_file).unwrap(), "new content\n");
    }

    #[test]
    fn write_file_rejects_a_directory_target_without_touching_it() {
        let dir = tempfile::tempdir().unwrap();
        let target = dir.path().join("carpeta");
        fs::create_dir(&target).unwrap();
        fs::write(target.join("keep.txt"), "intacto\n").unwrap();

        let err = write_file_tool(&args(json!({
            "path": target.to_string_lossy(),
            "content": "no debe escribirse\n"
        })))
        .unwrap_err()
        .to_string();

        assert!(err.contains("es un directorio"), "{err}");
        assert!(target.is_dir(), "el directorio debe seguir existiendo");
        assert_eq!(
            fs::read_to_string(target.join("keep.txt")).unwrap(),
            "intacto\n"
        );
    }

    /// Regresión: una reescritura whole-file que corrige el cuerpo de una
    /// función DEBE permitirse. La verificación protege contra la pérdida de
    /// funciones, no contra el cambio que la tarea pide.
    #[test]
    fn write_file_allows_rewriting_a_function_body() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("lib.rs");
        fs::write(&path, "pub fn add(a: i32, b: i32) -> i32 {\n    a - b\n}\n").unwrap();

        let out = write_file_tool(&args(json!({
            "path": path.to_string_lossy(),
            "content": "pub fn add(a: i32, b: i32) -> i32 {\n    a + b\n}\n"
        })))
        .unwrap();

        assert!(out.contains("verificado"), "{out}");
        assert_eq!(
            fs::read_to_string(&path).unwrap(),
            "pub fn add(a: i32, b: i32) -> i32 {\n    a + b\n}\n"
        );
    }

    /// Los cuerpos con líneas en blanco también deben poder cambiar: la
    /// heurística regex anterior cortaba el cuerpo en la primera línea vacía.
    #[test]
    fn write_file_allows_python_body_change_with_blank_lines() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("math_utils.py");
        let original = "def multiply(a, b):\n    result = a * b\n\n    return result\n";
        fs::write(&path, original).unwrap();

        let out = write_file_tool(&args(json!({
            "path": path.to_string_lossy(),
            "content": "def multiply(a, b):\n    result = a * b\n\n    return -result\n"
        })))
        .unwrap();

        assert!(out.contains("verificado"), "{out}");
        assert!(fs::read_to_string(&path)
            .unwrap()
            .contains("return -result"));
    }

    /// Los bloques anidados no deben confundir la verificación (el regex
    /// anterior se detenía en la primera llave de cierre).
    #[test]
    fn write_file_allows_changes_inside_nested_blocks() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("nested.rs");
        let original =
            "pub fn sign(x: i32) -> i32 {\n    if x > 0 {\n        1\n    } else {\n        -1\n    }\n}\n";
        fs::write(&path, original).unwrap();

        let out = write_file_tool(&args(json!({
            "path": path.to_string_lossy(),
            "content": "pub fn sign(x: i32) -> i32 {\n    if x >= 0 {\n        1\n    } else {\n        -1\n    }\n}\n"
        })))
        .unwrap();

        assert!(out.contains("verificado"), "{out}");
    }

    /// Eliminar una función existente es destructivo: se rechaza antes de
    /// escribir y el archivo queda intacto.
    #[test]
    fn write_file_rejects_removing_an_existing_function() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("lib.py");
        let original = "def add(a, b):\n    return a + b\n\ndef sub(a, b):\n    return a - b\n";
        fs::write(&path, original).unwrap();

        let err = write_file_tool(&args(json!({
            "path": path.to_string_lossy(),
            "content": "def add(a, b):\n    return a + b\n"
        })))
        .unwrap_err()
        .to_string();

        assert!(err.contains("elimina símbolos"), "{err}");
        assert!(err.contains("sub"), "{err}");
        assert_eq!(fs::read_to_string(&path).unwrap(), original);
    }

    /// Una reescritura que rompe la sintaxis se rechaza antes de escribir.
    #[test]
    fn write_file_rejects_a_rewrite_that_introduces_syntax_errors() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("broken.py");
        let original = "def add(a, b):\n    return a + b\n";
        fs::write(&path, original).unwrap();

        let err = write_file_tool(&args(json!({
            "path": path.to_string_lossy(),
            "content": "def add(a, b)\n    return a + b\n"
        })))
        .unwrap_err()
        .to_string();

        assert!(err.contains("errores de sintaxis"), "{err}");
        assert_eq!(fs::read_to_string(&path).unwrap(), original);
    }

    /// Caso real del benchmark del 2026-11-26: el agente sustituyó `Cargo.toml`
    /// por uno inventado y el proyecto dejó de compilar.
    /// Los manifiestos siguen BLOQUEADOS sin allow_manifest_overwrite.
    #[test]
    fn write_file_refuses_to_replace_a_manifest_without_flag() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("Cargo.toml");
        let original = "[package]\nname = \"real\"\nversion = \"0.1.0\"\n";
        fs::write(&path, original).unwrap();

        let err = write_file_tool(&args(json!({
            "path": path.to_string_lossy(),
            "content": "[package]\nname = \"invented\"\n"
        })))
        .unwrap_err()
        .to_string();

        // Mensaje específico para manifiestos
        assert!(err.contains("manifiesto"), "{err}");
        assert!(err.contains("allow_manifest_overwrite"), "{err}");
        assert_eq!(fs::read_to_string(&path).unwrap(), original);
    }

    #[test]
    fn write_file_allows_manifest_overwrite_with_explicit_flag() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("package.json");
        fs::write(&path, "{\"name\":\"real\"}\n").unwrap();

        // Con allow_manifest_overwrite=true, write_file PERMITIDO con verificación.
        // JSON no tiene funciones, así que verificación pasa.
        let out = write_file_tool(&args(json!({
            "path": path.to_string_lossy(),
            "content": "{\"name\":\"new\"}\n",
            "allow_manifest_overwrite": true
        })))
        .unwrap();

        assert!(out.contains("verificado"), "{out}");
        assert_eq!(fs::read_to_string(&path).unwrap(), "{\"name\":\"new\"}\n");
    }

    #[test]
    fn write_file_can_create_a_new_manifest() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("pyproject.toml");

        write_file_tool(&args(json!({
            "path": path.to_string_lossy(),
            "content": "[project]\nname = \"nuevo\"\n"
        })))
        .unwrap();

        assert!(path.is_file());
    }

    #[test]
    fn edit_replaces_a_unique_fragment() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("a.py");
        fs::write(&path, "def suma(a, b):\n    return a - b\n").unwrap();

        let out = edit_file_tool(&args(json!({
            "path": path.to_string_lossy(),
            "old_string": "return a - b",
            "new_string": "return a + b"
        })))
        .unwrap();

        assert!(out.contains("1 reemplazo"), "{out}");
        assert_eq!(
            fs::read_to_string(&path).unwrap(),
            "def suma(a, b):\n    return a + b\n"
        );
    }

    #[test]
    fn edit_refuses_ambiguous_fragments_without_replace_all() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("a.py");
        let original = "x = 1\ny = 1\n";
        fs::write(&path, original).unwrap();

        let err = edit_file_tool(&args(json!({
            "path": path.to_string_lossy(),
            "old_string": "= 1",
            "new_string": "= 2"
        })))
        .unwrap_err()
        .to_string();

        assert!(err.contains("2 veces"), "{err}");
        assert_eq!(fs::read_to_string(&path).unwrap(), original);
    }

    #[test]
    fn edit_reports_missing_fragment_without_writing() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("a.py");
        fs::write(&path, "hola\n").unwrap();

        let err = edit_file_tool(&args(json!({
            "path": path.to_string_lossy(),
            "old_string": "adios",
            "new_string": "hola"
        })))
        .unwrap_err()
        .to_string();

        assert!(err.contains("no aparece"), "{err}");
        assert_eq!(fs::read_to_string(&path).unwrap(), "hola\n");
    }

    #[test]
    fn edit_replace_all_changes_every_occurrence() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("a.py");
        fs::write(&path, "x = 1\ny = 1\n").unwrap();

        edit_file_tool(&args(json!({
            "path": path.to_string_lossy(),
            "old_string": "= 1",
            "new_string": "= 2",
            "replace_all": true
        })))
        .unwrap();

        assert_eq!(fs::read_to_string(&path).unwrap(), "x = 2\ny = 2\n");
    }

    #[test]
    fn edit_refuses_to_destroy_the_whole_file() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("pastebin.py");
        let original: String = (0..71).map(|i| format!("line {i}\n")).collect();
        fs::write(&path, &original).unwrap();

        let err = edit_file_tool(&args(json!({
            "path": path.to_string_lossy(),
            "old_string": original,
            "new_string": "import sys\n"
        })))
        .unwrap_err()
        .to_string();

        assert!(err.contains("edit rechazado"), "{err}");
        assert_eq!(fs::read_to_string(&path).unwrap(), original);
    }

    #[test]
    fn edit_refuses_to_replace_a_whole_manifest() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("pyproject.toml");
        let original = "[project]\nname = \"real\"\nversion = \"1.0\"\n";
        fs::write(&path, original).unwrap();

        let err = edit_file_tool(&args(json!({
            "path": path.to_string_lossy(),
            "old_string": original,
            "new_string": "[project]\nname = \"invented\"\n"
        })))
        .unwrap_err()
        .to_string();

        assert!(err.contains("manifiesto"), "{err}");
        assert!(err.contains("allow_manifest_overwrite"), "{err}");
        assert_eq!(fs::read_to_string(&path).unwrap(), original);
    }

    #[test]
    fn edit_allows_a_targeted_manifest_change() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("Cargo.toml");
        fs::write(&path, "[package]\nname = \"real\"\n\n[dependencies]\n").unwrap();

        edit_file_tool(&args(json!({
            "path": path.to_string_lossy(),
            "old_string": "[dependencies]\n",
            "new_string": "[dependencies]\nserde = \"1\"\n"
        })))
        .unwrap();

        assert_eq!(
            fs::read_to_string(&path).unwrap(),
            "[package]\nname = \"real\"\n\n[dependencies]\nserde = \"1\"\n"
        );
    }

    #[test]
    fn edit_rejects_identical_strings() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("a.py");
        fs::write(&path, "hola\n").unwrap();

        let err = edit_file_tool(&args(json!({
            "path": path.to_string_lossy(),
            "old_string": "hola",
            "new_string": "hola"
        })))
        .unwrap_err()
        .to_string();

        // El texto existe en el archivo: se informa de que ya está aplicado.
        assert!(err.contains("YA contiene"), "{err}");
    }

    #[test]
    fn write_file_requires_path() {
        let err = write_file_tool(&args(json!({"content": "x"})))
            .unwrap_err()
            .to_string();
        assert!(err.contains("path"), "{err}");
    }

    #[test]
    fn write_file_requires_content_instead_of_truncating() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("keep.txt");
        fs::write(&path, "important\n").unwrap();

        let err = write_file_tool(&args(json!({"path": path.to_string_lossy()})))
            .unwrap_err()
            .to_string();

        assert!(err.contains("content"), "{err}");
        // Un `content` ausente no puede convertirse en un archivo vacío.
        assert_eq!(fs::read_to_string(&path).unwrap(), "important\n");
    }

    #[test]
    fn apply_patch_rejects_a_file_instead_of_silently_using_cwd() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("real.txt");
        fs::write(&file, "alpha\n").unwrap();

        let err = apply_patch_tool(&args(json!({
            "path": file.to_string_lossy(),
            "patch": "--- a/real.txt\n+++ b/real.txt\n@@ -1 +1 @@\n-alpha\n+beta\n"
        })))
        .unwrap_err()
        .to_string();

        assert!(err.contains("directorio"), "{err}");
        assert_eq!(fs::read_to_string(&file).unwrap(), "alpha\n");
    }

    #[test]
    fn repo_map_extracts_rust_visibility_and_async_symbols() {
        let source = "\
pub async fn fetch() {}\n\
async fn load() {}\n\
pub fn run() {}\n\
fn private() {}\n\
struct Foo {\n\
}\n\
pub struct Bar<T> {}\n\
class Baz(Base):\n\
    pass\n\
async def go():\n\
    pass\n\
";
        let symbols = symbols_in_source(source);

        for expected in [
            "  fn fetch",
            "  fn load",
            "  fn run",
            "  fn private",
            "  struct Foo",
            "  struct Bar",
            "  class Baz",
            "  def go",
        ] {
            assert!(
                symbols.iter().any(|s| s == expected),
                "missing {expected:?} in {symbols:?}"
            );
        }
        assert!(
            !symbols.iter().any(|s| s.contains("c fn")),
            "async fn was sliced incorrectly: {symbols:?}"
        );
    }

    #[test]
    fn bash_profile_exposes_only_the_shell_tool() {
        let registry = ToolRegistry::new();
        let full = registry.get_tools_schema_for(ToolProfile::Full);
        let bash = registry.get_tools_schema_for(ToolProfile::BashOnly);

        assert!(full.len() > 10);
        assert_eq!(bash.len(), 1, "el perfil mínimo debe exponer una sola tool");
        assert_eq!(bash[0].name, "bash");
        assert!(registry.tools.contains_key("bash"));
    }

    #[test]
    fn tool_profile_parses_known_names() {
        assert_eq!(ToolProfile::from_str("full"), Some(ToolProfile::Full));
        assert_eq!(ToolProfile::from_str("bash"), Some(ToolProfile::BashOnly));
        // `minimal` es ahora el perfil ultra-ligero (read_file + grep).
        assert_eq!(ToolProfile::from_str("MINIMAL"), Some(ToolProfile::Minimal));
        assert_eq!(
            ToolProfile::from_str("read_grep"),
            Some(ToolProfile::Minimal)
        );
        assert_eq!(ToolProfile::from_str("atomic"), Some(ToolProfile::Atomic));
        assert_eq!(ToolProfile::from_str("otro"), None);
    }

    #[tokio::test]
    async fn bash_tool_runs_a_command() {
        let registry = ToolRegistry::new();
        let func = registry.tools.get("bash").unwrap();
        let ctx = ToolContext::new();
        // cwd explícito: evita depender del cwd global del proceso, que otros
        // tests mutan durante la ejecución en paralelo.
        let out = func(
            args(json!({
                "command": "echo hola",
                "sandbox": false,
                "cwd": env!("CARGO_MANIFEST_DIR")
            })),
            ctx,
        )
        .await
        .unwrap();
        let content = match out {
            ToolResponseType::Text { content, .. } => content,
            _ => panic!("expected Text"),
        };
        assert!(content.contains("hola"), "{content}");
    }

    #[tokio::test]
    async fn run_command_requires_a_command() {
        let registry = ToolRegistry::new();
        let func = registry.tools.get("run_command").unwrap();
        let ctx = ToolContext::new();
        let err = func(args(json!({"timeout": 1})), ctx).await.unwrap_err();
        assert!(err.to_string().contains("command"), "{err}");
    }

    #[cfg(target_os = "linux")]
    #[tokio::test]
    #[ignore = "requiere Landlock (Linux 5.13+); ejecutar con --ignored"]
    async fn run_command_with_landlock_blocks_writes_outside_the_workspace() {
        assert!(
            crate::landlock_guard::WriteConfiner::new(&[])
                .unwrap()
                .is_some(),
            "Landlock debe estar disponible al ejecutar este test explícitamente"
        );
        let inside = tempfile::TempDir::new().unwrap();
        let base = std::env::var("HOME")
            .map(std::path::PathBuf::from)
            .unwrap_or_else(|_| std::path::PathBuf::from("/var/tmp"));
        let outside = tempfile::Builder::new()
            .prefix("lai-landlock-it-")
            .tempdir_in(base)
            .unwrap();

        let registry = ToolRegistry::new();
        let func = registry.tools.get("run_command").unwrap();
        let ctx = ToolContext::new();

        let ok_path = inside.path().join("ok.txt");
        std::env::set_var("LAI_LANDLOCK", "1");
        let ok = func(
            args(json!({
                "command": format!("echo hi > {}", ok_path.display()),
                "cwd": inside.path().to_string_lossy(),
                "sandbox": false
            })),
            ctx.clone(),
        )
        .await;
        assert!(
            ok.is_ok(),
            "escribir dentro del workspace debe funcionar: {:?}",
            ok.err()
        );
        assert!(ok_path.exists());

        let bad_path = outside.path().join("bad.txt");
        let bad = func(
            args(json!({
                "command": format!("echo hi > {}", bad_path.display()),
                "cwd": inside.path().to_string_lossy(),
                "sandbox": false
            })),
            ctx,
        )
        .await;
        // El comando se ejecuta pero el kernel niega la escritura: el resultado
        // contiene el código de salida distinto de cero.
        std::env::remove_var("LAI_LANDLOCK");
        match bad {
            Ok(out) => {
                let text = format!("{out:?}");
                assert!(
                    text.contains("EXIT CODE")
                        || text.contains("denied")
                        || text.contains("Permission"),
                    "se esperaba un fallo de escritura, salida: {text}"
                );
            }
            Err(e) => assert!(
                e.to_string().contains("Permission") || e.to_string().contains("denied"),
                "error inesperado: {e}"
            ),
        }
        assert!(
            !bad_path.exists(),
            "el archivo no debe existir fuera del workspace"
        );
    }

    #[tokio::test]
    async fn run_command_honours_the_timeout() {
        let registry = ToolRegistry::new();
        let func = registry.tools.get("run_command").unwrap();
        let ctx = ToolContext::new();
        let started = Instant::now();
        let command = if cfg!(windows) {
            "ping -n 6 127.0.0.1 >nul"
        } else {
            "sleep 5"
        };
        let err = func(
            args(json!({
                "command": command,
                "timeout": 1,
                "sandbox": false,
                "cwd": env!("CARGO_MANIFEST_DIR")
            })),
            ctx,
        )
        .await
        .unwrap_err();

        assert!(err.to_string().contains("timed out"), "{err}");
        assert!(
            started.elapsed() < Duration::from_secs(4),
            "timeout took too long: {:?}",
            started.elapsed()
        );
    }

    #[tokio::test]
    async fn run_python_requires_code() {
        let registry = ToolRegistry::new();
        let func = registry.tools.get("run_python").unwrap();
        let ctx = ToolContext::new();
        let err = func(args(json!({"timeout": 1})), ctx).await.unwrap_err();
        assert!(err.to_string().contains("code"), "{err}");
    }

    #[test]
    fn write_file_creates_missing_parent_directories() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("a").join("b").join("new.rs");
        write_file_tool(&args(json!({
            "path": path.to_string_lossy(),
            "content": "fn main() {}\n"
        })))
        .unwrap();
        assert_eq!(fs::read_to_string(&path).unwrap(), "fn main() {}\n");
    }

    #[test]
    fn apply_patch_reports_failure_as_error() {
        // Un parche que no encaja NO puede devolver Ok: el bucle del agente
        // imprimiría "Done" y el modelo repetiría la misma llamada.
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("real.txt");
        fs::write(&file, "alpha\nbeta\ngamma\n").unwrap();

        let err = apply_patch_tool(&args(json!({
            "path": dir.path().to_string_lossy(),
            "patch": "--- a/real.txt\n+++ b/real.txt\n@@ -1,3 +1,3 @@\n-this line does not exist\n+replacement\n"
        })))
        .unwrap_err()
        .to_string();

        assert!(err.contains("did NOT apply"), "{err}");
        // Y el archivo queda intacto, byte por byte: no se escribió nada.
        assert_eq!(fs::read_to_string(&file).unwrap(), "alpha\nbeta\ngamma\n");
        assert!(!dir.path().join("real.txt.rej").exists());
        assert!(!dir.path().join("real.txt.orig").exists());
    }

    #[test]
    fn apply_patch_applies_a_valid_hunk_in_a_repo() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        let ok = Command::new("git")
            .args(["init", "--quiet"])
            .current_dir(root)
            .status()
            .map(|s| s.success())
            .unwrap_or(false);
        if !ok {
            return; // sin git no hay nada que comprobar aquí
        }
        let file = root.join("real.txt");
        fs::write(&file, "alpha\nbeta\ngamma\n").unwrap();

        let out = apply_patch_tool(&args(json!({
            "path": root.to_string_lossy(),
            "patch": "--- a/real.txt\n+++ b/real.txt\n@@ -1,3 +1,3 @@\n alpha\n-beta\n+BETA\n gamma\n"
        })))
        .unwrap();

        assert!(out.contains("applied"), "{out}");
        // git puede normalizar finales de línea según core.autocrlf; lo que
        // importa es que el hunk se aplicó.
        assert_eq!(
            fs::read_to_string(&file).unwrap().replace("\r\n", "\n"),
            "alpha\nBETA\ngamma\n"
        );
    }

    #[test]
    fn apply_patch_requires_patch_text() {
        let err = apply_patch_tool(&args(json!({"path": ".", "patch": "   "})))
            .unwrap_err()
            .to_string();
        assert!(err.contains("patch"), "{err}");
    }

    fn init_git_repo(dir: &Path) -> bool {
        Command::new("git")
            .args(["init", "--quiet"])
            .current_dir(dir)
            .status()
            .map(|s| s.success())
            .unwrap_or(false)
    }

    #[test]
    fn apply_patch_rejects_replacing_a_whole_manifest() {
        let dir = tempfile::tempdir().unwrap();
        assert!(
            init_git_repo(dir.path()),
            "git debe estar disponible: estos tests verifican el guardarraíl de manifiestos sobre un repo real"
        );
        let manifest = dir.path().join("Cargo.toml");
        fs::write(
            &manifest,
            "[package]\nname = \"demo\"\nversion = \"0.1.0\"\n\n[dependencies]\nserde = \"1\"\n",
        )
        .unwrap();

        let err = apply_patch_tool(&args(json!({
            "path": dir.path().to_string_lossy(),
            "patch": "--- a/Cargo.toml\n+++ b/Cargo.toml\n@@ -1,6 +1,2 @@\n-[package]\n-name = \"demo\"\n-version = \"0.1.0\"\n-\n-[dependencies]\n-serde = \"1\"\n+[package]\n+name = \"invented\"\n"
        })))
        .unwrap_err()
        .to_string();

        assert!(err.contains("manifiesto"), "{err}");
        // Nada se escribió.
        assert!(fs::read_to_string(&manifest).unwrap().contains("serde"));
    }

    #[test]
    fn apply_patch_allows_a_targeted_manifest_change() {
        let dir = tempfile::tempdir().unwrap();
        assert!(
            init_git_repo(dir.path()),
            "git debe estar disponible: estos tests verifican el guardarraíl de manifiestos sobre un repo real"
        );
        let manifest = dir.path().join("Cargo.toml");
        fs::write(
            &manifest,
            "[package]\nname = \"demo\"\nversion = \"0.1.0\"\n\n[dependencies]\n",
        )
        .unwrap();

        let out = apply_patch_tool(&args(json!({
            "path": dir.path().to_string_lossy(),
            "patch": "--- a/Cargo.toml\n+++ b/Cargo.toml\n@@ -4,2 +4,3 @@\n \n [dependencies]\n+serde = \"1\"\n"
        })))
        .unwrap();

        assert!(out.contains("applied"), "{out}");
        assert!(fs::read_to_string(&manifest).unwrap().contains("serde"));
    }

    #[test]
    fn apply_patch_rejects_deleting_a_manifest() {
        let dir = tempfile::tempdir().unwrap();
        assert!(
            init_git_repo(dir.path()),
            "git debe estar disponible: estos tests verifican el guardarraíl de manifiestos sobre un repo real"
        );
        let manifest = dir.path().join("package.json");
        fs::write(&manifest, "{\n  \"name\": \"demo\"\n}\n").unwrap();

        let err = apply_patch_tool(&args(json!({
            "path": dir.path().to_string_lossy(),
            "patch": "--- a/package.json\n+++ /dev/null\n@@ -1,3 +0,0 @@\n-{\n-  \"name\": \"demo\"\n-}\n"
        })))
        .unwrap_err()
        .to_string();

        assert!(err.contains("manifiesto"), "{err}");
        assert!(manifest.exists());
    }

    #[test]
    fn apply_patch_allows_replacing_a_manifest_with_opt_in() {
        let dir = tempfile::tempdir().unwrap();
        assert!(
            init_git_repo(dir.path()),
            "git debe estar disponible: estos tests verifican el guardarraíl de manifiestos sobre un repo real"
        );
        let manifest = dir.path().join("Cargo.toml");
        fs::write(&manifest, "[package]\nname = \"demo\"\n").unwrap();

        let out = apply_patch_tool(&args(json!({
            "path": dir.path().to_string_lossy(),
            "patch": "--- a/Cargo.toml\n+++ b/Cargo.toml\n@@ -1,2 +1,2 @@\n-[package]\n-name = \"demo\"\n+[package]\n+name = \"renamed\"\n",
            "allow_manifest_overwrite": true
        })))
        .unwrap();

        assert!(out.contains("applied"), "{out}");
        assert!(fs::read_to_string(&manifest).unwrap().contains("renamed"));
    }

    #[test]
    fn run_shell_tool_without_sandbox_runs_plain() {
        let out = run_shell_tool_with(
            &args(json!({
                "command": "echo plain-ok",
                "sandbox": false,
                "cwd": env!("CARGO_MANIFEST_DIR")
            })),
            false,
        )
        .unwrap();
        assert!(out.contains("plain-ok"), "{out}");
    }

    #[test]
    fn run_shell_tool_required_rejects_explicit_disable() {
        let err = run_shell_tool_with(&args(json!({"command": "echo hi", "sandbox": false})), true)
            .unwrap_err()
            .to_string();
        assert!(err.contains("no se puede"), "{err}");
    }

    #[test]
    fn run_shell_tool_runs_under_sandbox_when_requested() {
        if !crate::sandbox::preflight().available {
            return; // sin bwrap no se puede comprobar el camino feliz
        }
        let out = run_shell_tool_with(
            &args(json!({
                "command": "echo sandbox-ok",
                "sandbox": true,
                "cwd": env!("CARGO_MANIFEST_DIR")
            })),
            true,
        )
        .unwrap();
        assert!(out.contains("sandbox-ok"), "{out}");
    }

    #[ignore = "requiere bubblewrap (sandbox real); ejecutar con --ignored"]
    #[test]
    fn sandbox_blocks_network_access() {
        assert!(
            crate::sandbox::preflight().available,
            "bubblewrap debe estar disponible al ejecutar este test explícitamente"
        );
        let out = run_shell_tool_with(
            &args(json!({
                "command": "getent hosts example.com >/dev/null 2>&1 && echo NET_UP || echo NO_NET",
                "sandbox": true
            })),
            true,
        )
        .unwrap();
        assert!(
            out.contains("NO_NET"),
            "la red no debería estar disponible: {out}"
        );
    }

    #[test]
    fn shell_guard_rejects_redirect_into_manifest() {
        let err = run_shell_tool_with(&args(json!({"command": "echo x > Cargo.toml"})), false)
            .unwrap_err()
            .to_string();
        assert!(err.contains("manifiesto"), "{err}");
    }

    #[test]
    fn shell_guard_rejects_heredoc_into_manifest() {
        let err = run_shell_tool_with(
            &args(json!({"command": "cat > package.json <<EOF\n{}\nEOF"})),
            false,
        )
        .unwrap_err()
        .to_string();
        assert!(err.contains("manifiesto"), "{err}");
    }

    #[test]
    fn shell_guard_rejects_rm_and_tee_on_manifest() {
        for command in [
            "rm -f pyproject.toml",
            "tee go.mod",
            "dd if=/dev/zero of=Cargo.lock",
        ] {
            let err = run_shell_tool_with(&args(json!({"command": command})), false)
                .unwrap_err()
                .to_string();
            assert!(err.contains("manifiesto"), "{command}: {err}");
        }
    }

    #[test]
    fn shell_guard_allows_reading_and_targeted_writes() {
        // Leer un manifiesto y escribir otro archivo no se bloquea.
        let dir = tempfile::tempdir().unwrap();
        fs::write(dir.path().join("Cargo.toml"), "[package]\n").unwrap();
        let out = run_shell_tool_with(
            &args(json!({
                "command": "cat Cargo.toml >/dev/null 2>&1; echo ok > notas.txt",
                "cwd": dir.path().to_string_lossy(),
                "sandbox": false
            })),
            false,
        )
        .unwrap();
        assert!(!out.contains("rechazado"), "{out}");
        assert!(dir.path().join("notas.txt").exists());
    }

    #[test]
    fn shell_guard_can_be_disabled_explicitly() {
        let dir = tempfile::tempdir().unwrap();
        let target = dir.path().join("Cargo.toml");
        let out = run_shell_tool_with(
            &args(json!({
                "command": "echo x > Cargo.toml",
                "cwd": dir.path().to_string_lossy(),
                "allow_manifest_overwrite": true,
                "sandbox": false
            })),
            false,
        )
        .unwrap();
        assert!(!out.contains("rechazado"), "{out}");
        assert_eq!(fs::read_to_string(&target).unwrap().trim(), "x");
    }

    #[test]
    fn shell_words_handles_quotes() {
        let words = shell_words(r#"echo "a b" 'c d' > "Cargo.toml""#);
        assert_eq!(words, vec!["echo", "a b", "c d", ">", "Cargo.toml"]);
    }

    #[test]
    fn edit_falls_back_to_indentation_agnostic_match() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("code.py");
        fs::write(&path, "def f():\n    return 1\n\nprint(f())\n").unwrap();

        // old_string con indentación incorrecta (sin los 4 espacios).
        let out = edit_file_tool(&args(json!({
            "path": path.to_string_lossy(),
            "old_string": "def f():\nreturn 1",
            "new_string": "def f():\n    return 2"
        })))
        .unwrap();

        assert!(out.contains("Edited"), "{out}");
        assert_eq!(
            fs::read_to_string(&path).unwrap(),
            "def f():\n    return 2\n\nprint(f())\n"
        );
    }

    #[test]
    fn edit_indentation_fallback_refuses_ambiguous_matches() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("code.py");
        fs::write(&path, "if a:\n    x = 1\nif b:\n    x = 1\n").unwrap();

        let err = edit_file_tool(&args(json!({
            "path": path.to_string_lossy(),
            "old_string": "x = 1",
            "new_string": "x = 2"
        })))
        .unwrap_err()
        .to_string();

        assert!(err.contains("veces"), "{err}");
        // Nada se escribió.
        assert!(fs::read_to_string(&path).unwrap().contains("x = 1"));
    }

    #[test]
    fn edit_indentation_fallback_keeps_trailing_newline() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("code.py");
        fs::write(&path, "  a = 1\n  b = 2\nc = 3\n").unwrap();

        edit_file_tool(&args(json!({
            "path": path.to_string_lossy(),
            "old_string": "a = 1\nb = 2",
            "new_string": "a = 9\nb = 8"
        })))
        .unwrap();

        assert_eq!(
            fs::read_to_string(&path).unwrap(),
            "  a = 9\n  b = 8\nc = 3\n"
        );
    }

    #[test]
    fn indentation_agnostic_span_returns_none_without_match() {
        assert!(indentation_agnostic_span("alpha\nbeta\n", "gamma").is_none());
    }

    #[ignore = "requiere bubblewrap (sandbox real); ejecutar con --ignored"]
    #[test]
    fn sandbox_hides_home_directory_files() {
        assert!(
            crate::sandbox::preflight().available,
            "bubblewrap debe estar disponible al ejecutar este test explícitamente"
        );
        let Some(home) = std::env::var_os("HOME") else {
            return;
        };
        let decoy = std::path::PathBuf::from(home)
            .join(format!(".lai-sandbox-probe-{}", std::process::id()));
        if fs::write(&decoy, "secret").is_err() {
            return;
        }
        let out = run_shell_tool_with(
            &args(json!({
                "command": format!(
                    "cat '{}' >/dev/null 2>&1 && echo LEAK || echo HIDDEN",
                    decoy.display()
                ),
                "sandbox": true
            })),
            true,
        )
        .unwrap();
        let _ = fs::remove_file(&decoy);
        assert!(
            out.contains("HIDDEN"),
            "HOME no debería estar montado: {out}"
        );
    }

    #[ignore = "requiere bubblewrap (sandbox real); ejecutar con --ignored"]
    #[test]
    fn sandbox_scrubs_secret_environment_variables() {
        assert!(
            crate::sandbox::preflight().available,
            "bubblewrap debe estar disponible al ejecutar este test explícitamente"
        );
        let out = run_shell_tool_with(
            &args(json!({
                "command": "echo \"tok=[$GITHUB_TOKEN] ssh=[$SSH_AUTH_SOCK]\"",
                "sandbox": true
            })),
            true,
        )
        .unwrap();
        assert!(!out.contains("tok=[") || out.contains("tok=[]"), "{out}");
        assert!(out.contains("tok=[]"), "{out}");
        assert!(out.contains("ssh=[]"), "{out}");
    }

    #[test]
    fn every_registered_tool_has_a_schema() {
        // Lección de Bees: nunca anunciar al modelo una herramienta que no
        // puede ver, ni registrar una que no se anuncia.
        let registry = ToolRegistry::new();
        let schemas: Vec<String> = registry
            .get_tools_schema()
            .into_iter()
            .map(|s| s.name)
            .collect();
        for name in registry.tools.keys() {
            assert!(
                schemas.contains(name),
                "la herramienta '{name}' está registrada pero no tiene esquema"
            );
        }
        for name in &schemas {
            assert!(
                registry.tools.contains_key(name),
                "el esquema '{name}' no corresponde a ninguna herramienta"
            );
        }
    }

    #[test]
    fn bash_profile_exposes_exactly_one_tool() {
        let registry = ToolRegistry::new();
        let schemas = registry.get_tools_schema_for(ToolProfile::BashOnly);
        assert_eq!(schemas.len(), 1);
        assert_eq!(schemas[0].name, "bash");
    }

    #[ignore = "requiere bubblewrap (sandbox real); ejecutar con --ignored"]
    #[test]
    fn sandbox_blocks_writes_outside_the_workspace() {
        assert!(
            crate::sandbox::preflight().available,
            "bubblewrap debe estar disponible al ejecutar este test explícitamente"
        );
        let out = run_shell_tool_with(
            &args(json!({
                "command": "touch /etc/lai-sandbox-was-here 2>/dev/null && echo WROTE || echo READONLY",
                "sandbox": true
            })),
            true,
        )
        .unwrap();
        assert!(
            out.contains("READONLY"),
            "/etc debería ser de solo lectura: {out}"
        );
    }

    #[ignore = "requiere bubblewrap (sandbox real); ejecutar con --ignored"]
    #[test]
    fn sandbox_masks_run_directory() {
        assert!(
            crate::sandbox::preflight().available,
            "bubblewrap debe estar disponible al ejecutar este test explícitamente"
        );
        let out = run_shell_tool_with(
            &args(json!({
                "command": "ls -A /run 2>/dev/null | head -5",
                "sandbox": true
            })),
            true,
        )
        .unwrap();
        assert!(
            out.trim().is_empty() || out.contains("(no output"),
            "/run debería estar vacío: {out}"
        );
    }

    #[test]
    fn read_file_rejects_credential_paths() {
        for path in [
            "/home/user/.ssh/id_ed25519",
            "/home/user/.aws/credentials",
            "/home/user/project/id_rsa",
            "C:\\Users\\me\\.ssh\\id_rsa",
            "/home/user/.npmrc",
            "/home/user/private.pem",
            "/home/user/.docker/config.json",
        ] {
            let err = read_file_tool(&args(json!({"path": path})))
                .unwrap_err()
                .to_string();
            assert!(err.contains("credencial"), "{path}: {err}");
        }
    }

    #[test]
    fn read_file_allows_public_and_normal_files() {
        let dir = tempfile::tempdir().unwrap();
        let normal = dir.path().join("main.rs");
        fs::write(&normal, "fn main() {}\n").unwrap();
        assert!(read_file_tool(&args(json!({"path": normal.to_string_lossy()}))).is_ok());

        let public_key = dir.path().join("id_rsa.pub");
        fs::write(&public_key, "ssh-rsa AAA\n").unwrap();
        assert!(read_file_tool(&args(json!({"path": public_key.to_string_lossy()}))).is_ok());
    }

    #[test]
    fn read_file_can_override_sensitive_guard() {
        let dir = tempfile::tempdir().unwrap();
        let key = dir.path().join("id_rsa");
        fs::write(&key, "secret\n").unwrap();
        let out = read_file_tool(&args(json!({
            "path": key.to_string_lossy(),
            "allow_sensitive_read": true
        })))
        .unwrap();
        assert!(out.contains("secret"), "{out}");
    }

    #[test]
    fn grep_rejects_credential_directories() {
        let err = grep_tool(&args(json!({
            "pattern": "PRIVATE KEY",
            "path": "/home/user/.ssh"
        })))
        .unwrap_err()
        .to_string();
        assert!(err.contains("credencial"), "{err}");
    }

    #[test]
    fn todo_tool_manages_a_short_list() {
        let _ = todo_tool(&args(json!({"action": "clear"})));

        let out = todo_tool(&args(json!({
            "action": "set",
            "items": ["leer el issue", "reproducir el bug"]
        })))
        .unwrap();
        assert!(out.contains("2 pendientes"), "{out}");

        let out = todo_tool(&args(json!({"action": "done", "index": 1}))).unwrap();
        assert!(out.contains("[x] leer el issue"), "{out}");
        assert!(out.contains("1 pendientes"), "{out}");

        let out = todo_tool(&args(json!({"action": "add", "text": "ejecutar tests"}))).unwrap();
        assert!(out.contains("ejecutar tests"), "{out}");

        let _ = todo_tool(&args(json!({"action": "clear"})));
    }

    #[test]
    fn todo_tool_rejects_invalid_input() {
        let err = todo_tool(&args(json!({"action": "set"})))
            .unwrap_err()
            .to_string();
        assert!(err.contains("items"), "{err}");

        let err = todo_tool(&args(json!({"action": "done", "index": 99})))
            .unwrap_err()
            .to_string();
        assert!(err.contains("99"), "{err}");

        let err = todo_tool(&args(json!({"action": "volcar"})))
            .unwrap_err()
            .to_string();
        assert!(err.contains("desconocida"), "{err}");
    }

    #[test]
    fn todo_tool_caps_the_list() {
        let items: Vec<String> = (0..25).map(|i| format!("paso {i}")).collect();
        let err = todo_tool(&args(json!({"action": "set", "items": items})))
            .unwrap_err()
            .to_string();
        assert!(err.contains("20"), "{err}");
        let _ = todo_tool(&args(json!({"action": "clear"})));
    }

    #[test]
    fn git_tools_fail_loudly_on_error() {
        let dir = tempfile::tempdir().unwrap();
        // Un directorio que no es un repositorio: git devuelve error y antes se
        // convertía en una cadena vacía (éxito aparente).
        let err = run_git(dir.path().to_str().unwrap(), &["status"])
            .unwrap_err()
            .to_string();
        assert!(err.contains("git status falló"), "{err}");
    }

    #[test]
    fn git_commit_with_nothing_to_commit_is_an_error() {
        let dir = tempfile::tempdir().unwrap();
        assert!(
            init_git_repo(dir.path()),
            "git debe estar disponible: estos tests verifican el guardarraíl de manifiestos sobre un repo real"
        );
        // Sin configuración de usuario, git commit falla; con ella, falla por
        // "nothing to commit". En ambos casos debe ser un Err.
        let err = run_git(dir.path().to_str().unwrap(), &["commit", "-m", "x"])
            .unwrap_err()
            .to_string();
        assert!(err.contains("falló"), "{err}");
    }

    #[test]
    fn git_status_in_a_repo_returns_output() {
        let dir = tempfile::tempdir().unwrap();
        assert!(
            init_git_repo(dir.path()),
            "git debe estar disponible: estos tests verifican el guardarraíl de manifiestos sobre un repo real"
        );
        let out = run_git(dir.path().to_str().unwrap(), &["status"]).unwrap();
        assert!(!out.is_empty(), "git status debería devolver algo");
    }

    #[ignore = "requiere bubblewrap (sandbox real); ejecutar con --ignored"]
    #[test]
    fn run_python_works_under_sandbox_with_private_tmp() {
        assert!(
            crate::sandbox::preflight().available,
            "bubblewrap debe estar disponible al ejecutar este test explícitamente"
        );
        let out = run_python_tool_with(
            &args(json!({"code": "import os; print('PY_OK', os.path.exists('/tmp/lai_script.py'))", "sandbox": true})),
            true,
        )
        .unwrap();
        assert!(out.contains("PY_OK True"), "{out}");
    }

    #[ignore = "requiere bubblewrap (sandbox real); ejecutar con --ignored"]
    #[test]
    fn sandbox_private_tmp_is_not_the_host_tmp() {
        assert!(
            crate::sandbox::preflight().available,
            "bubblewrap debe estar disponible al ejecutar este test explícitamente"
        );
        let host_marker = std::path::PathBuf::from("/tmp/lai-host-tmp-marker");
        if fs::write(&host_marker, "host").is_err() {
            return;
        }
        let out = run_shell_tool_with(
            &args(json!({
                "command": "test -f /tmp/lai-host-tmp-marker && echo SHARED || echo PRIVATE",
                "sandbox": true
            })),
            true,
        )
        .unwrap();
        let _ = fs::remove_file(&host_marker);
        assert!(
            out.contains("PRIVATE"),
            "/tmp no debería compartirse: {out}"
        );
    }

    #[ignore = "requiere bubblewrap (sandbox real); ejecutar con --ignored"]
    #[test]
    fn sandbox_works_when_the_workspace_is_under_tmp() {
        assert!(
            crate::sandbox::preflight().available,
            "bubblewrap debe estar disponible al ejecutar este test explícitamente"
        );
        // Regresión: con --tmpfs /tmp aplicado después del bind, un workspace
        // dentro de /tmp quedaba tapado y bwrap fallaba con "Can't chdir".
        let dir = tempfile::tempdir().unwrap();
        let out = run_shell_tool_with(
            &args(json!({
                "command": "pwd && echo WS_OK",
                "cwd": dir.path().to_string_lossy(),
                "sandbox": true
            })),
            true,
        )
        .unwrap();
        assert!(out.contains("WS_OK"), "{out}");
    }

    #[test]
    fn edit_identical_strings_reports_already_applied() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("code.py");
        fs::write(&path, "def f():\n    return 2\n").unwrap();

        let err = edit_file_tool(&args(json!({
            "path": path.to_string_lossy(),
            "old_string": "return 2",
            "new_string": "return 2"
        })))
        .unwrap_err()
        .to_string();

        // El texto ya está: el mensaje debe decir que verifique y termine, no
        // pedirle que reescriba (causa nº1 de parches vacíos en n=62).
        assert!(err.contains("YA contiene"), "{err}");
        assert!(err.contains("Verifica"), "{err}");
    }

    #[test]
    fn edit_identical_strings_absent_still_asks_to_rewrite() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("code.py");
        fs::write(&path, "def f():\n    return 1\n").unwrap();

        let err = edit_file_tool(&args(json!({
            "path": path.to_string_lossy(),
            "old_string": "return 3",
            "new_string": "return 3"
        })))
        .unwrap_err()
        .to_string();
        assert!(err.contains("idénticos"), "{err}");
    }

    #[test]
    fn jaro_winkler_matches_known_values() {
        assert!((jaro_winkler("abc", "abc") - 1.0).abs() < 1e-9);
        assert!(jaro_winkler("abc", "xyz") < 0.1);
        assert!(jaro_winkler("martha", "marhta") > 0.95);
        assert!(jaro_winkler("", "") == 1.0);
        assert!(jaro_winkler("a", "") == 0.0);
    }

    #[test]
    fn edit_uses_fuzzy_fallback_for_a_near_miss() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("code.py");
        fs::write(&path, "def f():\n    return valor + 1\n").unwrap();

        // Una diferencia interna (coma/espacio) que no es de indentación.
        let out = edit_file_tool(&args(json!({
            "path": path.to_string_lossy(),
            "old_string": "def f():\n    return valor  + 1",
            "new_string": "def f():\n    return valor + 2"
        })))
        .unwrap();
        assert!(out.contains("Edited"), "{out}");
        assert!(fs::read_to_string(&path).unwrap().contains("valor + 2"));
    }

    /// Regla 38/39 (2027-01-02): regresión del fallo `suma` edit de la suite
    /// held-out v15. `print('2 + 2')` no es subcadena exacta de
    /// `print('2 + 2 = 4')`; con el umbral fuzzy 0.92 (JW≈0.9556) se sustituía
    /// la línea completa y se perdía ` = 4`. El umbral estricto debe rechazar
    /// el fragmento sin escribir y devolver la pista de la región más parecida.
    #[test]
    fn edit_rejects_truncated_literal_fuzzy_match_regression_suma() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("suma.py");
        fs::write(&path, "print('2 + 2 = 4')\n").unwrap();

        let err = edit_file_tool(&args(json!({
            "path": path.to_string_lossy(),
            "old_string": "print('2 + 2')",
            "new_string": "print('3 + 3')"
        })))
        .unwrap_err()
        .to_string();
        assert!(err.contains("más parecido"), "{err}");
        assert_eq!(
            fs::read_to_string(&path).unwrap(),
            "print('2 + 2 = 4')\n",
            "un old_string truncado no debe modificar el archivo"
        );

        fs::write(&path, "print('3 + 3 = 6')\n").unwrap();
        assert!(edit_file_tool(&args(json!({
            "path": path.to_string_lossy(),
            "old_string": "print('3 + 3')",
            "new_string": "print('listo')"
        })))
        .is_err());
        assert_eq!(fs::read_to_string(&path).unwrap(), "print('3 + 3 = 6')\n");
    }

    #[test]
    fn fuzzy_span_rejects_low_similarity() {
        let content = "alpha beta\ngamma delta\n";
        assert!(fuzzy_span(content, "totalmente distinto", 0.92).is_none());
    }

    #[test]
    #[cfg(unix)]
    fn resolve_input_path_falls_back_to_filesystem_root() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("marker.txt");
        fs::write(&file, "x").unwrap();
        // Ruta relativa que no existe desde el CWD pero sí desde la raíz.
        let relative = file.to_string_lossy().trim_start_matches('/').to_string();
        let (resolved, note) = resolve_input_path(&relative);
        assert_eq!(resolved, file.to_string_lossy());
        assert!(note.is_some(), "debe avisar del cambio de ruta");
    }

    #[test]
    fn resolve_input_path_keeps_existing_paths() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("a.txt");
        fs::write(&file, "x").unwrap();
        let (resolved, note) = resolve_input_path(&file.to_string_lossy());
        assert_eq!(resolved, file.to_string_lossy());
        assert!(note.is_none());
    }

    #[test]
    fn edit_failure_includes_the_closest_region() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("code.py");
        fs::write(
            &path,
            "def f(attr):\n    if attr == 'prop':\n        raise AttributeError('nope')\n    return 1\n",
        )
        .unwrap();

        let err = edit_file_tool(&args(json!({
            "path": path.to_string_lossy(),
            "old_string": "if attr == 'prop':\n    raise AttributeError(f\"{attr} has no prop\")",
            "new_string": "if attr == 'prop':\n    return 0"
        })))
        .unwrap_err()
        .to_string();

        // El error debe mostrar el texto real con sus líneas.
        assert!(err.contains("más parecido"), "{err}");
        assert!(err.contains("AttributeError('nope')"), "{err}");
        assert!(err.contains("líneas"), "{err}");
    }

    #[test]
    fn edit_failure_without_similarity_does_not_invent_a_hint() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("code.py");
        fs::write(&path, "alpha\nbeta\n").unwrap();

        let err = edit_file_tool(&args(json!({
            "path": path.to_string_lossy(),
            "old_string": "zzzzzzzzzzzzzzzzzzzz",
            "new_string": "yyyyyyyyyyyyyyyyyyyy"
        })))
        .unwrap_err()
        .to_string();
        assert!(!err.contains("más parecido"), "{err}");
    }

    #[test]
    fn canonical_hint_handles_short_files() {
        assert_eq!(closest_region_hint("a\n", "b\nc\nd"), String::new());
    }

    #[test]
    fn edit_identical_strings_absent_includes_the_closest_region() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("code.py");
        fs::write(
            &path,
            "def f(attr):\n    if attr == 'prop':\n        raise AttributeError('nope')\n",
        )
        .unwrap();

        // old == new y el texto no está: el mensaje debe orientar con texto real.
        let err = edit_file_tool(&args(json!({
            "path": path.to_string_lossy(),
            "old_string": "if attr == 'prop':\n    raise AttributeError(f\"{attr} prop\")",
            "new_string": "if attr == 'prop':\n    raise AttributeError(f\"{attr} prop\")"
        })))
        .unwrap_err()
        .to_string();

        assert!(err.contains("idénticos"), "{err}");
        assert!(err.contains("más parecido"), "{err}");
        assert!(err.contains("AttributeError('nope')"), "{err}");
    }

    #[test]
    fn edit_identical_strings_absent_without_similarity_stays_generic() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("code.py");
        fs::write(&path, "alpha\nbeta\n").unwrap();

        let err = edit_file_tool(&args(json!({
            "path": path.to_string_lossy(),
            "old_string": "zzzzzzzzzzzzzzzzzzzzzzzz",
            "new_string": "zzzzzzzzzzzzzzzzzzzzzzzz"
        })))
        .unwrap_err()
        .to_string();

        assert!(err.contains("idénticos"), "{err}");
        assert!(err.contains("read_file"), "{err}");
    }

    #[test]
    fn replace_lines_replaces_a_range() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("code.py");
        fs::write(&path, "a\nb\nc\nd\n").unwrap();

        let out = replace_lines_tool(&args(json!({
            "path": path.to_string_lossy(),
            "start_line": 2,
            "end_line": 3,
            "new_content": "B\nC"
        })))
        .unwrap();

        assert_eq!(fs::read_to_string(&path).unwrap(), "a\nB\nC\nd\n");
        assert!(out.contains("líneas 2-3"), "{out}");
    }

    #[test]
    fn replace_lines_inserts_without_deleting() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("code.py");
        fs::write(&path, "a\nb\n").unwrap();

        replace_lines_tool(&args(json!({
            "path": path.to_string_lossy(),
            "start_line": 2,
            "end_line": 1,
            "new_content": "insertado"
        })))
        .unwrap();

        assert_eq!(fs::read_to_string(&path).unwrap(), "a\ninsertado\nb\n");
    }

    #[test]
    fn replace_lines_deletes_when_content_is_empty() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("code.py");
        fs::write(&path, "a\nb\nc\n").unwrap();

        replace_lines_tool(&args(json!({
            "path": path.to_string_lossy(),
            "start_line": 2,
            "end_line": 2,
            "new_content": ""
        })))
        .unwrap();

        assert_eq!(fs::read_to_string(&path).unwrap(), "a\nc\n");
    }

    #[test]
    fn replace_lines_rejects_out_of_range_explicitly() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("code.py");
        fs::write(&path, "a\nb\n").unwrap();

        let err = replace_lines_tool(&args(json!({
            "path": path.to_string_lossy(),
            "start_line": 99,
            "end_line": 100,
            "new_content": "x"
        })))
        .unwrap_err()
        .to_string();
        assert!(err.contains("más allá del final"), "{err}");
        // Nada se escribió.
        assert_eq!(fs::read_to_string(&path).unwrap(), "a\nb\n");
    }

    #[test]
    fn replace_lines_rejects_inverted_range_with_hint() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("code.py");
        fs::write(&path, "a\nb\n").unwrap();

        let err = replace_lines_tool(&args(json!({
            "path": path.to_string_lossy(),
            "start_line": 2,
            "end_line": 0,
            "new_content": "x"
        })))
        .unwrap_err()
        .to_string();
        assert!(err.contains("end_line"), "{err}");
    }

    #[test]
    fn replace_lines_requires_all_arguments() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("a.py");
        fs::write(&path, "x\n").unwrap();
        for missing in ["path", "start_line", "end_line", "new_content"] {
            let mut value = json!({
                "path": path.to_string_lossy(),
                "start_line": 1,
                "end_line": 1,
                "new_content": "y"
            });
            value.as_object_mut().unwrap().remove(missing);
            let err = replace_lines_tool(&args(value)).unwrap_err().to_string();
            assert!(err.contains(missing), "{missing}: {err}");
        }
    }

    #[test]
    fn replace_lines_guards_manifests() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("Cargo.toml");
        fs::write(&path, "[package]\nname = \"a\"\nversion = \"1\"\n").unwrap();

        let err = replace_lines_tool(&args(json!({
            "path": path.to_string_lossy(),
            "start_line": 1,
            "end_line": 3,
            "new_content": "[package]\nname = \"b\""
        })))
        .unwrap_err()
        .to_string();
        assert!(err.contains("manifiesto"), "{err}");
    }

    #[test]
    fn read_file_numbered_prefixes_lines() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("code.py");
        fs::write(&path, "uno\ndos\ntres\n").unwrap();

        let out = read_file_tool(&args(json!({
            "path": path.to_string_lossy(),
            "numbered": true
        })))
        .unwrap();

        assert!(out.contains("1\tuno"), "{out}");
        assert!(out.contains("3\ttres"), "{out}");
    }

    #[test]
    fn read_file_numbers_lines_by_default() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("code.py");
        fs::write(&path, "uno\ndos\n").unwrap();

        let out = read_file_tool(&args(json!({
            "path": path.to_string_lossy()
        })))
        .unwrap();

        assert!(out.contains("1\tuno"), "{out}");
        assert!(out.contains("2\tdos"), "{out}");
    }

    #[test]
    fn file_tracker_detects_stale_and_unread_files() {
        let tracker = FileReadTracker::new();
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("a.py");
        fs::write(&path, "x = 1\n").unwrap();

        // Sin lectura previa, la comprobación falla.
        let err = tracker
            .verify_not_stale(&path, true)
            .unwrap_err()
            .to_string();
        assert!(err.contains("no se ha leído"), "{err}");

        // Tras registrar la lectura, la misma ruta (canonicalizada) pasa.
        tracker.record_read(&path).unwrap();
        tracker.verify_not_stale(&path, true).unwrap();
        let alias = dir.path().join(".").join("a.py");
        tracker.verify_not_stale(&alias, true).unwrap();

        // Un cambio externo invalida la lectura.
        fs::write(&path, "x = 2\n").unwrap();
        let err = tracker
            .verify_not_stale(&path, true)
            .unwrap_err()
            .to_string();
        assert!(err.contains("cambió desde que se leyó"), "{err}");

        // Con enforcement desactivado no bloquea.
        tracker.verify_not_stale(&path, false).unwrap();
    }

    #[test]
    fn file_tracker_updates_after_own_write() {
        let tracker = FileReadTracker::new();
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("a.py");
        fs::write(&path, "x = 1\n").unwrap();
        tracker.record_read(&path).unwrap();

        fs::write(&path, "x = 2\n").unwrap();
        tracker.update_after_write(&path).unwrap();

        tracker.verify_not_stale(&path, true).unwrap();
    }
}

#[cfg(test)]
mod working_dir_tests {
    use super::*;

    /// Regresión 2026-12-21 (piloto SWE): `edit`, `write_file` y `replace_lines`
    /// ignoraban `ctx.working_dir` y resolvían el `path` relativo contra el cwd
    /// del proceso. Resultado: el `edit` reportaba éxito, `git status` salía
    /// vacío y el parche se perdía. Aquí se fija que escriben en el workspace.
    #[test]
    fn write_edit_and_replace_resolve_relative_to_working_dir() {
        let dir = std::env::temp_dir().join(format!(
            "lai_wd_{}_{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        std::fs::create_dir_all(&dir).unwrap();
        let ws = dir.to_string_lossy().to_string();

        // write_file relativo -> dentro del workspace
        let mut args = HashMap::new();
        args.insert("path".to_string(), serde_json::json!("pkg/a.py"));
        args.insert("content".to_string(), serde_json::json!("x = 1\n"));
        std::fs::create_dir_all(dir.join("pkg")).unwrap();
        write_file_tool_in(&args, Some(&ws)).expect("write_file debe escribir");
        assert!(
            dir.join("pkg/a.py").is_file(),
            "no escribió en el workspace"
        );

        // edit relativo -> en el mismo archivo
        let mut args = HashMap::new();
        args.insert("path".to_string(), serde_json::json!("pkg/a.py"));
        args.insert("old_string".to_string(), serde_json::json!("x = 1"));
        args.insert("new_string".to_string(), serde_json::json!("x = 2"));
        edit_file_tool_in(&args, Some(&ws)).expect("edit debe aplicar");
        let after = std::fs::read_to_string(dir.join("pkg/a.py")).unwrap();
        assert_eq!(after, "x = 2\n", "edit no aplicó en el workspace");

        // replace_lines relativo -> en el mismo archivo
        let mut args = HashMap::new();
        args.insert("path".to_string(), serde_json::json!("pkg/a.py"));
        args.insert("start_line".to_string(), serde_json::json!(1));
        args.insert("end_line".to_string(), serde_json::json!(1));
        args.insert("new_content".to_string(), serde_json::json!("x = 3"));
        replace_lines_tool_in(&args, Some(&ws)).expect("replace_lines debe aplicar");
        let after = std::fs::read_to_string(dir.join("pkg/a.py")).unwrap();
        assert_eq!(after, "x = 3\n", "replace_lines no aplicó en el workspace");

        std::fs::remove_dir_all(&dir).ok();
    }

    /// Sin `working_dir` el comportamiento previo se conserva (path tal cual).
    #[test]
    fn no_working_dir_keeps_previous_behaviour() {
        assert_eq!(resolve_tool_path("a/b.py", None), "a/b.py");
        assert_eq!(resolve_tool_path("/abs/b.py", Some("/ws")), "/abs/b.py");
    }
}
