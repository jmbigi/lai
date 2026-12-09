//! Refinador determinista de parches post-generación (REQ-049).
//!
//! Motivo: Luo et al. (2026, `arXiv:2608.13292`) muestran que incluso los
//! parches que resuelven la tarea son mucho más grandes que los del
//! desarrollador (+242,14 % de cambios totales de media), y que reducirlos con
//! prompting cuesta entre 49 y 217 instancias resueltas. El refinamiento
//! determinista ataca el mismo problema **sin modelo**: transformaciones
//! mecánicas, reversibles y medibles.
//!
//! Este módulo **no ejecuta** pruebas ni declara que un parche sea correcto.
//! Decide si el parche es estructuralmente válido y está dentro del alcance
//! autorizado; la corrección la decide el verificador (REQ-036). Un
//! `Decision::Acceptable` significa «puede pasar a verificación», no «válido».
//!
//! Salvaguardas (REQ-049):
//! - Nunca modifica hunks que tocan pruebas: los rechaza.
//! - Conserva el parche original: `refine` devuelve el refinado, no lo aplica.
//! - Cualquier hunk fuera de alcance se elimina y se reporta.

use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

/// Un hunk de un parche unificado.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Hunk {
    /// Línea de cabecera tal cual, p. ej. `@@ -1,3 +1,4 @@`.
    pub header: String,
    /// Texto del sufijo de la cabecera después de `@@`, si lo hay.
    pub context: String,
    /// Líneas del cuerpo, incluyendo el prefijo ` `/`+`/`-`.
    pub lines: Vec<String>,
}

/// Sección de un archivo dentro del parche.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FileSection {
    /// Ruta tal como aparece tras `+++ b/` (o `+++ `).
    pub path: PathBuf,
    /// Líneas de cabecera previas a los hunks (`diff --git`, `index`, `---`, `+++`).
    pub preamble: Vec<String>,
    pub hunks: Vec<Hunk>,
}

/// Métricas de un parche.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct PatchStats {
    pub files: usize,
    pub hunks: usize,
    pub lines_added: usize,
    pub lines_removed: usize,
    /// `lines_added + lines_removed`.
    pub total_changes: usize,
}

impl PatchStats {
    fn from_sections(sections: &[FileSection]) -> Self {
        let mut stats = PatchStats {
            files: sections.len(),
            ..PatchStats::default()
        };
        for section in sections {
            for hunk in &section.hunks {
                stats.hunks += 1;
                for line in &hunk.lines {
                    if line.starts_with('+') && !line.starts_with("+++") {
                        stats.lines_added += 1;
                    } else if line.starts_with('-') && !line.starts_with("---") {
                        stats.lines_removed += 1;
                    }
                }
            }
        }
        stats.total_changes = stats.lines_added + stats.lines_removed;
        stats
    }
}

/// Motivo por el que se elimina o rechaza parte de un parche.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum RefineAction {
    /// Hunk descartado porque no contenía cambios reales.
    DroppedEmptyHunk { path: String },
    /// Hunk descartado porque su ruta está fuera del alcance autorizado.
    DroppedOutOfScope { path: String },
    /// Hunk duplicado descartado.
    DroppedDuplicate { path: String },
    /// Hunk descartado porque su cuerpo no encaja con la cabecera declarada.
    DroppedInconsistentHunk { path: String, reason: String },
    /// El parche toca una prueba: se rechaza entero (no se recorta).
    RejectedTouchesTests { path: String },
}

/// Veredicto del refinador.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum Decision {
    /// Estructuralmente válido y dentro de alcance: puede pasar a verificación.
    Acceptable,
    /// Rechazado; el parche original debe conservarse.
    Rejected { reason: String },
}

/// Resultado del refinamiento.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RefineOutcome {
    /// Parche refinado (vacío si se rechazó).
    pub refined: String,
    pub decision: Decision,
    pub before: PatchStats,
    pub after: PatchStats,
    pub actions: Vec<RefineAction>,
}

impl RefineOutcome {
    /// Reducción porcentual de cambios totales; `None` si el original no tenía.
    pub fn reduction_percent(&self) -> Option<f64> {
        if self.before.total_changes == 0 {
            return None;
        }
        let saved = self.before.total_changes as f64 - self.after.total_changes as f64;
        Some(saved / self.before.total_changes as f64 * 100.0)
    }
}

