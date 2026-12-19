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
use crate::verification_engine::VerificationVerdict;
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::Instant;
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
}

/// Trait para verificadores externos.
pub trait ExternalVerifier: Send + Sync {
    /// Nombre del verificador (ej: "dafny", "tlc", "crown", "marabou", "eran").
    fn name(&self) -> &'static str;

    /// Comando base (binario).
    fn binary(&self) -> &'static str;

    /// Verifica si el binario está disponible en el PATH.
    fn is_available(&self) -> bool {
        Command::new(resolve_binary(self.binary()))
            .arg("--version")
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status()
            .map(|s| s.success())
            .unwrap_or(false)
    }

    /// Ejecuta la verificación y devuelve el resultado.
    fn verify(
        &self,
        file: &Path,
        _timeout_secs: u64,
    ) -> Result<ExternalVerificationResult, ExternalVerifierError>;

    /// Niveles de verificación soportados.
    fn supported_levels(&self) -> Vec<VerificationLevel> {
        vec![
            VerificationLevel::Syntax,
            VerificationLevel::TypeCheck,
            VerificationLevel::SecurityScan,
        ]
    }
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
    let python_ok = Command::new(resolve_binary("python3"))
        .arg("--version")
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .map(|s| s.success())
        .unwrap_or(false);
    if !python_ok {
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
        _timeout_secs: u64,
    ) -> Result<ExternalVerificationResult, ExternalVerifierError> {
        if !file.exists() {
            return Err(ExternalVerifierError::FileNotFound(
                file.display().to_string(),
            ));
        }

        let start = Instant::now();
        let output = Command::new(resolve_binary(self.binary()))
            .args(["verify", file.to_str().unwrap()])
            .current_dir(verifier_workdir(file))
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .output();

        let output = match output {
            Ok(out) => out,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
                return Err(ExternalVerifierError::BinaryNotFound(
                    "dafny no encontrado en PATH. Instale Dafny: https://dafny.org/".to_string(),
                ));
            }
            Err(e) => return Err(ExternalVerifierError::ExecutionFailed(e.to_string())),
        };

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
        })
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
        tla_jar().is_some()
            && Command::new(resolve_binary("java"))
                .arg("-version")
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .status()
                .map(|s| s.success())
                .unwrap_or(false)
    }

    fn verify(
        &self,
        file: &Path,
        _timeout_secs: u64,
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
        let mut args = vec!["-jar".to_string(), jar.display().to_string()];

        if config_file.exists() {
            args.push("-config".to_string());
            args.push(config_file.to_str().unwrap().to_string());
        }

        args.push(file.to_str().unwrap().to_string());

        let start = Instant::now();
        let output = Command::new(java)
            .args(&args)
            .current_dir(verifier_workdir(file))
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .output();

        let output = match output {
            Ok(out) => out,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
                return Err(ExternalVerifierError::BinaryNotFound(
                    "java no encontrado en PATH. Instale un JRE 11+ para ejecutar TLC.".to_string(),
                ));
            }
            Err(e) => return Err(ExternalVerifierError::ExecutionFailed(e.to_string())),
        };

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
        })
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
        _timeout_secs: u64,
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
        let output = Command::new(self.binary())
            .args([&crown_script, "--config", file.to_str().unwrap()])
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .output();

        let output = match output {
            Ok(out) => out,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
                return Err(ExternalVerifierError::BinaryNotFound(
                    "python3 o alpha-beta-crown no encontrado. Instale: pip install alpha-beta-crown".to_string(),
                ));
            }
            Err(e) => return Err(ExternalVerifierError::ExecutionFailed(e.to_string())),
        };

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
        })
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
        _timeout_secs: u64,
    ) -> Result<ExternalVerificationResult, ExternalVerifierError> {
        if !file.exists() {
            return Err(ExternalVerifierError::FileNotFound(
                file.display().to_string(),
            ));
        }

        let start = Instant::now();
        let output = Command::new(self.binary())
            .args([file.to_str().unwrap()])
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .output();

        let output = match output {
            Ok(out) => out,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
                return Err(ExternalVerifierError::BinaryNotFound(
                    "marabou no encontrado en PATH. Instale Marabou: https://github.com/NeuralNetworkVerification/Marabou".to_string(),
                ));
            }
            Err(e) => return Err(ExternalVerifierError::ExecutionFailed(e.to_string())),
        };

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
        })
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
        _timeout_secs: u64,
    ) -> Result<ExternalVerificationResult, ExternalVerifierError> {
        if !file.exists() {
            return Err(ExternalVerifierError::FileNotFound(
                file.display().to_string(),
            ));
        }

        let eran_script = std::env::var("ERAN_PATH").unwrap_or_else(|_| "eran.py".to_string());

        let start = Instant::now();
        let output = Command::new(self.binary())
            .args([&eran_script, file.to_str().unwrap()])
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .output();

        let output = match output {
            Ok(out) => out,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
                return Err(ExternalVerifierError::BinaryNotFound(
                    "python3 o ERAN no encontrado. Instale ERAN: https://github.com/eth-sri/eran"
                        .to_string(),
                ));
            }
            Err(e) => return Err(ExternalVerifierError::ExecutionFailed(e.to_string())),
        };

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
        })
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
        _timeout_secs: u64,
    ) -> Result<ExternalVerificationResult, ExternalVerifierError> {
        if !file.exists() {
            return Err(ExternalVerifierError::FileNotFound(
                file.display().to_string(),
            ));
        }
        let start = Instant::now();
        let mut command = Command::new(resolve_binary(self.binary));
        if self.name == "z3" {
            command.args(["-smt2", file.to_str().unwrap()]);
        } else {
            command.args(["--lang=smt2", file.to_str().unwrap()]);
        }
        let output = command
            .current_dir(verifier_workdir(file))
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .output();
        let output = match output {
            Ok(out) => out,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
                return Err(ExternalVerifierError::BinaryNotFound(format!(
                    "{} no encontrado. Instálelo en ~/.lai/tools o defina LAI_{}_BIN.",
                    self.binary,
                    self.binary.to_ascii_uppercase()
                )));
            }
            Err(e) => return Err(ExternalVerifierError::ExecutionFailed(e.to_string())),
        };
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
        })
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

/// Ejecuta un verificador externo y mapea a veredicto acotado.
pub async fn run_external_verification(
    verifier_name: &str,
    file: &Path,
    _timeout_secs: u64,
    _required: bool,
) -> Result<VerificationVerdict, ExternalVerifierError> {
    let verifier = VerifierFactory::create(verifier_name).ok_or_else(|| {
        ExternalVerifierError::ParseError(format!("Verificador desconocido: {}", verifier_name))
    })?;

    if !verifier.is_available() {
        return Err(ExternalVerifierError::BinaryNotFound(format!(
            "{} no disponible. Verificadores disponibles: {:?}",
            verifier_name,
            VerifierFactory::available_verifiers()
        )));
    }

    let result = verifier.verify(file, _timeout_secs)?;
    let mapped = result.verdict.to_verdict(true);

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
        std::env::set_var("LAI_Z3_BIN", "C:\\custom\\z3.exe");
        assert_eq!(resolve_binary("z3"), PathBuf::from("C:\\custom\\z3.exe"));
        std::env::remove_var("LAI_Z3_BIN");
    }

    #[test]
    fn crown_and_eran_require_their_script_not_just_python3() {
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
}
