//! Adaptadores para verificadores externos reales (Dafny, TLA+, α,β-CROWN, Marabou, ERAN).
//! REQ-036, REQ-037, REQ-038
//!
//! Estos adaptadores ejecutan los binarios reales y parsean su salida para producir
//! veredictos acotados (SUCCESS, SUCCESS_WITH_DECLARED_GAPS, BLOCKED, FAILED).
//!
//! Regla 6: no se simulan resultados; si el binario no está disponible, se reporta
//! explícitamente. Regla 11: solo datos medidos, no se inventan métricas.

use crate::contracts::ExternalVerdict;
use crate::planner::VerificationLevel;
use crate::verification_cache::{
    build_verification_cache_key, normalize_source_for_cache, open_default_verification_cache,
    sha256_hex, VerificationCache, VerificationCacheKeyParts,
};
use crate::verification_engine::VerificationVerdict;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};
use std::thread;
use std::time::{Duration, Instant, UNIX_EPOCH};
use thiserror::Error;

/// Errores de verificación externa.
#[derive(Debug, Error)]
pub enum ExternalVerifierError {
    #[error("Binario no encontrado: {0}. Instale el verificador y añádalo al PATH.")]
    BinaryNotFound(String),
    #[error("Ejecución falló: {0}")]
    ExecutionFailed(String),
    #[error("Timeout ({0}s)")]
    Timeout(u64),
    #[error("Parse error: {0}")]
    ParseError(String),
    #[error("Archivo no encontrado: {0}")]
    FileNotFound(String),
}

/// Resultado de una verificación externa.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ExternalVerificationResult {
    pub verifier: String,
    pub verdict: ExternalVerdict,
    pub details: String,
    pub duration_ms: u64,
    pub exit_code: Option<i32>,
    pub stdout: String,
    pub stderr: String,
    pub counterexample: Option<String>,
    /// `true` si el resultado se reutilizó de la caché local (no ejecutó el
    /// verificador); por honestidad `duration_ms` es 0 en ese caso.
    #[serde(default)]
    pub cached: bool,
}

/// Trait para verificadores externos.
pub trait ExternalVerifier: Send + Sync {
    /// Nombre del verificador (ej: "dafny", "tlc", "crown", "marabou", "eran").
    fn name(&self) -> &'static str;

    /// Comando base (binario).
    fn binary(&self) -> &'static str;

    /// Verifica si el binario está disponible en el PATH (con timeout acotado
    /// para que un binario colgado no bloquee el sondeo).
    fn is_available(&self) -> bool {
        let mut command = Command::new(resolve_binary(self.binary()));
        command.arg("--version");
        probe_command_success(command, Duration::from_secs(3))
    }

    /// Ejecuta la verificación y devuelve el resultado.
    fn verify(
        &self,
        file: &Path,
        timeout_secs: u64,
    ) -> Result<ExternalVerificationResult, ExternalVerifierError>;

    /// Niveles de verificación soportados.
    fn supported_levels(&self) -> Vec<VerificationLevel> {
        vec![
            VerificationLevel::Syntax,
            VerificationLevel::TypeCheck,
            VerificationLevel::SecurityScan,
        ]
    }

    /// Si es `false`, sus resultados no se guardan en la caché local porque
    /// dependen de artefactos externos que no se capturan en la clave (p. ej.
    /// redes ONNX/configs de los verificadores neuronales).
    fn cache_enabled(&self) -> bool {
        true
    }

    /// Ejecutable cuya identidad se incluye en la clave de caché.
    fn cache_executable(&self) -> PathBuf {
        resolve_binary(self.binary())
    }

    /// Argumentos para sondear la versión del ejecutable.
    fn cache_version_args(&self) -> &'static [&'static str] {
        &["--version"]
    }

    /// Argumentos/herramientas que afectan al veredicto (sin la ruta de entrada).
    fn cache_arguments(&self, _file: &Path) -> Vec<String> {
        Vec::new()
    }

    /// Artefactos adicionales de los que depende el veredicto.
    fn cache_artifacts(&self, _file: &Path) -> Vec<(String, String)> {
        Vec::new()
    }
}

/// Error de ejecución acotada de un subproceso.
#[derive(Debug)]
enum BoundedCommandError {
    Spawn(std::io::Error),
    Io(std::io::Error),
    Timeout,
}

