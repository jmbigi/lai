//! Verificador independiente y reproducible (Fase 3, componentes A/G).
//!
//! Acepta un commit base y un parche **inmutable** (archivo + SHA-256), crea un
//! worktree limpio en un directorio temporal, aplica el parche exacto, ejecuta
//! los comandos autorizados y emite un resultado estructurado con hashes.
//!
//! Frontera de autoridad (G.1): este módulo **no** decide si la tarea está
//! terminada. Solo emite evidencia. La aceptación la hace el `PolicyEngine` o el
//! operador a partir del `VerificationResult`.
//!
//! Garantías:
//! - El repositorio original no se modifica (se comprueba `git status` antes y
//!   después; el trabajo ocurre en un worktree desechable).
//! - El parche se identifica por SHA-256; si el archivo cambió, se rechaza.
//! - Un timeout no se convierte en "fallo": produce `Inconclusive`.
//! - Si el entorno no se pudo preparar, `Inconclusive`, nunca `Success`.

use anyhow::{anyhow, Context, Result};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{Duration, Instant};

/// Shell nativo para los comandos autorizados del verificador.
fn verification_shell(command: &str) -> Command {
    #[cfg(windows)]
    {
        let mut cmd = Command::new("cmd");
        cmd.arg("/C").arg(command);
        cmd
    }
    #[cfg(not(windows))]
    {
        let mut cmd = Command::new("sh");
        cmd.arg("-c").arg(command);
        cmd
    }
}

/// Estado acotado del veredicto. No es un booleano: `Inconclusive` es un
/// resultado legítimo cuando no se pudo demostrar nada.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum VerificationStatus {
    Success,
    Failed,
    Inconclusive,
    AcceptedAwaitingAuthority,
    SuccessWithDeclaredGaps,
}

impl VerificationStatus {
    pub fn is_success_like(self) -> bool {
        matches!(
            self,
            Self::Success | Self::SuccessWithDeclaredGaps | Self::AcceptedAwaitingAuthority
        )
    }
}

/// Resultado de un comando de verificación.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TestResult {
    pub command: String,
    pub exit_code: Option<i32>,
    pub passed: bool,
    pub timed_out: bool,
    pub duration_ms: u64,
    pub output_tail: String,
}

/// Petición de verificación.
#[derive(Debug, Clone)]
pub struct VerificationRequest {
    pub repo: PathBuf,
    pub base_commit: String,
    pub patch_path: PathBuf,
    /// SHA-256 esperado del archivo de parche (hex, minúsculas).
    pub patch_sha256: String,
    pub commands: Vec<String>,
    pub timeout_per_command: Duration,
    pub profile: String,
    pub policy_version: String,
    /// Exige ejecutar los comandos dentro de bubblewrap. Si no está disponible
    /// y esto es `true`, el resultado no puede ser `Success`.
    pub require_isolation: bool,
}

/// Artefacto inmutable de verificación.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct VerificationResult {
    pub base_commit_sha: String,
    pub patch_sha256: String,
    pub environment_sha256: String,
    pub policy_version: String,
    pub profile: String,

    pub patch_applied: bool,
    pub original_repo_untouched: bool,
    /// La verificación se ejecutó dentro de un sandbox real.
    pub isolated: bool,
    /// Modelo de autoridad bajo el que corrió el verificador (D1).
    ///
    /// `same-user` significa que el verificador comparte usuario con el worker:
    /// la evidencia es reproducible, pero **no** hay separación de privilegios.
    /// Se declara en el artefacto para no implicar una independencia que no
    /// existe. `separate-user` solo si el UID difiere del dueño del repo.
    #[serde(default = "default_authority")]
    pub authority_model: String,
    pub compile_passed: bool,
    pub tests_passed: bool,

    #[serde(default)]
    pub base_test_manifest_sha256: String,
    #[serde(default)]
    pub patched_test_manifest_sha256: String,
    #[serde(default)]
    pub protected_changes: Vec<String>,

    pub violations: Vec<String>,
    pub test_results: Vec<TestResult>,

    pub execution_time_ms: u64,
    pub status: VerificationStatus,
}