/// Política del refinador. Todo explícito, nada implícito.
#[derive(Debug, Clone)]
pub struct RefinePolicy {
    /// Prefijos de ruta autorizados. Vacío = todo autorizado.
    pub allowed_prefixes: Vec<String>,
    /// Patrones que identifican pruebas; un hunk que las toca rechaza el parche.
    pub test_markers: Vec<String>,
    /// Eliminar hunks sin cambios reales.
    pub drop_empty_hunks: bool,
    /// Eliminar hunks duplicados dentro del mismo archivo.
    pub drop_duplicates: bool,
}

impl Default for RefinePolicy {
    fn default() -> Self {
        Self {
            allowed_prefixes: Vec::new(),
            test_markers: vec![
                "/tests/".to_string(),
                "tests/".to_string(),
                "/test/".to_string(),
                "__tests__/".to_string(),
                "conftest.py".to_string(),
                "test_".to_string(),
                "_test.".to_string(),
                ".test.".to_string(),
                "_spec.".to_string(),
                ".spec.".to_string(),
            ],
            drop_empty_hunks: true,
            drop_duplicates: true,
        }
    }
}

impl RefinePolicy {
    /// Construye una política con un alcance explícito.
    pub fn with_scope<S: Into<String>>(prefixes: Vec<S>) -> Self {
        Self {
            allowed_prefixes: prefixes.into_iter().map(Into::into).collect(),
            ..Self::default()
        }
    }

    fn in_scope(&self, path: &Path) -> bool {
        if self.allowed_prefixes.is_empty() {
            return true;
        }
        let text = path.to_string_lossy().replace('\\', "/");
        self.allowed_prefixes
            .iter()
            .any(|prefix| text == *prefix || text.starts_with(prefix.as_str()))
    }

    fn is_test(&self, path: &Path) -> bool {
        let text = path.to_string_lossy().replace('\\', "/");
        self.test_markers
            .iter()
            .any(|marker| text.contains(marker.as_str()))
    }
}

/// Compara dos parches y devuelve las métricas de cada uno.
pub fn compare(before: &str, after: &str) -> (PatchStats, PatchStats) {
    (
        PatchStats::from_sections(&parse(before)),
        PatchStats::from_sections(&parse(after)),
    )
}

/// Cuenta líneas añadidas y quitadas de un parche.
pub fn stats(patch: &str) -> PatchStats {
    PatchStats::from_sections(&parse(patch))
}

/// Refina un parche aplicando la política. Nunca aplica el parche al disco.
pub fn refine(patch: &str, policy: &RefinePolicy) -> RefineOutcome {
    let mut sections = parse(patch);
    let before = PatchStats::from_sections(&sections);
    let mut actions = Vec::new();

    // 1. Rechazo íntegro si alguna ruta toca pruebas: recortar un cambio de
    //    pruebas dejaría un parche que no es el que se generó.
    for section in &sections {
        if policy.is_test(&section.path) {
            let path = section.path.display().to_string();
            actions.push(RefineAction::RejectedTouchesTests { path: path.clone() });
            return RefineOutcome {
                refined: String::new(),
                decision: Decision::Rejected {
                    reason: format!("el parche modifica una prueba: {path}"),
                },
                before,
                after: PatchStats::default(),
                actions,
            };
        }
    }

    // 2. Filtrado por alcance, vacíos, duplicados e inconsistencia.
    for section in &mut sections {
        let path = section.path.display().to_string();
        let mut seen: Vec<String> = Vec::new();
        let mut kept = Vec::new();

        for hunk in section.hunks.drain(..) {
            if !policy.in_scope(&section.path) {
                actions.push(RefineAction::DroppedOutOfScope { path: path.clone() });
                continue;
            }
            if policy.drop_empty_hunks && !has_changes(&hunk) {
                actions.push(RefineAction::DroppedEmptyHunk { path: path.clone() });
                continue;
            }
            if let Err(reason) = header_matches_body(&hunk) {
                actions.push(RefineAction::DroppedInconsistentHunk {
                    path: path.clone(),
                    reason,
                });
                continue;
            }
            let fingerprint = format!("{}\n{}", hunk.header, hunk.lines.join("\n"));
            if policy.drop_duplicates && seen.contains(&fingerprint) {
                actions.push(RefineAction::DroppedDuplicate { path: path.clone() });
                continue;
            }
            seen.push(fingerprint);
            kept.push(hunk);
        }
        section.hunks = kept;
    }

    sections.retain(|section| !section.hunks.is_empty());
    let refined = render(&sections);
    let after = PatchStats::from_sections(&sections);

    let decision = if sections.is_empty() {
        Decision::Rejected {
            reason: "el refinamiento no dejó ningún hunk aplicable".to_string(),
        }
    } else {
        Decision::Acceptable
    };

    RefineOutcome {
        refined: if matches!(decision, Decision::Rejected { .. }) {
            String::new()
        } else {
            refined
        },
        decision,
        before,
        after,
        actions,
    }
}

