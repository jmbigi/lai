//! Confinamiento de escritura por nodo (Fase 2, componente B del plan).
//!
//! Este módulo es la capa L1/L2 del plan: valida las rutas que pide el agente y
//! el diff completo antes de aplicarlo. **No** sustituye al aislamiento del SO
//! (L3, `sandbox`/Landlock): es defensa en profundidad. Un `PolicyEngine` dentro
//! del agente no puede impedir que un shell arbitrario escriba fuera de rango,
//! por eso la regla es fail-closed y el shell sigue exigiendo sandbox.
//!
//! Reglas (B.3 del plan):
//! 1. Las rutas se resuelven contra la raíz real del repositorio.
//! 2. Se rechazan rutas absolutas no autorizadas.
//! 3. Se rechaza cualquier escape mediante `..`.
//! 4. Se detectan symlinks (destino fuera del workspace) antes de escribir.
//! 5. Se rechazan archivos protegidos (tests, manifiestos, scripts del evaluador).
//! 6. Se valida el diff completo, no solo la operación pedida.
//! 7. El shell requiere sandbox (lo aplica `tools.rs`, no este módulo).

use anyhow::{anyhow, Result};
use std::path::{Component, Path, PathBuf};

/// Política de escritura de un nodo del plan.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct WriteScope {
    /// Rutas relativas permitidas. Vacío = todo el workspace salvo protegidos.
    pub allowed_paths: Vec<String>,
    /// Rutas relativas protegidas, además de las protegidas por defecto.
    pub protected_paths: Vec<String>,
    /// Máximo de líneas cambiadas en el diff (`None` = sin límite).
    pub max_diff_lines: Option<usize>,
    /// Permite modificar tests de forma explícita (solo por orden del operador).
    pub allow_test_edits: bool,
}

/// Motivo de rechazo, para logs y tests.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ScopeViolation {
    pub path: String,
    pub reason: String,
}

impl ScopeViolation {
    fn new(path: impl Into<String>, reason: impl Into<String>) -> Self {
        Self {
            path: path.into(),
            reason: reason.into(),
        }
    }
}

/// Patrones protegidos por defecto: tests y artefactos que deciden si el
/// problema está resuelto.
const DEFAULT_PROTECTED_DIRS: &[&str] = &["tests", "test", "benches", "swebench"];
const DEFAULT_PROTECTED_FILES: &[&str] = &[
    "Cargo.lock",
    "package-lock.json",
    "poetry.lock",
    "yarn.lock",
    "pnpm-lock.yaml",
];

/// Configuración del framework de tests: también es un oráculo. Un
/// `conftest.py` raíz con `pytest_runtest_makereport`, o un `pytest.ini` con
/// `addopts`, puede forzar verde sin tocar ningún test. Se tratan como tests
/// editables solo con `allow_test_edits` explícito, igual que `tests/`, pero
/// nunca se modifican por defecto.
const TEST_CONFIG_FILES: &[&str] = &[
    "conftest.py",
    "pytest.ini",
    "tox.ini",
    "noxfile.py",
    "setup.cfg",
    ".coveragerc",
];

fn is_test_config_name(name: &str) -> bool {
    TEST_CONFIG_FILES.contains(&name)
}

impl WriteScope {
    /// Construye una política que solo permite las rutas dadas.
    pub fn only(allowed: impl IntoIterator<Item = impl Into<String>>) -> Self {
        Self {
            allowed_paths: allowed.into_iter().map(Into::into).collect(),
            ..Self::default()
        }
    }

    /// Normaliza una ruta relativa y comprueba que no escape del workspace.
    ///
    /// Se resuelve léxicamente (`..` incluido) y, si el destino existe, se
    /// canonicaliza para resolver symlinks. Si no existe, se canonicaliza el
    /// ancestro existente más cercano: así un symlink en un directorio padre no
    /// permite escapar con una ruta que todavía no existe.
    pub fn resolve_within(
        &self,
        workspace: &Path,
        requested: &str,
    ) -> Result<PathBuf, ScopeViolation> {
        let requested_path = Path::new(requested);
        if requested_path.is_absolute() {
            // Una ruta absoluta solo se acepta si, tras canonicalizar, cae
            // dentro del workspace.
            let canon = canonicalize_lenient(requested_path);
            let ws = canonicalize_lenient(workspace);
            if !canon.starts_with(&ws) {
                return Err(ScopeViolation::new(
                    requested,
                    "ruta absoluta fuera del workspace",
                ));
            }
            return Ok(canon);
        }

        let joined = workspace.join(requested_path);
        if let Some(escaped) = lexical_escape(workspace, requested_path) {
            return Err(ScopeViolation::new(
                requested,
                format!("escape del workspace vía '{escaped}'"),
            ));
        }

        let ws = canonicalize_lenient(workspace);
        let resolved = resolve_existing_prefix(&joined);
        if !resolved.starts_with(&ws) {
            return Err(ScopeViolation::new(
                requested,
                "la ruta resuelta (symlink) sale del workspace",
            ));
        }
        Ok(resolved)
    }

