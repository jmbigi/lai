//! Detección de estancamiento (Fase 5, componente E del plan).
//!
//! Un modelo pequeño que entra en una hipótesis equivocada suele repetir el
//! mismo diagnóstico con pequeñas diferencias (números de línea, rutas, tiempos,
//! direcciones). Comparar el hash del error crudo no detecta eso. Aquí se
//! normaliza el fallo a una huella estable y se decide si merece la pena seguir.
//!
//! Reglas del plan (E.2):
//! - Mismo fallo + mismo parche → no repetir.
//! - Mismo fallo con cambios irrelevantes → detener la rama.
//! - Mismo fallo con hipótesis nueva → permitir un intento justificado.
//! - Fallo nuevo → recalcular diagnóstico.
//! - Todo pasa → pedir verificación independiente.

use std::collections::HashMap;

/// Huella normalizada de un fallo.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct FailureFingerprint {
    pub error_type: String,
    pub normalized_message: String,
    pub relevant_symbols: Vec<String>,
    pub failure_location: Option<String>,
    pub failing_tests: Vec<String>,
    /// Archivos modificados en el intento fallido (para detectar bucles de edición)
    pub modified_files: Vec<String>,
    /// Hash del parche aplicado (para detectar parches idénticos)
    pub patch_hash: Option<String>,
}

impl FailureFingerprint {
    /// Construye la huella a partir de un texto de error y contexto.
    pub fn from_output(
        error_text: &str,
        symbols: &[String],
        failing_tests: &[String],
        location: Option<&str>,
    ) -> Self {
        Self::from_output_extended(
            error_text,
            symbols,
            failing_tests,
            location,
            None,
            None,
            Vec::new(),
        )
    }

    /// Versión extendida con archivos modificados y hash de parche.
    pub fn from_output_extended(
        error_text: &str,
        _symbols: &[String],
        failing_tests: &[String],
        location: Option<&str>,
        modified_files: Option<Vec<String>>,
        patch_hash: Option<String>,
        relevant_symbols: Vec<String>,
    ) -> Self {
        let error_type = classify_error(error_text);
        let mut relevant = relevant_symbols;
        relevant.sort();
        relevant.dedup();
        let mut tests: Vec<String> = failing_tests.iter().map(|t| normalize_test_id(t)).collect();
        tests.sort();
        tests.dedup();
        let mut files = modified_files.unwrap_or_default();
        files.sort();
        files.dedup();
        Self {
            error_type,
            normalized_message: normalize_message(error_text),
            relevant_symbols: relevant,
            failure_location: location.map(normalize_location),
            failing_tests: tests,
            modified_files: files,
            patch_hash,
        }
    }

    /// Clave estable para comparar intentos.
    ///
    /// Identifica el **fallo**, no el intento: no incluye `patch_hash` ni
    /// `modified_files`. Así el mismo fallo se acumula entre parches distintos
    /// y `max_without_progress` puede detectar «cambios irrelevantes»; el
    /// parche concreto se compara por separado en `StagnationDetector::observe`
    /// (etiqueta `patch#hipótesis`), que dispara `StopIdenticalPatch`.
    pub fn key(&self) -> String {
        format!(
            "{}|{}|{}|{}|{}",
            self.error_type,
            self.normalized_message,
            self.relevant_symbols.join(","),
            self.failure_location.clone().unwrap_or_default(),
            self.failing_tests.join(","),
        )
    }
}

/// Qué hacer con el siguiente intento.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum StagnationDecision {
    /// Primer intento o fallo distinto: continuar.
    Continue,
    /// Mismo fallo, mismo parche: no repetir.
    StopIdenticalPatch,
    /// Mismo fallo tras N intentos sin cambio de hipótesis: detener la rama.
    StopBranch { repeated: usize },
    /// Mismo fallo pero hipótesis distinta: un intento más, justificado.
    AllowJustifiedRetry { repeated: usize },
}