/// Línea de metadatos del hunk (`\ No newline at end of file`). No cuenta
/// como línea de contexto ni de cambio.
fn is_meta_line(line: &str) -> bool {
    line.starts_with('\\')
}

fn has_changes(hunk: &Hunk) -> bool {
    hunk.lines.iter().any(|line| {
        !is_meta_line(line) && (line.starts_with('+') || line.starts_with('-')) && line.len() > 1
    })
}

/// Comprueba que el cuerpo encaja con los contadores de la cabecera.
fn header_matches_body(hunk: &Hunk) -> Result<(), String> {
    let Some((old_count, new_count)) = parse_header_counts(&hunk.header) else {
        return Err(format!("cabecera no reconocida: {}", hunk.header));
    };
    let mut old_seen = 0usize;
    let mut new_seen = 0usize;
    for line in &hunk.lines {
        if is_meta_line(line) {
            // `\ No newline at end of file` no es una línea del contenido.
            continue;
        }
        if line.starts_with('+') {
            new_seen += 1;
        } else if line.starts_with('-') {
            old_seen += 1;
        } else {
            old_seen += 1;
            new_seen += 1;
        }
    }
    // Algunos generadores escriben `@@ -a +b @@` sin recuento (1 implícito).
    if old_seen == old_count && new_seen == new_count {
        Ok(())
    } else {
        Err(format!(
            "la cabecera declara {old_count}/{new_count} pero el cuerpo tiene {old_seen}/{new_seen}"
        ))
    }
}

/// Extrae `(líneas_viejas, líneas_nuevas)` de `@@ -a,b +c,d @@`.
fn parse_header_counts(header: &str) -> Option<(usize, usize)> {
    let inner = header.trim().strip_prefix("@@")?.trim();
    let inner = inner.split("@@").next()?.trim();
    let mut parts = inner.split_whitespace();
    let old = parts.next()?;
    let new = parts.next()?;
    Some((
        count_of(old.strip_prefix('-')?)?,
        count_of(new.strip_prefix('+')?)?,
    ))
}

fn count_of(spec: &str) -> Option<usize> {
    match spec.split_once(',') {
        Some((_, count)) => count.parse().ok(),
        None => Some(1),
    }
}

/// Parsea un parche unificado en secciones por archivo.
pub fn parse(patch: &str) -> Vec<FileSection> {
    let normalized = patch.replace("\r\n", "\n");
    let lines: Vec<&str> = normalized.lines().collect();

    // Índices donde empieza cada sección de archivo. Un parche git abre con
    // `diff --git` y repite `---`/`+++`; un parche unificado simple abre con
    // `---` seguido de `+++`.
    let mut starts: Vec<usize> = Vec::new();
    for (i, line) in lines.iter().enumerate() {
        let is_git = line.starts_with("diff --git");
        let is_plain = line.starts_with("--- ")
            && lines
                .get(i + 1)
                .is_some_and(|next| next.starts_with("+++ "));
        if is_git || is_plain {
            if let Some(&last) = starts.last() {
                if lines[last].starts_with("diff --git") && is_plain {
                    continue;
                }
            }
            starts.push(i);
        }
    }

    let mut sections = Vec::new();
    for (n, &start) in starts.iter().enumerate() {
        let end = starts.get(n + 1).copied().unwrap_or(lines.len());
        let mut section = FileSection {
            path: PathBuf::new(),
            preamble: Vec::new(),
            hunks: Vec::new(),
        };
        let mut hunk: Option<Hunk> = None;

        for line in &lines[start..end] {
            if line.starts_with("@@") {
                if let Some(pending) = hunk.take() {
                    section.hunks.push(pending);
                }
                let (header, context) = split_hunk_header(line);
                hunk = Some(Hunk {
                    header,
                    context,
                    lines: Vec::new(),
                });
                continue;
            }

            if let Some(active) = hunk.as_mut() {
                if is_hunk_line(line) {
                    active.lines.push((*line).to_string());
                    continue;
                }
                // Línea ajena al hunk: lo cierra y sigue como preámbulo.
                if let Some(pending) = hunk.take() {
                    section.hunks.push(pending);
                }
            }

            if line.starts_with("+++ ") {
                section.path = path_from_marker(line);
            } else if section.path.as_os_str().is_empty() && line.starts_with("diff --git ") {
                if let Some(path) = path_from_git_header(line) {
                    section.path = path;
                }
            }
            section.preamble.push((*line).to_string());
        }

        if let Some(pending) = hunk.take() {
            section.hunks.push(pending);
        }
        if !section.path.as_os_str().is_empty() {
            sections.push(section);
        }
    }

    sections
}