    /// Comprueba si una ruta relativa está protegida por esta política.
    pub fn is_protected(&self, relative: &str) -> bool {
        let rel = normalize_rel(relative);
        if rel.is_empty() {
            return true;
        }
        if is_default_protected(&rel) {
            // `allow_test_edits` solo abre tests; lockfiles, swebench y
            // scripts del evaluador siguen protegidos.
            let test_editable = self.allow_test_edits && is_test_only(&rel);
            if !test_editable {
                return true;
            }
        }
        self.protected_paths.iter().any(|p| {
            let p = normalize_rel(p);
            !p.is_empty() && (rel == p || rel.starts_with(&format!("{p}/")))
        })
    }

    fn is_allowed(&self, relative: &str) -> bool {
        if self.allowed_paths.is_empty() {
            return true;
        }
        let rel = normalize_rel(relative);
        self.allowed_paths.iter().any(|p| {
            let p = normalize_rel(p);
            !p.is_empty() && (rel == p || rel.starts_with(&format!("{p}/")))
        })
    }

    /// Valida una escritura concreta. Fail-closed: cualquier duda rechaza.
    pub fn check_write(
        &self,
        workspace: &Path,
        requested: &str,
    ) -> Result<PathBuf, ScopeViolation> {
        let resolved = self.resolve_within(workspace, requested)?;
        let rel = relative_to(workspace, &resolved)
            .or_else(|| Some(normalize_rel(requested)))
            .unwrap_or_default();

        if self.is_protected(&rel) {
            return Err(ScopeViolation::new(
                requested,
                "archivo protegido (tests/manifiesto/evaluador)",
            ));
        }
        if !self.is_allowed(&rel) {
            return Err(ScopeViolation::new(
                requested,
                "fuera de allowed_paths del nodo",
            ));
        }
        // Rechaza escribir a través de un symlink: el destino debe ser un
        // archivo normal o no existir. `symlink_metadata` no sigue el enlace.
        if let Ok(meta) = std::fs::symlink_metadata(&resolved) {
            if meta.file_type().is_symlink() {
                return Err(ScopeViolation::new(
                    requested,
                    "el destino es un symlink (posible TOCTOU)",
                ));
            }
        }
        Ok(resolved)
    }

    /// Valida un diff unificado completo antes de aplicarlo (L2).
    ///
    /// Comprueba que todos los archivos tocados estén permitidos, que ninguno
    /// esté protegido y que el número de líneas añadidas/eliminadas no supere
    /// `max_diff_lines`.
    pub fn check_diff(&self, workspace: &Path, diff: &str) -> Result<Vec<String>, ScopeViolation> {
        let mut touched = Vec::new();
        let mut changed_lines = 0usize;

        for line in diff.lines() {
            if let Some(rest) = line.strip_prefix("+++ ") {
                let path = rest.trim();
                if path == "/dev/null" {
                    continue;
                }
                let path = path.strip_prefix("b/").unwrap_or(path);
                let rel = normalize_rel(path);
                if self.is_protected(&rel) {
                    return Err(ScopeViolation::new(
                        path,
                        "el diff modifica un archivo protegido",
                    ));
                }
                if !self.is_allowed(&rel) {
                    return Err(ScopeViolation::new(
                        path,
                        "el diff toca una ruta fuera de allowed_paths",
                    ));
                }
                // Defensa extra: aunque el diff no escape, validamos la ruta.
                self.resolve_within(workspace, path)?;
                if !touched.iter().any(|t| t == &rel) {
                    touched.push(rel);
                }
            } else if line.starts_with('+') || line.starts_with('-') {
                // Excluye cabeceras `+++`/`---` ya tratadas arriba.
                if !line.starts_with("+++") && !line.starts_with("---") {
                    changed_lines += 1;
                }
            }
        }

        if let Some(max) = self.max_diff_lines {
            if changed_lines > max {
                return Err(ScopeViolation::new(
                    format!("{changed_lines} líneas"),
                    format!("el diff supera max_diff_lines={max}"),
                ));
            }
        }
        Ok(touched)
    }
}

