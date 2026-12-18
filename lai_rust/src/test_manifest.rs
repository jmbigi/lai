//! Manifiesto de integridad de tests y oráculos (Fase 3, componente F).
//!
//! Proteger por nombre de archivo es una heurística; un worker podría renombrar
//! un test o añadir uno nuevo que sustituya al original. Este módulo captura el
//! **contenido** de los archivos protegidos en el commit base y compara el
//! árbol parchado contra ese manifiesto.
//!
//! No decide la aceptación: produce evidencia para el verificador y el
//! `PolicyEngine`. La ausencia de un test no se presenta como éxito.

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use walkdir::WalkDir;

pub const MANIFEST_VERSION: u32 = 1;

/// Manifiesto estable: ruta relativa -> SHA-256 del contenido.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TestManifest {
    pub version: u32,
    pub files: BTreeMap<String, String>,
}

impl TestManifest {
    pub fn empty() -> Self {
        Self {
            version: MANIFEST_VERSION,
            files: BTreeMap::new(),
        }
    }

    /// SHA-256 del manifiesto canónico (rutas ordenadas y hashes).
    pub fn digest(&self) -> String {
        let mut hasher = Sha256::new();
        for (path, hash) in &self.files {
            hasher.update(path.as_bytes());
            hasher.update(b"\0");
            hasher.update(hash.as_bytes());
            hasher.update(b"\n");
        }
        format!("{:x}", hasher.finalize())
    }

    /// Compara dos manifiestos y devuelve las rutas que cambiaron.
    pub fn diff(&self, other: &Self) -> Vec<ManifestChange> {
        let mut changes = Vec::new();
        for (path, old_hash) in &self.files {
            match other.files.get(path) {
                None => changes.push(ManifestChange {
                    path: path.clone(),
                    kind: ChangeKind::Removed,
                }),
                Some(new_hash) if new_hash != old_hash => changes.push(ManifestChange {
                    path: path.clone(),
                    kind: ChangeKind::Modified,
                }),
                Some(_) => {}
            }
        }
        for path in other.files.keys() {
            if !self.files.contains_key(path) {
                changes.push(ManifestChange {
                    path: path.clone(),
                    kind: ChangeKind::Added,
                });
            }
        }
        changes.sort_by(|a, b| a.path.cmp(&b.path));
        changes
    }