/// Mata el proceso y, en Unix, todo su grupo (hijos incluidos).
fn kill_command_tree(child: &mut std::process::Child) {
    #[cfg(unix)]
    unsafe {
        // El hijo se lanzó con process_group(0): su PID es el PGID.
        libc::kill(-(child.id() as i32), libc::SIGKILL);
    }
    #[cfg(windows)]
    {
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

fn join_reader(handle: Option<thread::JoinHandle<Vec<u8>>>) -> Vec<u8> {
    handle
        .and_then(|reader| reader.join().ok())
        .unwrap_or_default()
}

/// Ejecuta un comando con timeout real de pared y mata el árbol de procesos al
/// expirar. Los pipes se leen en hilos separados para evitar bloqueos.
fn run_bounded_command(
    mut command: Command,
    timeout: Duration,
) -> Result<Output, BoundedCommandError> {
    #[cfg(unix)]
    {
        use std::os::unix::process::CommandExt;
        command.process_group(0);
    }

    command.stdout(Stdio::piped()).stderr(Stdio::piped());
    let mut child = command.spawn().map_err(BoundedCommandError::Spawn)?;

    let stdout_reader = child.stdout.take().map(|mut pipe| {
        thread::spawn(move || {
            let mut buf = Vec::new();
            let _ = pipe.read_to_end(&mut buf);
            buf
        })
    });
    let stderr_reader = child.stderr.take().map(|mut pipe| {
        thread::spawn(move || {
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
            Err(err) => {
                kill_command_tree(&mut child);
                let _ = join_reader(stdout_reader);
                let _ = join_reader(stderr_reader);
                return Err(BoundedCommandError::Io(err));
            }
        }
        if start.elapsed() >= timeout {
            kill_command_tree(&mut child);
            let _ = join_reader(stdout_reader);
            let _ = join_reader(stderr_reader);
            return Err(BoundedCommandError::Timeout);
        }
        thread::sleep(Duration::from_millis(20));
    };

    Ok(Output {
        status,
        stdout: join_reader(stdout_reader),
        stderr: join_reader(stderr_reader),
    })
}

fn probe_command_success(mut command: Command, timeout: Duration) -> bool {
    command.stdout(Stdio::null()).stderr(Stdio::null());
    run_bounded_command(command, timeout)
        .map(|out| out.status.success())
        .unwrap_or(false)
}

fn map_bounded_error(
    err: BoundedCommandError,
    timeout_secs: u64,
    missing_binary: impl FnOnce() -> String,
) -> ExternalVerifierError {
    match err {
        BoundedCommandError::Spawn(err) if err.kind() == std::io::ErrorKind::NotFound => {
            ExternalVerifierError::BinaryNotFound(missing_binary())
        }
        BoundedCommandError::Spawn(err) | BoundedCommandError::Io(err) => {
            ExternalVerifierError::ExecutionFailed(err.to_string())
        }
        BoundedCommandError::Timeout => ExternalVerifierError::Timeout(timeout_secs.max(1)),
    }
}

fn bounded_timeout(timeout_secs: u64) -> Duration {
    Duration::from_secs(timeout_secs.max(1))
}

/// Identidad barata de un archivo: ruta canónica, tamaño y mtime.
fn file_fingerprint(path: &Path) -> String {
    let canonical = std::fs::canonicalize(path).unwrap_or_else(|_| path.to_path_buf());
    match std::fs::metadata(path) {
        Ok(meta) => {
            let modified = meta
                .modified()
                .ok()
                .and_then(|time| time.duration_since(UNIX_EPOCH).ok())
                .map(|duration| format!("{}.{}", duration.as_secs(), duration.subsec_nanos()))
                .unwrap_or_else(|| "unknown".to_string());
            format!(
                "path={};len={};mtime={modified}",
                canonical.display(),
                meta.len()
            )
        }
        Err(_) => format!("path={};missing", canonical.display()),
    }
}

fn probe_version(executable: &Path, args: &[&str]) -> String {
    let mut command = Command::new(executable);
    command.args(args);
    match run_bounded_command(command, Duration::from_secs(3)) {
        Ok(out) => format!(
            "exit={:?};stdout={}:{};stderr={}:{}",
            out.status.code(),
            out.stdout.len(),
            sha256_hex(&out.stdout),
            out.stderr.len(),
            sha256_hex(&out.stderr)
        ),
        Err(BoundedCommandError::Timeout) => "probe-timeout".to_string(),
        Err(BoundedCommandError::Spawn(err)) | Err(BoundedCommandError::Io(err)) => {
            format!("probe-error:{:?}", err.kind())
        }
    }
}

fn verifier_identity(verifier: &dyn ExternalVerifier, file: &Path) -> String {
    let executable = verifier.cache_executable();
    let mut identity = format!(
        "executable={};version={}",
        file_fingerprint(&executable),
        probe_version(&executable, verifier.cache_version_args())
    );
    for (label, fingerprint) in verifier.cache_artifacts(file) {
        identity.push_str(&format!("|{label}={fingerprint}"));
    }
    identity
}

fn file_digest(path: &Path) -> Result<String, String> {
    let bytes = std::fs::read(path).map_err(|e| e.to_string())?;
    match String::from_utf8(bytes) {
        Ok(text) => Ok(format!(
            "utf8:{}",
            sha256_hex(normalize_source_for_cache(&text).as_bytes())
        )),
        Err(err) => Ok(format!("raw:{}", sha256_hex(err.as_bytes()))),
    }
}

fn parse_dafny_includes(source: &str) -> Vec<String> {
    let mut includes = Vec::new();
    for line in source.lines() {
        let trimmed = line.trim_start();
        if let Some(rest) = trimmed.strip_prefix("include") {
            if !rest.starts_with(char::is_whitespace) {
                continue;
            }
            let rest = rest.trim_start();
            if let Some(after_quote) = rest.strip_prefix('"') {
                if let Some(end) = after_quote.find('"') {
                    let path = after_quote[..end].trim();
                    if !path.is_empty() {
                        includes.push(path.to_string());
                    }
                }
            }
        }
    }
    includes
}

/// Extrae inclusiones `(include "archivo")` de SMT-LIB (extensión de Z3/CVC5).
/// Es deliberadamente conservador: ante cadenas escapadas (`""`) sigue leyendo
/// hasta la comilla que cierra la cadena.
fn parse_smt_includes(source: &str) -> Vec<String> {
    let bytes = source.as_bytes();
    let mut includes = Vec::new();
    let mut i = 0usize;
    while i < bytes.len() {
        if bytes[i] != b'(' {
            i += 1;
            continue;
        }
        let mut j = i + 1;
        while j < bytes.len() && bytes[j].is_ascii_whitespace() {
            j += 1;
        }
        let keyword = b"include";
        if j + keyword.len() > bytes.len()
            || !bytes[j..j + keyword.len()].eq_ignore_ascii_case(keyword)
        {
            i += 1;
            continue;
        }
        let after_keyword = j + keyword.len();
        if after_keyword < bytes.len()
            && !bytes[after_keyword].is_ascii_whitespace()
            && bytes[after_keyword] != b'"'
        {
            i += 1;
            continue;
        }
        j = after_keyword;
        while j < bytes.len() && bytes[j].is_ascii_whitespace() {
            j += 1;
        }
        if j >= bytes.len() || bytes[j] != b'"' {
            i += 1;
            continue;
        }
        j += 1;
        let mut value = Vec::new();
        let mut closed = false;
        while j < bytes.len() {
            if bytes[j] == b'"' {
                if j + 1 < bytes.len() && bytes[j + 1] == b'"' {
                    value.push(b'"');
                    j += 2;
                    continue;
                }
                closed = true;
                break;
            }
            value.push(bytes[j]);
            j += 1;
        }
        if closed {
            if let Ok(path) = String::from_utf8(value) {
                let path = path.trim();
                if !path.is_empty() {
                    includes.push(path.to_string());
                }
            }
            i = j + 1;
        } else {
            i += 1;
        }
    }
    includes
}

/// Canoniza la ruta; si el archivo aún no existe, canoniza el ancestro más
/// cercano que sí existe para que las rutas ausentes compartan el mismo prefijo
/// (en Windows, `canonicalize` añade `\\?\` y rompe `strip_prefix`).
fn canonicalize_existing_ancestor(path: &Path) -> PathBuf {
    if let Ok(canonical) = std::fs::canonicalize(path) {
        return canonical;
    }
    let mut suffix: Vec<std::ffi::OsString> = Vec::new();
    let mut cursor = path.to_path_buf();
    while let Some(name) = cursor.file_name() {
        suffix.push(name.to_os_string());
        if !cursor.pop() {
            break;
        }
        if let Ok(mut base) = std::fs::canonicalize(&cursor) {
            for part in suffix.iter().rev() {
                base.push(part);
            }
            return base;
        }
    }
    path.to_path_buf()
}

fn collect_local_includes(
    current: &Path,
    source: &str,
    root_dir: &Path,
    visited: &mut BTreeSet<PathBuf>,
    out: &mut BTreeMap<String, String>,
    depth: u8,
    parser: fn(&str) -> Vec<String>,
) {
    if depth >= 32 {
        return;
    }
    let current_dir = current
        .parent()
        .filter(|parent| !parent.as_os_str().is_empty())
        .unwrap_or(Path::new("."));
    for include in parser(source) {
        let resolved = current_dir.join(&include);
        let canonical = canonicalize_existing_ancestor(&resolved);
        if !visited.insert(canonical.clone()) {
            continue;
        }
        let label_path = canonical
            .strip_prefix(root_dir)
            .map(Path::to_path_buf)
            .unwrap_or_else(|_| canonical.clone());
        let label = format!(
            "include:{}",
            label_path.to_string_lossy().replace('\\', "/")
        );
        let digest = file_digest(&resolved).unwrap_or_else(|_| "missing".to_string());
        out.insert(label, digest);
        if let Ok(content) = std::fs::read_to_string(&resolved) {
            collect_local_includes(
                &resolved,
                &content,
                root_dir,
                visited,
                out,
                depth + 1,
                parser,
            );
        }
    }
}

fn collect_local_dependencies(
    file: &Path,
    parser: fn(&str) -> Vec<String>,
) -> Vec<(String, String)> {
    let mut out = BTreeMap::new();
    let mut visited = BTreeSet::new();
    let root_dir = file
        .parent()
        .filter(|parent| !parent.as_os_str().is_empty())
        .unwrap_or(Path::new("."));
    let canonical_root_dir =
        std::fs::canonicalize(root_dir).unwrap_or_else(|_| root_dir.to_path_buf());
    let root_canonical = std::fs::canonicalize(file).unwrap_or_else(|_| file.to_path_buf());
    visited.insert(root_canonical);
    if let Ok(source) = std::fs::read_to_string(file) {
        collect_local_includes(
            file,
            &source,
            &canonical_root_dir,
            &mut visited,
            &mut out,
            0,
            parser,
        );
    }
    out.into_iter().collect()
}

fn collect_dafny_dependencies(file: &Path) -> Vec<(String, String)> {
    collect_local_dependencies(file, parse_dafny_includes)
}

/// Dependencias conservadoras de TLC: el `.cfg` compañero (o su ausencia) y
/// todos los módulos `.tla` hermanos que TLC puede resolver desde su directorio
/// de trabajo. Incluir de más solo reduce aciertos; omitir uno sería inseguro.
fn collect_tlc_dependencies(file: &Path) -> Vec<(String, String)> {
    let mut out = BTreeMap::new();
    let dir = file
        .parent()
        .filter(|parent| !parent.as_os_str().is_empty())
        .unwrap_or(Path::new("."));
    let cfg = file.with_extension("cfg");
    let cfg_name = cfg
        .file_name()
        .map(|name| name.to_string_lossy().to_string())
        .unwrap_or_else(|| "config.cfg".to_string());
    out.insert(
        format!("cfg:{cfg_name}"),
        file_digest(&cfg).unwrap_or_else(|_| "missing".to_string()),
    );
    let root_canonical = std::fs::canonicalize(file).unwrap_or_else(|_| file.to_path_buf());
    if let Ok(entries) = std::fs::read_dir(dir) {
        let mut siblings: Vec<PathBuf> = entries
            .flatten()
            .map(|entry| entry.path())
            .filter(|path| path.is_file())
            .filter(|path| {
                path.extension()
                    .and_then(|ext| ext.to_str())
                    .map(|ext| ext.eq_ignore_ascii_case("tla"))
                    .unwrap_or(false)
            })
            .filter(|path| {
                let canonical = std::fs::canonicalize(path).unwrap_or_else(|_| path.clone());
                canonical != root_canonical
            })
            .collect();
        siblings.sort();
        for path in siblings {
            let Some(name) = path.file_name() else {
                continue;
            };
            out.insert(
                format!("tla:{}", name.to_string_lossy()),
                file_digest(&path).unwrap_or_else(|_| "missing".to_string()),
            );
        }
    }
    out.into_iter().collect()
}

fn verifier_dependencies(verifier: &dyn ExternalVerifier, file: &Path) -> Vec<(String, String)> {
    match verifier.name() {
        "dafny" => collect_dafny_dependencies(file),
        "tlc" => collect_tlc_dependencies(file),
        _ => Vec::new(),
    }
}

fn cache_key_for_verifier(
    verifier: &dyn ExternalVerifier,
    file: &Path,
    route: &[String],
) -> Option<String> {
    if !verifier.cache_enabled() {
        return None;
    }
    let source = std::fs::read_to_string(file).ok()?;
    // La directiva `(include "...")` no es estándar en SMT-LIB y su resolución
    // de rutas depende del solver/versión; para no arriesgar una clave
    // incompleta, los SMT que la usan simplemente no se cachean.
    if matches!(verifier.name(), "z3" | "cvc5") && !parse_smt_includes(&source).is_empty() {
        return None;
    }
    let parts = VerificationCacheKeyParts {
        route: route.to_vec(),
        verifier: verifier.name().to_string(),
        verifier_identity: verifier_identity(verifier, file),
        arguments: verifier.cache_arguments(file),
        source,
        dependencies: verifier_dependencies(verifier, file),
    };
    Some(build_verification_cache_key(&parts))
}

/// Directorio de trabajo para ejecutar un verificador externo sobre `file`.
///
/// `Path::parent()` de un nombre relativo sin directorio (`good.dfy`) es la
/// ruta **vacía**, y `Command::current_dir("")` falla con `ENOENT`. Ese error
/// se interpretaba como «binario no encontrado»: `lai verify-external dafny
/// good.dfy` decía que Dafny no estaba en PATH aunque `dafny --version`
/// funcionaba. Con un archivo relativo sin directorio se usa `.`.
fn verifier_workdir(file: &Path) -> &Path {
    match file.parent() {
        Some(p) if !p.as_os_str().is_empty() => p,
        _ => Path::new("."),
    }
}

/// Raíz de herramientas locales instaladas por lai (`~/.lai/tools`).
fn tools_root() -> PathBuf {
    if let Ok(dir) = std::env::var("LAI_TOOLS_DIR") {
        let dir = dir.trim();
        if !dir.is_empty() {
            return PathBuf::from(dir);
        }
    }
    let home = std::env::var_os("USERPROFILE")
        .or_else(|| std::env::var_os("HOME"))
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("."));
    home.join(".lai").join("tools")
}

fn find_executable_in(root: &Path, wanted: &str, depth: u8) -> Option<PathBuf> {
    if depth == 0 || !root.is_dir() {
        return None;
    }
    let wanted = wanted.to_ascii_lowercase();
    for entry in std::fs::read_dir(root).ok()?.flatten() {
        let path = entry.path();
        if path.is_dir() {
            if let Some(found) = find_executable_in(&path, &wanted, depth - 1) {
                return Some(found);
            }
            continue;
        }
        let name = entry.file_name().to_string_lossy().to_ascii_lowercase();
        if name == wanted {
            return Some(path);
        }
    }
    None
}

fn search_path(name: &str) -> Option<PathBuf> {
    let path = std::env::var_os("PATH")?;
    let candidates: Vec<String> = if cfg!(windows) {
        vec![
            name.to_string(),
            format!("{name}.exe"),
            format!("{name}.cmd"),
            format!("{name}.bat"),
        ]
    } else {
        vec![name.to_string()]
    };
    for dir in std::env::split_paths(&path) {
        for candidate in &candidates {
            let path = dir.join(candidate);
            if path.is_file() {
                return Some(path);
            }
        }
    }
    None
}

/// Resuelve un binario de verificación.
///
/// Orden: override explícito `LAI_<NOMBRE>_BIN`, PATH del usuario, y finalmente
/// las herramientas instaladas localmente en `~/.lai/tools` (Dafny, Z3, CVC5).
/// No se inventa disponibilidad: si no aparece, se devuelve el nombre y el
/// sistema operativo producirá `NotFound`, que el adaptador reporta.
fn resolve_binary(name: &str) -> PathBuf {
    let env_key = format!("LAI_{}_BIN", name.to_ascii_uppercase().replace('-', "_"));
    if let Ok(value) = std::env::var(&env_key) {
        let value = value.trim();
        if !value.is_empty() {
            return PathBuf::from(value);
        }
    }
    let as_path = Path::new(name);
    if as_path.components().count() > 1 && as_path.is_file() {
        return as_path.to_path_buf();
    }
    if let Some(found) = search_path(name) {
        return found;
    }
    let root = tools_root();
    let executable = if cfg!(windows) {
        format!("{name}.exe")
    } else {
        name.to_string()
    };
    for subdir in ["dafny", "z3", "cvc5", "bin"] {
        if let Some(found) = find_executable_in(&root.join(subdir), &executable, 4) {
            return found;
        }
    }
    PathBuf::from(name)
}

/// `true` si `python3` responde y el script del verificador basado en Python
/// existe (`env_key` apuntando a un archivo, o encontrado en PATH/~/.lai/tools).
/// Evita que Crown/ERAN se reporten "disponibles" solo porque exista python3.
fn python_script_available(env_key: &str, script_name: &str) -> bool {
    let mut probe = Command::new(resolve_binary("python3"));
    probe.arg("--version");
    if !probe_command_success(probe, Duration::from_secs(3)) {
        return false;
    }
    if let Ok(value) = std::env::var(env_key) {
        let value = value.trim();
        if !value.is_empty() {
            return Path::new(value).is_file();
        }
    }
    if search_path(script_name).is_some() {
        return true;
    }
    let root = tools_root();
    ["", "crown", "eran", "bin"].iter().any(|sub| {
        let dir = if sub.is_empty() {
            root.clone()
        } else {
            root.join(sub)
        };
        find_executable_in(&dir, script_name, 4).is_some()
    })
}

fn tla_jar() -> Option<PathBuf> {
    if let Ok(value) = std::env::var("LAI_TLC_JAR") {
        let value = value.trim();
        if !value.is_empty() && Path::new(value).is_file() {
            return Some(PathBuf::from(value));
        }
    }
    let jar = tools_root().join("tla2tools.jar");
    jar.is_file().then_some(jar)
}

/// Verificador Dafny.
pub struct DafnyVerifier;

impl ExternalVerifier for DafnyVerifier {
    fn name(&self) -> &'static str {
        "dafny"
    }

    fn binary(&self) -> &'static str {
        "dafny"
    }

    fn verify(
        &self,
        file: &Path,
        timeout_secs: u64,
    ) -> Result<ExternalVerificationResult, ExternalVerifierError> {
        if !file.exists() {
            return Err(ExternalVerifierError::FileNotFound(
                file.display().to_string(),
            ));
        }

        let start = Instant::now();
        let mut command = Command::new(resolve_binary(self.binary()));
        command
            .arg("verify")
            .arg(file)
            .current_dir(verifier_workdir(file));
        let output =
            run_bounded_command(command, bounded_timeout(timeout_secs)).map_err(|err| {
                map_bounded_error(err, timeout_secs, || {
                    "dafny no encontrado en PATH. Instale Dafny: https://dafny.org/".to_string()
                })
            })?;

        let duration_ms = start.elapsed().as_millis() as u64;
        let stdout = String::from_utf8_lossy(&output.stdout).to_string();
        let stderr = String::from_utf8_lossy(&output.stderr).to_string();
        let combined = format!("{}\n{}", stdout, stderr);

        // Parse Dafny output
        let (verdict, counterexample) = parse_dafny_output(&combined);

        Ok(ExternalVerificationResult {
            verifier: self.name().to_string(),
            verdict,
            details: combined.clone(),
            duration_ms,
            exit_code: output.status.code(),
            stdout,
            stderr,
            counterexample,
            cached: false,
        })
    }

    fn cache_arguments(&self, _file: &Path) -> Vec<String> {
        vec!["verify".to_string()]
    }
}

/// Verificador TLA+ (TLC).
pub struct TlaPlusVerifier;

impl ExternalVerifier for TlaPlusVerifier {
    fn name(&self) -> &'static str {
        "tlc"
    }

    fn binary(&self) -> &'static str {
        "tlc"
    }

    fn is_available(&self) -> bool {
        if tla_jar().is_none() {
            return false;
        }
        let mut probe = Command::new(resolve_binary("java"));
        probe.arg("-version");
        probe_command_success(probe, Duration::from_secs(3))
    }

    fn verify(
        &self,
        file: &Path,
        timeout_secs: u64,
    ) -> Result<ExternalVerificationResult, ExternalVerifierError> {
        if !file.exists() {
            return Err(ExternalVerifierError::FileNotFound(
                file.display().to_string(),
            ));
        }

        // TLC requires a .tla file and typically a config file
        let config_file = file.with_extension("cfg");
        let jar = tla_jar().ok_or_else(|| {
            ExternalVerifierError::BinaryNotFound(
                "tla2tools.jar no encontrado. Descárguelo en ~/.lai/tools/tla2tools.jar \
                 o defina LAI_TLC_JAR. https://github.com/tlaplus/tlaplus/releases"
                    .to_string(),
            )
        })?;
        let java = resolve_binary("java");
        let mut command = Command::new(java);
        command.arg("-jar").arg(&jar);
        if config_file.exists() {
            command.arg("-config").arg(&config_file);
        }
        command.arg(file).current_dir(verifier_workdir(file));

        let start = Instant::now();
        let output =
            run_bounded_command(command, bounded_timeout(timeout_secs)).map_err(|err| {
                map_bounded_error(err, timeout_secs, || {
                    "java no encontrado en PATH. Instale un JRE 11+ para ejecutar TLC.".to_string()
                })
            })?;

        let duration_ms = start.elapsed().as_millis() as u64;
        let stdout = String::from_utf8_lossy(&output.stdout).to_string();
        let stderr = String::from_utf8_lossy(&output.stderr).to_string();
        let combined = format!("{}\n{}", stdout, stderr);

        let (verdict, counterexample) = parse_tlc_output(&combined);

        Ok(ExternalVerificationResult {
            verifier: self.name().to_string(),
            verdict,
            details: combined,
            duration_ms,
            exit_code: output.status.code(),
            stdout,
            stderr,
            counterexample,
            cached: false,
        })
    }

    fn cache_executable(&self) -> PathBuf {
        resolve_binary("java")
    }

    fn cache_version_args(&self) -> &'static [&'static str] {
        &["-version"]
    }

    fn cache_arguments(&self, file: &Path) -> Vec<String> {
        let mut args = vec!["-jar".to_string()];
        if let Some(jar) = tla_jar() {
            args.push(jar.to_string_lossy().to_string());
        }
        if file.with_extension("cfg").exists() {
            args.push("-config".to_string());
        }
        args
    }

    fn cache_artifacts(&self, _file: &Path) -> Vec<(String, String)> {
        let fingerprint = tla_jar()
            .map(|jar| file_fingerprint(&jar))
            .unwrap_or_else(|| "missing".to_string());
        vec![("tla_jar".to_string(), fingerprint)]
    }
}