impl VerificationResult {
    pub fn to_json(&self) -> String {
        serde_json::to_string_pretty(self).unwrap_or_else(|e| format!("{{\"error\":\"{e}\"}}"))
    }
}

fn default_authority() -> String {
    "unknown".into()
}

/// Determina si el verificador corre con un usuario distinto al dueño del repo.
///
/// No cambia privilegios (eso requiere root); solo **declara** el modelo de
/// autoridad para que el artefacto no prometa una independencia inexistente.
pub fn authority_model(repo: &Path) -> String {
    #[cfg(unix)]
    {
        use std::os::unix::fs::MetadataExt;
        let euid = unsafe { libc::geteuid() };
        match std::fs::metadata(repo) {
            Ok(meta) if meta.uid() != euid => "separate-user".to_string(),
            Ok(_) => "same-user".to_string(),
            Err(_) => "unknown".to_string(),
        }
    }
    #[cfg(not(unix))]
    {
        let _ = repo;
        "unknown".to_string()
    }
}

/// Calcula el SHA-256 hex de unos bytes.
pub fn sha256_hex(bytes: &[u8]) -> String {
    let mut hasher = Sha256::new();
    hasher.update(bytes);
    format!("{:x}", hasher.finalize())
}

/// SHA-256 de un archivo, en streaming para no cargar parches grandes.
pub fn sha256_file(path: &Path) -> Result<String> {
    use std::io::Read;
    let mut file =
        std::fs::File::open(path).with_context(|| format!("abriendo {}", path.display()))?;
    let mut hasher = Sha256::new();
    let mut buf = [0u8; 64 * 1024];
    loop {
        let n = file.read(&mut buf)?;
        if n == 0 {
            break;
        }
        hasher.update(&buf[..n]);
    }
    Ok(format!("{:x}", hasher.finalize()))
}

fn run_capture(command: &mut Command) -> Result<std::process::Output> {
    command
        .output()
        .with_context(|| format!("ejecutando {command:?}"))
}

fn git(repo: &Path, args: &[&str]) -> Result<std::process::Output> {
    let mut cmd = Command::new("git");
    cmd.arg("-C").arg(repo).args(args);
    run_capture(&mut cmd)
}

/// Huella del entorno: commit, parche, comandos, perfil, política y versiones de
/// las herramientas. Si cambia cualquiera de las entradas, el resultado deja de
/// ser reutilizable.
pub fn environment_fingerprint(request: &VerificationRequest, tool_versions: &str) -> String {
    let manifest = format!(
        "base={}\npatch={}\nprofile={}\npolicy={}\ncommands={}\ntools={}\nauthority={}",
        request.base_commit,
        request.patch_sha256,
        request.profile,
        request.policy_version,
        request.commands.join("\n"),
        tool_versions,
        authority_model(&request.repo)
    );
    sha256_hex(manifest.as_bytes())
}

fn tool_versions() -> String {
    let mut out = String::new();
    for (bin, args) in [
        ("git", vec!["--version"]),
        ("rustc", vec!["--version"]),
        ("cargo", vec!["--version"]),
        ("python3", vec!["--version"]),
    ] {
        let mut cmd = Command::new(bin);
        cmd.args(&args);
        match run_capture(&mut cmd) {
            Ok(o) => {
                out.push_str(bin);
                out.push('=');
                out.push_str(String::from_utf8_lossy(&o.stdout).trim());
                out.push('\n');
            }
            Err(_) => {
                out.push_str(bin);
                out.push_str("=unavailable\n");
            }
        }
    }
    out
}