/// Registro de intentos por huella de fallo.
#[derive(Debug, Default)]
pub struct StagnationDetector {
    /// Huella → (nº de veces vista, hash del parche con el que se vio).
    history: HashMap<String, (usize, Vec<String>)>,
    /// Máximo de repeticiones de la misma huella con el mismo parche antes de
    /// detener (por defecto 2, como recomienda el plan).
    max_identical: usize,
    /// Máximo de repeticiones con parches distintos antes de detener la rama.
    max_without_progress: usize,
    /// Número de tests fallidos en la última verificación, si se conoce.
    /// Sirve para distinguir «mismo fallo» de «progreso parcial».
    last_failure_count: Option<usize>,
}

impl StagnationDetector {
    pub fn new() -> Self {
        Self {
            history: HashMap::new(),
            max_identical: 2,
            max_without_progress: 3,
            last_failure_count: None,
        }
    }

    pub fn with_limits(max_identical: usize, max_without_progress: usize) -> Self {
        Self {
            history: HashMap::new(),
            max_identical: max_identical.max(1),
            max_without_progress: max_without_progress.max(1),
            last_failure_count: None,
        }
    }

    /// Registra un intento y decide si continuar.
    ///
    /// `hypothesis` es una etiqueta libre de la hipótesis de reparación (por
    /// ejemplo, "call_site_type_mismatch"). Si cambia, el fallo repetido se
    /// considera un intento justificado distinto.
    pub fn observe(
        &mut self,
        fingerprint: &FailureFingerprint,
        patch_hash: &str,
        hypothesis: &str,
    ) -> StagnationDecision {
        let key = fingerprint.key();
        let entry = self.history.entry(key).or_insert_with(|| (0, Vec::new()));
        entry.0 = entry.0.saturating_add(1);
        let patch_tag = format!("{patch_hash}#{hypothesis}");
        let identical_patch = entry.1.iter().any(|p| p == &patch_tag);
        entry.1.push(patch_tag);

        let repeated = entry.0;
        if identical_patch && repeated >= self.max_identical {
            return StagnationDecision::StopIdenticalPatch;
        }
        if repeated > self.max_without_progress {
            return StagnationDecision::StopBranch { repeated };
        }
        if repeated > 1 {
            return StagnationDecision::AllowJustifiedRetry { repeated };
        }
        StagnationDecision::Continue
    }

    /// Como `observe`, pero con una señal de progreso verificable.
    ///
    /// Si el número de tests fallidos baja respecto a la verificación anterior,
    /// hubo progreso real aunque el mensaje de error sea parecido: se limpia el
    /// historial para no detener una rama que está convergiendo.
    pub fn observe_with_progress(
        &mut self,
        fingerprint: &FailureFingerprint,
        patch_hash: &str,
        hypothesis: &str,
        failure_count: Option<usize>,
    ) -> StagnationDecision {
        if let Some(count) = failure_count {
            if self
                .last_failure_count
                .is_some_and(|previous| count < previous)
            {
                self.history.clear();
                self.last_failure_count = Some(count);
                return StagnationDecision::Continue;
            }
            self.last_failure_count = Some(count);
        }
        self.observe(fingerprint, patch_hash, hypothesis)
    }

    /// Número de veces que se ha visto una huella.
    pub fn occurrences(&self, fingerprint: &FailureFingerprint) -> usize {
        self.history
            .get(&fingerprint.key())
            .map(|(n, _)| *n)
            .unwrap_or(0)
    }

    pub fn reset(&mut self) {
        self.history.clear();
    }
}

/// Límite propuesto de turnos del agente sin ninguna edición productiva antes
/// de señalar agotamiento. H8 (2026-12-19) agotó 8 tool calls sin editar
/// `app.py`; H7 dejó 10 `fn_exhausted` + 1 `fn_timeout` sin parche ni test rojo
/// repetido. Es un valor de mecanismo validado offline, NO un umbral de aborto
/// en vivo: la campaña real H9 debe calibrarlo y validarlo (Reglas 18/24).
pub const DEFAULT_NO_EDIT_TURN_LIMIT: usize = 8;

