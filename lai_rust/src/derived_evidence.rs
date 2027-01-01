//! Evidencia derivada de resultados de comandos.
//!
//! Inspirado (reimplementación limpia, sin copiar código) en el contrato
//! `SandboxResult` de DeepPilotWin (`autonomy/autonomy_engine.py`): el éxito
//! (`ok`) no es un campo que el llamador pueda fijar a mano; se deriva del
//! código de salida y del estado de timeout, y la salida se acota para no
//! arrastrar logs enormes al contexto (Regla 14).
//!
//! Regla de sonidez local: `ok()` es verdadero si y solo si el comando terminó
//! por sí mismo con código 0. Un timeout nunca es éxito, aunque el proceso
//! alcanzase a devolver 0 justo antes de ser matado.

use std::process::Output;

/// Límite de bytes conservados del final de stdout (64 KiB).
pub const MAX_STDOUT_BYTES: usize = 64 * 1024;
/// Límite de bytes conservados del final de stderr (16 KiB).
pub const MAX_STDERR_BYTES: usize = 16 * 1024;

/// Resultado de un comando con `ok` derivado y salidas acotadas por la cola.
///
/// El campo `ok` es privado y solo se calcula en los constructores; no existe
/// un setter ni deserialización que permita declarar éxito sin evidencia.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DerivedCommandOutcome {
    exit_code: Option<i32>,
    timed_out: bool,
    ok: bool,
    stdout_tail: String,
    stderr_tail: String,
    stdout_truncated: bool,
    stderr_truncated: bool,
}

impl DerivedCommandOutcome {
    /// Construye el resultado a partir de hechos observados del proceso.
    pub fn from_parts(exit_code: Option<i32>, timed_out: bool, stdout: &str, stderr: &str) -> Self {
        let (stdout_tail, stdout_truncated) = tail_bytes(stdout, MAX_STDOUT_BYTES);
        let (stderr_tail, stderr_truncated) = tail_bytes(stderr, MAX_STDERR_BYTES);
        let ok = !timed_out && exit_code == Some(0);
        Self {
            exit_code,
            timed_out,
            ok,
            stdout_tail,
            stderr_tail,
            stdout_truncated,
            stderr_truncated,
        }
    }

    /// Deriva el resultado de la salida de `std::process::Command`.
    ///
    /// `Output` no distingue timeout: si el llamador usó un runner acotado y
    /// este devolvió `Output`, el proceso terminó dentro del límite.
    pub fn from_output(output: &Output) -> Self {
        let stdout = String::from_utf8_lossy(&output.stdout);
        let stderr = String::from_utf8_lossy(&output.stderr);
        Self::from_parts(output.status.code(), false, &stdout, &stderr)
    }

    /// Éxito derivado: terminado sin timeout y con código de salida 0.
    pub fn ok(&self) -> bool {
        self.ok
    }

    pub fn exit_code(&self) -> Option<i32> {
        self.exit_code
    }

    pub fn timed_out(&self) -> bool {
        self.timed_out
    }

    pub fn stdout_tail(&self) -> &str {
        &self.stdout_tail
    }

    pub fn stderr_tail(&self) -> &str {
        &self.stderr_tail
    }

    pub fn stdout_truncated(&self) -> bool {
        self.stdout_truncated
    }

    pub fn stderr_truncated(&self) -> bool {
        self.stderr_truncated
    }

    /// Texto combinado acotado (stdout y stderr) para diagnóstico o feedback.
    pub fn combined_tail(&self) -> String {
        let mut text = self.stdout_tail.clone();
        text.push_str(&self.stderr_tail);
        text
    }
}

/// Conserva los últimos `max_bytes` bytes sin cortar un carácter UTF-8.
fn tail_bytes(text: &str, max_bytes: usize) -> (String, bool) {
    if text.len() <= max_bytes {
        return (text.to_string(), false);
    }
    let mut start = text.len() - max_bytes;
    while start < text.len() && !text.is_char_boundary(start) {
        start += 1;
    }
    (text[start..].to_string(), true)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::process::Command;

    #[test]
    fn exit_zero_without_timeout_is_ok() {
        let outcome = DerivedCommandOutcome::from_parts(Some(0), false, "ok\n", "");
        assert!(outcome.ok());
        assert_eq!(outcome.exit_code(), Some(0));
        assert!(!outcome.timed_out());
    }

    #[test]
    fn nonzero_exit_is_not_ok() {
        let outcome = DerivedCommandOutcome::from_parts(Some(2), false, "", "boom");
        assert!(!outcome.ok());
        assert_eq!(outcome.stderr_tail(), "boom");
    }

    #[test]
    fn timeout_is_never_ok_even_with_exit_zero() {
        let outcome = DerivedCommandOutcome::from_parts(Some(0), true, "ok", "");
        assert!(!outcome.ok());
        assert!(outcome.timed_out());
    }

    #[test]
    fn missing_exit_code_is_not_ok() {
        let outcome = DerivedCommandOutcome::from_parts(None, false, "signal", "");
        assert!(!outcome.ok());
    }

    #[test]
    fn long_outputs_keep_the_tail_and_flag_truncation() {
        let stdout = format!("HEAD{}TAIL", "x".repeat(MAX_STDOUT_BYTES + 100));
        let stderr = format!("{}ERR", "y".repeat(MAX_STDERR_BYTES + 10));
        let outcome = DerivedCommandOutcome::from_parts(Some(0), false, &stdout, &stderr);
        assert!(outcome.stdout_truncated());
        assert!(outcome.stderr_truncated());
        assert!(outcome.stdout_tail().len() <= MAX_STDOUT_BYTES);
        assert!(outcome.stderr_tail().len() <= MAX_STDERR_BYTES);
        assert!(outcome.stdout_tail().ends_with("TAIL"));
        assert!(!outcome.stdout_tail().contains("HEAD"));
        assert!(outcome.stderr_tail().ends_with("ERR"));
    }

    #[test]
    fn truncation_respects_utf8_boundaries() {
        let text = format!("{}éé", "a".repeat(10));
        let (tail, truncated) = tail_bytes(&text, 3);
        assert!(truncated);
        assert!(tail.chars().all(|c| c == 'é'));
        assert!(tail.len() <= 3);
    }

    #[test]
    fn short_output_is_not_truncated() {
        let outcome = DerivedCommandOutcome::from_parts(Some(0), false, "abc", "def");
        assert!(!outcome.stdout_truncated());
        assert!(!outcome.stderr_truncated());
        assert_eq!(outcome.combined_tail(), "abcdef");
    }

    #[test]
    fn from_output_derives_from_real_exit_status() {
        let success = if cfg!(windows) {
            Command::new("cmd").args(["/C", "exit 0"]).output()
        } else {
            Command::new("sh").args(["-c", "exit 0"]).output()
        }
        .expect("run success command");
        let failure = if cfg!(windows) {
            Command::new("cmd").args(["/C", "exit 1"]).output()
        } else {
            Command::new("sh").args(["-c", "exit 1"]).output()
        }
        .expect("run failure command");
        assert!(DerivedCommandOutcome::from_output(&success).ok());
        let failed = DerivedCommandOutcome::from_output(&failure);
        assert!(!failed.ok());
        assert_eq!(failed.exit_code(), Some(1));
    }
}