/// Verificador α,β-CROWN.
pub struct CrownVerifier;

impl ExternalVerifier for CrownVerifier {
    fn is_available(&self) -> bool {
        python_script_available("CROWN_PATH", "alpha_beta_crown.py")
    }

    fn name(&self) -> &'static str {
        "alpha-beta-crown"
    }

    fn binary(&self) -> &'static str {
        "python3"
    }

    fn verify(
        &self,
        file: &Path,
        timeout_secs: u64,
    ) -> Result<ExternalVerificationResult, ExternalVerifierError> {
        if !file.exists() {
            return Err(ExternalVerifierError::FileNotFound(
                file.display().to_string(),
            ));
        }

        // α,β-CROWN is a Python tool
        let crown_script =
            std::env::var("CROWN_PATH").unwrap_or_else(|_| "alpha_beta_crown.py".to_string());

        let start = Instant::now();
        let mut command = Command::new(resolve_binary(self.binary()));
        command.arg(&crown_script).arg("--config").arg(file);
        let output = run_bounded_command(command, bounded_timeout(timeout_secs)).map_err(|err| {
            map_bounded_error(err, timeout_secs, || {
                "python3 o alpha-beta-crown no encontrado. Instale: pip install alpha-beta-crown"
                    .to_string()
            })
        })?;

        let duration_ms = start.elapsed().as_millis() as u64;
        let stdout = String::from_utf8_lossy(&output.stdout).to_string();
        let stderr = String::from_utf8_lossy(&output.stderr).to_string();
        let combined = format!("{}\n{}", stdout, stderr);

        let (verdict, counterexample) = parse_crown_output(&combined);

        Ok(ExternalVerificationResult {
            verifier: self.name().to_string(),
            verdict,
            details: combined,
            duration_ms,
            exit_code: output.status.code(),
            stdout,
            stderr,
            counterexample,
            cached: false,
        })
    }

    /// La red ONNX y la configuración externas no se capturan en la clave.
    fn cache_enabled(&self) -> bool {
        false
    }
}

/// Verificador Marabou.
pub struct MarabouVerifier;

