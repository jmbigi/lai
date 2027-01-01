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
                    // Las cabeceras `+++`/`---` viven en el preámbulo, nunca en
                    // `hunk.lines`, así que aquí basta el primer carácter.
                    if is_meta_line(line) {
                        continue;
                    }
                    if line.starts_with('+') {
                        stats.lines_added += 1;
                    } else if line.starts_with('-') {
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
        // Una ruta con `..` puede escapar del prefijo (`src/../etc/x`), así que
        // se considera fuera de alcance sin intentar normalizarla.
        if path
            .components()
            .any(|c| matches!(c, std::path::Component::ParentDir))
        {
            return false;
        }
        let text = path.to_string_lossy().replace('\\', "/");
        self.allowed_prefixes.iter().any(|prefix| {
            let prefix = prefix.trim_end_matches('/');
            // Comparación por componente: `src` no debe casar con `src2/`.
            text == prefix
                || text
                    .strip_prefix(prefix)
                    .is_some_and(|rest| rest.starts_with('/'))
        })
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

/// Candidato de parche con su estado de corrección y métricas deterministas.
///
/// La corrección la aporta el verificador (tests/build); este módulo solo
/// ordena candidatos ya verificados o pendientes, nunca la inventa.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PatchCandidate {
    pub patch: String,
    pub correctness_ok: bool,
    pub stats: PatchStats,
}

impl PatchCandidate {
    pub fn new(patch: impl Into<String>, correctness_ok: bool) -> Self {
        let patch = patch.into();
        let stats = stats(&patch);
        Self {
            patch,
            correctness_ok,
            stats,
        }
    }
}

/// Dominancia Pareto con compuerta dura de corrección y objetivos de tamaño
/// (menos archivos, menos hunks, menos cambios totales es mejor).
pub fn pareto_dominates(a: &PatchCandidate, b: &PatchCandidate) -> bool {
    if a.correctness_ok != b.correctness_ok {
        return a.correctness_ok;
    }
    let all_le = a.stats.files <= b.stats.files
        && a.stats.hunks <= b.stats.hunks
        && a.stats.total_changes <= b.stats.total_changes;
    let strict = a.stats.files < b.stats.files
        || a.stats.hunks < b.stats.hunks
        || a.stats.total_changes < b.stats.total_changes;
    all_le && strict
}

/// Selecciona el mejor candidato: si hay alguno correcto, ignora los
/// incorrectos; entre el frente Pareto desempata por menos cambios totales,
/// menos archivos, menos hunks y menor índice.
pub fn select_pareto_best(candidates: &[PatchCandidate]) -> Option<usize> {
    if candidates.is_empty() {
        return None;
    }
    let has_correct = candidates.iter().any(|c| c.correctness_ok);
    let eligible: Vec<usize> = candidates
        .iter()
        .enumerate()
        .filter(|(_, c)| !has_correct || c.correctness_ok)
        .map(|(i, _)| i)
        .collect();
    let front: Vec<usize> = (0..candidates.len())
        .filter(|&i| {
            eligible.contains(&i)
                && !eligible
                    .iter()
                    .any(|&j| j != i && pareto_dominates(&candidates[j], &candidates[i]))
        })
        .collect();
    front.into_iter().min_by(|&i, &j| {
        let a = &candidates[i].stats;
        let b = &candidates[j].stats;
        (a.total_changes, a.files, a.hunks, i).cmp(&(b.total_changes, b.files, b.hunks, j))
    })
}