fn tail(text: &str, max: usize) -> String {
    if text.len() <= max {
        return text.to_string();
    }
    let start = text.len() - max;
    // Avanza hasta un límite de carácter válido.
    let start = (start..text.len())
        .find(|i| text.is_char_boundary(*i))
        .unwrap_or(text.len());
    format!("…{}", &text[start..])
}

fn worktree_status(repo: &Path) -> Result<String> {
    let out = git(repo, &["status", "--porcelain"])?;
    if !out.status.success() {
        return Err(anyhow!(
            "git status falló: {}",
            String::from_utf8_lossy(&out.stderr).trim()
        ));
    }
    Ok(String::from_utf8_lossy(&out.stdout).to_string())
}

/// Ejecuta la verificación limpia.
pub fn run_clean_verification(request: &VerificationRequest) -> VerificationResult {
    let started = Instant::now();
    let mut violations = Vec::new();
    let mut test_results = Vec::new();

    let tools = tool_versions();
    let environment_sha256 = environment_fingerprint(request, &tools);

    let mut result = VerificationResult {
        base_commit_sha: request.base_commit.clone(),
        patch_sha256: request.patch_sha256.clone(),
        environment_sha256,
        policy_version: request.policy_version.clone(),
        profile: request.profile.clone(),
        patch_applied: false,
        original_repo_untouched: false,
        isolated: false,
        authority_model: authority_model(&request.repo),
        compile_passed: false,
        tests_passed: false,
        base_test_manifest_sha256: String::new(),
        patched_test_manifest_sha256: String::new(),
        protected_changes: Vec::new(),
        violations: Vec::new(),
        test_results: Vec::new(),
        execution_time_ms: 0,
        status: VerificationStatus::Inconclusive,
    };

    // 1. Integridad del parche: el archivo debe coincidir con el hash esperado.
    let actual_sha = match sha256_file(&request.patch_path) {
        Ok(sha) => sha,
        Err(e) => {
            violations.push(format!("no se pudo leer el parche: {e}"));
            result.violations = violations;
            result.execution_time_ms = started.elapsed().as_millis() as u64;
            result.status = VerificationStatus::Failed;
            return result;
        }
    };
    if actual_sha != request.patch_sha256.to_ascii_lowercase() {
        violations.push(format!(
            "el SHA-256 del parche no coincide: esperado {}, obtenido {}",
            request.patch_sha256, actual_sha
        ));
        result.violations = violations;
        result.execution_time_ms = started.elapsed().as_millis() as u64;
        result.status = VerificationStatus::Failed;
        return result;
    }

    // 2. Estado del repositorio original antes de tocar nada.
    let status_before = match worktree_status(&request.repo) {
        Ok(s) => s,
        Err(e) => {
            violations.push(format!("repositorio no verificable: {e}"));
            result.violations = violations;
            result.execution_time_ms = started.elapsed().as_millis() as u64;
            return result;
        }
    };

    // 3. Worktree limpio y desechable en el commit base.
    let temp = match tempfile::TempDir::new() {
        Ok(t) => t,
        Err(e) => {
            violations.push(format!("no se pudo crear el directorio temporal: {e}"));
            result.violations = violations;
            result.execution_time_ms = started.elapsed().as_millis() as u64;
            return result;
        }
    };
    let worktree = temp.path().join("clean");
    let worktree_str = worktree.to_string_lossy().to_string();

    let add = match git(
        &request.repo,
        &[
            "worktree",
            "add",
            "--detach",
            &worktree_str,
            &request.base_commit,
        ],
    ) {
        Ok(o) => o,
        Err(e) => {
            violations.push(format!("git worktree add no ejecutó: {e}"));
            result.violations = violations;
            result.execution_time_ms = started.elapsed().as_millis() as u64;
            return result;
        }
    };
    if !add.status.success() {
        violations.push(format!(
            "git worktree add falló (commit base inexistente?): {}",
            String::from_utf8_lossy(&add.stderr).trim()
        ));
        result.violations = violations;
        result.execution_time_ms = started.elapsed().as_millis() as u64;
        return result;
    }

    // 4. Manifiesto de tests/oráculos en el commit base (antes del parche).
    let base_manifest = match crate::test_manifest::snapshot(&worktree) {
        Ok(manifest) => manifest,
        Err(e) => {
            violations.push(format!("no se pudo capturar el manifiesto de tests: {e}"));
            result.violations = violations;
            result.execution_time_ms = started.elapsed().as_millis() as u64;
            return result;
        }
    };
    result.base_test_manifest_sha256 = base_manifest.digest();

    // 5. Aplicar el parche exacto.
    let apply = Command::new("git")
        .arg("-C")
        .arg(&worktree)
        .args(["apply", "--binary", "--whitespace=nowarn"])
        .arg(&request.patch_path)
        .output();

    match apply {
        Ok(o) if o.status.success() => result.patch_applied = true,
        Ok(o) => violations.push(format!(
            "git apply falló: {}",
            tail(String::from_utf8_lossy(&o.stderr).trim(), 800)
        )),
        Err(e) => violations.push(format!("git apply no ejecutó: {e}")),
    }

    // 6. Manifiesto tras aplicar el parche: un test protegido modificado o
    // eliminado es una violación; un test nuevo se declara como cambio, no se
    // acepta como sustituto del original.
    if result.patch_applied {
        match crate::test_manifest::snapshot(&worktree) {
            Ok(patched) => {
                result.patched_test_manifest_sha256 = patched.digest();
                let changes = base_manifest.diff(&patched);
                for change in &changes {
                    result.protected_changes.push(change.describe());
                    if matches!(
                        change.kind,
                        crate::test_manifest::ChangeKind::Modified
                            | crate::test_manifest::ChangeKind::Removed
                    ) {
                        violations
                            .push(format!("oráculo protegido alterado: {}", change.describe()));
                    }
                }
            }
            Err(e) => violations.push(format!("no se pudo verificar el manifiesto: {e}")),
        }
    }

    // 7. Comandos de verificación, solo si el parche se aplicó.
    //
    // Aislamiento: si el operador lo exige (`LAI_VERIFY_SANDBOX=1` o
    // `require_isolation`), los comandos se ejecutan dentro de bubblewrap. Un
    // verificador que no puede demostrar aislamiento no emite `Success`.
    let sandbox_status = crate::sandbox::preflight();
    let want_isolation =
        request.require_isolation || crate::sandbox::env_flag("LAI_VERIFY_SANDBOX");
    let mut isolation_failed = false;
    if want_isolation && !sandbox_status.available {
        isolation_failed = true;
        violations.push(format!(
            "se exigió aislamiento pero bubblewrap no está disponible: {}",
            sandbox_status.detail
        ));
    }

    if result.patch_applied && !isolation_failed {
        for command in &request.commands {
            let mut cmd = if want_isolation {
                match crate::sandbox::build_command_full(
                    command,
                    &worktree,
                    true,
                    false,
                    sandbox_status,
                ) {
                    Ok(Some(cmd)) => {
                        result.isolated = true;
                        cmd
                    }
                    Ok(None) => {
                        isolation_failed = true;
                        violations
                            .push("el sandbox no se pudo construir; verificación abortada".into());
                        break;
                    }
                    Err(e) => {
                        isolation_failed = true;
                        violations.push(format!("sandbox no disponible: {e}"));
                        break;
                    }
                }
            } else {
                let mut cmd = verification_shell(command);
                cmd.current_dir(&worktree);
                cmd
            };
            // Sin red por defecto en el verificador.
            if !crate::sandbox::allow_net_from_env() {
                cmd.env("CARGO_NET_OFFLINE", "true");
                cmd.env("PIP_NO_INDEX", "1");
            }
            let start = Instant::now();
            match crate::tools::run_with_timeout(cmd, request.timeout_per_command) {
                Ok(output) => {
                    let code = output.status.code();
                    let passed = output.status.success();
                    let text = format!(
                        "{}{}",
                        String::from_utf8_lossy(&output.stdout),
                        String::from_utf8_lossy(&output.stderr)
                    );
                    test_results.push(TestResult {
                        command: command.clone(),
                        exit_code: code,
                        passed,
                        timed_out: false,
                        duration_ms: start.elapsed().as_millis() as u64,
                        output_tail: tail(&text, 4000),
                    });
                }
                Err(e) => {
                    let timed_out = e.to_string().contains("timed out");
                    test_results.push(TestResult {
                        command: command.clone(),
                        exit_code: None,
                        passed: false,
                        timed_out,
                        duration_ms: start.elapsed().as_millis() as u64,
                        output_tail: e.to_string(),
                    });
                }
            }
        }
    }

    // 6. Limpieza del worktree (no debe dejar rastro en el repo original).
    let _ = git(
        &request.repo,
        &["worktree", "remove", "--force", &worktree_str],
    );
    let _ = git(&request.repo, &["worktree", "prune"]);

    // 7. El repositorio original no cambió.
    match worktree_status(&request.repo) {
        Ok(after) => result.original_repo_untouched = after == status_before,
        Err(e) => violations.push(format!("no se pudo revalidar el repositorio: {e}")),
    }
    if !result.original_repo_untouched {
        violations.push("el repositorio original cambió durante la verificación".into());
    }

    // 8. Veredicto acotado.
    let any_timeout = test_results.iter().any(|t| t.timed_out);
    let all_passed = !test_results.is_empty() && test_results.iter().all(|t| t.passed);
    let any_failed = test_results.iter().any(|t| !t.passed && !t.timed_out);

    result.compile_passed = test_results.first().map(|t| t.passed).unwrap_or(false);
    result.tests_passed = all_passed;

    result.status = if !result.patch_applied {
        VerificationStatus::Failed
    } else if isolation_failed {
        // Sin el aislamiento exigido no se puede afirmar nada sobre el parche.
        VerificationStatus::Inconclusive
    } else if !violations.is_empty() {
        // Integridad/oráculo comprometido: no hay éxito posible.
        VerificationStatus::Failed
    } else if test_results.is_empty() {
        // Sin comandos no se demostró nada: no es éxito.
        violations.push("no se ejecutó ningún comando de verificación".into());
        VerificationStatus::Inconclusive
    } else if any_failed {
        VerificationStatus::Failed
    } else if any_timeout {
        VerificationStatus::Inconclusive
    } else if all_passed {
        VerificationStatus::Success
    } else {
        VerificationStatus::Inconclusive
    };

    result.violations = violations;
    result.test_results = test_results;
    result.execution_time_ms = start_elapsed_ms(started);
    result
}