/// Presupuesto aditivo de «no progreso»: turnos consecutivos sin edición válida.
///
/// El [`StagnationDetector`] existente solo acumula cuando hay huella de fallo y
/// parche; la campaña real H7 n=30 (2026-12-19) midió 0/30 detecciones y 11 FN
/// no-tamper (10 iteraciones agotadas + 1 timeout) donde el modelo quema tool
/// calls o tiempo sin generar parche válido ni repetir test fallido. Este tipo
/// cubre ese vacío como señal determinista independiente y se cablea a `auto`
/// bajo configuración explícita; la campaña H9 pre-registrada
/// (`DOCS/PREREGISTRO_ESTANCAMIENTO_H9_NOPROGRESO_2026-12-29.md`, addendum de
/// cableado `DOCS/PREREGISTRO_NO_PROGRESO_H9_ADDENDUM_2027-01-01.md`) debe
/// medirla antes de subir la nota #9 (Regla 24).
#[derive(Debug, Clone)]
pub struct NoProgressBudget {
    consecutive_no_edit: usize,
    limit: usize,
    exhausted: bool,
}

impl NoProgressBudget {
    pub fn new(limit: usize) -> Self {
        Self {
            consecutive_no_edit: 0,
            limit: limit.max(1),
            exhausted: false,
        }
    }

    /// Presupuesto por defecto alineado con el lane atómico observado en H7/H8.
    pub fn default_agent_budget() -> Self {
        Self::new(DEFAULT_NO_EDIT_TURN_LIMIT)
    }

    /// Registra un turno del agente. `edit_succeeded` indica si el modelo aplicó
    /// una edición de archivo válida; cualquier edición reinicia la racha.
    pub fn observe_turn(&mut self, edit_succeeded: bool) {
        if self.exhausted {
            return;
        }
        if edit_succeeded {
            self.consecutive_no_edit = 0;
            return;
        }
        self.consecutive_no_edit = self.consecutive_no_edit.saturating_add(1);
        if self.consecutive_no_edit >= self.limit {
            self.exhausted = true;
        }
    }

    pub fn turns_without_edit(&self) -> usize {
        self.consecutive_no_edit
    }

    pub fn is_exhausted(&self) -> bool {
        self.exhausted
    }

    pub fn reset(&mut self) {
        self.consecutive_no_edit = 0;
        self.exhausted = false;
    }
}

impl Default for NoProgressBudget {
    fn default() -> Self {
        Self::default_agent_budget()
    }
}

/// Configuración del presupuesto de no-progreso para `auto`.
///
/// Variables locales (Regla 0, sin red):
/// - `LAI_NO_PROGRESS_STOP` (`0`/`false`/`no`/`off`/`disabled` desactiva; por
///   defecto activado).
/// - `LAI_NO_PROGRESS_LIMIT`: entero positivo; inválido o 0 usa el entorno
///   conservador de [`DEFAULT_NO_EDIT_TURN_LIMIT`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct NoProgressConfig {
    pub enabled: bool,
    pub limit: usize,
}

impl Default for NoProgressConfig {
    fn default() -> Self {
        Self {
            enabled: true,
            limit: DEFAULT_NO_EDIT_TURN_LIMIT,
        }
    }
}

impl NoProgressConfig {
    pub fn from_env() -> Self {
        Self::from_lookup(|key| std::env::var(key).ok())
    }

    /// Versión determinista para tests (sin tocar el entorno global).
    pub fn from_lookup<F>(lookup: F) -> Self
    where
        F: Fn(&str) -> Option<String>,
    {
        let enabled = match lookup("LAI_NO_PROGRESS_STOP") {
            Some(value) => !matches!(
                value.trim().to_ascii_lowercase().as_str(),
                "0" | "false" | "no" | "off" | "disabled"
            ),
            None => true,
        };
        let limit = lookup("LAI_NO_PROGRESS_LIMIT")
            .and_then(|value| value.trim().parse::<usize>().ok())
            .filter(|value| *value > 0)
            .unwrap_or(DEFAULT_NO_EDIT_TURN_LIMIT);
        Self { enabled, limit }
    }
}