/// Refina un parche aplicando la política. Nunca aplica el parche al disco.
pub fn refine(patch: &str, policy: &RefinePolicy) -> RefineOutcome {
    let mut sections = parse(patch);
    let before = PatchStats::from_sections(&sections);
    let mut actions = Vec::new();

    // 1. Rechazo íntegro si alguna ruta toca pruebas. Se comprueba ANTES del
    //    filtro de alcance a propósito: un parche que modifica pruebas no es
    //    «el mismo parche sin la parte de pruebas», es otro parche, y recortarlo
    //    ocultaría que el modelo intentó tocar el oráculo.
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
    let mut had_hunks: Vec<bool> = sections.iter().map(|s| !s.hunks.is_empty()).collect();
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

    // Una sección sin hunks que nunca tuvo hunks es un binario o un rename: se
    // conserva tal cual (descartarla perdería contenido real sin avisar). Una
    // sección que tenía hunks y se quedó sin ellos se elimina.
    let mut index = 0usize;
    sections.retain(|section| {
        let keep = !section.hunks.is_empty() || !had_hunks[index];
        index += 1;
        keep
    });
    had_hunks.clear();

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
    // Una línea `+` sola (contenido vacío) SÍ es un cambio: añade una línea en
    // blanco. Exigir `len() > 1` descartaba cambios legítimos.
    hunk.lines
        .iter()
        .any(|line| !is_meta_line(line) && (line.starts_with('+') || line.starts_with('-')))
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
///
/// El fin de un hunk lo deciden los contadores de su cabecera, no el aspecto de
/// la línea siguiente. Así una línea eliminada `-- x` (que se serializa como
/// `--- x`) o una añadida `++ y` (`+++ y`) dentro del cuerpo no se confunden con
/// una cabecera de archivo.
pub fn parse(patch: &str) -> Vec<FileSection> {
    let normalized = patch.replace("\r\n", "\n");
    let mut sections: Vec<FileSection> = Vec::new();
    let mut current: Option<FileSection> = None;
    let mut hunk: Option<Hunk> = None;
    // Líneas que faltan por consumir del hunk activo.
    let mut remaining_old = 0usize;
    let mut remaining_new = 0usize;

    // `--- a/x` pendiente: si el `+++` es `/dev/null` (borrado) la ruta real
    // está en el `---`, no en el `+++`.
    let mut pending_old_path: Option<PathBuf> = None;

    for line in normalized.lines() {
        // ¿Sigue el hunk consumiendo líneas?
        if hunk.is_some() && (remaining_old > 0 || remaining_new > 0) {
            let mut consumed = false;
            if is_meta_line(line) {
                // No consume contadores.
                consumed = true;
            } else if line.starts_with('+') {
                if remaining_new > 0 {
                    remaining_new -= 1;
                    consumed = true;
                }
            } else if line.starts_with('-') {
                if remaining_old > 0 {
                    remaining_old -= 1;
                    consumed = true;
                }
            } else if remaining_old > 0 && remaining_new > 0 {
                remaining_old -= 1;
                remaining_new -= 1;
                consumed = true;
            }
            if consumed {
                if let Some(active) = hunk.as_mut() {
                    active.lines.push(line.to_string());
                }
                continue;
            }
        }

        if line.starts_with("@@") {
            if let Some(pending) = hunk.take() {
                if let Some(section) = current.as_mut() {
                    section.hunks.push(pending);
                }
            }
            let (header, context) = split_hunk_header(line);
            let (old_count, new_count) = parse_header_counts(&header).unwrap_or((0, 0));
            remaining_old = old_count;
            remaining_new = new_count;
            hunk = Some(Hunk {
                header,
                context,
                lines: Vec::new(),
            });
            continue;
        }

        // Un `--- ` abre archivo nuevo solo si ya hay contenido previo en la
        // sección actual. El hunk activo aún no está en `section.hunks`, así
        // que también cuenta como contenido.
        let has_previous_content =
            hunk.is_some() || current.as_ref().is_some_and(|s| !s.hunks.is_empty());
        let starts_new_file = line.starts_with("diff --git")
            || (line.starts_with("--- ") && pending_old_path.is_none() && has_previous_content);

        if starts_new_file {
            if let Some(pending) = hunk.take() {
                if let Some(section) = current.as_mut() {
                    section.hunks.push(pending);
                }
            }
            if let Some(section) = current.take() {
                sections.push(section);
            }
            current = Some(FileSection {
                path: PathBuf::new(),
                preamble: Vec::new(),
                hunks: Vec::new(),
            });
            pending_old_path = None;
            remaining_old = 0;
            remaining_new = 0;
        } else if current.is_none() {
            current = Some(FileSection {
                path: PathBuf::new(),
                preamble: Vec::new(),
                hunks: Vec::new(),
            });
        }

        let section = current.as_mut().expect("current se crea arriba");

        if line.starts_with("--- ") {
            pending_old_path = Some(path_from_marker(line, "a/"));
            section.preamble.push(line.to_string());
            continue;
        }
        if line.starts_with("+++ ") {
            let new_path = path_from_marker(line, "b/");
            section.path = if new_path == Path::new("/dev/null") {
                pending_old_path.clone().unwrap_or(new_path)
            } else {
                new_path
            };
            pending_old_path = None;
            section.preamble.push(line.to_string());
            continue;
        }
        if section.path.as_os_str().is_empty() && line.starts_with("diff --git ") {
            if let Some(path) = path_from_git_header(line) {
                section.path = path;
            }
        }
        section.preamble.push(line.to_string());
    }

    if let Some(pending) = hunk.take() {
        if let Some(section) = current.as_mut() {
            section.hunks.push(pending);
        }
    }
    if let Some(section) = current.take() {
        sections.push(section);
    }

    sections.retain(|section| !section.path.as_os_str().is_empty());
    sections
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
    let mut rest = trimmed.trim_start_matches('@');
    if let Some(pos) = rest.find("@@") {
        let context = rest[pos + 2..].trim().to_string();
        rest = &rest[..pos];
        let _ = rest;
        return (trimmed.to_string(), context);
    }
    (trimmed.to_string(), String::new())
}

/// Extrae la ruta de una marca `--- a/x` / `+++ b/x`, recortando **un solo**
/// prefijo (`a/` o `b/`). Recortar en cascada convertía `b/a/x.rs` en `x.rs`.
fn path_from_marker(line: &str, prefix: &str) -> PathBuf {
    let raw = line
        .trim_start_matches("+++ ")
        .trim_start_matches("--- ")
        .trim();
    let raw = raw.split('\t').next().unwrap_or(raw);
    let raw = raw.strip_prefix(prefix).unwrap_or(raw);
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
    fn deleting_a_test_file_is_rejected() {
        // En un borrado el `+++` es `/dev/null`; la ruta real está en `---`.
        let patch = "\
diff --git a/tests/old.rs b/tests/old.rs
deleted file mode 100644
--- a/tests/old.rs
+++ /dev/null
@@ -1,2 +0,0 @@
-fn a() {}
-fn b() {}
";
        let outcome = refine(patch, &RefinePolicy::default());
        match outcome.decision {
            Decision::Rejected { reason } => {
                assert!(reason.contains("tests/old.rs"), "ruta perdida: {reason}")
            }
            other => panic!("borrar una prueba debe rechazarse, fue {other:?}"),
        }
    }

    #[test]
    fn deleting_a_source_file_keeps_its_path_and_scope() {
        let patch = "\
--- a/src/old.rs
+++ /dev/null
@@ -1,1 +0,0 @@
-fn a() {}
";
        let outcome = refine(patch, &RefinePolicy::with_scope(vec!["src/"]));
        assert_eq!(outcome.decision, Decision::Acceptable);
        assert_eq!(outcome.after.lines_removed, 1);
        assert!(
            outcome.refined.contains("src/old.rs"),
            "la ruta del borrado debe conservarse: {}",
            outcome.refined
        );
    }

    #[test]
    fn binary_file_section_is_preserved() {
        // Un binario no tiene hunks: descartarlo perdería el cambio en silencio.
        let patch = "\
diff --git a/assets/logo.png b/assets/logo.png
index 1111111..2222222 100644
Binary files a/assets/logo.png and b/assets/logo.png differ
";
        let outcome = refine(patch, &RefinePolicy::default());
        assert_eq!(outcome.decision, Decision::Acceptable);
        assert_eq!(outcome.after.files, 1, "el binario no debe desaparecer");
        assert!(outcome.refined.contains("assets/logo.png"));
    }

    #[test]
    fn marker_like_lines_inside_a_hunk_are_not_file_boundaries() {
        // Una línea eliminada `-- x` se serializa como `--- x`; una añadida
        // `++ y` como `+++ y`. No deben partir el hunk.
        let patch = "\
--- a/src/q.sql
+++ b/src/q.sql
@@ -1,3 +1,3 @@
--- comentario viejo
++ comentario nuevo
 select 1;
--drop
+--keep
";
        let sections = parse(patch);
        assert_eq!(
            sections.len(),
            1,
            "no debe haber dos archivos: {sections:?}"
        );
        assert_eq!(sections[0].hunks.len(), 1);
        let outcome = refine(patch, &RefinePolicy::default());
        assert_eq!(outcome.decision, Decision::Acceptable);
        assert_eq!(outcome.after.lines_added, 2);
        assert_eq!(outcome.after.lines_removed, 2);
    }

    #[test]
    fn stats_count_content_starting_with_plus_plus() {
        // Añadir `++i;` produce la línea `+++i;`, que no es una cabecera.
        let patch = "\
--- a/src/c.c
+++ b/src/c.c
@@ -1,1 +1,2 @@
 int i;
+++i;
";
        let stats = stats(patch);
        assert_eq!(stats.lines_added, 1, "`+++i;` es un cambio real");
    }

    #[test]
    fn empty_line_addition_is_a_change() {
        let patch = "\
--- a/src/lib.rs
+++ b/src/lib.rs
@@ -1,1 +1,2 @@
 a
+
";
        let outcome = refine(patch, &RefinePolicy::default());
        assert_eq!(outcome.decision, Decision::Acceptable);
        assert_eq!(outcome.after.lines_added, 1);
    }

    #[test]
    fn scope_rejects_parent_dir_escape() {
        let policy = RefinePolicy::with_scope(vec!["src/"]);
        assert!(!policy.in_scope(std::path::Path::new("src/../etc/passwd")));
        assert!(policy.in_scope(std::path::Path::new("src/lib.rs")));
    }

    #[test]
    fn scope_does_not_match_partial_directory_names() {
        let policy = RefinePolicy::with_scope(vec!["src"]);
        assert!(policy.in_scope(std::path::Path::new("src/lib.rs")));
        assert!(!policy.in_scope(std::path::Path::new("src2/lib.rs")));
    }

    #[test]
    fn marker_strips_only_one_prefix() {
        assert_eq!(
            path_from_marker("+++ b/a/x.rs", "b/"),
            PathBuf::from("a/x.rs")
        );
        assert_eq!(
            path_from_marker("--- a/b/y.rs", "a/"),
            PathBuf::from("b/y.rs")
        );
    }

    #[test]
    fn hunk_header_context_is_extracted() {
        let (_, context) = split_hunk_header("@@ -1,3 +1,4 @@ fn main() {");
        assert_eq!(context, "fn main() {");
        let (_, empty) = split_hunk_header("@@ -1,3 +1,4 @@");
        assert_eq!(empty, "");
    }

    #[test]
    fn multiple_hunks_in_one_file_are_all_kept() {
        let patch = "\
--- a/src/lib.rs
+++ b/src/lib.rs
@@ -1,1 +1,2 @@
 a
+b
@@ -10,1 +11,2 @@
 c
+d
";
        let outcome = refine(patch, &RefinePolicy::default());
        assert_eq!(outcome.after.files, 1);
        assert_eq!(outcome.after.hunks, 2);
        assert_eq!(outcome.after.lines_added, 2);
    }

    #[test]
    fn crlf_input_is_normalized() {
        let crlf = SAMPLE.replace('\n', "\r\n");
        let outcome = refine(&crlf, &RefinePolicy::default());
        assert!(!outcome.refined.contains('\r'));
        assert_eq!(outcome.after.total_changes, 3);
    }

    fn tiny_patch(added: usize) -> String {
        // La cabecera debe declarar `added` líneas nuevas además del contexto:
        // `parse` solo consume dentro de los contadores declarados.
        let mut patch = format!(
            "--- a/src/lib.rs\n+++ b/src/lib.rs\n@@ -1,1 +1,{} @@\n a\n",
            added + 1
        );
        for i in 0..added {
            patch.push_str(&format!("+line {i}\n"));
        }
        patch
    }

    #[test]
    fn pareto_rejects_incorrect_even_if_much_smaller() {
        let wrong = PatchCandidate::new(tiny_patch(1), false);
        let right = PatchCandidate::new(tiny_patch(10), true);
        assert!(pareto_dominates(&right, &wrong));
        assert!(!pareto_dominates(&wrong, &right));
        assert_eq!(select_pareto_best(&[wrong.clone(), right]), Some(1));
    }

    #[test]
    fn pareto_smaller_valid_dominates_larger_valid() {
        let small = PatchCandidate::new(tiny_patch(2), true);
        let large = PatchCandidate::new(tiny_patch(8), true);
        assert!(pareto_dominates(&small, &large));
        assert!(!pareto_dominates(&large, &small));
        assert_eq!(select_pareto_best(&[large, small]), Some(1));
        assert_eq!(select_pareto_best(&[]), None);
    }

    #[test]
    fn pareto_equal_metrics_tie_break_by_index() {
        let a = PatchCandidate::new(tiny_patch(2), true);
        let b = PatchCandidate::new(tiny_patch(2), true);
        assert!(!pareto_dominates(&a, &b));
        assert_eq!(select_pareto_best(&[a, b]), Some(0));
    }

    #[test]
    fn pareto_tradeoff_between_files_and_changes() {
        // 1 archivo pero 3 cambios vs 2 archivos y 2 cambios: ninguno domina.
        let one_file_big = PatchCandidate::new(
            "--- a/src/a.rs\n+++ b/src/a.rs\n@@ -1,1 +1,4 @@\n x\n+a\n+b\n+c\n",
            true,
        );
        let two_files_small = PatchCandidate::new(
            "--- a/src/a.rs\n+++ b/src/a.rs\n@@ -1,1 +1,2 @@\n x\n+a\n--- a/src/b.rs\n+++ b/src/b.rs\n@@ -1,1 +1,2 @@\n y\n+b\n",
            true,
        );
        assert!(!pareto_dominates(&one_file_big, &two_files_small));
        assert!(!pareto_dominates(&two_files_small, &one_file_big));
        // Frente Pareto con empate: gana el de menos cambios totales (2 < 3).
        assert_eq!(
            select_pareto_best(&[two_files_small, one_file_big]),
            Some(0)
        );
    }
}