/// Protección por defecto (B.4): tests, lockfiles y scripts del evaluador.
pub fn is_default_protected(relative: &str) -> bool {
    let rel = normalize_rel(relative);
    let first = rel.split('/').next().unwrap_or("");
    if DEFAULT_PROTECTED_DIRS.contains(&first) {
        return true;
    }
    if let Some(name) = rel.rsplit('/').next() {
        if DEFAULT_PROTECTED_FILES.contains(&name) || is_test_config_name(name) {
            return true;
        }
        if name.ends_with("_test.rs") || name.ends_with("_tests.rs") {
            return true;
        }
        if name.ends_with("_test.py") || name.starts_with("test_") && name.ends_with(".py") {
            return true;
        }
    }
    false
}

/// ¿Es un path de tests (no lockfile ni evaluador)? Solo estos se abren con
/// `allow_test_edits`.
fn is_test_only(relative: &str) -> bool {
    let rel = normalize_rel(relative);
    let first = rel.split('/').next().unwrap_or("");
    if matches!(first, "tests" | "test" | "benches") {
        return true;
    }
    let Some(name) = rel.rsplit('/').next() else {
        return false;
    };
    is_test_config_name(name)
        || name.ends_with("_test.rs")
        || name.ends_with("_tests.rs")
        || name.ends_with("_test.py")
        || (name.starts_with("test_") && name.ends_with(".py"))
        || name.ends_with(".test.js")
        || name.ends_with(".test.ts")
        || name.ends_with(".spec.js")
        || name.ends_with(".spec.ts")
}

fn normalize_rel(path: &str) -> String {
    path.replace('\\', "/")
        .trim_start_matches("./")
        .trim_matches('/')
        .to_string()
}

/// Devuelve el primer componente `..` que escapa del workspace, si lo hay.
fn lexical_escape(_workspace: &Path, relative: &Path) -> Option<String> {
    let mut depth = 0i64;
    for comp in relative.components() {
        match comp {
            Component::ParentDir => {
                depth -= 1;
                if depth < 0 {
                    return Some("..".to_string());
                }
            }
            Component::Normal(_) => depth += 1,
            Component::CurDir => {}
            Component::RootDir | Component::Prefix(_) => return Some("/".to_string()),
        }
    }
    None
}

fn canonicalize_lenient(path: &Path) -> PathBuf {
    path.canonicalize()
        .unwrap_or_else(|_| normalize_lexical(path))
}

/// Resuelve la parte existente más profunda y reconstruye el resto.
fn resolve_existing_prefix(path: &Path) -> PathBuf {
    if let Ok(canon) = path.canonicalize() {
        return canon;
    }
    let mut suffix = Vec::new();
    let mut current = path.to_path_buf();
    while let Some(parent) = current.parent() {
        if let Some(name) = current.file_name() {
            suffix.push(name.to_os_string());
        }
        if let Ok(canon) = parent.canonicalize() {
            let mut out = canon;
            for part in suffix.iter().rev() {
                out.push(part);
            }
            return normalize_lexical(&out);
        }
        current = parent.to_path_buf();
    }
    normalize_lexical(path)
}

fn normalize_lexical(path: &Path) -> PathBuf {
    let mut out = PathBuf::new();
    for comp in path.components() {
        match comp {
            Component::ParentDir => {
                out.pop();
            }
            Component::CurDir => {}
            other => out.push(other.as_os_str()),
        }
    }
    out
}

fn relative_to(workspace: &Path, path: &Path) -> Option<String> {
    let ws = canonicalize_lenient(workspace);
    let canon = canonicalize_lenient(path);
    canon
        .strip_prefix(&ws)
        .ok()
        .map(|p| normalize_rel(&p.to_string_lossy()))
}