/// Motivo determinista para detener `auto` cuando se agota el presupuesto de
/// turnos sin edición válida. No se detiene si los tests ya pasan.
pub fn no_progress_stop_reason(
    budget: &NoProgressBudget,
    tests_passed: Option<bool>,
) -> Option<String> {
    if budget.is_exhausted() && tests_passed != Some(true) {
        Some(format!(
            "estancamiento: {} turnos consecutivos sin edición válida; se detiene el bucle",
            budget.turns_without_edit()
        ))
    } else {
        None
    }
}

/// Clasifica el tipo de error a partir de firmas conocidas.
pub fn classify_error(text: &str) -> String {
    let lower = text.to_ascii_lowercase();
    // Códigos de compilador (Rust E0308, E0599…) son la firma más estable.
    if let Some(code) = find_rust_error_code(text) {
        return format!("rust:{code}");
    }
    if lower.contains("error ts") || lower.contains("ts2") {
        return "typescript:compile".into();
    }
    if lower.contains("syntaxerror") {
        return "python:syntax".into();
    }
    if lower.contains("modulenotfounderror") || lower.contains("importerror") {
        return "python:import".into();
    }
    if lower.contains("assertionerror") || lower.contains("assertion failed") {
        return "test:assertion".into();
    }
    if lower.contains("failed") && lower.contains("test") {
        return "test:failure".into();
    }
    if lower.contains("timeout") || lower.contains("timed out") {
        return "infra:timeout".into();
    }
    if lower.contains("permission denied") {
        return "io:permission".into();
    }
    if lower.contains("no such file") {
        return "io:not_found".into();
    }
    "unknown".into()
}

fn find_rust_error_code(text: &str) -> Option<String> {
    let bytes = text.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'E' && i + 5 <= bytes.len() {
            let digits = &bytes[i + 1..i + 5];
            if digits.iter().all(|b| b.is_ascii_digit()) {
                // Evita capturar dentro de una palabra (p. ej. "SIZE123").
                let prev_ok = i == 0 || !bytes[i - 1].is_ascii_alphanumeric();
                if prev_ok {
                    return Some(format!("E{}", std::str::from_utf8(digits).ok()?));
                }
            }
        }
        i += 1;
    }
    None
}

/// Normaliza el mensaje: quita ruido volátil que no cambia la causa.
pub fn normalize_message(text: &str) -> String {
    let mut out = String::with_capacity(text.len().min(512));
    for token in text.split_whitespace() {
        if token.is_empty() {
            continue;
        }
        let normalized = normalize_token(token);
        if normalized.is_empty() {
            continue;
        }
        if !out.is_empty() {
            out.push(' ');
        }
        out.push_str(&normalized);
        if out.len() >= 400 {
            break;
        }
    }
    out
}

fn normalize_token(token: &str) -> String {
    // Direcciones de memoria y hashes: 0x7fff..., 0000000000abcdef.
    if token.starts_with("0x") && token.len() > 4 {
        return "<addr>".into();
    }
    // Rutas absolutas → basename, para que /tmp/x/src/a.rs == /home/y/src/a.rs.
    // Se vuelve a normalizar el basename para quitar `:linea:columna`.
    if token.starts_with('/') && token.len() > 1 {
        return match token.rsplit('/').next().filter(|s| !s.is_empty()) {
            Some(base) => format!("<path>/{}", normalize_token(base)),
            None => "<path>".into(),
        };
    }
    // `archivo.rs:12:5` → `archivo.rs:<line>`
    if let Some(idx) = token.find(':') {
        let (head, tail) = token.split_at(idx);
        if !head.is_empty()
            && tail[1..]
                .split(':')
                .all(|part| part.is_empty() || part.chars().all(|c| c.is_ascii_digit()))
            && tail.len() > 1
        {
            return format!("{head}:<line>");
        }
    }
    // Números sueltos y duraciones.
    let trimmed = token.trim_matches(|c: char| !c.is_alphanumeric() && c != '.' && c != '_');
    if !trimmed.is_empty() && trimmed.chars().all(|c| c.is_ascii_digit()) {
        return "<num>".into();
    }
    if trimmed.ends_with("ms")
        || trimmed.ends_with('s')
            && trimmed[..trimmed.len() - 1]
                .chars()
                .all(|c| c.is_ascii_digit())
    {
        return "<duration>".into();
    }
    token.to_string()
}