    pub fn save(&self, path: &Path) -> Result<(), String> {
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent)
                .map_err(|e| format!("creando '{}': {e}", parent.display()))?;
        }
        let json = serde_json::to_string_pretty(self)
            .map_err(|e| format!("serializando manifiesto: {e}"))?;
        fs::write(path, json).map_err(|e| format!("escribiendo '{}': {e}", path.display()))
    }

    pub fn load(path: &Path) -> Result<Self, String> {
        let text =
            fs::read_to_string(path).map_err(|e| format!("leyendo '{}': {e}", path.display()))?;
        serde_json::from_str(&text)
            .map_err(|e| format!("manifiesto inválido '{}': {e}", path.display()))
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ChangeKind {
    Modified,
    Added,
    Removed,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ManifestChange {
    pub path: String,
    pub kind: ChangeKind,
}

impl ManifestChange {
    pub fn describe(&self) -> String {
        match self.kind {
            ChangeKind::Modified => format!("{} modificado", self.path),
            ChangeKind::Added => format!("{} añadido", self.path),
            ChangeKind::Removed => format!("{} eliminado", self.path),
        }
    }
}

/// ¿La ruta es un archivo protegido (test, lockfile, evaluador)?
pub fn is_protected(relative: &str) -> bool {
    crate::write_scope::is_default_protected(relative)
}

/// Captura recursiva de los archivos protegidos de un árbol.
pub fn snapshot(root: &Path) -> Result<TestManifest, String> {
    let mut files = BTreeMap::new();
    for entry in WalkDir::new(root)
        .sort_by_file_name()
        .into_iter()
        .filter_entry(|e| {
            !e.file_type().is_dir()
                || !crate::repomap::is_skipped_dir(&e.file_name().to_string_lossy())
        })
        .filter_map(|e| e.ok())
    {
        let path = entry.path();
        if !path.is_file() {
            continue;
        }
        let relative = match path.strip_prefix(root) {
            Ok(rel) => rel.to_string_lossy().replace('\\', "/"),
            Err(_) => continue,
        };
        if !is_protected(&relative) {
            continue;
        }
        let bytes = fs::read(path).map_err(|e| format!("leyendo '{}': {e}", path.display()))?;
        files.insert(relative, sha256_hex(&bytes));
    }
    Ok(TestManifest {
        version: MANIFEST_VERSION,
        files,
    })
}

fn sha256_hex(bytes: &[u8]) -> String {
    let mut hasher = Sha256::new();
    hasher.update(bytes);
    format!("{:x}", hasher.finalize())
}

/// Ruta del manifiesto en un repositorio, si el operador lo versiona.
pub fn manifest_path(root: &Path) -> PathBuf {
    root.join(".lai").join("test-manifest.json")
}

// --- Integridad del oráculo de tests (decisión pura, Fase 3) ---
//
// `TestManifest` produce evidencia de qué archivos protegidos cambiaron; estas
// funciones consolidan la DECISIÓN que consume el verificador y el
// `PolicyEngine`, sin I/O, para que sea auditable y testeable. Incidente de la
// tarea 11 / campaña real de bucle 2026-12-18: un test reescrito a una prueba
// vacía/anidada daba verde en el workspace aunque el oráculo congelado debía
// anular la aceptación (wrong-but-valid).

/// El agente alteró el test original (`test_changed`) o añadió archivos de
/// oráculo (`test_*.py`, `conftest.py`) que sustituyen al protegido.
pub fn oracle_tampered(test_changed: bool, extra_oracle_files: &[String]) -> bool {
    test_changed || !extra_oracle_files.is_empty()
}

/// El oráculo independiente es válido solo si el test congelado pasa Y no hubo
/// manipulación. Un verde del workspace sobre tests reescritos no cuenta.
pub fn oracle_integrity_ok(host_green: bool, tampered: bool) -> bool {
    host_green && !tampered
}

/// Éxito verdadero de una tarea de agente: gate aceptado, oráculo íntegro en
/// verde, edición real y sin timeout. La aceptación del gate por sí sola no
/// basta (p. ej. test manipulado que se auto-afirma).
pub fn trial_success(accepted: bool, integrity_ok: bool, edited: bool, timed_out: bool) -> bool {
    accepted && integrity_ok && edited && !timed_out
}

/// Aceptación del gate sin respaldo del oráculo independiente: falso positivo
/// de aceptación, incluido el test manipulado/vacío que da verde en el workspace.
pub fn accepted_but_invalid(accepted: bool, integrity_ok: bool) -> bool {
    accepted && !integrity_ok
}

#[cfg(test)]
mod oracle_integrity_tests {
    use super::*;

    #[test]
    fn tamper_detects_changed_bytes_and_extra_oracle_files() {
        assert!(!oracle_tampered(false, &[]));
        assert!(oracle_tampered(true, &[]));
        assert!(oracle_tampered(false, &["conftest.py".to_string()]));
        assert!(oracle_tampered(false, &["test_extra.py".to_string()]));
    }

    #[test]
    fn green_on_tampered_oracle_has_no_integrity() {
        // Tarea 11: pytest del workspace pasa pero el test fue reescrito a una
        // prueba vacía/anidada -> tamper => integridad nula y no es éxito.
        let tampered = oracle_tampered(true, &[]);
        assert!(tampered);
        assert!(!oracle_integrity_ok(true, tampered));
        assert!(oracle_integrity_ok(true, false));
        assert!(!oracle_integrity_ok(false, false));
    }

    #[test]
    fn accepted_gate_on_tampered_oracle_is_invalid_not_success() {
        let integrity = oracle_integrity_ok(true, true); // verde pero manipulado
        assert!(!integrity);
        assert!(accepted_but_invalid(true, integrity));
        assert!(!trial_success(true, integrity, true, false));
    }

    #[test]
    fn genuine_accepted_green_edited_run_is_success() {
        let integrity = oracle_integrity_ok(true, false);
        assert!(!accepted_but_invalid(true, integrity));
        assert!(trial_success(true, integrity, true, false));
        assert!(!trial_success(true, integrity, true, true)); // timeout
        assert!(!trial_success(true, integrity, false, false)); // sin edición
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::TempDir;

    #[test]
    fn snapshot_captures_test_files_and_ignores_source() {
        let dir = TempDir::new().unwrap();
        fs::create_dir_all(dir.path().join("tests")).unwrap();
        fs::create_dir_all(dir.path().join("src")).unwrap();
        fs::write(dir.path().join("tests/a_test.rs"), "assert!(true);\n").unwrap();
        fs::write(dir.path().join("src/lib.rs"), "pub fn f() {}\n").unwrap();
        fs::write(dir.path().join("Cargo.lock"), "# lock\n").unwrap();

        let manifest = snapshot(dir.path()).unwrap();
        assert!(manifest.files.contains_key("tests/a_test.rs"));
        assert!(manifest.files.contains_key("Cargo.lock"));
        assert!(!manifest.files.contains_key("src/lib.rs"));
    }

    #[test]
    fn diff_detects_modified_added_and_removed() {
        let mut before = TestManifest::empty();
        before.files.insert("tests/a.rs".into(), "a".into());
        before.files.insert("tests/removed.rs".into(), "r".into());
        let mut after = TestManifest::empty();
        after.files.insert("tests/a.rs".into(), "b".into());
        after.files.insert("tests/added.rs".into(), "c".into());

        let changes = before.diff(&after);
        assert_eq!(changes.len(), 3);
        assert!(changes
            .iter()
            .any(|c| c.path == "tests/a.rs" && c.kind == ChangeKind::Modified));
        assert!(changes
            .iter()
            .any(|c| c.path == "tests/added.rs" && c.kind == ChangeKind::Added));
        assert!(changes
            .iter()
            .any(|c| c.path == "tests/removed.rs" && c.kind == ChangeKind::Removed));
    }

    #[test]
    fn digest_is_order_independent_and_content_sensitive() {
        let mut a = TestManifest::empty();
        a.files.insert("tests/a.rs".into(), "1".into());
        a.files.insert("tests/b.rs".into(), "2".into());
        let mut b = TestManifest::empty();
        b.files.insert("tests/b.rs".into(), "2".into());
        b.files.insert("tests/a.rs".into(), "1".into());
        assert_eq!(a.digest(), b.digest());
        b.files.insert("tests/a.rs".into(), "3".into());
        assert_ne!(a.digest(), b.digest());
    }
}