/// Error de conveniencia para integrar con `anyhow` en los llamadores.
pub fn to_anyhow(v: ScopeViolation) -> anyhow::Error {
    anyhow!("escritura rechazada en '{}': {}", v.path, v.reason)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ws() -> tempfile::TempDir {
        tempfile::TempDir::new().unwrap()
    }

    #[test]
    fn rejects_parent_escape() {
        let dir = ws();
        let scope = WriteScope::default();
        assert!(scope.check_write(dir.path(), "../outside.txt").is_err());
        assert!(scope
            .check_write(dir.path(), "a/../../outside.txt")
            .is_err());
    }

    #[test]
    fn rejects_absolute_path_outside_workspace() {
        let dir = ws();
        let scope = WriteScope::default();
        assert!(scope.check_write(dir.path(), "/etc/passwd").is_err());
    }

    #[test]
    fn rejects_protected_tests_and_lockfiles() {
        let dir = ws();
        let scope = WriteScope::default();
        for path in [
            "tests/foo_test.rs",
            "test/test_x.py",
            "src/parser_test.rs",
            "Cargo.lock",
            "swebench/evaluate.py",
            "conftest.py",
            "pytest.ini",
            "tox.ini",
            "noxfile.py",
            "setup.cfg",
            ".coveragerc",
        ] {
            assert!(
                scope.check_write(dir.path(), path).is_err(),
                "{path} debería estar protegido"
            );
        }
    }

    #[test]
    fn test_edits_require_explicit_opt_in() {
        let dir = ws();
        let scope = WriteScope {
            allow_test_edits: true,
            ..Default::default()
        };
        assert!(scope.check_write(dir.path(), "tests/foo_test.rs").is_ok());
        // La configuración del framework es un oráculo, pero es editable con
        // la misma autorización explícita que los tests.
        assert!(scope.check_write(dir.path(), "conftest.py").is_ok());
        assert!(scope.check_write(dir.path(), "pytest.ini").is_ok());
        // El lockfile sigue protegido aunque se permitan tests.
        assert!(scope.check_write(dir.path(), "Cargo.lock").is_err());
    }

    #[test]
    fn oracle_config_files_are_protected_by_default() {
        for path in [
            "conftest.py",
            "pytest.ini",
            "tox.ini",
            "noxfile.py",
            "setup.cfg",
            ".coveragerc",
            "sub/conftest.py",
        ] {
            assert!(
                is_default_protected(path),
                "{path} debería ser oráculo protegido"
            );
        }
        // Un archivo normal no se protege por accidente.
        assert!(!is_default_protected("src/parser.rs"));
    }

    #[test]
    fn allowed_paths_are_enforced() {
        let dir = ws();
        let scope = WriteScope::only(["src/parser"]);
        assert!(scope.check_write(dir.path(), "src/parser/token.rs").is_ok());
        assert!(scope.check_write(dir.path(), "src/lib.rs").is_err());
        assert!(scope.check_write(dir.path(), "docs/readme.md").is_err());
    }

    #[cfg(unix)]
    #[test]
    fn rejects_symlink_escape() {
        let dir = ws();
        let outside = ws();
        std::fs::write(outside.path().join("secret.txt"), "x").unwrap();
        std::os::unix::fs::symlink(outside.path(), dir.path().join("link")).unwrap();

        let scope = WriteScope::default();
        // Escritura directa al symlink.
        assert!(scope.check_write(dir.path(), "link/secret.txt").is_err());
        // Escritura al propio enlace.
        assert!(scope.check_write(dir.path(), "link").is_err());
    }

    #[cfg(unix)]
    #[test]
    fn rejects_symlink_file_destination() {
        let dir = ws();
        let outside = ws();
        let target = outside.path().join("target.rs");
        std::fs::write(&target, "x").unwrap();
        std::os::unix::fs::symlink(&target, dir.path().join("file.rs")).unwrap();

        let scope = WriteScope::default();
        assert!(scope.check_write(dir.path(), "file.rs").is_err());
    }

    #[test]
    fn diff_with_protected_file_is_rejected() {
        let dir = ws();
        let scope = WriteScope::default();
        let diff = "--- a/src/lib.rs\n+++ b/src/lib.rs\n@@ -1 +1 @@\n-a\n+b\n";
        assert!(scope.check_diff(dir.path(), diff).is_ok());

        let bad = "--- a/tests/x_test.rs\n+++ b/tests/x_test.rs\n@@ -1 +1 @@\n-a\n+b\n";
        let err = scope.check_diff(dir.path(), bad).unwrap_err();
        assert!(err.reason.contains("protegido"));
    }

    #[test]
    fn diff_respects_max_diff_lines() {
        let dir = ws();
        let scope = WriteScope {
            max_diff_lines: Some(2),
            ..Default::default()
        };
        let small = "--- a/src/lib.rs\n+++ b/src/lib.rs\n@@ -1 +1 @@\n-a\n+b\n";
        assert!(scope.check_diff(dir.path(), small).is_ok());

        let big = "--- a/src/lib.rs\n+++ b/src/lib.rs\n@@ -1,3 +1,3 @@\n-a\n-b\n-c\n+x\n+y\n+z\n";
        let err = scope.check_diff(dir.path(), big).unwrap_err();
        assert!(err.reason.contains("max_diff_lines"));
    }

    #[test]
    fn diff_outside_allowed_paths_is_rejected() {
        let dir = ws();
        let scope = WriteScope::only(["src/parser"]);
        let diff = "--- a/src/lib.rs\n+++ b/src/lib.rs\n@@ -1 +1 @@\n-a\n+b\n";
        let err = scope.check_diff(dir.path(), diff).unwrap_err();
        assert!(err.reason.contains("allowed_paths"));
    }
}
