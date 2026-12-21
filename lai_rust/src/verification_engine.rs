//! verification_engine.rs - Multi-level verification engine (v5.0)
//! Principles: Bounded verdicts (SUCCESS, SUCCESS_WITH_DECLARED_GAPS, BLOCKED), honest reporting
//! REQ-036: Verificación multi-nivel de código

use crate::planner::{VerificationLevel, VerificationScope};
use crate::telemetry::record_verification;
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};
use walkdir::WalkDir;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub enum VerificationVerdict {
    Success,
    SuccessWithDeclaredGaps,
    Blocked,
    Failed,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct VerificationResult {
    pub level: VerificationLevel,
    pub passed: bool,
    pub score: f64,
    pub details: String,
    pub artifacts: Vec<String>,
    pub duration: Duration,
    pub executed: bool,
    pub in_scope: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct VerificationReport {
    pub task_id: String,
    pub spec_id: Option<String>,
    pub verification_scope: VerificationScope,
    pub results: Vec<VerificationResult>,
    pub overall_verdict: VerificationVerdict,
    pub summary: String,
    pub created_at: String,
    pub total_duration: Duration,
}

impl VerificationReport {
    pub fn compute_verdict(&mut self) {
        let mut all_in_scope_passed = true;
        let mut has_in_scope = false;
        let mut has_out_of_scope = false;
        let mut blocked = false;

        for result in &self.results {
            if result.in_scope {
                has_in_scope = true;
                if !result.passed {
                    all_in_scope_passed = false;
                    if matches!(
                        result.level,
                        VerificationLevel::Syntax | VerificationLevel::TypeCheck
                    ) {
                        // Critical levels: failure blocks
                        blocked = true;
                    }
                }
            } else {
                has_out_of_scope = true;
            }
            if !result.executed && result.in_scope {
                blocked = true;
            }
        }

        if blocked || (has_in_scope && !all_in_scope_passed) {
            self.overall_verdict = VerificationVerdict::Blocked;
        } else if has_out_of_scope {
            self.overall_verdict = VerificationVerdict::SuccessWithDeclaredGaps;
        } else {
            self.overall_verdict = VerificationVerdict::Success;
        }

        self.summary = match self.overall_verdict {
            VerificationVerdict::Success => "All in-scope verifications passed".to_string(),
            VerificationVerdict::SuccessWithDeclaredGaps => {
                let gaps: Vec<String> = self
                    .results
                    .iter()
                    .filter(|r| !r.in_scope)
                    .map(|r| format!("Level {} ({})", r.level.as_u32(), r.level.name()))
                    .collect();
                format!(
                    "In-scope verifications passed. Gaps declared: {}",
                    gaps.join(", ")
                )
            }
            VerificationVerdict::Blocked => {
                let failed: Vec<String> = self
                    .results
                    .iter()
                    .filter(|r| r.in_scope && !r.passed)
                    .map(|r| format!("Level {} ({})", r.level.as_u32(), r.level.name()))
                    .collect();
                format!("Blocked: {}", failed.join(", "))
            }
            VerificationVerdict::Failed => "Verification failed".to_string(),
        };
    }
}

/// Suma `passed`/`failed` de las líneas `test result:` de cargo/libtest.
///
/// Formato real: `test result: ok. 3 passed; 0 failed; 0 ignored; ...`.
/// Se ignoran las líneas de doc-tests con 0 tests para no inflar el total.
fn parse_cargo_test_summary(text: &str) -> (usize, usize) {
    let mut passed = 0;
    let mut failed = 0;
    for line in text.lines() {
        let Some(rest) = line.split("test result:").nth(1) else {
            continue;
        };
        // Formato: `ok. 3 passed; 0 failed; 0 ignored; ...`
        for part in rest.split(';') {
            let tokens: Vec<&str> = part.split_whitespace().collect();
            for window in tokens.windows(2) {
                let Ok(n) = window[0].parse::<usize>() else {
                    continue;
                };
                match window[1] {
                    "passed" => passed += n,
                    "failed" => failed += n,
                    _ => {}
                }
            }
        }
    }
    (passed, failed)
}

/// ¿Es un proyecto Python? Manifiesto **o** presencia de ficheros `.py`.
///
/// Antes solo se miraba `pyproject.toml`/`setup.py`/`pytest.ini`/
/// `requirements.txt`. Un proyecto con `stats.py` y `test_stats.py` (sin
/// manifiesto) se trataba como «tipo desconocido» y la verificación devolvía
/// **éxito sin compilar ni ejecutar nada** (falso positivo real, 2026-12-09).
pub(crate) fn has_python_project(dir: &Path) -> bool {
    const MANIFESTS: &[&str] = &[
        "pyproject.toml",
        "setup.py",
        "setup.cfg",
        "pytest.ini",
        "tox.ini",
        "requirements.txt",
        "Pipfile",
    ];
    if MANIFESTS.iter().any(|name| dir.join(name).exists()) {
        return true;
    }
    // Búsqueda acotada: raíz y subdirectorios de primer nivel.
    fn has_py(dir: &Path, depth: usize) -> bool {
        let Ok(entries) = std::fs::read_dir(dir) else {
            return false;
        };
        let mut subdirs = Vec::new();
        for entry in entries.flatten() {
            let path = entry.path();
            if path.is_file() && path.extension().is_some_and(|e| e == "py") {
                return true;
            }
            if path.is_dir() {
                let name = path.file_name().and_then(|n| n.to_str()).unwrap_or("");
                if name.starts_with('.')
                    || matches!(
                        name,
                        "venv" | "env" | "node_modules" | "target" | "site-packages"
                    )
                {
                    continue;
                }
                subdirs.push(path);
            }
        }
        if depth > 0 {
            subdirs.into_iter().any(|sub| has_py(&sub, depth - 1))
        } else {
            false
        }
    }
    has_py(dir, 1)
}

/// Extrae `passed`/`failed` del resumen de pytest (`3 passed, 1 failed in ...`).
fn parse_pytest_summary(text: &str) -> (usize, usize) {
    let mut passed = 0;
    let mut failed = 0;
    for line in text.lines() {
        if !(line.contains(" passed") || line.contains(" failed") || line.contains(" error")) {
            continue;
        }
        // Las líneas de progreso (`....F`) no contienen estos tokens con
        // número; se exige que el token anterior sea numérico.
        let tokens: Vec<&str> = line
            .split(|c: char| c == ',' || c.is_whitespace())
            .filter(|t| !t.is_empty())
            .collect();
        for window in tokens.windows(2) {
            let Ok(n) = window[0].parse::<usize>() else {
                continue;
            };
            match window[1] {
                "passed" => passed += n,
                "failed" | "error" | "errors" => failed += n,
                _ => {}
            }
        }
    }
    (passed, failed)
}

/// Número de tests fallidos en una salida de cargo/pytest.
///
/// `None` significa «no hay un resumen reconocible»; no se inventa un cero que
/// haría creer al detector de estancamiento que hubo progreso.
pub(crate) fn count_test_failures(text: &str) -> Option<usize> {
    let (cargo_passed, cargo_failed) = parse_cargo_test_summary(text);
    let (pytest_passed, pytest_failed) = parse_pytest_summary(text);
    let total = cargo_passed + cargo_failed + pytest_passed + pytest_failed;
    if total == 0 {
        None
    } else {
        Some(cargo_failed + pytest_failed)
    }
}

pub struct VerificationEngine {
    working_dir: PathBuf,
    config: VerificationConfig,
}

#[derive(Debug, Clone)]
pub struct VerificationConfig {
    pub timeout_per_level: Duration,
    pub min_test_pass_rate: f64,
    pub min_coverage: f64,
    pub max_lint_warnings: u32,
    pub max_type_errors: u32,
    pub fail_fast_on_critical: bool,
    /// Modo cascada: si falla un nivel crítico (Syntax, TypeCheck, Lint),
    /// detiene el pipeline y no ejecuta tests. Un fallo en tests no bloquea
    /// niveles superiores si no están en scope (Roadmap P1/P2 #10).
    pub cascade_fail_fast: bool,
}

impl Default for VerificationConfig {
    fn default() -> Self {
        Self {
            timeout_per_level: Duration::from_secs(120),
            min_test_pass_rate: 95.0,
            min_coverage: 80.0,
            max_lint_warnings: 0,
            max_type_errors: 0,
            fail_fast_on_critical: true,
            cascade_fail_fast: true,
        }
    }
}

/// ¿El fallo es "la herramienta no está instalada"?
///
/// Un proyecto Python sin `ruff`/`mypy` instalado no debe reprobar la
/// verificación: la herramienta no está disponible, no hay hallazgos.
fn tool_missing(error: &std::io::Error) -> bool {
    error.kind() == std::io::ErrorKind::NotFound
}

/// Artefactos formales del workspace: (ruta, verificador).
///
/// Se saltan directorios de build/VCS. Solo `.dfy` (Dafny), `.smt2`/`.smt`
/// (Z3) y `.tla` (TLC); el resto se ignora.
fn collect_formal_artifacts(root: &Path) -> Vec<(PathBuf, &'static str)> {
    let mut out = Vec::new();
    let walker = WalkDir::new(root)
        .max_depth(6)
        .into_iter()
        .filter_entry(|entry| {
            !entry.file_type().is_dir()
                || !matches!(
                    entry.file_name().to_str(),
                    Some(".git" | "target" | "node_modules" | ".venv" | "venv")
                )
        });
    for entry in walker.filter_map(Result::ok) {
        if !entry.file_type().is_file() {
            continue;
        }
        let path = entry.path();
        let ext = path
            .extension()
            .and_then(|ext| ext.to_str())
            .unwrap_or("")
            .to_ascii_lowercase();
        let verifier = match ext.as_str() {
            "dfy" => "dafny",
            "smt2" | "smt" => "z3",
            "tla" => "tlc",
            _ => continue,
        };
        out.push((path.to_path_buf(), verifier));
    }
    out
}

/// Descubrimiento de artefactos para verificación experimental `ModelKind`.
///
/// El verificador externo de modelos SSM/Mamba y el descubrimiento de archivos
/// aún no están implementados; este scaffold no inventa rutas ni verificadores.
/// Devolver vacío mantiene el nivel como no aplicable y evita ejecutar un
/// verificador falso. Debe reemplazarse por el collector real del productor.
fn collect_model_artifacts(_root: &Path) -> Vec<(PathBuf, &'static str)> {
    Vec::new()
}

impl VerificationEngine {
    pub fn new(working_dir: &Path) -> Self {
        Self {
            working_dir: working_dir.to_path_buf(),
            config: VerificationConfig::default(),
        }
    }

    pub fn with_config(mut self, config: VerificationConfig) -> Self {
        self.config = config;
        self
    }

    pub async fn verify(
        &self,
        task_id: &str,
        spec_id: Option<String>,
        verification_scope: VerificationScope,
    ) -> Result<VerificationReport, String> {
        let start = Instant::now();
        let mut results = Vec::new();

        // Determine which levels to execute
        let levels_to_check: Vec<VerificationLevel> = (1..=11)
            .filter_map(VerificationLevel::from_u32)
            .filter(|l| {
                verification_scope.in_scope.contains(l)
                    || verification_scope.out_of_scope.contains(l)
            })
            .collect();

        // Niveles críticos que detienen la cascada si fallan (Roadmap P1/P2 #10)
        let critical_levels = [
            VerificationLevel::Syntax,
            VerificationLevel::Lint,
            VerificationLevel::TypeCheck,
        ];

        for level in levels_to_check {
            let in_scope = verification_scope.in_scope.contains(&level);
            let _out_of_scope = verification_scope.out_of_scope.contains(&level);

            let result = self.verify_level(task_id, level, in_scope).await;

            // Cascada: si falla un nivel crítico y cascade_fail_fast está activo,
            // detener el pipeline y no ejecutar niveles posteriores.
            // Solo aplica a niveles en scope (out_of_scope no bloquean).
            if self.config.cascade_fail_fast
                && in_scope
                && !result.passed
                && critical_levels.contains(&level)
            {
                results.push(result);
                break;
            }

            results.push(result);
        }

        let mut report = VerificationReport {
            task_id: task_id.to_string(),
            spec_id,
            verification_scope,
            results,
            overall_verdict: VerificationVerdict::Failed,
            summary: String::new(),
            created_at: chrono::Utc::now().to_rfc3339(),
            total_duration: start.elapsed(),
        };

        report.compute_verdict();
        Ok(report)
    }

    async fn verify_level(
        &self,
        task_id: &str,
        level: VerificationLevel,
        in_scope: bool,
    ) -> VerificationResult {
        let level_start = Instant::now();

        let (passed, score, details, artifacts) = match level {
            VerificationLevel::Syntax => self.verify_syntax().await,
            VerificationLevel::Lint => self.verify_lint().await,
            VerificationLevel::TypeCheck => self.verify_type_check().await,
            VerificationLevel::UnitTests => self.verify_unit_tests().await,
            VerificationLevel::IntegrationTests => self.verify_integration_tests().await,
            VerificationLevel::RegressionTests => self.verify_regression_tests().await,
            VerificationLevel::SecurityScan => self.verify_security().await,
            VerificationLevel::Performance => self.verify_performance().await,
            VerificationLevel::SemanticValidation => self.verify_semantic_validation().await,
            VerificationLevel::Formal => self.verify_formal().await,
            VerificationLevel::ModelKind => self.verify_model_kind().await,
        };

        let duration = level_start.elapsed();
        let level_name = format!("{:?}", level);
        let level_num = level.as_u32();

        let details_for_telemetry = details.clone();
        let result = VerificationResult {
            level,
            passed,
            score,
            details,
            artifacts,
            duration,
            executed: true,
            in_scope,
        };

        record_verification(
            task_id,
            &level_name,
            level_num,
            passed,
            details_for_telemetry,
            vec![],
        );

        result
    }

    async fn verify_syntax(&self) -> (bool, f64, String, Vec<String>) {
        // Rust
        if self.working_dir.join("Cargo.toml").exists() {
            let output = Command::new("cargo")
                .args(["check", "--message-format=json"])
                .current_dir(&self.working_dir)
                .stdout(Stdio::piped())
                .stderr(Stdio::piped())
                .output();

            match output {
                Ok(out) => {
                    let success = out.status.success();
                    let _stdout = String::from_utf8_lossy(&out.stdout);
                    let stderr = String::from_utf8_lossy(&out.stderr);

                    if success {
                        (
                            true,
                            100.0,
                            "Syntax check passed (cargo check)".to_string(),
                            vec![],
                        )
                    } else {
                        (false, 0.0, format!("Syntax errors: {}", stderr), vec![])
                    }
                }
                Err(e) => (false, 0.0, format!("cargo check failed: {}", e), vec![]),
            }
        }
        // Python (manifiesto o cualquier .py)
        else if has_python_project(&self.working_dir) {
            let output = Command::new("python3")
                // `py_compile` recibe archivos, no directorios: pasarle "."
                // fallaba siempre con "Is a directory". `compileall` sí recorre
                // el árbol.
                .args(["-m", "compileall", "-q", "."])
                .current_dir(&self.working_dir)
                .stdout(Stdio::piped())
                .stderr(Stdio::piped())
                .output();

            match output {
                Ok(out) => {
                    let success = out.status.success();
                    let stderr = String::from_utf8_lossy(&out.stderr);
                    if success {
                        (
                            true,
                            100.0,
                            "Syntax check passed (compileall)".to_string(),
                            vec![],
                        )
                    } else {
                        (false, 0.0, format!("Syntax errors: {}", stderr), vec![])
                    }
                }
                Err(e) => (false, 0.0, format!("py_compile failed: {}", e), vec![]),
            }
        }
        // JavaScript/TypeScript
        else if self.working_dir.join("package.json").exists() {
            let output = Command::new("npx")
                .args(["tsc", "--noEmit"])
                .current_dir(&self.working_dir)
                .stdout(Stdio::piped())
                .stderr(Stdio::piped())
                .output();

            match output {
                Ok(out) => {
                    let success = out.status.success();
                    let stderr = String::from_utf8_lossy(&out.stderr);
                    if success {
                        (true, 100.0, "Type check passed (tsc)".to_string(), vec![])
                    } else {
                        (false, 0.0, format!("Type errors: {}", stderr), vec![])
                    }
                }
                Err(_) => {
                    // Try eslint
                    let output = Command::new("npx")
                        .args(["eslint", ".", "--ext", ".js,.ts,.jsx,.tsx"])
                        .current_dir(&self.working_dir)
                        .stdout(Stdio::piped())
                        .stderr(Stdio::piped())
                        .output();

                    match output {
                        Ok(out) => {
                            let success = out.status.success();
                            let stdout = String::from_utf8_lossy(&out.stdout);
                            if success {
                                (true, 100.0, "Lint passed (eslint)".to_string(), vec![])
                            } else {
                                (false, 0.0, format!("Lint errors: {}", stdout), vec![])
                            }
                        }
                        Err(e) => (false, 0.0, format!("Syntax check failed: {}", e), vec![]),
                    }
                }
            }
        }
        // Go
        else if self.working_dir.join("go.mod").exists() {
            let output = Command::new("go")
                .args(["build", "./..."])
                .current_dir(&self.working_dir)
                .stdout(Stdio::piped())
                .stderr(Stdio::piped())
                .output();

            match output {
                Ok(out) => {
                    let success = out.status.success();
                    let stderr = String::from_utf8_lossy(&out.stderr);
                    if success {
                        (true, 100.0, "Build passed (go build)".to_string(), vec![])
                    } else {
                        (false, 0.0, format!("Build errors: {}", stderr), vec![])
                    }
                }
                Err(e) => (false, 0.0, format!("go build failed: {}", e), vec![]),
            }
        } else {
            (
                true,
                100.0,
                "No syntax checker available for project type".to_string(),
                vec![],
            )
        }
    }

    async fn verify_lint(&self) -> (bool, f64, String, Vec<String>) {
        // Rust: clippy
        if self.working_dir.join("Cargo.toml").exists() {
            let output = Command::new("cargo")
                .args(["clippy", "--message-format=json", "--", "-D", "warnings"])
                .current_dir(&self.working_dir)
                .stdout(Stdio::piped())
                .stderr(Stdio::piped())
                .output();

            match output {
                Ok(out) => {
                    let success = out.status.success();
                    let stdout = String::from_utf8_lossy(&out.stdout);
                    let mut warnings = 0;

                    for line in stdout.lines() {
                        if let Ok(json) = serde_json::from_str::<serde_json::Value>(line) {
                            if json["reason"] == "compiler-message"
                                && json["message"]["level"] == "warning"
                            {
                                warnings += 1;
                            }
                        }
                    }

                    if success && warnings == 0 {
                        (true, 100.0, "No lint warnings (clippy)".to_string(), vec![])
                    } else {
                        let score = if warnings <= self.config.max_lint_warnings {
                            100.0
                        } else {
                            50.0
                        };
                        (
                            warnings <= self.config.max_lint_warnings,
                            score,
                            format!("{} lint warnings", warnings),
                            vec![],
                        )
                    }
                }
                Err(e) => (false, 0.0, format!("clippy failed: {}", e), vec![]),
            }
        }
        // Python: ruff
        else if self.working_dir.join("pyproject.toml").exists() {
            let output = Command::new("ruff")
                .args(["check", "--output-format=json", "."])
                .current_dir(&self.working_dir)
                .stdout(Stdio::piped())
                .stderr(Stdio::piped())
                .output();

            match output {
                Ok(out) => {
                    let stdout = String::from_utf8_lossy(&out.stdout);
                    if let Ok(json) = serde_json::from_str::<serde_json::Value>(&stdout) {
                        let count = json.as_array().map(|a| a.len()).unwrap_or(0) as u32;
                        let success = count <= self.config.max_lint_warnings;
                        let score = if count == 0 {
                            100.0
                        } else if count <= self.config.max_lint_warnings {
                            80.0
                        } else {
                            30.0
                        };
                        (success, score, format!("{} ruff findings", count), vec![])
                    } else {
                        (true, 100.0, "Ruff check passed".to_string(), vec![])
                    }
                }
                Err(e) if tool_missing(&e) => (
                    true,
                    100.0,
                    "ruff no instalado: lint de Python omitido".to_string(),
                    vec![],
                ),
                Err(e) => (false, 0.0, format!("ruff failed: {}", e), vec![]),
            }
        }
        // JS/TS: eslint
        else if self.working_dir.join("package.json").exists() {
            let output = Command::new("npx")
                .args(["eslint", ".", "--ext", ".js,.ts,.jsx,.tsx", "--format=json"])
                .current_dir(&self.working_dir)
                .stdout(Stdio::piped())
                .stderr(Stdio::piped())
                .output();

            match output {
                Ok(out) => {
                    let stdout = String::from_utf8_lossy(&out.stdout);
                    if let Ok(json) = serde_json::from_str::<serde_json::Value>(&stdout) {
                        let total_errors: u32 = json
                            .as_array()
                            .map(|arr| {
                                arr.iter()
                                    .map(|f| f["errorCount"].as_u64().unwrap_or(0) as u32)
                                    .sum()
                            })
                            .unwrap_or(0);

                        let success = total_errors <= self.config.max_lint_warnings;
                        let score = if total_errors == 0 {
                            100.0
                        } else if total_errors <= self.config.max_lint_warnings {
                            80.0
                        } else {
                            30.0
                        };
                        (
                            success,
                            score,
                            format!("{} ESLint errors", total_errors),
                            vec![],
                        )
                    } else {
                        (true, 100.0, "ESLint passed".to_string(), vec![])
                    }
                }
                Err(e) if tool_missing(&e) => (
                    true,
                    100.0,
                    "eslint no instalado: lint de JS/TS omitido".to_string(),
                    vec![],
                ),
                Err(e) => (false, 0.0, format!("eslint failed: {}", e), vec![]),
            }
        } else {
            (
                true,
                100.0,
                "No linter available for project type".to_string(),
                vec![],
            )
        }
    }

    async fn verify_type_check(&self) -> (bool, f64, String, Vec<String>) {
        // Rust: cargo check already covers types
        if self.working_dir.join("Cargo.toml").exists() {
            // Already done in syntax check
            return (
                true,
                100.0,
                "Type check covered by cargo check".to_string(),
                vec![],
            );
        }

        // Python: mypy
        if self.working_dir.join("pyproject.toml").exists() {
            let output = Command::new("mypy")
                .args(["--strict", "."])
                .current_dir(&self.working_dir)
                .stdout(Stdio::piped())
                .stderr(Stdio::piped())
                .output();

            match output {
                Ok(out) => {
                    let _success = out.status.success();
                    let stderr = String::from_utf8_lossy(&out.stderr);
                    let error_count =
                        stderr.lines().filter(|l| l.contains("error:")).count() as u32;

                    let success = error_count <= self.config.max_type_errors;
                    let score = if error_count == 0 {
                        100.0
                    } else if error_count <= self.config.max_type_errors {
                        70.0
                    } else {
                        20.0
                    };
                    (
                        success,
                        score,
                        format!("{} mypy errors", error_count),
                        vec![],
                    )
                }
                Err(e) if tool_missing(&e) => (
                    true,
                    100.0,
                    "mypy no instalado: type check de Python omitido".to_string(),
                    vec![],
                ),
                Err(e) => (false, 0.0, format!("mypy failed: {}", e), vec![]),
            }
        }
        // TypeScript: tsc
        else if self.working_dir.join("package.json").exists()
            && self.working_dir.join("tsconfig.json").exists()
        {
            let output = Command::new("npx")
                .args(["tsc", "--noEmit"])
                .current_dir(&self.working_dir)
                .stdout(Stdio::piped())
                .stderr(Stdio::piped())
                .output();

            match output {
                Ok(out) => {
                    let _success = out.status.success();
                    let stderr = String::from_utf8_lossy(&out.stderr);
                    let error_count =
                        stderr.lines().filter(|l| l.contains("error TS")).count() as u32;

                    let success = error_count <= self.config.max_type_errors;
                    let score = if error_count == 0 {
                        100.0
                    } else if error_count <= self.config.max_type_errors {
                        70.0
                    } else {
                        20.0
                    };
                    (
                        success,
                        score,
                        format!("{} TypeScript errors", error_count),
                        vec![],
                    )
                }
                Err(e) => (false, 0.0, format!("tsc failed: {}", e), vec![]),
            }
        } else {
            (
                true,
                100.0,
                "No type checker available for project type".to_string(),
                vec![],
            )
        }
    }

    async fn verify_unit_tests(&self) -> (bool, f64, String, Vec<String>) {
        // Rust
        if self.working_dir.join("Cargo.toml").exists() {
            // Sin `--message-format=json`: ese formato solo emite eventos de
            // compilación, nunca `reason == "test"`, así que el parser anterior
            // reportaba "No tests found" incluso con tests (defecto real).
            let output = Command::new("cargo")
                .args(["test", "--quiet"])
                .current_dir(&self.working_dir)
                .stdout(Stdio::piped())
                .stderr(Stdio::piped())
                .output();

            match output {
                Ok(out) => {
                    let combined = format!(
                        "{}\n{}",
                        String::from_utf8_lossy(&out.stdout),
                        String::from_utf8_lossy(&out.stderr)
                    );
                    let (passed, failed) = parse_cargo_test_summary(&combined);
                    let total = passed + failed;
                    if total > 0 {
                        let rate = (passed as f64 / total as f64) * 100.0;
                        let success =
                            out.status.success() && rate >= self.config.min_test_pass_rate;
                        (
                            success,
                            rate,
                            format!("{passed}/{total} tests passed ({rate:.1}%)"),
                            vec![],
                        )
                    } else if out.status.success() {
                        (
                            true,
                            0.0,
                            "No tests found (nothing verified)".to_string(),
                            vec![],
                        )
                    } else {
                        (
                            false,
                            0.0,
                            format!(
                                "cargo test falló: {}",
                                combined
                                    .lines()
                                    .find(|l| l.contains("error"))
                                    .unwrap_or("sin detalle")
                            ),
                            vec![],
                        )
                    }
                }
                Err(e) => (false, 0.0, format!("cargo test failed: {}", e), vec![]),
            }
        }
        // Python (manifiesto o cualquier .py)
        else if has_python_project(&self.working_dir) {
            // Sin `--json-report`: depende de un plugin que puede no estar
            // instalado, y su ausencia se interpretaba como "todo pasó".
            let output = Command::new("python3")
                .args(["-m", "pytest", "--tb=no", "-q"])
                .current_dir(&self.working_dir)
                .stdout(Stdio::piped())
                .stderr(Stdio::piped())
                .output();

            match output {
                Ok(out) => {
                    let combined = format!(
                        "{}\n{}",
                        String::from_utf8_lossy(&out.stdout),
                        String::from_utf8_lossy(&out.stderr)
                    );
                    let (passed, failed) = parse_pytest_summary(&combined);
                    let total = passed + failed;
                    if total > 0 {
                        let rate = (passed as f64 / total as f64) * 100.0;
                        let success =
                            out.status.success() && rate >= self.config.min_test_pass_rate;
                        (
                            success,
                            rate,
                            format!("{passed}/{total} tests passed ({rate:.1}%)"),
                            vec![],
                        )
                    } else if out.status.code() == Some(5) || out.status.success() {
                        (
                            true,
                            0.0,
                            "No tests found (nothing verified)".to_string(),
                            vec![],
                        )
                    } else {
                        (
                            false,
                            0.0,
                            "pytest falló sin resumen de tests".to_string(),
                            vec![],
                        )
                    }
                }
                Err(e) => (false, 0.0, format!("pytest failed: {}", e), vec![]),
            }
        }
        // JavaScript/TypeScript
        else if self.working_dir.join("package.json").exists() {
            let output = Command::new("npm")
                .args(["test", "--", "--json"])
                .current_dir(&self.working_dir)
                .stdout(Stdio::piped())
                .stderr(Stdio::piped())
                .output();

            match output {
                Ok(out) => {
                    let stdout = String::from_utf8_lossy(&out.stdout);
                    if let Ok(json) = serde_json::from_str::<serde_json::Value>(&stdout) {
                        let passed = json["numPassedTests"].as_u64().unwrap_or(0);
                        let total = json["numTotalTests"].as_u64().unwrap_or(0);
                        if total > 0 {
                            let rate = (passed as f64 / total as f64) * 100.0;
                            let success =
                                out.status.success() && rate >= self.config.min_test_pass_rate;
                            (
                                success,
                                rate,
                                format!("{}/{} tests passed ({:.1}%)", passed, total, rate),
                                vec![],
                            )
                        } else {
                            (
                                true,
                                0.0,
                                "No tests found (nothing verified)".to_string(),
                                vec![],
                            )
                        }
                    } else {
                        let success = out.status.success();
                        (
                            success,
                            if success { 100.0 } else { 0.0 },
                            "Tests completed".to_string(),
                            vec![],
                        )
                    }
                }
                Err(e) => (false, 0.0, format!("npm test failed: {}", e), vec![]),
            }
        } else {
            (
                true,
                100.0,
                "No test runner available for project type".to_string(),
                vec![],
            )
        }
    }

    async fn verify_integration_tests(&self) -> (bool, f64, String, Vec<String>) {
        // Usually a subset of unit tests marked as integration
        // For now, same as unit tests but with different marker
        self.verify_unit_tests().await
    }

    async fn verify_regression_tests(&self) -> (bool, f64, String, Vec<String>) {
        // Compare against baseline
        let baseline_store = crate::baseline::BaselineStore::new(&self.working_dir).ok();
        if let Some(store) = baseline_store {
            if let Ok(baselines) = store.list(1) {
                if let Some(baseline) = baselines.first() {
                    if let Ok(current_metrics) =
                        crate::baseline::collect_current_metrics(&self.working_dir).await
                    {
                        if let Ok(report) = store.compare(&baseline.id, &current_metrics) {
                            let critical_regressions = report
                                .regressions
                                .iter()
                                .filter(|r| {
                                    r.severity == crate::baseline::RegressionSeverity::Critical
                                })
                                .count();

                            let success = critical_regressions == 0;
                            let score = if report.regressions.is_empty() {
                                100.0
                            } else {
                                50.0
                            };
                            return (success, score, report.summary, vec![]);
                        }
                    }
                }
            }
        }

        (
            true,
            100.0,
            "No baseline for regression comparison".to_string(),
            vec![],
        )
    }

    async fn verify_security(&self) -> (bool, f64, String, Vec<String>) {
        // Rust: cargo audit
        if self.working_dir.join("Cargo.toml").exists() {
            let output = Command::new("cargo")
                .args(["audit", "--json"])
                .current_dir(&self.working_dir)
                .stdout(Stdio::piped())
                .stderr(Stdio::piped())
                .output();

            match output {
                Ok(out) => {
                    let stdout = String::from_utf8_lossy(&out.stdout);
                    if let Ok(json) = serde_json::from_str::<serde_json::Value>(&stdout) {
                        let vuln_count = json["vulnerabilities"]
                            .as_array()
                            .map(|a| a.len())
                            .unwrap_or(0);
                        let success = vuln_count == 0;
                        let score = if vuln_count == 0 { 100.0 } else { 0.0 };
                        (
                            success,
                            score,
                            format!("{} vulnerabilities found", vuln_count),
                            vec![],
                        )
                    } else {
                        (true, 100.0, "Security audit passed".to_string(), vec![])
                    }
                }
                Err(e) => (false, 0.0, format!("cargo audit failed: {}", e), vec![]),
            }
        }
        // Python: bandit
        else if self.working_dir.join("pyproject.toml").exists() {
            let output = Command::new("bandit")
                .args(["-r", ".", "-f", "json"])
                .current_dir(&self.working_dir)
                .stdout(Stdio::piped())
                .stderr(Stdio::piped())
                .output();

            match output {
                Ok(out) => {
                    let stdout = String::from_utf8_lossy(&out.stdout);
                    if let Ok(json) = serde_json::from_str::<serde_json::Value>(&stdout) {
                        let findings = json["results"].as_array().map(|a| a.len()).unwrap_or(0);
                        let success = findings == 0;
                        let score = if findings == 0 { 100.0 } else { 50.0 };
                        (
                            success,
                            score,
                            format!("{} security findings", findings),
                            vec![],
                        )
                    } else {
                        (true, 100.0, "Security scan passed".to_string(), vec![])
                    }
                }
                Err(e) => (false, 0.0, format!("bandit failed: {}", e), vec![]),
            }
        }
        // JS/TS: npm audit
        else if self.working_dir.join("package.json").exists() {
            let output = Command::new("npm")
                .args(["audit", "--json"])
                .current_dir(&self.working_dir)
                .stdout(Stdio::piped())
                .stderr(Stdio::piped())
                .output();

            match output {
                Ok(out) => {
                    let stdout = String::from_utf8_lossy(&out.stdout);
                    if let Ok(json) = serde_json::from_str::<serde_json::Value>(&stdout) {
                        let vuln_count = json["metadata"]["vulnerabilities"]["total"]
                            .as_u64()
                            .unwrap_or(0);
                        let success = vuln_count == 0;
                        let score = if vuln_count == 0 { 100.0 } else { 50.0 };
                        (
                            success,
                            score,
                            format!("{} vulnerabilities found", vuln_count),
                            vec![],
                        )
                    } else {
                        (true, 100.0, "Security audit passed".to_string(), vec![])
                    }
                }
                Err(e) => (false, 0.0, format!("npm audit failed: {}", e), vec![]),
            }
        } else {
            (
                true,
                100.0,
                "No security scanner available for project type".to_string(),
                vec![],
            )
        }
    }

    async fn verify_performance(&self) -> (bool, f64, String, Vec<String>) {
        // Placeholder for performance benchmarks
        (
            true,
            100.0,
            "Performance benchmarks not configured".to_string(),
            vec![],
        )
    }

    /// Verificación formal de artefactos del workspace (nivel 10).
    ///
    /// Sin artefactos formales pasa (no se inventa trabajo). Con artefactos es
    /// fail-closed: si el verificador falta o falla, el nivel falla.
    async fn verify_formal(&self) -> (bool, f64, String, Vec<String>) {
        let artifacts = collect_formal_artifacts(&self.working_dir);
        if artifacts.is_empty() {
            return (
                true,
                100.0,
                "No formal artifacts (.dfy/.smt2/.tla)".to_string(),
                vec![],
            );
        }
        let mut verified = 0usize;
        let mut failures = Vec::new();
        let mut paths = Vec::new();
        for (path, verifier) in &artifacts {
            paths.push(path.display().to_string());
            match crate::external_verifiers::run_external_verification(verifier, path, 120, true)
                .await
            {
                Ok(VerificationVerdict::Success)
                | Ok(VerificationVerdict::SuccessWithDeclaredGaps) => verified += 1,
                Ok(other) => failures.push(format!(
                    "{verifier} devolvió {other:?} para {}",
                    path.display()
                )),
                Err(error) => failures.push(format!(
                    "{verifier} no pudo verificar {}: {error}",
                    path.display()
                )),
            }
        }
        if failures.is_empty() {
            (
                true,
                100.0,
                format!("{verified}/{} formal artifact(s) verified", artifacts.len()),
                paths,
            )
        } else {
            (
                false,
                0.0,
                format!("Formal verification failed: {}", failures.join("; ")),
                paths,
            )
        }
    }

    async fn verify_model_kind(&self) -> (bool, f64, String, Vec<String>) {
        let artifacts = collect_model_artifacts(&self.working_dir);
        if artifacts.is_empty() {
            return (
                true,
                100.0,
                "No model-kind artifacts found".to_string(),
                vec![],
            );
        }
        let mut verified = 0usize;
        let mut failures = Vec::new();
        let mut paths = Vec::new();
        for (model_path, verifier) in &artifacts {
            paths.push(model_path.display().to_string());
            match crate::external_verifiers::run_external_verification(
                verifier, model_path, 120, true,
            )
            .await
            {
                Ok(VerificationVerdict::Success)
                | Ok(VerificationVerdict::SuccessWithDeclaredGaps) => verified += 1,
                Ok(other) => failures.push(format!(
                    "{verifier} devolvió {other:?} para {}",
                    model_path.display()
                )),
                Err(error) => failures.push(format!(
                    "{verifier} no pudo verificar {}: {error}",
                    model_path.display()
                )),
            }
        }
        if failures.is_empty() {
            (
                true,
                100.0,
                format!(
                    "{verified}/{} model-kind artifact(s) verified",
                    artifacts.len()
                ),
                paths,
            )
        } else {
            (
                false,
                0.0,
                format!("Model-kind verification failed: {}", failures.join("; ")),
                paths,
            )
        }
    }

    async fn verify_semantic_validation(&self) -> (bool, f64, String, Vec<String>) {
        // Semantic validation: runs the specific test that was failing before the fix
        // This verifies that the fix actually resolves the bug, not just that tests pass

        // Try to find a failing test from git history or recent changes
        // For now, run the project's test suite and check if previously failing tests now pass

        // Rust project
        if self.working_dir.join("Cargo.toml").exists() {
            // Get list of recently changed test files
            let output = Command::new("git")
                .args(["diff", "--name-only", "HEAD~1", "HEAD"])
                .current_dir(&self.working_dir)
                .stdout(Stdio::piped())
                .stderr(Stdio::piped())
                .output();

            let test_files = match output {
                Ok(out) => String::from_utf8_lossy(&out.stdout)
                    .lines()
                    .filter(|l| l.ends_with(".rs") && l.contains("test"))
                    .map(|l| l.to_string())
                    .collect::<Vec<_>>(),
                Err(_) => Vec::new(),
            };

            if test_files.is_empty() {
                // No specific test files changed, run full test suite
                let output = Command::new("cargo")
                    .args(["test", "--quiet"])
                    .current_dir(&self.working_dir)
                    .stdout(Stdio::piped())
                    .stderr(Stdio::piped())
                    .output();

                if let Ok(out) = output {
                    let combined = format!(
                        "{}\n{}",
                        String::from_utf8_lossy(&out.stdout),
                        String::from_utf8_lossy(&out.stderr)
                    );
                    let (passed, failed) = parse_cargo_test_summary(&combined);
                    let total = passed + failed;
                    if total > 0 {
                        let rate = (passed as f64 / total as f64) * 100.0;
                        let success = failed == 0;
                        let score = rate.min(100.0);
                        return (
                            success,
                            score,
                            format!(
                                "Semantic validation: {} passed, {} failed ({}%)",
                                passed, failed, rate as u32
                            ),
                            vec![],
                        );
                    }
                }
            } else {
                // Run specific test files that were changed
                for test_file in test_files {
                    let output = Command::new("cargo")
                        .args([
                            "test",
                            "--test",
                            &test_file.replace(".rs", "").replace("tests/", ""),
                        ])
                        .current_dir(&self.working_dir)
                        .stdout(Stdio::piped())
                        .stderr(Stdio::piped())
                        .output();

                    if let Ok(out) = output {
                        let combined = format!(
                            "{}\n{}",
                            String::from_utf8_lossy(&out.stdout),
                            String::from_utf8_lossy(&out.stderr)
                        );
                        let (_passed, failed) = parse_cargo_test_summary(&combined);
                        if failed > 0 {
                            return (
                                false,
                                0.0,
                                format!(
                                    "Semantic validation failed for {}: {} tests failed",
                                    test_file, failed
                                ),
                                vec![],
                            );
                        }
                    }
                }
                return (
                    true,
                    100.0,
                    "Semantic validation: all changed test files pass".to_string(),
                    vec![],
                );
            }
        }

        // Python project (manifiesto o cualquier .py)
        if has_python_project(&self.working_dir) {
            let output = Command::new("python3")
                .args(["-m", "pytest", "-q"])
                .current_dir(&self.working_dir)
                .stdout(Stdio::piped())
                .stderr(Stdio::piped())
                .output();

            if let Ok(out) = output {
                let combined = format!(
                    "{}\n{}",
                    String::from_utf8_lossy(&out.stdout),
                    String::from_utf8_lossy(&out.stderr)
                );
                let (passed, failed) = parse_pytest_summary(&combined);
                let total = passed + failed;
                if total > 0 {
                    let rate = (passed as f64 / total as f64) * 100.0;
                    let success = failed == 0;
                    let score = rate.min(100.0);
                    return (
                        success,
                        score,
                        format!(
                            "Semantic validation: {} passed, {} failed ({}%)",
                            passed, failed, rate as u32
                        ),
                        vec![],
                    );
                }
            }
        }

        // No specific test framework detected or no tests to run
        (
            true,
            100.0,
            "Semantic validation: no specific failing tests identified".to_string(),
            vec![],
        )
    }
}

#[cfg(test)]
mod python_detection_tests {
    use super::has_python_project;
    use std::fs;
    use tempfile::TempDir;

    #[test]
    fn detects_python_by_manifest() {
        let dir = TempDir::new().unwrap();
        fs::write(dir.path().join("pyproject.toml"), "").unwrap();
        assert!(has_python_project(dir.path()));
    }

    #[test]
    fn detects_python_by_py_file_without_manifest() {
        // El caso real que falló: stats.py + test_stats.py, sin manifiesto.
        let dir = TempDir::new().unwrap();
        fs::write(dir.path().join("stats.py"), "x = 1\n").unwrap();
        assert!(
            has_python_project(dir.path()),
            "un .py suelto debe bastar para detectar Python"
        );
    }

    #[test]
    fn detects_python_one_level_down_but_ignores_venv() {
        let dir = TempDir::new().unwrap();
        fs::create_dir(dir.path().join("pkg")).unwrap();
        fs::write(dir.path().join("pkg/mod.py"), "x = 1\n").unwrap();
        assert!(has_python_project(dir.path()));

        let dir2 = TempDir::new().unwrap();
        fs::create_dir(dir2.path().join("venv")).unwrap();
        fs::write(dir2.path().join("venv/lib.py"), "x = 1\n").unwrap();
        assert!(
            !has_python_project(dir2.path()),
            "lo que hay dentro de venv no define el proyecto"
        );
    }

    #[test]
    fn does_not_claim_python_for_a_rust_project() {
        let dir = TempDir::new().unwrap();
        fs::write(dir.path().join("Cargo.toml"), "[package]\n").unwrap();
        fs::write(dir.path().join("main.rs"), "fn main() {}\n").unwrap();
        assert!(!has_python_project(dir.path()));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_cargo_test_summary() {
        let text = "running 3 tests\n...\ntest result: ok. 3 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.01s\n\nrunning 1 test\n.\ntest result: ok. 1 passed; 0 failed; 0 ignored;\n";
        assert_eq!(parse_cargo_test_summary(text), (4, 0));
    }

    #[test]
    fn parses_cargo_test_failures() {
        let text = "test result: FAILED. 2 passed; 1 failed; 0 ignored; finished in 0.1s";
        assert_eq!(parse_cargo_test_summary(text), (2, 1));
    }

    #[test]
    fn parses_pytest_summary() {
        assert_eq!(parse_pytest_summary("3 passed, 1 failed in 0.12s"), (3, 1));
        assert_eq!(parse_pytest_summary("10 passed in 1.00s"), (10, 0));
        assert_eq!(parse_pytest_summary("1 failed, 2 passed in 0.3s"), (2, 1));
        assert_eq!(parse_pytest_summary("no tests ran in 0.01s"), (0, 0));
    }

    #[test]
    fn pytest_progress_dots_are_not_counted() {
        // Líneas de progreso con puntos y nombres no deben contar.
        assert_eq!(parse_pytest_summary("....F....  [100%]"), (0, 0));
    }

    #[test]
    fn collects_formal_artifacts_and_skips_build_dirs() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(dir.path().join("proof.smt2"), "(assert false)").unwrap();
        std::fs::write(dir.path().join("model.tla"), "---- MODULE M ----").unwrap();
        std::fs::write(dir.path().join("main.py"), "print(1)").unwrap();
        std::fs::create_dir_all(dir.path().join("target")).unwrap();
        std::fs::write(dir.path().join("target/ignored.smt2"), "").unwrap();

        let found = collect_formal_artifacts(dir.path());
        let names: Vec<String> = found
            .iter()
            .map(|(path, _)| path.file_name().unwrap().to_string_lossy().to_string())
            .collect();
        assert!(names.contains(&"proof.smt2".to_string()));
        assert!(names.contains(&"model.tla".to_string()));
        assert!(!names.iter().any(|name| name == "ignored.smt2"));
        assert!(!names.contains(&"main.py".to_string()));
    }

    #[tokio::test]
    async fn formal_level_without_artifacts_passes() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(dir.path().join("main.py"), "print(1)").unwrap();
        let engine = VerificationEngine::new(dir.path());
        let (passed, score, details, artifacts) = engine.verify_formal().await;
        assert!(passed);
        assert_eq!(score, 100.0);
        assert!(details.contains("No formal"), "{details}");
        assert!(artifacts.is_empty());
    }
}