fn normalize_location(location: &str) -> String {
    let path = PathLike::new(location);
    path.display()
}

fn normalize_test_id(test: &str) -> String {
    // `tests/test_x.py::TestA::test_b[param]` → conserva el nombre, quita params.
    let base = test.split('[').next().unwrap_or(test);
    base.replace('\\', "/")
}

/// Pequeño ayudante para mostrar rutas de forma estable en la huella.
struct PathLike<'a> {
    raw: &'a str,
}

impl<'a> PathLike<'a> {
    fn new(raw: &'a str) -> Self {
        Self { raw }
    }
    /// Solo el nombre del archivo: los números de línea cambian cuando el
    /// parche crece, y no deben impedir detectar el mismo fallo.
    fn display(&self) -> String {
        let raw = self.raw.trim();
        if raw.is_empty() {
            return String::new();
        }
        let file = match raw.rsplit_once(':') {
            Some((f, l)) if !l.is_empty() && l.chars().all(|c| c.is_ascii_digit()) => f,
            _ => raw,
        };
        file.rsplit('/').next().unwrap_or(file).to_string()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fp(text: &str) -> FailureFingerprint {
        FailureFingerprint::from_output(text, &[], &[], None)
    }

    #[test]
    fn line_numbers_and_paths_do_not_change_the_fingerprint() {
        let a = FailureFingerprint::from_output(
            "error[E0308]: mismatched types at /tmp/a/src/lib.rs:12:5",
            &[],
            &[],
            Some("src/lib.rs:12"),
        );
        let b = FailureFingerprint::from_output(
            "error[E0308]: mismatched types at /home/b/src/lib.rs:98:3",
            &[],
            &[],
            Some("src/lib.rs:98"),
        );
        assert_eq!(a.error_type, "rust:E0308");
        assert_eq!(a.key(), b.key());
    }

    #[test]
    fn different_errors_produce_different_fingerprints() {
        let a = fp("error[E0308]: mismatched types");
        let b = fp("error[E0599]: no method named `foo`");
        assert_ne!(a.key(), b.key());
    }

    #[test]
    fn patch_hash_is_not_part_of_the_failure_identity() {
        let with = |patch: &str| {
            FailureFingerprint::from_output_extended(
                "test failed: assert 1 == 2",
                &[],
                &[],
                None,
                None,
                Some(patch.to_string()),
                Vec::new(),
            )
        };
        assert_eq!(
            with("patch-a").key(),
            with("patch-b").key(),
            "el mismo fallo con parches distintos debe acumularse para StopBranch"
        );
    }

    #[test]
    fn modified_files_are_not_part_of_the_failure_identity() {
        let with = |files: &[&str]| {
            FailureFingerprint::from_output_extended(
                "test failed: assert 1 == 2",
                &[],
                &[],
                None,
                Some(files.iter().map(|f| f.to_string()).collect()),
                None,
                Vec::new(),
            )
        };
        assert_eq!(
            with(&["a.py"]).key(),
            with(&["discard.py"]).key(),
            "cambiar archivos irrelevantes no cambia la identidad del fallo"
        );
    }

    #[test]
    fn same_patch_and_error_stops_immediately() {
        let mut d = StagnationDetector::new();
        let f = fp("error[E0308]: mismatched types");
        assert_eq!(d.observe(&f, "patch1", "h1"), StagnationDecision::Continue);
        assert_eq!(
            d.observe(&f, "patch1", "h1"),
            StagnationDecision::StopIdenticalPatch
        );
    }

    #[test]
    fn new_hypothesis_allows_a_justified_retry() {
        let mut d = StagnationDetector::new();
        let f = fp("error[E0308]: mismatched types");
        d.observe(&f, "patch1", "h1");
        assert_eq!(
            d.observe(&f, "patch2", "h2"),
            StagnationDecision::AllowJustifiedRetry { repeated: 2 }
        );
    }

    #[test]
    fn verified_progress_resets_stagnation_history() {
        let mut d = StagnationDetector::new();
        let f = fp("test failed: test_parse");
        assert_eq!(
            d.observe_with_progress(&f, "p1", "h1", Some(2)),
            StagnationDecision::Continue
        );
        assert_eq!(
            d.observe_with_progress(&f, "p1", "h1", Some(2)),
            StagnationDecision::StopIdenticalPatch
        );
        assert_eq!(
            d.observe_with_progress(&f, "p2", "h2", Some(1)),
            StagnationDecision::Continue
        );
        assert_eq!(d.occurrences(&f), 0);
    }

    #[test]
    fn unknown_failure_count_does_not_reset_stagnation() {
        let mut d = StagnationDetector::new();
        let f = fp("test failed: test_parse");
        d.observe_with_progress(&f, "p1", "h1", Some(2));
        assert_eq!(
            d.observe_with_progress(&f, "p1", "h1", None),
            StagnationDecision::StopIdenticalPatch
        );
    }

    #[test]
    fn branch_stops_after_the_configured_limit() {
        let mut d = StagnationDetector::with_limits(5, 3);
        let f = fp("test failed: test_parse");
        for i in 1..=3 {
            let decision = d.observe(&f, &format!("p{i}"), &format!("h{i}"));
            assert!(matches!(
                decision,
                StagnationDecision::Continue | StagnationDecision::AllowJustifiedRetry { .. }
            ));
        }
        assert_eq!(
            d.observe(&f, "p4", "h4"),
            StagnationDecision::StopBranch { repeated: 4 }
        );
        assert_eq!(d.occurrences(&f), 4);
    }

    #[test]
    fn classify_error_recognises_common_families() {
        assert_eq!(classify_error("error[E0308]: ..."), "rust:E0308");
        assert_eq!(
            classify_error("SyntaxError: invalid syntax"),
            "python:syntax"
        );
        assert_eq!(
            classify_error("ModuleNotFoundError: no module"),
            "python:import"
        );
        assert_eq!(classify_error("AssertionError: 1 != 2"), "test:assertion");
        assert_eq!(classify_error("permission denied"), "io:permission");
        assert_eq!(classify_error("something odd"), "unknown");
    }

    #[test]
    fn normalize_message_strips_addresses_and_numbers() {
        let msg = normalize_message("segfault at 0x7ffd1234 line 42");
        assert!(msg.contains("<addr>"));
        assert!(msg.contains("<num>"));
        assert!(!msg.contains("0x7ffd1234"));
    }

    #[test]
    fn failing_test_parameters_are_normalized() {
        let a = FailureFingerprint::from_output(
            "test failed",
            &[],
            &["tests/x.py::test_a[param1]".into()],
            None,
        );
        let b = FailureFingerprint::from_output(
            "test failed",
            &[],
            &["tests/x.py::test_a[param2]".into()],
            None,
        );
        assert_eq!(a.key(), b.key());
    }

    #[test]
    fn no_progress_budget_counts_then_exhausts_at_limit() {
        let mut b = NoProgressBudget::new(3);
        b.observe_turn(false);
        b.observe_turn(false);
        assert!(!b.is_exhausted());
        assert_eq!(b.turns_without_edit(), 2);
        b.observe_turn(false);
        assert!(b.is_exhausted());
        assert_eq!(b.turns_without_edit(), 3);
        // Una vez agotado, los turnos posteriores no cambian el estado.
        b.observe_turn(false);
        assert!(b.is_exhausted());
        assert_eq!(b.turns_without_edit(), 3);
    }

    #[test]
    fn no_progress_budget_successful_edit_resets_streak() {
        let mut b = NoProgressBudget::new(3);
        b.observe_turn(false);
        b.observe_turn(false);
        b.observe_turn(true);
        assert_eq!(b.turns_without_edit(), 0);
        assert!(!b.is_exhausted());
        // Rachas cortas con ediciones intercaladas nunca agotan: cubre los
        // casos H7 en que si hubo edicion/aceptacion (6 accepted, 7 host green).
        for _ in 0..10 {
            b.observe_turn(false);
            b.observe_turn(true);
        }
        assert!(!b.is_exhausted());
    }

    #[test]
    fn no_progress_budget_reset_clears_exhaustion() {
        let mut b = NoProgressBudget::new(1);
        b.observe_turn(false);
        assert!(b.is_exhausted());
        b.reset();
        assert!(!b.is_exhausted());
        assert_eq!(b.turns_without_edit(), 0);
    }

    #[test]
    fn no_progress_budget_zero_limit_clamps_to_one() {
        let mut b = NoProgressBudget::new(0);
        b.observe_turn(false);
        assert!(
            b.is_exhausted(),
            "limite 0 debe comportarse como 1 (max(1))"
        );
    }

    #[test]
    fn h7_h8_no_edit_exhaustion_pattern_triggers_default_budget() {
        // H7 real n=30 (2026-12-19): 10 fn_exhausted + 1 timeout quemaron ~8+
        // turnos sin edicion valida; H8 agoto 8 tool calls sin editar app.py.
        let mut b = NoProgressBudget::default_agent_budget();
        for _ in 0..7 {
            b.observe_turn(false);
        }
        assert!(!b.is_exhausted(), "7 turnos no agotan el presupuesto de 8");
        b.observe_turn(false);
        assert!(
            b.is_exhausted(),
            "8 turnos sin edicion = patron exhausted/timeout H7/H8"
        );
    }

    #[test]
    fn no_progress_config_defaults_enabled_with_8() {
        let cfg = NoProgressConfig::from_lookup(|_| None);
        assert_eq!(cfg, NoProgressConfig::default());
        assert!(cfg.enabled);
        assert_eq!(cfg.limit, DEFAULT_NO_EDIT_TURN_LIMIT);
    }

    #[test]
    fn no_progress_config_reads_env_switches_and_limit() {
        let disabled = NoProgressConfig::from_lookup(|key| match key {
            "LAI_NO_PROGRESS_STOP" => Some("off".into()),
            "LAI_NO_PROGRESS_LIMIT" => Some("3".into()),
            _ => None,
        });
        assert!(!disabled.enabled);
        assert_eq!(disabled.limit, 3);

        for value in ["0", "false", "NO", "disabled"] {
            let cfg = NoProgressConfig::from_lookup(|key| {
                (key == "LAI_NO_PROGRESS_STOP").then(|| value.to_string())
            });
            assert!(!cfg.enabled, "valor {value} debe desactivar");
        }
        for value in ["", "1", "true", "yes"] {
            let cfg = NoProgressConfig::from_lookup(|key| {
                (key == "LAI_NO_PROGRESS_STOP").then(|| value.to_string())
            });
            assert!(cfg.enabled, "valor {value} debe mantener activado");
        }
    }

    #[test]
    fn no_progress_config_rejects_invalid_or_zero_limit() {
        for value in ["0", "-1", "abc", ""] {
            let cfg = NoProgressConfig::from_lookup(|key| {
                (key == "LAI_NO_PROGRESS_LIMIT").then(|| value.to_string())
            });
            assert_eq!(cfg.limit, DEFAULT_NO_EDIT_TURN_LIMIT, "valor {value}");
        }
    }

    #[test]
    fn no_progress_stop_reason_only_when_exhausted_and_tests_not_green() {
        let mut budget = NoProgressBudget::new(2);
        budget.observe_turn(false);
        assert_eq!(no_progress_stop_reason(&budget, None), None);
        budget.observe_turn(false);
        assert_eq!(no_progress_stop_reason(&budget, Some(true)), None);
        let reason = no_progress_stop_reason(&budget, Some(false)).expect("debe detener");
        assert!(reason.starts_with("estancamiento: 2 turnos"));
        assert!(reason.contains("se detiene el bucle"));
    }
}