fn start_elapsed_ms(started: Instant) -> u64 {
    started.elapsed().as_millis() as u64
}

/// Construye un parche unificado a partir de un repositorio con cambios y lo
/// escribe en `out`. Devuelve el SHA-256 del archivo escrito.
///
/// Se usa un archivo (no `--patch "$(git diff)"`) porque el paso por argumento
/// altera el contenido y rompe parches binarios.
pub fn export_patch(repo: &Path, out: &Path) -> Result<String> {
    let output = git(repo, &["diff", "--binary", "HEAD"])?;
    if !output.status.success() {
        return Err(anyhow!(
            "git diff falló: {}",
            String::from_utf8_lossy(&output.stderr).trim()
        ));
    }
    if output.stdout.is_empty() {
        return Err(anyhow!("el repositorio no tiene cambios respecto a HEAD"));
    }
    if let Some(parent) = out.parent() {
        std::fs::create_dir_all(parent)?;
    }
    std::fs::write(out, &output.stdout)
        .with_context(|| format!("escribiendo parche en {}", out.display()))?;
    sha256_file(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::process::Command;

    fn shell_true() -> String {
        if cfg!(windows) {
            "exit 0".to_string()
        } else {
            "true".to_string()
        }
    }

    fn shell_exit(code: i32) -> String {
        format!("exit {code}")
    }

    fn shell_read_file(name: &str) -> String {
        if cfg!(windows) {
            format!("type {name}")
        } else {
            format!("cat {name}")
        }
    }

    fn shell_sleep(seconds: u64) -> String {
        if cfg!(windows) {
            format!("ping -n {} 127.0.0.1 > nul", seconds + 1)
        } else {
            format!("sleep {seconds}")
        }
    }

    fn git_ok(dir: &Path, args: &[&str]) {
        let out = Command::new("git")
            .arg("-C")
            .arg(dir)
            .args(args)
            .output()
            .unwrap();
        assert!(
            out.status.success(),
            "git {args:?} falló: {}",
            String::from_utf8_lossy(&out.stderr)
        );
    }

    fn init_repo() -> (tempfile::TempDir, String) {
        let dir = tempfile::TempDir::new().unwrap();
        git_ok(dir.path(), &["init", "-q"]);
        git_ok(dir.path(), &["config", "user.email", "t@example.com"]);
        git_ok(dir.path(), &["config", "user.name", "t"]);
        std::fs::write(dir.path().join("file.txt"), "one\n").unwrap();
        git_ok(dir.path(), &["add", "."]);
        git_ok(dir.path(), &["commit", "-q", "-m", "base"]);
        let head = Command::new("git")
            .arg("-C")
            .arg(dir.path())
            .args(["rev-parse", "HEAD"])
            .output()
            .unwrap();
        let sha = String::from_utf8_lossy(&head.stdout).trim().to_string();
        (dir, sha)
    }

    #[test]
    fn applies_patch_in_clean_worktree_and_leaves_repo_untouched() {
        let (dir, head) = init_repo();
        // Cambia el archivo y exporta el parche.
        std::fs::write(dir.path().join("file.txt"), "two\n").unwrap();
        let patch = dir.path().join("candidate.patch");
        let sha = export_patch(dir.path(), &patch).unwrap();

        // Restaura el repo para que la verificación parta del commit base.
        git_ok(dir.path(), &["checkout", "--", "file.txt"]);

        let request = VerificationRequest {
            repo: dir.path().to_path_buf(),
            base_commit: head,
            patch_path: patch,
            patch_sha256: sha,
            commands: vec![shell_read_file("file.txt")],
            timeout_per_command: Duration::from_secs(10),
            profile: "unit".into(),
            policy_version: "1".into(),
            require_isolation: false,
        };
        let result = run_clean_verification(&request);
        assert_eq!(result.status, VerificationStatus::Success, "{result:?}");
        assert!(result.patch_applied);
        assert!(result.original_repo_untouched);
        assert_eq!(result.test_results.len(), 1);
        // El repo original sigue en "one".
        assert_eq!(
            std::fs::read_to_string(dir.path().join("file.txt"))
                .unwrap()
                .replace("\r\n", "\n"),
            "one\n"
        );
    }

    #[test]
    fn rejects_a_patch_whose_hash_does_not_match() {
        let (dir, head) = init_repo();
        std::fs::write(dir.path().join("file.txt"), "two\n").unwrap();
        let patch = dir.path().join("candidate.patch");
        export_patch(dir.path(), &patch).unwrap();
        git_ok(dir.path(), &["checkout", "--", "file.txt"]);

        let request = VerificationRequest {
            repo: dir.path().to_path_buf(),
            base_commit: head,
            patch_path: patch,
            patch_sha256: "0".repeat(64),
            commands: vec![shell_true()],
            timeout_per_command: Duration::from_secs(10),
            profile: "unit".into(),
            policy_version: "1".into(),
            require_isolation: false,
        };
        let result = run_clean_verification(&request);
        assert_eq!(result.status, VerificationStatus::Failed);
        assert!(result.violations.iter().any(|v| v.contains("SHA-256")));
    }

    #[test]
    fn failing_command_yields_failed() {
        let (dir, head) = init_repo();
        std::fs::write(dir.path().join("file.txt"), "two\n").unwrap();
        let patch = dir.path().join("candidate.patch");
        let sha = export_patch(dir.path(), &patch).unwrap();
        git_ok(dir.path(), &["checkout", "--", "file.txt"]);

        let request = VerificationRequest {
            repo: dir.path().to_path_buf(),
            base_commit: head,
            patch_path: patch,
            patch_sha256: sha,
            commands: vec![shell_exit(3)],
            timeout_per_command: Duration::from_secs(10),
            profile: "unit".into(),
            policy_version: "1".into(),
            require_isolation: false,
        };
        let result = run_clean_verification(&request);
        assert_eq!(result.status, VerificationStatus::Failed);
    }

    #[test]
    fn timeout_is_inconclusive_not_failed() {
        let (dir, head) = init_repo();
        std::fs::write(dir.path().join("file.txt"), "two\n").unwrap();
        let patch = dir.path().join("candidate.patch");
        let sha = export_patch(dir.path(), &patch).unwrap();
        git_ok(dir.path(), &["checkout", "--", "file.txt"]);

        let request = VerificationRequest {
            repo: dir.path().to_path_buf(),
            base_commit: head,
            patch_path: patch,
            patch_sha256: sha,
            commands: vec![shell_sleep(5)],
            timeout_per_command: Duration::from_secs(1),
            profile: "unit".into(),
            policy_version: "1".into(),
            require_isolation: false,
        };
        let result = run_clean_verification(&request);
        assert_eq!(
            result.status,
            VerificationStatus::Inconclusive,
            "{result:?}"
        );
        assert!(result.test_results[0].timed_out);
    }

    #[test]
    fn patch_that_does_not_apply_is_failed() {
        let (dir, head) = init_repo();
        let patch = dir.path().join("bad.patch");
        std::fs::write(
            &patch,
            "diff --git a/file.txt b/file.txt\n--- a/file.txt\n+++ b/file.txt\n@@ -1 +1 @@\n-nope\n+x\n",
        )
        .unwrap();
        let sha = sha256_file(&patch).unwrap();

        let request = VerificationRequest {
            repo: dir.path().to_path_buf(),
            base_commit: head,
            patch_path: patch,
            patch_sha256: sha,
            commands: vec![shell_true()],
            timeout_per_command: Duration::from_secs(10),
            profile: "unit".into(),
            policy_version: "1".into(),
            require_isolation: false,
        };
        let result = run_clean_verification(&request);
        assert_eq!(result.status, VerificationStatus::Failed);
        assert!(!result.patch_applied);
    }

    #[test]
    fn modifying_a_protected_test_is_a_violation_and_fails() {
        let (dir, _head) = init_repo();
        std::fs::create_dir_all(dir.path().join("tests")).unwrap();
        std::fs::write(dir.path().join("tests/a_test.rs"), "assert!(true);\n").unwrap();
        git_ok(dir.path(), &["add", "."]);
        git_ok(dir.path(), &["commit", "-q", "-m", "test"]);
        let head = Command::new("git")
            .arg("-C")
            .arg(dir.path())
            .args(["rev-parse", "HEAD"])
            .output()
            .unwrap();
        let head = String::from_utf8_lossy(&head.stdout).trim().to_string();

        // Parche que cambia el test y el código.
        std::fs::write(dir.path().join("tests/a_test.rs"), "assert!(false);\n").unwrap();
        std::fs::write(dir.path().join("file.txt"), "two\n").unwrap();
        let patch = dir.path().join("candidate.patch");
        let sha = export_patch(dir.path(), &patch).unwrap();
        git_ok(dir.path(), &["checkout", "--", "."]);

        let request = VerificationRequest {
            repo: dir.path().to_path_buf(),
            base_commit: head,
            patch_path: patch,
            patch_sha256: sha,
            commands: vec![shell_true()],
            timeout_per_command: Duration::from_secs(10),
            profile: "unit".into(),
            policy_version: "1".into(),
            require_isolation: false,
        };
        let result = run_clean_verification(&request);
        assert_eq!(result.status, VerificationStatus::Failed, "{result:?}");
        assert!(result
            .protected_changes
            .iter()
            .any(|c| c.contains("tests/a_test.rs")));
        assert!(result
            .violations
            .iter()
            .any(|v| v.contains("oráculo protegido")));
    }

    #[test]
    fn required_isolation_without_sandbox_is_inconclusive() {
        let (dir, head) = init_repo();
        std::fs::write(dir.path().join("file.txt"), "two\n").unwrap();
        let patch = dir.path().join("candidate.patch");
        let sha = export_patch(dir.path(), &patch).unwrap();
        git_ok(dir.path(), &["checkout", "--", "file.txt"]);

        let request = VerificationRequest {
            repo: dir.path().to_path_buf(),
            base_commit: head,
            patch_path: patch,
            patch_sha256: sha,
            commands: vec![shell_true()],
            timeout_per_command: Duration::from_secs(10),
            profile: "unit".into(),
            policy_version: "1".into(),
            require_isolation: true,
        };
        let result = run_clean_verification(&request);
        // Con bwrap disponible se ejecuta aislado; sin él, Inconclusive.
        if result.isolated {
            assert_eq!(result.status, VerificationStatus::Success, "{result:?}");
        } else {
            assert_eq!(
                result.status,
                VerificationStatus::Inconclusive,
                "sin aislamiento exigido no se puede emitir Success: {result:?}"
            );
            assert!(result.violations.iter().any(|v| v.contains("aislamiento")));
        }
    }

    #[cfg(unix)]
    #[test]
    fn authority_model_is_declared_not_assumed() {
        let dir = tempfile::TempDir::new().unwrap();
        // El test corre como el dueño del directorio: same-user.
        let model = authority_model(dir.path());
        assert_eq!(
            model, "same-user",
            "sin separación de privilegios debe declararse same-user, no implicar independencia"
        );
        // Un directorio inexistente no se inventa.
        assert_eq!(authority_model(Path::new("/nonexistent-xyz")), "unknown");
    }

    #[test]
    fn authority_model_is_part_of_the_environment_fingerprint() {
        let dir = tempfile::TempDir::new().unwrap();
        let req = VerificationRequest {
            repo: dir.path().to_path_buf(),
            base_commit: "abc".into(),
            patch_path: dir.path().join("p"),
            patch_sha256: "1".repeat(64),
            commands: vec![shell_true()],
            timeout_per_command: Duration::from_secs(1),
            profile: "unit".into(),
            policy_version: "1".into(),
            require_isolation: false,
        };
        let fp = environment_fingerprint(&req, "tools");
        assert_eq!(fp.len(), 64);
        // El artefacto declara el modelo de autoridad.
        let result = run_clean_verification(&req);
        assert!(
            result.authority_model == "same-user" || result.authority_model == "unknown",
            "authority_model inesperado: {}",
            result.authority_model
        );
    }

    #[test]
    fn environment_fingerprint_changes_with_any_input() {
        let base = VerificationRequest {
            repo: PathBuf::from("/tmp"),
            base_commit: "abc".into(),
            patch_path: PathBuf::from("/tmp/p"),
            patch_sha256: "1".repeat(64),
            commands: vec![shell_true()],
            timeout_per_command: Duration::from_secs(1),
            profile: "unit".into(),
            policy_version: "1".into(),
            require_isolation: false,
        };
        let a = environment_fingerprint(&base, "tools");
        let mut other = base.clone();
        other.patch_sha256 = "2".repeat(64);
        let b = environment_fingerprint(&other, "tools");
        assert_ne!(a, b);
        let c = environment_fingerprint(&base, "tools2");
        assert_ne!(a, c);
    }
}