fn is_hunk_line(line: &str) -> bool {
    line.is_empty()
        || line.starts_with(' ')
        || line.starts_with('+')
        || line.starts_with('-')
        || line.starts_with('\\')
}

fn path_from_git_header(line: &str) -> Option<PathBuf> {
    let rest = line.strip_prefix("diff --git ")?;
    let target = rest.split_whitespace().last()?;
    let target = target.strip_prefix("b/").unwrap_or(target);
    Some(PathBuf::from(target))
}

fn split_hunk_header(line: &str) -> (String, String) {
    let trimmed = line.trim_end();
    // `@@ -a,b +c,d @@ contexto opcional`
    let mut pieces = trimmed.splitn(3, '@');
    let _ = pieces.next();
    let _ = pieces.next();
    let rest = pieces.next().unwrap_or("");
    (trimmed.to_string(), rest.trim().to_string())
}

fn path_from_marker(line: &str) -> PathBuf {
    let raw = line.trim_start_matches("+++ ").trim();
    let raw = raw.split('\t').next().unwrap_or(raw);
    let raw = raw.strip_prefix("b/").unwrap_or(raw);
    let raw = raw.strip_prefix("a/").unwrap_or(raw);
    PathBuf::from(raw)
}

fn render(sections: &[FileSection]) -> String {
    let mut out = String::new();
    for section in sections {
        for line in &section.preamble {
            out.push_str(line);
            out.push('\n');
        }
        for hunk in &section.hunks {
            out.push_str(&hunk.header);
            out.push('\n');
            for line in &hunk.lines {
                out.push_str(line);
                out.push('\n');
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    const SAMPLE: &str = "\
diff --git a/src/lib.rs b/src/lib.rs
--- a/src/lib.rs
+++ b/src/lib.rs
@@ -1,3 +1,4 @@
 fn main() {
-    println!(\"old\");
+    println!(\"new\");
+    // added
 }
";

    #[test]
    fn parses_one_file_and_one_hunk() {
        let sections = parse(SAMPLE);
        assert_eq!(sections.len(), 1, "debe haber una sección");
        assert_eq!(sections[0].path, PathBuf::from("src/lib.rs"));
        assert_eq!(sections[0].hunks.len(), 1);
        let stats = stats(SAMPLE);
        assert_eq!(stats.lines_added, 2);
        assert_eq!(stats.lines_removed, 1);
        assert_eq!(stats.total_changes, 3);
    }

    #[test]
    fn refinement_is_idempotent_on_clean_patch() {
        let policy = RefinePolicy::default();
        let first = refine(SAMPLE, &policy);
        assert_eq!(first.decision, Decision::Acceptable);
        assert_eq!(first.before, first.after);
        let second = refine(&first.refined, &policy);
        assert_eq!(
            second.refined, first.refined,
            "refinar dos veces no debe cambiar nada"
        );
    }

    #[test]
    fn drops_hunk_outside_authorized_scope() {
        let patch = "\
--- a/src/lib.rs
+++ b/src/lib.rs
@@ -1,1 +1,2 @@
 a
+b
--- a/other/file.rs
+++ b/other/file.rs
@@ -1,1 +1,2 @@
 a
+b
";
        let policy = RefinePolicy::with_scope(vec!["src/"]);
        let outcome = refine(patch, &policy);
        assert_eq!(outcome.decision, Decision::Acceptable);
        assert_eq!(outcome.after.files, 1);
        assert!(outcome
            .actions
            .iter()
            .any(|a| matches!(a, RefineAction::DroppedOutOfScope { .. })));
        assert!(!outcome.refined.contains("other/file.rs"));
    }

    #[test]
    fn rejects_any_patch_that_touches_tests() {
        let patch = "\
--- a/src/lib.rs
+++ b/src/lib.rs
@@ -1,1 +1,2 @@
 a
+b
--- a/tests/integration.rs
+++ b/tests/integration.rs
@@ -1,1 +1,2 @@
 a
+b
";
        let outcome = refine(patch, &RefinePolicy::default());
        match outcome.decision {
            Decision::Rejected { reason } => assert!(reason.contains("prueba")),
            other => panic!("debía rechazarse, fue {other:?}"),
        }
        assert!(
            outcome.refined.is_empty(),
            "un parche rechazado no se devuelve"
        );
    }

    #[test]
    fn drops_empty_hunks() {
        let patch = "\
--- a/src/lib.rs
+++ b/src/lib.rs
@@ -1,1 +1,1 @@
 unchanged context only
";
        let outcome = refine(patch, &RefinePolicy::default());
        assert!(matches!(outcome.decision, Decision::Rejected { .. }));
        assert!(outcome
            .actions
            .iter()
            .any(|a| matches!(a, RefineAction::DroppedEmptyHunk { .. })));
    }

    #[test]
    fn drops_duplicate_hunks() {
        let patch = "\
--- a/src/lib.rs
+++ b/src/lib.rs
@@ -1,1 +1,2 @@
 a
+b
@@ -1,1 +1,2 @@
 a
+b
";
        let outcome = refine(patch, &RefinePolicy::default());
        assert_eq!(outcome.after.hunks, 1);
        assert_eq!(outcome.before.hunks, 2);
        assert!(outcome
            .actions
            .iter()
            .any(|a| matches!(a, RefineAction::DroppedDuplicate { .. })));
    }

    #[test]
    fn drops_hunk_whose_header_lies() {
        let patch = "\
--- a/src/lib.rs
+++ b/src/lib.rs
@@ -1,5 +1,5 @@
 a
+b
";
        let outcome = refine(patch, &RefinePolicy::default());
        assert!(outcome
            .actions
            .iter()
            .any(|a| matches!(a, RefineAction::DroppedInconsistentHunk { .. })));
    }

    #[test]
    fn compare_reports_before_and_after() {
        let refined = refine(SAMPLE, &RefinePolicy::default()).refined;
        let (before, after) = compare(SAMPLE, &refined);
        assert_eq!(before.total_changes, 3);
        assert_eq!(after.total_changes, 3);
        assert_eq!(before.files, after.files);
    }

    #[test]
    fn reduction_is_reported_and_none_without_changes() {
        let outcome = refine(SAMPLE, &RefinePolicy::default());
        assert_eq!(outcome.reduction_percent(), Some(0.0));
        let empty = RefineOutcome {
            refined: String::new(),
            decision: Decision::Acceptable,
            before: PatchStats::default(),
            after: PatchStats::default(),
            actions: Vec::new(),
        };
        assert_eq!(empty.reduction_percent(), None);
    }

    #[test]
    fn header_counts_are_parsed_in_both_forms() {
        assert_eq!(parse_header_counts("@@ -1,3 +1,4 @@"), Some((3, 4)));
        assert_eq!(parse_header_counts("@@ -7 +8 @@ fn main()"), Some((1, 1)));
        assert_eq!(parse_header_counts("not a header"), None);
    }

    #[test]
    fn hunk_with_no_newline_marker_is_consistent() {
        // Un diff real termina a veces con `\ No newline at end of file`;
        // esa línea no cuenta en los recuentos de la cabecera.
        let patch = "--- a/src/lib.rs\n+++ b/src/lib.rs\n@@ -1,2 +1,2 @@\n a\n-b\n+b\n\\ No newline at end of file\n";
        let outcome = refine(patch, &RefinePolicy::default());
        assert_eq!(
            outcome.decision,
            Decision::Acceptable,
            "un hunk válido con marca de fin de archivo no debe descartarse"
        );
        assert_eq!(outcome.after.lines_added, 1);
        assert_eq!(outcome.after.lines_removed, 1);
        assert!(outcome.refined.contains("No newline at end of file"));
    }

    #[test]
    fn crlf_input_is_normalized() {
        let crlf = SAMPLE.replace('\n', "\r\n");
        let outcome = refine(&crlf, &RefinePolicy::default());
        assert!(!outcome.refined.contains('\r'));
        assert_eq!(outcome.after.total_changes, 3);
    }
}