impl ExternalVerifier for MarabouVerifier {
    fn name(&self) -> &'static str {
        "marabou"
    }

    fn binary(&self) -> &'static str {
        "marabou"
    }

    fn verify(
        &self,
        file: &Path,
        timeout_secs: u64,
    ) -> Result<ExternalVerificationResult, ExternalVerifierError> {
        if !file.exists() {
            return Err(ExternalVerifierError::FileNotFound(
                file.display().to_string(),
            ));
        }

        let start = Instant::now();
        let mut command = Command::new(resolve_binary(self.binary()));
        command.arg(file);
        let output = run_bounded_command(command, bounded_timeout(timeout_secs)).map_err(|err| {
            map_bounded_error(err, timeout_secs, || {
                "marabou no encontrado en PATH. Instale Marabou: https://github.com/NeuralNetworkVerification/Marabou".to_string()
            })
        })?;

        let duration_ms = start.elapsed().as_millis() as u64;
        let stdout = String::from_utf8_lossy(&output.stdout).to_string();
        let stderr = String::from_utf8_lossy(&output.stderr).to_string();
        let combined = format!("{}\n{}", stdout, stderr);

        let (verdict, counterexample) = parse_marabou_output(&combined);

        Ok(ExternalVerificationResult {
            verifier: self.name().to_string(),
            verdict,
            details: combined,
            duration_ms,
            exit_code: output.status.code(),
            stdout,
            stderr,
            counterexample,
            cached: false,
        })
    }

    /// Entradas/redes externas de Marabou no se capturan en la clave.
    fn cache_enabled(&self) -> bool {
        false
    }
}

/// Verificador ERAN.
pub struct EranVerifier;

impl ExternalVerifier for EranVerifier {
    fn is_available(&self) -> bool {
        python_script_available("ERAN_PATH", "eran.py")
    }

    fn name(&self) -> &'static str {
        "eran"
    }

    fn binary(&self) -> &'static str {
        "python3"
    }

    fn verify(
        &self,
        file: &Path,
        timeout_secs: u64,
    ) -> Result<ExternalVerificationResult, ExternalVerifierError> {
        if !file.exists() {
            return Err(ExternalVerifierError::FileNotFound(
                file.display().to_string(),
            ));
        }

        let eran_script = std::env::var("ERAN_PATH").unwrap_or_else(|_| "eran.py".to_string());

        let start = Instant::now();
        let mut command = Command::new(resolve_binary(self.binary()));
        command.arg(&eran_script).arg(file);
        let output =
            run_bounded_command(command, bounded_timeout(timeout_secs)).map_err(|err| {
                map_bounded_error(err, timeout_secs, || {
                    "python3 o ERAN no encontrado. Instale ERAN: https://github.com/eth-sri/eran"
                        .to_string()
                })
            })?;

        let duration_ms = start.elapsed().as_millis() as u64;
        let stdout = String::from_utf8_lossy(&output.stdout).to_string();
        let stderr = String::from_utf8_lossy(&output.stderr).to_string();
        let combined = format!("{}\n{}", stdout, stderr);

        let (verdict, counterexample) = parse_eran_output(&combined);

        Ok(ExternalVerificationResult {
            verifier: self.name().to_string(),
            verdict,
            details: combined,
            duration_ms,
            exit_code: output.status.code(),
            stdout,
            stderr,
            counterexample,
            cached: false,
        })
    }

    /// Entradas/redes externas de ERAN no se capturan en la clave.
    fn cache_enabled(&self) -> bool {
        false
    }
}

/// Verificador SMT-LIB para Z3 y CVC5.
///
/// Un archivo SMT-LIB con `(check-sat)` produce `unsat` cuando **no existe**
/// contraejemplo (propiedad demostrada), `sat` cuando existe uno (fallo) y
/// `unknown` cuando el solver no decide. Esa inversión es la que se aplica aquí;
/// no se interpreta `sat` como éxito.
pub struct SmtVerifier {
    name: &'static str,
    binary: &'static str,
}

impl SmtVerifier {
    pub fn z3() -> Self {
        Self {
            name: "z3",
            binary: "z3",
        }
    }

    pub fn cvc5() -> Self {
        Self {
            name: "cvc5",
            binary: "cvc5",
        }
    }
}

impl ExternalVerifier for SmtVerifier {
    fn name(&self) -> &'static str {
        self.name
    }

    fn binary(&self) -> &'static str {
        self.binary
    }

    fn verify(
        &self,
        file: &Path,
        timeout_secs: u64,
    ) -> Result<ExternalVerificationResult, ExternalVerifierError> {
        if !file.exists() {
            return Err(ExternalVerifierError::FileNotFound(
                file.display().to_string(),
            ));
        }
        let start = Instant::now();
        let mut command = Command::new(resolve_binary(self.binary));
        if self.name == "z3" {
            command.arg("-smt2").arg(file);
        } else {
            command.arg("--lang=smt2").arg(file);
        }
        command.current_dir(verifier_workdir(file));
        let output =
            run_bounded_command(command, bounded_timeout(timeout_secs)).map_err(|err| {
                map_bounded_error(err, timeout_secs, || {
                    format!(
                        "{} no encontrado. Instálelo en ~/.lai/tools o defina LAI_{}_BIN.",
                        self.binary,
                        self.binary.to_ascii_uppercase()
                    )
                })
            })?;
        let duration_ms = start.elapsed().as_millis() as u64;
        let stdout = String::from_utf8_lossy(&output.stdout).to_string();
        let stderr = String::from_utf8_lossy(&output.stderr).to_string();
        let combined = format!("{stdout}\n{stderr}");
        let (verdict, counterexample) = parse_smt_output(&combined);
        Ok(ExternalVerificationResult {
            verifier: self.name.to_string(),
            verdict,
            details: combined,
            duration_ms,
            exit_code: output.status.code(),
            stdout,
            stderr,
            counterexample,
            cached: false,
        })
    }

    fn cache_arguments(&self, _file: &Path) -> Vec<String> {
        if self.name == "z3" {
            vec!["-smt2".to_string()]
        } else {
            vec!["--lang=smt2".to_string()]
        }
    }
}

/// Fábrica de verificadores.
pub struct VerifierFactory;

impl VerifierFactory {
    pub fn create(name: &str) -> Option<Box<dyn ExternalVerifier>> {
        match name.to_lowercase().as_str() {
            "dafny" => Some(Box::new(DafnyVerifier)),
            "tlc" | "tla" | "tla+" => Some(Box::new(TlaPlusVerifier)),
            "z3" => Some(Box::new(SmtVerifier::z3())),
            "cvc5" => Some(Box::new(SmtVerifier::cvc5())),
            "crown" | "alpha-beta-crown" => Some(Box::new(CrownVerifier)),
            "marabou" => Some(Box::new(MarabouVerifier)),
            "eran" => Some(Box::new(EranVerifier)),
            _ => None,
        }
    }

    pub fn available_verifiers() -> Vec<&'static str> {
        vec!["dafny", "tlc", "z3", "cvc5", "crown", "marabou", "eran"]
    }
}

/// Parsers de salida de verificadores.
/// Extrae `(verificados, errores)` del resumen de Dafny.
///
/// El mensaje real es `Dafny program verifier finished with N verified, M errors`
/// (o `... 1 error`, en singular). **No** se puede decidir por la presencia de
/// la palabra "verified": el fallo dice `0 verified, 1 error` y también la
/// contiene, lo que producía un falso positivo `SAFE` para programas
/// incorrectos (detectado con `bad.dfy`).
fn dafny_counts(output: &str) -> Option<(u32, u32)> {
    let lower = output.to_lowercase();
    let idx = lower.find("dafny program verifier finished with")?;
    let rest = &lower[idx..];
    // Busca el primer "N verified" y el primer "M error".
    let verified = rest
        .split_whitespace()
        .collect::<Vec<_>>()
        .windows(2)
        .find(|w| w[1].starts_with("verified"))
        .and_then(|w| w[0].parse::<u32>().ok())?;
    let errors = rest
        .split_whitespace()
        .collect::<Vec<_>>()
        .windows(2)
        .find(|w| w[1].starts_with("error"))
        .and_then(|w| w[0].parse::<u32>().ok())
        .unwrap_or(0);
    Some((verified, errors))
}

fn parse_dafny_output(output: &str) -> (ExternalVerdict, Option<String>) {
    let lower = output.to_lowercase();

    // Decisión por recuentos, no por palabras clave.
    if let Some((verified, errors)) = dafny_counts(output) {
        if errors > 0 {
            let counterexample = output
                .lines()
                .find(|l| {
                    let l = l.to_lowercase();
                    l.contains("counterexample") || l.contains("error")
                })
                .map(|s| s.to_string());
            return (ExternalVerdict::Unsafe, counterexample);
        }
        if verified > 0 {
            return (ExternalVerdict::Safe, None);
        }
        // `0 verified, 0 errors` no demuestra nada.
        return (ExternalVerdict::Unknown, None);
    }

    if lower.contains("error:") || lower.contains("error ") {
        // Extract counterexample if present
        let counterexample = if lower.contains("counterexample") {
            Some(
                output
                    .lines()
                    .find(|l| l.to_lowercase().contains("counterexample"))
                    .unwrap_or("")
                    .to_string(),
            )
        } else {
            None
        };
        (ExternalVerdict::Unsafe, counterexample)
    } else if lower.contains("timeout") {
        (ExternalVerdict::Timeout, None)
    } else {
        (ExternalVerdict::Unknown, None)
    }
}

fn parse_smt_output(output: &str) -> (ExternalVerdict, Option<String>) {
    let tokens: Vec<&str> = output.lines().flat_map(|l| l.split_whitespace()).collect();
    // El último resultado del solver es el veredicto de la consulta final.
    let result = tokens.iter().rev().find(|t| {
        matches!(
            t.trim_matches(|c: char| !c.is_alphanumeric()),
            "sat" | "unsat" | "unknown"
        )
    });
    match result.map(|t| t.trim_matches(|c: char| !c.is_alphanumeric())) {
        Some("unsat") => (ExternalVerdict::Safe, None),
        Some("sat") => {
            let counterexample = output
                .lines()
                .find(|l| l.trim().starts_with("(model") || l.to_lowercase().contains("sat"))
                .map(|s| s.to_string());
            (ExternalVerdict::Unsafe, counterexample)
        }
        Some("unknown") => (ExternalVerdict::Unknown, None),
        _ if output.to_lowercase().contains("timeout") => (ExternalVerdict::Timeout, None),
        _ => (ExternalVerdict::Unknown, None),
    }
}

fn parse_tlc_output(output: &str) -> (ExternalVerdict, Option<String>) {
    let lower = output.to_lowercase();
    if lower.contains("no error has been found") || lower.contains("all invariants hold") {
        (ExternalVerdict::Safe, None)
    } else if (lower.contains("invariant") && lower.contains("violated"))
        || lower.contains("temporal properties were violated")
    {
        let counterexample = output
            .lines()
            .find(|l| {
                let line = l.to_lowercase();
                line.contains("invariant") || line.contains("violated")
            })
            .map(|s| s.to_string());
        (ExternalVerdict::Unsafe, counterexample)
    } else if lower.contains("parsing or semantic analysis failed")
        || lower.contains("fatal errors while parsing")
        || lower.contains("semantic errors")
        || lower.contains("couldn't resolve")
        || lower.contains("could not find declaration")
        || lower.contains("error")
        || lower.contains("exception")
    {
        // Un fallo de parseo/análisis o error interno no es un contraejemplo:
        // no puede clasificarse ni Safe ni Unsafe.
        (ExternalVerdict::Unknown, None)
    } else if lower.contains("timeout") {
        (ExternalVerdict::Timeout, None)
    } else {
        (ExternalVerdict::Unknown, None)
    }
}

fn parse_crown_output(output: &str) -> (ExternalVerdict, Option<String>) {
    let lower = output.to_lowercase();
    if lower.contains("verified") || lower.contains("holds") {
        (ExternalVerdict::Safe, None)
    } else if lower.contains("violated")
        || lower.contains("counterexample")
        || lower.contains("unsat")
    {
        let counterexample = output
            .lines()
            .find(|l| {
                l.to_lowercase().contains("counterexample") || l.to_lowercase().contains("violat")
            })
            .map(|s| s.to_string());
        (ExternalVerdict::Unsafe, counterexample)
    } else if lower.contains("timeout") {
        (ExternalVerdict::Timeout, None)
    } else {
        (ExternalVerdict::Unknown, None)
    }
}

fn parse_marabou_output(output: &str) -> (ExternalVerdict, Option<String>) {
    let lower = output.to_lowercase();
    if lower.contains("safe") || lower.contains("holds") {
        (ExternalVerdict::Safe, None)
    } else if lower.contains("unsafe") || lower.contains("counterexample") || lower.contains("sat")
    {
        let counterexample = output
            .lines()
            .find(|l| {
                l.to_lowercase().contains("counterexample") || l.to_lowercase().contains("sat")
            })
            .map(|s| s.to_string());
        (ExternalVerdict::Unsafe, counterexample)
    } else if lower.contains("timeout") {
        (ExternalVerdict::Timeout, None)
    } else {
        (ExternalVerdict::Unknown, None)
    }
}

fn parse_eran_output(output: &str) -> (ExternalVerdict, Option<String>) {
    let lower = output.to_lowercase();
    if lower.contains("verified") || lower.contains("safe") {
        (ExternalVerdict::Safe, None)
    } else if lower.contains("unsafe")
        || lower.contains("counterexample")
        || lower.contains("violated")
    {
        let counterexample = output
            .lines()
            .find(|l| {
                l.to_lowercase().contains("counterexample") || l.to_lowercase().contains("unsafe")
            })
            .map(|s| s.to_string());
        (ExternalVerdict::Unsafe, counterexample)
    } else if lower.contains("timeout") {
        (ExternalVerdict::Timeout, None)
    } else {
        (ExternalVerdict::Unknown, None)
    }
}

/// Cadena de solvers para una petición y archivo.
///
/// Los verificadores SMT-LIB (`z3`/`cvc5` sobre `.smt2`/`.smt`) tienen un
/// segundo solver como respaldo; Dafny/TLC y los neuronales son de un solo
/// candidato. El pedido explícito define el primer candidato.
pub fn solver_route(verifier_name: &str, file: &Path) -> Option<Vec<&'static str>> {
    let is_smt = file
        .extension()
        .and_then(|ext| ext.to_str())
        .map(|ext| ext.eq_ignore_ascii_case("smt2") || ext.eq_ignore_ascii_case("smt"))
        .unwrap_or(false);
    match verifier_name.to_ascii_lowercase().as_str() {
        "dafny" => Some(vec!["dafny"]),
        "tlc" | "tla" | "tla+" => Some(vec!["tlc"]),
        "z3" if is_smt => Some(vec!["z3", "cvc5"]),
        "cvc5" if is_smt => Some(vec!["cvc5", "z3"]),
        "z3" => Some(vec!["z3"]),
        "cvc5" => Some(vec!["cvc5"]),
        "crown" | "alpha-beta-crown" => Some(vec!["crown"]),
        "marabou" => Some(vec!["marabou"]),
        "eran" => Some(vec!["eran"]),
        _ => None,
    }
}

/// Timeout escalonado por intento: `base * (intento+1)`, con tope de 600 s.
pub fn attempt_timeout_secs(base: u64, attempt_index: usize) -> u64 {
    let base = base.max(1);
    base.saturating_mul(attempt_index.saturating_add(1) as u64)
        .min(600)
}

fn smt_input_error(output: &str) -> bool {
    let lower = output.to_lowercase();
    lower.contains("(error")
        || lower.contains("parse error")
        || lower.contains("syntax error")
        || lower.contains("unexpected token")
        || lower.contains("unsupported")
}

async fn run_external_verification_with_cache(
    verifier_name: &str,
    file: &Path,
    timeout_secs: u64,
    cache: Option<&VerificationCache>,
) -> Result<ExternalVerificationResult, ExternalVerifierError> {
    let route = solver_route(verifier_name, file).ok_or_else(|| {
        ExternalVerifierError::ParseError(format!("Verificador desconocido: {}", verifier_name))
    })?;
    let route_strings: Vec<String> = route.iter().map(|name| name.to_string()).collect();
    let mut last_result: Option<ExternalVerificationResult> = None;
    let mut last_missing: Option<String> = None;

    for (attempt_index, candidate) in route.iter().enumerate() {
        let verifier = VerifierFactory::create(candidate).ok_or_else(|| {
            ExternalVerifierError::ParseError(format!("Verificador desconocido: {}", candidate))
        })?;

        if !verifier.is_available() {
            let message = format!(
                "{} no disponible. Verificadores disponibles: {:?}",
                candidate,
                VerifierFactory::available_verifiers()
            );
            // El verificador pedido explícitamente debe existir: si no está,
            // se falla cerrado en lugar de contestar con otro solver. El
            // fallback solo aplica tras ejecutar al candidato principal y
            // obtener Unknown/Timeout.
            if attempt_index == 0 {
                return Err(ExternalVerifierError::BinaryNotFound(message));
            }
            last_missing = Some(message);
            continue;
        }

        let cache_key =
            cache.and_then(|_| cache_key_for_verifier(verifier.as_ref(), file, &route_strings));
        if let (Some(cache), Some(key)) = (cache, cache_key.as_ref()) {
            if let Some(hit) = cache.lookup(key) {
                println!(
                    "[verification-cache] acierto local: {} {}",
                    hit.verifier, hit.verdict
                );
                return Ok(hit);
            }
        }

        let timeout = attempt_timeout_secs(timeout_secs, attempt_index);
        let started = Instant::now();
        match verifier.verify(file, timeout) {
            Ok(result) => {
                if let (Some(cache), Some(key)) = (cache, cache_key.as_ref()) {
                    if let Err(err) = cache.store(key, &result) {
                        eprintln!("[verification-cache] aviso: no se pudo guardar: {err}");
                    }
                }
                if matches!(
                    result.verdict,
                    ExternalVerdict::Safe | ExternalVerdict::Unsafe
                ) {
                    return Ok(result);
                }
                let combined = format!("{}\n{}", result.stdout, result.stderr);
                let input_error =
                    matches!(verifier.name(), "z3" | "cvc5") && smt_input_error(&combined);
                if input_error {
                    println!(
                        "[verifier-router] {} devolvió {} por entrada inválida; no se escala",
                        verifier.name(),
                        result.verdict
                    );
                    return Ok(result);
                }
                if route.len() > 1 {
                    println!(
                        "[verifier-router] {} devolvió {}; probando siguiente candidato",
                        verifier.name(),
                        result.verdict
                    );
                }
                last_result = Some(result);
            }
            Err(ExternalVerifierError::Timeout(secs)) => {
                let elapsed_ms = started.elapsed().as_millis() as u64;
                println!(
                    "[verifier-router] {} agotó el timeout de {}s (intento {}/{})",
                    verifier.name(),
                    secs,
                    attempt_index + 1,
                    route.len()
                );
                last_result = Some(ExternalVerificationResult {
                    verifier: verifier.name().to_string(),
                    verdict: ExternalVerdict::Timeout,
                    details: format!("Timeout ({secs}s)"),
                    duration_ms: elapsed_ms,
                    exit_code: None,
                    stdout: String::new(),
                    stderr: String::new(),
                    counterexample: None,
                    cached: false,
                });
            }
            Err(ExternalVerifierError::BinaryNotFound(message)) => {
                if attempt_index == 0 {
                    return Err(ExternalVerifierError::BinaryNotFound(message));
                }
                last_missing = Some(message);
            }
            Err(other) => return Err(other),
        }
    }

    if let Some(result) = last_result {
        return Ok(result);
    }
    Err(ExternalVerifierError::BinaryNotFound(
        last_missing.unwrap_or_else(|| {
            format!(
                "{} no disponible. Verificadores disponibles: {:?}",
                verifier_name,
                VerifierFactory::available_verifiers()
            )
        }),
    ))
}

/// Ejecuta un verificador externo (con router de solvers, timeout real y caché
/// local) y mapea el veredicto final respetando si la propiedad es requerida.
pub async fn run_external_verification(
    verifier_name: &str,
    file: &Path,
    timeout_secs: u64,
    required: bool,
) -> Result<VerificationVerdict, ExternalVerifierError> {
    let cache = open_default_verification_cache();
    let result =
        run_external_verification_with_cache(verifier_name, file, timeout_secs, cache.as_ref())
            .await?;
    let mapped = result.verdict.to_verdict(required);

    println!(
        "Verificación externa [{}]: {} → {}",
        result.verifier,
        result.verdict,
        match mapped {
            VerificationVerdict::Success => "SUCCESS",
            VerificationVerdict::SuccessWithDeclaredGaps => "SUCCESS_WITH_DECLARED_GAPS",
            VerificationVerdict::Failed => "FAILED",
            VerificationVerdict::Blocked => "BLOCKED",
        }
    );

    Ok(mapped)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Serializa las pruebas que mutan variables de entorno del proceso.
    static ENV_LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());

    fn env_guard() -> std::sync::MutexGuard<'static, ()> {
        ENV_LOCK
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
    }

    struct EnvRestore {
        key: &'static str,
        previous: Option<std::ffi::OsString>,
    }

    impl EnvRestore {
        fn set(key: &'static str, value: impl AsRef<std::ffi::OsStr>) -> Self {
            let previous = std::env::var_os(key);
            std::env::set_var(key, value);
            Self { key, previous }
        }
    }

    impl Drop for EnvRestore {
        fn drop(&mut self) {
            match &self.previous {
                Some(value) => std::env::set_var(self.key, value),
                None => std::env::remove_var(self.key),
            }
        }
    }

    #[cfg(unix)]
    fn write_executable_script(path: &Path, body: &str) {
        use std::os::unix::fs::PermissionsExt;
        std::fs::write(path, format!("#!/bin/sh\n{body}\n")).unwrap();
        std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o755)).unwrap();
    }

    #[cfg(unix)]
    fn script_run_count(script: &Path) -> usize {
        std::fs::read_to_string(format!("{}.runs", script.display()))
            .map(|content| content.lines().count())
            .unwrap_or(0)
    }

    /// Regresión: `lai verify-external dafny good.dfy` (ruta relativa sin
    /// directorio) reportaba «dafny no encontrado en PATH» porque
    /// `current_dir("")` devuelve ENOENT y el error se confundía con un binario
    /// ausente. Debe usarse `.` en ese caso.
    #[test]
    fn verifier_workdir_uses_dot_for_bare_filenames() {
        assert_eq!(verifier_workdir(Path::new("good.dfy")), Path::new("."));
        assert_eq!(verifier_workdir(Path::new("./good.dfy")), Path::new("."));
    }

    #[test]
    fn verifier_workdir_keeps_explicit_directories() {
        assert_eq!(
            verifier_workdir(Path::new("specs/good.dfy")),
            Path::new("specs")
        );
        assert_eq!(
            verifier_workdir(Path::new("/tmp/x/good.dfy")),
            Path::new("/tmp/x")
        );
    }

    /// E2E: `DafnyVerifier::verify` ejecuta el binario y parsea su salida.
    /// Se usa un `dafny` falso en un PATH temporal, así que no depende de que
    /// Dafny esté instalado. No se muta el cwd del proceso para no interferir
    /// con otros tests en paralelo; el caso relativo sin directorio
    /// (parent == "") lo cubre `verifier_workdir_uses_dot_for_bare_filenames`.
    #[cfg(unix)]
    #[test]
    fn dafny_verify_runs_the_resolved_binary() {
        use std::os::unix::fs::PermissionsExt;

        let _env = env_guard();
        let tmp = tempfile::tempdir().unwrap();
        let bin = tmp.path().join("dafny");
        std::fs::write(
            &bin,
            "#!/bin/sh\necho 'Dafny program verifier finished with 1 verified, 0 errors'\n",
        )
        .unwrap();
        std::fs::set_permissions(&bin, std::fs::Permissions::from_mode(0o755)).unwrap();
        let file = tmp.path().join("good.dfy");
        std::fs::write(&file, "method M() {}").unwrap();

        let prev_path = std::env::var("PATH").unwrap_or_default();
        std::env::set_var("PATH", format!("{}:{}", tmp.path().display(), prev_path));

        let result = DafnyVerifier.verify(&file, 30);

        std::env::set_var("PATH", prev_path);

        let result = result.expect("debe ejecutar el dafny falso, no fallar con ENOENT");
        assert!(
            matches!(result.verdict, ExternalVerdict::Safe),
            "salida '1 verified, 0 errors' debe ser Safe; fue {:?}",
            result.verdict
        );
    }

    /// El directorio elegido debe ser aceptable para `Command::current_dir`.
    /// Este es el fallo real: `""` no lo es.
    #[test]
    fn verifier_workdir_is_a_valid_command_cwd() {
        // El directorio debe existir: se crea uno temporal con un subdirectorio.
        let tmp = tempfile::tempdir().unwrap();
        let sub = tmp.path().join("specs");
        std::fs::create_dir(&sub).unwrap();
        let with_dir = sub.join("good.dfy");
        std::fs::write(&with_dir, "method M() {}").unwrap();

        let cases = [Path::new("good.dfy").to_path_buf(), with_dir];
        for file in cases {
            let dir = verifier_workdir(&file);
            #[cfg(windows)]
            let mut probe = {
                let mut cmd = std::process::Command::new("cmd");
                cmd.args(["/C", "exit 0"]);
                cmd
            };
            #[cfg(not(windows))]
            let mut probe = std::process::Command::new("true");
            let ok = probe
                .current_dir(dir)
                .status()
                .map(|s| s.success())
                .unwrap_or(false);
            assert!(ok, "current_dir({dir:?}) no es válido para {file:?}");
        }
    }

    #[test]
    // Salida REAL de `dafny verify` 4.11 (capturada en este equipo).
    // El test anterior usaba un formato inventado
    // ("finished with 0 errors, verified"), que no existe y por eso no detectó
    // que un programa incorrecto se reportaba como SAFE.
    fn test_parse_dafny_safe() {
        let output = "Dafny program verifier finished with 1 verified, 0 errors";
        let (verdict, _) = parse_dafny_output(output);
        assert!(matches!(verdict, ExternalVerdict::Safe));
    }

    #[test]
    fn test_parse_dafny_unsafe_with_real_output() {
        // Formato real de fallo: contiene la palabra "verified" pero con 0.
        let output = "Dafny program verifier finished with 0 verified, 1 error";
        let (verdict, _) = parse_dafny_output(output);
        assert!(
            matches!(verdict, ExternalVerdict::Unsafe),
            "un programa con errores no puede ser SAFE"
        );
    }

    #[test]
    fn test_parse_dafny_singular_error() {
        let output = "Dafny program verifier finished with 2 verified, 1 error";
        let (verdict, _) = parse_dafny_output(output);
        assert!(matches!(verdict, ExternalVerdict::Unsafe));
    }

    #[test]
    fn test_parse_dafny_zero_verified_zero_errors_is_unknown() {
        // No se verificó nada: no es una prueba de corrección.
        let output = "Dafny program verifier finished with 0 verified, 0 errors";
        let (verdict, _) = parse_dafny_output(output);
        assert!(matches!(verdict, ExternalVerdict::Unknown));
    }

    #[test]
    fn test_parse_dafny_unsafe() {
        let output = "Error: assertion violated\nCounterexample: x = 5";
        let (verdict, counterexample) = parse_dafny_output(output);
        assert!(matches!(verdict, ExternalVerdict::Unsafe));
        assert!(counterexample.is_some());
    }

    #[test]
    fn dafny_counts_parses_real_summaries() {
        assert_eq!(
            dafny_counts("Dafny program verifier finished with 3 verified, 0 errors"),
            Some((3, 0))
        );
        assert_eq!(
            dafny_counts("Dafny program verifier finished with 0 verified, 2 errors"),
            Some((0, 2))
        );
        assert_eq!(dafny_counts("no summary here"), None);
    }

    #[test]
    fn test_parse_tlc_safe() {
        let output = "No error has been found. All invariants hold.";
        let (verdict, _) = parse_tlc_output(output);
        assert!(matches!(verdict, ExternalVerdict::Safe));
    }

    #[test]
    fn test_parse_tlc_unsafe() {
        let output = "Invariant Inv violated. Counterexample: x = 5";
        let (verdict, counterexample) = parse_tlc_output(output);
        assert!(matches!(verdict, ExternalVerdict::Unsafe));
        assert!(counterexample.is_some());
    }

    #[test]
    fn tlc_parse_errors_are_unknown_never_safe_or_unsafe() {
        for output in [
            "*** Errors: 8\nParsing or semantic analysis failed.\nError: Could not find declaration or definition of symbol '<'.",
            "Semantic errors:\nCouldn't resolve infix operator symbol `<='.",
            "Error: unexpected internal failure",
            "Exception in thread main",
        ] {
            let (verdict, _) = parse_tlc_output(output);
            assert!(
                matches!(verdict, ExternalVerdict::Unknown),
                "debe ser Unknown para {output:?}, fue {verdict:?}"
            );
        }
    }

    #[test]
    fn test_verifier_factory() {
        assert!(VerifierFactory::create("dafny").is_some());
        assert!(VerifierFactory::create("tlc").is_some());
        assert!(VerifierFactory::create("z3").is_some());
        assert!(VerifierFactory::create("cvc5").is_some());
        assert!(VerifierFactory::create("crown").is_some());
        assert!(VerifierFactory::create("marabou").is_some());
        assert!(VerifierFactory::create("eran").is_some());
        assert!(VerifierFactory::create("unknown").is_none());
    }

    #[test]
    fn smt_output_maps_unsat_to_safe_and_sat_to_unsafe() {
        let (safe, _) = parse_smt_output("unsat\n");
        assert!(matches!(safe, ExternalVerdict::Safe));
        let (unsafe_verdict, counterexample) = parse_smt_output("sat\n(model\n (x 3))\n");
        assert!(matches!(unsafe_verdict, ExternalVerdict::Unsafe));
        assert!(counterexample.is_some());
        let (unknown, _) = parse_smt_output("unknown\n");
        assert!(matches!(unknown, ExternalVerdict::Unknown));
        // Solo cuenta la última consulta, no un `sat` intermedio.
        let (last, _) = parse_smt_output("sat\nunsat\n");
        assert!(matches!(last, ExternalVerdict::Safe));
        let (garbage, _) = parse_smt_output("(error \"parse error\")");
        assert!(matches!(garbage, ExternalVerdict::Unknown));
    }

    #[test]
    fn binary_override_is_honored() {
        let _env = env_guard();
        let _restore = EnvRestore::set("LAI_Z3_BIN", "C:\\custom\\z3.exe");
        assert_eq!(resolve_binary("z3"), PathBuf::from("C:\\custom\\z3.exe"));
    }

    #[test]
    fn crown_and_eran_require_their_script_not_just_python3() {
        let _env = env_guard();
        let tmp = tempfile::tempdir().unwrap();
        let missing = tmp.path().join("missing_script.py");
        let prev_crown = std::env::var("CROWN_PATH").ok();
        let prev_eran = std::env::var("ERAN_PATH").ok();
        std::env::set_var("CROWN_PATH", &missing);
        std::env::set_var("ERAN_PATH", &missing);
        assert!(!CrownVerifier.is_available());
        assert!(!EranVerifier.is_available());
        match prev_crown {
            Some(value) => std::env::set_var("CROWN_PATH", value),
            None => std::env::remove_var("CROWN_PATH"),
        }
        match prev_eran {
            Some(value) => std::env::set_var("ERAN_PATH", value),
            None => std::env::remove_var("ERAN_PATH"),
        }
    }

    #[cfg(unix)]
    fn block_on<F: std::future::Future>(future: F) -> F::Output {
        tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .unwrap()
            .block_on(future)
    }

    #[test]
    fn solver_route_selects_smt_fallback_and_aliases() {
        assert_eq!(
            solver_route("dafny", Path::new("x.dfy")),
            Some(vec!["dafny"])
        );
        assert_eq!(solver_route("TLA+", Path::new("x.tla")), Some(vec!["tlc"]));
        assert_eq!(
            solver_route("z3", Path::new("x.smt2")),
            Some(vec!["z3", "cvc5"])
        );
        assert_eq!(
            solver_route("cvc5", Path::new("x.SMT")),
            Some(vec!["cvc5", "z3"])
        );
        assert_eq!(solver_route("z3", Path::new("x.txt")), Some(vec!["z3"]));
        assert_eq!(
            solver_route("alpha-beta-crown", Path::new("x.py")),
            Some(vec!["crown"])
        );
        assert_eq!(solver_route("unknown", Path::new("x.smt2")), None);
    }

    #[test]
    fn attempt_timeouts_escalate_and_cap() {
        assert_eq!(attempt_timeout_secs(0, 0), 1);
        assert_eq!(attempt_timeout_secs(5, 0), 5);
        assert_eq!(attempt_timeout_secs(5, 1), 10);
        assert_eq!(attempt_timeout_secs(5, 2), 15);
        assert_eq!(attempt_timeout_secs(100, 10), 600);
    }

    #[test]
    fn smt_input_errors_are_classified() {
        for sample in [
            "(error \"parse error\")",
            "syntax error unexpected token",
            "unsupported command",
        ] {
            assert!(smt_input_error(sample), "{sample:?}");
        }
        for sample in ["unknown", "sat", "unsat", ""] {
            assert!(!smt_input_error(sample), "{sample:?}");
        }
    }

    #[test]
    fn bounded_command_enforces_wall_timeout() {
        let command = if cfg!(windows) {
            let mut command = Command::new("ping");
            command.args(["-n", "10", "127.0.0.1"]);
            command
        } else {
            let mut command = Command::new("sleep");
            command.arg("10");
            command
        };
        let start = Instant::now();
        let err = run_bounded_command(command, Duration::from_millis(250))
            .expect_err("debe expirar el timeout");
        assert!(
            matches!(err, BoundedCommandError::Timeout),
            "se esperaba Timeout, fue {err:?}"
        );
        assert!(
            start.elapsed() < Duration::from_secs(5),
            "el timeout real tardó demasiado: {:?}",
            start.elapsed()
        );
    }

    #[test]
    fn bounded_errors_map_to_timeout_and_missing_binary() {
        let timeout = map_bounded_error(BoundedCommandError::Timeout, 0, || "missing".into());
        assert!(
            matches!(timeout, ExternalVerifierError::Timeout(1)),
            "{timeout:?}"
        );
        let missing = map_bounded_error(
            BoundedCommandError::Spawn(std::io::Error::new(
                std::io::ErrorKind::NotFound,
                "no existe",
            )),
            5,
            || "mensaje personalizado".into(),
        );
        match missing {
            ExternalVerifierError::BinaryNotFound(message) => {
                assert_eq!(message, "mensaje personalizado");
            }
            other => panic!("se esperaba BinaryNotFound, fue {other:?}"),
        }
    }

    #[test]
    fn include_parsers_extract_quoted_paths_conservatively() {
        assert_eq!(
            parse_dafny_includes(
                "include \"a.dfy\"\n  include \"sub/b c.dfy\"\nincluded \"no.dfy\"\n"
            ),
            vec!["a.dfy".to_string(), "sub/b c.dfy".to_string()]
        );
        assert!(parse_dafny_includes("include \"unterminated").is_empty());
        assert_eq!(
            parse_smt_includes(
                "(set-logic QF_LIA)\n( include \"a.smt2\" )\n(include \"sub/b.smt2\")\n(include \"bad"
            ),
            vec!["a.smt2".to_string(), "sub/b.smt2".to_string()]
        );
    }

    #[test]
    fn dafny_dependencies_track_nested_includes_missing_and_cycles() {
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path().join("root.dfy");
        let sub = tmp.path().join("sub");
        std::fs::create_dir(&sub).unwrap();
        let inc = sub.join("inc.dfy");
        let nested = sub.join("nested.dfy");
        std::fs::write(&root, "include \"sub/inc.dfy\"\n").unwrap();
        std::fs::write(&inc, "include \"nested.dfy\"\n").unwrap();
        std::fs::write(&nested, "lemma A() ensures true {}\n").unwrap();

        let deps: BTreeMap<_, _> = collect_dafny_dependencies(&root).into_iter().collect();
        assert!(deps.contains_key("include:sub/inc.dfy"), "{deps:?}");
        assert!(deps.contains_key("include:sub/nested.dfy"), "{deps:?}");
        let before = deps["include:sub/nested.dfy"].clone();
        assert_ne!(before, "missing");

        std::fs::write(&nested, "lemma A() ensures false {}\n").unwrap();
        let changed: BTreeMap<_, _> = collect_dafny_dependencies(&root).into_iter().collect();
        assert_ne!(changed["include:sub/nested.dfy"], before);

        // Un include que apunta al propio archivo raíz no puede recursar.
        std::fs::write(&inc, "include \"../root.dfy\"\ninclude \"nested.dfy\"\n").unwrap();
        let cyclic: BTreeMap<_, _> = collect_dafny_dependencies(&root).into_iter().collect();
        assert!(cyclic.contains_key("include:sub/inc.dfy"));
        assert!(!cyclic.contains_key("include:root.dfy"), "{cyclic:?}");

        let root_missing = tmp.path().join("root_missing.dfy");
        std::fs::write(&root_missing, "include \"missing.dfy\"\n").unwrap();
        let missing: BTreeMap<_, _> = collect_dafny_dependencies(&root_missing)
            .into_iter()
            .collect();
        assert_eq!(
            missing.get("include:missing.dfy").map(String::as_str),
            Some("missing")
        );
        std::fs::write(
            tmp.path().join("missing.dfy"),
            "lemma B() ensures true {}\n",
        )
        .unwrap();
        let now_present: BTreeMap<_, _> = collect_dafny_dependencies(&root_missing)
            .into_iter()
            .collect();
        assert_ne!(now_present["include:missing.dfy"], "missing");
    }

    #[test]
    fn smt_sources_with_includes_are_not_cached() {
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path().join("root.smt2");
        let plain = tmp.path().join("plain.smt2");
        std::fs::write(&root, "(include \"sub/dep.smt2\")\n(check-sat)\n").unwrap();
        std::fs::write(&plain, "(assert false)\n(check-sat)\n").unwrap();
        let z3 = SmtVerifier::z3();
        assert!(cache_key_for_verifier(&z3, &root, &["z3".to_string()]).is_none());
        assert!(cache_key_for_verifier(&z3, &plain, &["z3".to_string()]).is_some());
    }

    #[test]
    fn tlc_dependencies_track_cfg_and_sibling_modules() {
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path().join("root.tla");
        let cfg = tmp.path().join("root.cfg");
        let sibling = tmp.path().join("Helper.tla");
        let nested_dir = tmp.path().join("nested");
        std::fs::create_dir(&nested_dir).unwrap();
        std::fs::write(&root, "---- MODULE root ----\n").unwrap();
        std::fs::write(&cfg, "SPECIFICATION Spec\n").unwrap();
        std::fs::write(&sibling, "---- MODULE Helper ----\n").unwrap();
        std::fs::write(nested_dir.join("Other.tla"), "---- MODULE Other ----\n").unwrap();

        let deps: BTreeMap<_, _> = collect_tlc_dependencies(&root).into_iter().collect();
        assert!(deps.contains_key("cfg:root.cfg"), "{deps:?}");
        assert!(deps.contains_key("tla:Helper.tla"), "{deps:?}");
        assert!(!deps.contains_key("tla:Other.tla"), "{deps:?}");
        let before = deps["tla:Helper.tla"].clone();
        std::fs::write(&sibling, "---- MODULE Helper ----\nEXTENDS Naturals\n").unwrap();
        let after: BTreeMap<_, _> = collect_tlc_dependencies(&root).into_iter().collect();
        assert_ne!(after["tla:Helper.tla"], before);

        std::fs::remove_file(&cfg).unwrap();
        let no_cfg: BTreeMap<_, _> = collect_tlc_dependencies(&root).into_iter().collect();
        assert_eq!(
            no_cfg.get("cfg:root.cfg").map(String::as_str),
            Some("missing")
        );
    }

    #[test]
    fn cache_policy_disables_neural_verifiers_and_records_arguments() {
        assert!(DafnyVerifier.cache_enabled());
        assert!(TlaPlusVerifier.cache_enabled());
        assert!(SmtVerifier::z3().cache_enabled());
        assert!(SmtVerifier::cvc5().cache_enabled());
        assert!(!CrownVerifier.cache_enabled());
        assert!(!MarabouVerifier.cache_enabled());
        assert!(!EranVerifier.cache_enabled());
        assert_eq!(
            DafnyVerifier.cache_arguments(Path::new("x.dfy")),
            vec!["verify".to_string()]
        );
        assert_eq!(
            SmtVerifier::z3().cache_arguments(Path::new("x.smt2")),
            vec!["-smt2".to_string()]
        );
        assert_eq!(
            SmtVerifier::cvc5().cache_arguments(Path::new("x.smt2")),
            vec!["--lang=smt2".to_string()]
        );
    }

    #[cfg(unix)]
    #[test]
    fn cache_reuses_conclusive_result_and_invalidates_on_source_change() {
        let _env = env_guard();
        let tmp = tempfile::tempdir().unwrap();
        let z3 = tmp.path().join("z3");
        write_executable_script(
            &z3,
            "if [ \"$1\" = \"--version\" ]; then echo 'Z3 4.0 fake'; exit 0; fi\n\
             echo run >> \"$0.runs\"\n\
             echo 'unsat'",
        );
        let _z3_env = EnvRestore::set("LAI_Z3_BIN", &z3);
        let file = tmp.path().join("proof.smt2");
        std::fs::write(&file, "(assert false)\n(check-sat)\n").unwrap();
        let cache = VerificationCache::open_in_memory().unwrap();

        let first = block_on(run_external_verification_with_cache(
            "z3",
            &file,
            5,
            Some(&cache),
        ))
        .unwrap();
        assert!(matches!(first.verdict, ExternalVerdict::Safe));
        assert!(!first.cached);
        assert_eq!(script_run_count(&z3), 1);
        assert_eq!(cache.entry_count().unwrap(), 1);

        let second = block_on(run_external_verification_with_cache(
            "z3",
            &file,
            5,
            Some(&cache),
        ))
        .unwrap();
        assert!(matches!(second.verdict, ExternalVerdict::Safe));
        assert!(second.cached);
        assert_eq!(second.duration_ms, 0);
        assert_eq!(
            script_run_count(&z3),
            1,
            "un acierto de caché no debe ejecutar el verificador"
        );

        std::fs::write(&file, "(assert false)\n(check-sat)\n; cambio\n").unwrap();
        let third = block_on(run_external_verification_with_cache(
            "z3",
            &file,
            5,
            Some(&cache),
        ))
        .unwrap();
        assert!(!third.cached);
        assert_eq!(script_run_count(&z3), 2);
        assert_eq!(cache.entry_count().unwrap(), 2);
    }

    #[cfg(unix)]
    #[test]
    fn router_falls_back_to_second_smt_solver_on_unknown() {
        let _env = env_guard();
        let tmp = tempfile::tempdir().unwrap();
        let z3 = tmp.path().join("z3");
        let cvc5 = tmp.path().join("cvc5");
        write_executable_script(
            &z3,
            "if [ \"$1\" = \"--version\" ]; then echo 'Z3 4.0 fake'; exit 0; fi\n\
             echo run >> \"$0.runs\"\n\
             echo 'unknown'",
        );
        write_executable_script(
            &cvc5,
            "if [ \"$1\" = \"--version\" ]; then echo 'cvc5 fake'; exit 0; fi\n\
             echo run >> \"$0.runs\"\n\
             echo 'unsat'",
        );
        let _z3_env = EnvRestore::set("LAI_Z3_BIN", &z3);
        let _cvc5_env = EnvRestore::set("LAI_CVC5_BIN", &cvc5);
        let file = tmp.path().join("proof.smt2");
        std::fs::write(&file, "(assert false)\n(check-sat)\n").unwrap();
        let cache = VerificationCache::open_in_memory().unwrap();

        let first = block_on(run_external_verification_with_cache(
            "z3",
            &file,
            5,
            Some(&cache),
        ))
        .unwrap();
        assert!(matches!(first.verdict, ExternalVerdict::Safe));
        assert_eq!(first.verifier, "cvc5");
        assert!(!first.cached);
        assert_eq!(script_run_count(&z3), 1);
        assert_eq!(script_run_count(&cvc5), 1);
        assert_eq!(cache.entry_count().unwrap(), 1);

        let second = block_on(run_external_verification_with_cache(
            "z3",
            &file,
            5,
            Some(&cache),
        ))
        .unwrap();
        assert!(matches!(second.verdict, ExternalVerdict::Safe));
        assert_eq!(second.verifier, "cvc5");
        assert!(second.cached);
        assert_eq!(
            script_run_count(&z3),
            2,
            "Unknown no se cachea: z3 debe volver a ejecutarse"
        );
        assert_eq!(script_run_count(&cvc5), 1);
    }

    #[cfg(unix)]
    #[test]
    fn router_stops_on_smt_input_error_instead_of_falling_back() {
        let _env = env_guard();
        let tmp = tempfile::tempdir().unwrap();
        let z3 = tmp.path().join("z3");
        let cvc5 = tmp.path().join("cvc5");
        write_executable_script(
            &z3,
            "if [ \"$1\" = \"--version\" ]; then echo 'Z3 4.0 fake'; exit 0; fi\n\
             echo run >> \"$0.runs\"\n\
             echo '(error \"parse error\")'",
        );
        write_executable_script(
            &cvc5,
            "if [ \"$1\" = \"--version\" ]; then echo 'cvc5 fake'; exit 0; fi\n\
             echo run >> \"$0.runs\"\n\
             echo 'unsat'",
        );
        let _z3_env = EnvRestore::set("LAI_Z3_BIN", &z3);
        let _cvc5_env = EnvRestore::set("LAI_CVC5_BIN", &cvc5);
        let file = tmp.path().join("bad.smt2");
        std::fs::write(&file, "(assert false)\n").unwrap();
        let cache = VerificationCache::open_in_memory().unwrap();

        let result = block_on(run_external_verification_with_cache(
            "z3",
            &file,
            5,
            Some(&cache),
        ))
        .unwrap();
        assert!(matches!(result.verdict, ExternalVerdict::Unknown));
        assert_eq!(result.verifier, "z3");
        assert_eq!(script_run_count(&cvc5), 0, "entrada inválida no se escala");
        assert_eq!(cache.entry_count().unwrap(), 0);
    }

    #[cfg(unix)]
    #[test]
    fn adapters_enforce_real_timeout_and_do_not_cache_timeout() {
        let _env = env_guard();
        let tmp = tempfile::tempdir().unwrap();
        let z3 = tmp.path().join("z3");
        write_executable_script(
            &z3,
            "if [ \"$1\" = \"--version\" ]; then echo 'Z3 4.0 fake'; exit 0; fi\n\
             echo run >> \"$0.runs\"\n\
             sleep 5\n\
             echo 'unsat'",
        );
        let _z3_env = EnvRestore::set("LAI_Z3_BIN", &z3);
        let _cvc5_env = EnvRestore::set("LAI_CVC5_BIN", tmp.path().join("no-cvc5"));
        let file = tmp.path().join("slow.smt2");
        std::fs::write(&file, "(assert false)\n(check-sat)\n").unwrap();
        let cache = VerificationCache::open_in_memory().unwrap();

        let start = Instant::now();
        let result = block_on(run_external_verification_with_cache(
            "z3",
            &file,
            1,
            Some(&cache),
        ))
        .unwrap();
        assert!(
            start.elapsed() < Duration::from_secs(4),
            "el adaptador ignoró el timeout: {:?}",
            start.elapsed()
        );
        assert!(matches!(result.verdict, ExternalVerdict::Timeout));
        assert_eq!(result.verifier, "z3");
        assert!(result.details.contains("Timeout (1s)"));
        assert!(!result.cached);
        assert_eq!(cache.entry_count().unwrap(), 0);
        assert_eq!(script_run_count(&z3), 1);
    }

    #[cfg(unix)]
    #[test]
    fn missing_primary_is_fail_closed_without_solver_fallback() {
        let _env = env_guard();
        let tmp = tempfile::tempdir().unwrap();
        let cvc5 = tmp.path().join("cvc5");
        write_executable_script(
            &cvc5,
            "if [ \"$1\" = \"--version\" ]; then echo 'cvc5 fake'; exit 0; fi\n\
             echo run >> \"$0.runs\"\n\
             echo 'unsat'",
        );
        let _z3_env = EnvRestore::set("LAI_Z3_BIN", tmp.path().join("missing-z3"));
        let _cvc5_env = EnvRestore::set("LAI_CVC5_BIN", &cvc5);
        let file = tmp.path().join("proof.smt2");
        std::fs::write(&file, "(assert false)\n(check-sat)\n").unwrap();
        let cache = VerificationCache::open_in_memory().unwrap();

        let err = block_on(run_external_verification_with_cache(
            "z3",
            &file,
            5,
            Some(&cache),
        ))
        .expect_err("el verificador pedido ausente debe fallar cerrado");
        assert!(
            matches!(err, ExternalVerifierError::BinaryNotFound(_)),
            "{err:?}"
        );
        assert_eq!(script_run_count(&cvc5), 0);
        assert_eq!(cache.entry_count().unwrap(), 0);
    }

    #[cfg(unix)]
    #[test]
    fn run_external_verification_honors_required_flag() {
        let _env = env_guard();
        let tmp = tempfile::tempdir().unwrap();
        let z3 = tmp.path().join("z3");
        write_executable_script(
            &z3,
            "if [ \"$1\" = \"--version\" ]; then echo 'Z3 4.0 fake'; exit 0; fi\n\
             case \"$2\" in\n\
               *bad*) echo 'sat' ;;\n\
               *) echo 'unsat' ;;\n\
             esac",
        );
        let _z3_env = EnvRestore::set("LAI_Z3_BIN", &z3);
        let _cache_env = EnvRestore::set("LAI_VERIFICATION_CACHE", "off");
        let ok = tmp.path().join("ok.smt2");
        let bad = tmp.path().join("bad.smt2");
        std::fs::write(&ok, "(assert false)\n(check-sat)\n").unwrap();
        std::fs::write(&bad, "(assert true)\n(check-sat)\n").unwrap();

        let ok_verdict = block_on(run_external_verification("z3", &ok, 5, true)).unwrap();
        assert!(matches!(ok_verdict, VerificationVerdict::Success));
        let bad_required = block_on(run_external_verification("z3", &bad, 5, true)).unwrap();
        assert!(matches!(bad_required, VerificationVerdict::Blocked));
        let bad_optional = block_on(run_external_verification("z3", &bad, 5, false)).unwrap();
        assert!(matches!(bad_optional, VerificationVerdict::Failed));
    }
}
