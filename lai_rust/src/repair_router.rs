//! Router de verificación → reparación.
//!
//! `VerificationEngine` produce un veredicto y resultados por nivel; hasta ahora
//! `cmd_verify` y `plan execute` se detenían ahí. Este módulo clasifica cada
//! fallo en una categoría determinista y propone la estrategia de reparación
//! ya existente en `repair_engine::RepairStrategy`, con un hash estable del
//! error para agrupar fallos idénticos entre intentos.
//!
//! Además, implementa la lógica de **Refine Remainder Avanzado** (Roadmap P1/P2 #11):
//! - Clasificación de errores por categoría (sintaxis, tipos, lógica, dependencias)
//! - Selección de estrategia de reintento (retry, fallback model, human-in-the-loop)
//! - Cache de intentos fallidos por fingerprint de error
//! - Clasificación de errores para replanificación inteligente
//!
//! No aplica cambios por sí solo: es la señal que un bucle de reparación
//! (humano o automático) puede consumir. Así no se simula una reparación que
//! no se ha ejecutado.

use crate::planner::VerificationLevel;
use crate::repair_engine::RepairStrategy;
use crate::verification_engine::{VerificationReport, VerificationVerdict};
use once_cell::sync::Lazy;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::collections::HashMap;
use std::sync::Mutex;

/// Tipo de error más granular para clasificación precisa.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ErrorCategory {
    Syntax,
    TypeError,
    LogicError,
    DependencyError,
    RuntimeError,
    SecurityVulnerability,
    PerformanceIssue,
    StyleError,
    Unknown,
}

impl std::fmt::Display for ErrorCategory {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let name = match self {
            ErrorCategory::Syntax => "SyntaxError",
            ErrorCategory::TypeError => "TypeError",
            ErrorCategory::LogicError => "LogicError",
            ErrorCategory::DependencyError => "DependencyError",
            ErrorCategory::RuntimeError => "RuntimeError",
            ErrorCategory::SecurityVulnerability => "SecurityVulnerability",
            ErrorCategory::PerformanceIssue => "PerformanceIssue",
            ErrorCategory::StyleError => "StyleError",
            ErrorCategory::Unknown => "Unknown",
        };
        f.write_str(name)
    }
}

/// Estrategia de reintento para un fallo específico.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum RetryStrategy {
    /// Reintentar con el mismo modelo y parámetros ajustados
    Retry,
    /// Cambiar a modelo fallback (más grande o diferente)
    FallbackModel,
    /// Requiere intervención humana
    HumanInTheLoop,
    /// No reintentar, marcar como no recuperable
    Abort,
}

/// Cache de intentos fallidos por fingerprint de error.
#[derive(Debug, Default)]
pub struct FailureCache {
    attempts: Mutex<HashMap<String, u32>>,
}

impl FailureCache {
    /// Incrementa el contador para un fingerprint y devuelve el conteo actual.
    pub fn record_failure(&self, fingerprint: &str) -> u32 {
        let mut attempts = self.attempts.lock().unwrap();
        let count = attempts.entry(fingerprint.to_string()).or_insert(0);
        *count += 1;
        *count
    }

    /// Obtiene el número de intentos previos para un fingerprint.
    pub fn get_attempts(&self, fingerprint: &str) -> u32 {
        self.attempts
            .lock()
            .unwrap()
            .get(fingerprint)
            .copied()
            .unwrap_or(0)
    }

    /// Verifica si se ha superado el límite de reintentos para un fingerprint.
    pub fn is_exhausted(&self, fingerprint: &str, max_retries: u32) -> bool {
        self.get_attempts(fingerprint) >= max_retries
    }
}

/// Fallo clasificado de un nivel de verificación con capacidades avanzadas.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FailureSignal {
    pub level: VerificationLevel,
    pub category: ErrorCategory,
    pub severity: String,
    /// El fallo cuenta para el veredicto acotado.
    pub in_scope: bool,
    pub strategy: RepairStrategy,
    /// SHA-256 truncado del detalle normalizado, para deduplicar intentos.
    pub error_hash: String,
    pub detail: String,
    /// Número de intentos previos para este fingerprint.
    pub attempt_count: u32,
    /// Estrategia de reintento recomendada.
    pub retry_strategy: RetryStrategy,
}

impl FailureSignal {
    pub fn summary(&self) -> String {
        format!(
            "[{}] {} ({}, {}): {} → {:?} (hash {})",
            self.severity,
            self.level.name(),
            self.category,
            if self.in_scope { "in-scope" } else { "gap" },
            self.detail.lines().next().unwrap_or(""),
            self.strategy,
            self.error_hash
        )
    }
}

fn classify_level(level: VerificationLevel) -> (&'static str, &'static str, RepairStrategy) {
    match level {
        VerificationLevel::Syntax => ("SyntaxError", "Critical", RepairStrategy::ApplySuggestedFix),
        VerificationLevel::Lint => ("StyleError", "Medium", RepairStrategy::AutoFixTool),
        VerificationLevel::TypeCheck => {
            ("TypeError", "Critical", RepairStrategy::ApplySuggestedFix)
        }
        VerificationLevel::UnitTests
        | VerificationLevel::IntegrationTests
        | VerificationLevel::RegressionTests
        | VerificationLevel::SemanticValidation => {
            ("LogicError", "High", RepairStrategy::RegenerateFromSpec)
        }
        VerificationLevel::SecurityScan => (
            "SecurityVulnerability",
            "Critical",
            RepairStrategy::RestoreCheckpoint,
        ),
        VerificationLevel::Performance => (
            "PerformanceIssue",
            "Medium",
            RepairStrategy::RegenerateFromSpec,
        ),
        VerificationLevel::Formal => (
            "FormalProofError",
            "Critical",
            RepairStrategy::RegenerateFromSpec,
        ),
        VerificationLevel::ModelKind => (
            "ModelKindUnsupported",
            "High",
            RepairStrategy::RegenerateFromSpec,
        ),
    }
}

fn error_hash(level: VerificationLevel, detail: &str) -> String {
    let mut hasher = Sha256::new();
    hasher.update(level.name().as_bytes());
    hasher.update(b"\0");
    // Normaliza espacios para que el mismo error con distinto formato agrupe.
    let normalized = detail.split_whitespace().collect::<Vec<_>>().join(" ");
    hasher.update(normalized.as_bytes());
    format!("{:x}", hasher.finalize())[..16].to_string()
}

/// Cache global para tracking de intentos fallidos.
static GLOBAL_FAILURE_CACHE: Lazy<FailureCache> = Lazy::new(FailureCache::default);

/// Determina la estrategia de reintento basada en la categoría del error y el número de intentos.
fn determine_retry_strategy(category: &ErrorCategory, attempt_count: u32) -> RetryStrategy {
    match category {
        ErrorCategory::Syntax | ErrorCategory::StyleError => {
            // Errores de sintaxis/estilo: reintentar una vez, luego fallback
            if attempt_count == 0 {
                RetryStrategy::Retry
            } else {
                RetryStrategy::FallbackModel
            }
        }
        ErrorCategory::TypeError => {
            // Errores de tipos: reintentar una vez, luego fallback
            if attempt_count == 0 {
                RetryStrategy::Retry
            } else {
                RetryStrategy::FallbackModel
            }
        }
        ErrorCategory::LogicError => {
            // Errores lógicos: reintentar una vez, luego fallback, luego humano
            match attempt_count {
                0 => RetryStrategy::Retry,
                1 => RetryStrategy::FallbackModel,
                _ => RetryStrategy::HumanInTheLoop,
            }
        }
        ErrorCategory::DependencyError => {
            // Errores de dependencias: reintentar, luego fallback
            if attempt_count == 0 {
                RetryStrategy::Retry
            } else {
                RetryStrategy::FallbackModel
            }
        }
        ErrorCategory::RuntimeError => {
            // Errores en tiempo de ejecución: reintentar, luego humano
            match attempt_count {
                0 => RetryStrategy::Retry,
                1 => RetryStrategy::FallbackModel,
                _ => RetryStrategy::HumanInTheLoop,
            }
        }
        ErrorCategory::SecurityVulnerability => {
            // Vulnerabilidades: no reintentar, restaurar checkpoint
            RetryStrategy::Abort
        }
        ErrorCategory::PerformanceIssue => {
            // Problemas de rendimiento: reintentar una vez, luego fallar
            if attempt_count == 0 {
                RetryStrategy::Retry
            } else {
                RetryStrategy::Abort
            }
        }
        ErrorCategory::Unknown => {
            // Desconocido: reintentar una vez, luego humano
            if attempt_count == 0 {
                RetryStrategy::Retry
            } else {
                RetryStrategy::HumanInTheLoop
            }
        }
    }
}

/// Clasifica un error en una categoría más granular basándose en el mensaje de error.
fn categorize_error(level: VerificationLevel, detail: &str) -> ErrorCategory {
    let detail_lower = detail.to_lowercase();
    match level {
        VerificationLevel::Syntax => ErrorCategory::Syntax,
        VerificationLevel::Lint => ErrorCategory::StyleError,
        VerificationLevel::TypeCheck => ErrorCategory::TypeError,
        VerificationLevel::SecurityScan => ErrorCategory::SecurityVulnerability,
        VerificationLevel::Performance => ErrorCategory::PerformanceIssue,
        VerificationLevel::Formal => ErrorCategory::LogicError,
        VerificationLevel::ModelKind => ErrorCategory::DependencyError,
        // Para tests y validación semántica, analizar el mensaje de error
        VerificationLevel::UnitTests
        | VerificationLevel::IntegrationTests
        | VerificationLevel::RegressionTests
        | VerificationLevel::SemanticValidation => {
            if detail_lower.contains("import")
                || detail_lower.contains("module")
                || detail_lower.contains("dependency")
            {
                ErrorCategory::DependencyError
            } else if detail_lower.contains("type") || detail_lower.contains("typeerror") {
                ErrorCategory::TypeError
            } else if detail_lower.contains("syntax") || detail_lower.contains("parse") {
                ErrorCategory::Syntax
            } else {
                ErrorCategory::LogicError
            }
        }
    }
}

/// Clasifica los fallos de un informe con capacidades avanzadas.
pub fn classify_report(report: &VerificationReport) -> Vec<FailureSignal> {
    if matches!(
        report.overall_verdict,
        VerificationVerdict::Success | VerificationVerdict::SuccessWithDeclaredGaps
    ) {
        return Vec::new();
    }

    report
        .results
        .iter()
        .filter(|result| !result.passed)
        .map(|result| {
            let (_category, severity, strategy) = classify_level(result.level);
            let category_enum = categorize_error(result.level, &result.details);
            let err_hash = error_hash(result.level, &result.details);
            let attempt_count = GLOBAL_FAILURE_CACHE.get_attempts(&err_hash);
            let retry_strategy = determine_retry_strategy(
                &categorize_error(result.level, &result.details),
                attempt_count,
            );

            FailureSignal {
                level: result.level,
                category: category_enum,
                severity: severity.to_string(),
                in_scope: result.in_scope,
                strategy,
                error_hash: err_hash,
                detail: result.details.clone(),
                attempt_count,
                retry_strategy,
            }
        })
        .collect()
}

/// Registra un intento fallido en el cache global.
pub fn record_failure(fingerprint: &str) -> u32 {
    GLOBAL_FAILURE_CACHE.record_failure(fingerprint)
}

/// Obtiene el número de intentos previos para un fingerprint.
pub fn get_failure_attempts(fingerprint: &str) -> u32 {
    GLOBAL_FAILURE_CACHE.get_attempts(fingerprint)
}

/// Verifica si un fingerprint ha agotado sus reintentos.
pub fn is_failure_exhausted(fingerprint: &str, max_retries: u32) -> bool {
    GLOBAL_FAILURE_CACHE.is_exhausted(fingerprint, max_retries)
}

/// Texto listo para consola/log. Si no hay señales, lo dice explícitamente.
pub fn render_signals(signals: &[FailureSignal]) -> String {
    if signals.is_empty() {
        return "Sin fallos que enrutar.".to_string();
    }
    let mut lines = vec![format!(
        "Diagnóstico estructurado ({} fallo(s)):",
        signals.len()
    )];
    for signal in signals {
        lines.push(format!("  {}", signal.summary()));
    }
    lines.join("\n")
}

/// Una acción diagnóstica candidata con su ganancia de información (REQ-058).
#[derive(Debug, Clone, PartialEq)]
pub struct RankedAction {
    pub action: String,
    /// EIG exacto `I(Causa;Evidencia|acción)` en nats; `0.0` declarado
    /// cuando no hay modelo A/B para calcularlo.
    pub eig: f64,
}

/// Ordena acciones diagnósticas por EIG descendente (Regla 20, REQ-058).
///
/// Sustituye a ordenar por heurísticas de incertidumbre (entropía cruda,
/// longitud de respuesta): la acción que más información mutua aporta
/// sobre las causas candidatas va primero, que es lo que un bucle de
/// reparación debería ejecutar antes de gastar tokens en adivinar.
///
/// Dos formas de modelo, ambas con la **misma** matriz `B` por acción:
/// - `a_by_action = Some(...)`: verosimilitud `A[a]` propia de cada acción
///   (diagnóstico activo: cada sonda observa distinto), EIG vía
///   [`crate::active_inference::information_gain_with_action_likelihood`].
/// - `a = Some(...)` y `a_by_action = None`: `A` compartida, EIG vía
///   [`crate::active_inference::information_gain`] (el funcional del engine).
/// - `action_indices[i]` es la acción POMDP de `actions[i]`.
/// - Sin modelo (algún slice requerido `None`, longitudes distintas o
///   `beliefs` vacío): se conserva el orden de entrada y `eig = 0.0` en
///   todas, declarado en el resultado — nunca se inventa un ranking.
pub fn rank_diagnostic_actions(
    actions: &[String],
    action_indices: Option<&[usize]>,
    a: Option<&[Vec<f64>]>,
    a_by_action: Option<&[Vec<Vec<f64>>]>,
    b: Option<&[Vec<Vec<f64>>]>,
    beliefs: Option<&[f64]>,
) -> Vec<RankedAction> {
    enum Model<'a> {
        Shared {
            idx: &'a [usize],
            a: &'a [Vec<f64>],
            b: &'a [Vec<Vec<f64>>],
            beliefs: &'a [f64],
        },
        PerAction {
            idx: &'a [usize],
            a_by_action: &'a [Vec<Vec<f64>>],
            b: &'a [Vec<Vec<f64>>],
            beliefs: &'a [f64],
        },
    }
    let model = match (action_indices, a, a_by_action, b, beliefs) {
        (Some(idx), _, Some(a_act), Some(b), Some(beliefs))
            if idx.len() == actions.len()
                && a_act.len() == actions.len()
                && !beliefs.is_empty() =>
        {
            Some(Model::PerAction {
                idx,
                a_by_action: a_act,
                b,
                beliefs,
            })
        }
        (Some(idx), Some(a), None, Some(b), Some(beliefs))
            if idx.len() == actions.len() && !beliefs.is_empty() =>
        {
            Some(Model::Shared { idx, a, b, beliefs })
        }
        _ => None,
    };

    let mut ranked: Vec<RankedAction> = actions
        .iter()
        .enumerate()
        .map(|(i, name)| RankedAction {
            action: name.clone(),
            eig: match &model {
                Some(Model::Shared { idx, a, b, beliefs }) => {
                    crate::active_inference::information_gain(a, b, beliefs, idx[i])
                }
                Some(Model::PerAction {
                    idx,
                    a_by_action,
                    b,
                    beliefs,
                }) => crate::active_inference::information_gain_with_action_likelihood(
                    &a_by_action[idx[i]],
                    &b[idx[i]],
                    beliefs,
                ),
                None => 0.0,
            },
        })
        .collect();

    if model.is_some() {
        // Orden estable: a igual EIG se conserva el orden de entrada.
        ranked.sort_by(|x, y| {
            y.eig
                .partial_cmp(&x.eig)
                .unwrap_or(std::cmp::Ordering::Equal)
        });
    }
    ranked
}

/// Sonda de sintaxis del bucle real de reparación (`lai repair`).
pub const PROBE_SYNTAX: &str = "syntax";
/// Sonda de tests del bucle real de reparación (`lai repair`).
pub const PROBE_TESTS: &str = "tests";

/// Matrices del modelo diagnóstico de reparación: `(a_by_action, b, beliefs)`.
pub type RepairDiagnosticModel = (Vec<Vec<Vec<f64>>>, Vec<Vec<Vec<f64>>>, Vec<f64>);

/// Modelo generativo del diagnóstico de reparación (REQ-058).
///
/// Devuelve `(a_by_action, b, beliefs)`:
/// - Estados (causas): 0 = `SyntaxError`, 1 = `LogicError`.
/// - Observaciones: 0 = pass, 1 = syntax_error, 2 = test_failure.
/// - Acciones: 0 = [`PROBE_SYNTAX`], 1 = [`PROBE_TESTS`].
/// - `B` identidad por acción: una sonda **observa** la causa, no la cambia.
/// - `A[a]` declara la fiabilidad de cada sonda: la de sintaxis detecta
///   casi siempre `SyntaxError` y casi nunca `test_failure`; la de tests
///   reporta `syntax_error` cuando el fallo de sintaxis impide la ejecución
///   y `test_failure` para causas de lógica.
///
/// Las creencias previas salen del texto del error (heurística
/// determinista, ver [`prior_beliefs_from_hint`]): pista de sintaxis ⇒
/// `[0.85, 0.15]`; pista de fallo de tests/lógica ⇒ `[0.15, 0.85]`; sin
/// pista o empate ⇒ `[0.5, 0.5]`.
pub fn repair_diagnostic_model(error_hint: Option<&str>) -> RepairDiagnosticModel {
    let a_by_action = vec![
        // acción 0: sonda de sintaxis [obs][estado]
        vec![
            vec![0.04, 0.98], // pass
            vec![0.95, 0.02], // syntax_error
            vec![0.01, 0.00], // test_failure
        ],
        // acción 1: sonda de tests [obs][estado]
        vec![
            vec![0.00, 0.05], // pass
            vec![0.90, 0.00], // syntax_error
            vec![0.10, 0.95], // test_failure
        ],
    ];
    let identity = vec![vec![1.0, 0.0], vec![0.0, 1.0]];
    let b = vec![identity.clone(), identity];
    let beliefs = prior_beliefs_from_hint(error_hint);
    (a_by_action, b, beliefs)
}

/// Creencias previas `[SyntaxError, LogicError]` a partir del texto del
/// error (heurística determinista de palabras clave, case-insensitive).
///
/// Cuenta coincidencias de cada conjunto de pistas; gana el conjunto con
/// más coincidencias, y a empate (incluido 0–0) se queda la creencia
/// neutra `[0.5, 0.5]` — sin sesgo inventado.
pub fn prior_beliefs_from_hint(error_hint: Option<&str>) -> Vec<f64> {
    const SYNTAX_HINTS: &[&str] = &[
        "syntax",
        "parse",
        "unexpected token",
        "indentation",
        "invalid syntax",
        "unterminated",
        "eof while parsing",
    ];
    const LOGIC_HINTS: &[&str] = &[
        "assert",
        "test failed",
        "failed test",
        "panic",
        "traceback",
        "nameerror",
        "typeerror",
        "valueerror",
        "keyerror",
        "indexerror",
        "attributeerror",
        "mismatch",
        "expected",
    ];
    let text = error_hint.unwrap_or("").to_lowercase();
    if text.trim().is_empty() {
        return vec![0.5, 0.5];
    }
    let syntax_score = SYNTAX_HINTS.iter().filter(|k| text.contains(*k)).count();
    let logic_score = LOGIC_HINTS.iter().filter(|k| text.contains(*k)).count();
    if syntax_score > logic_score {
        vec![0.85, 0.15]
    } else if logic_score > syntax_score {
        vec![0.15, 0.85]
    } else {
        vec![0.5, 0.5]
    }
}

/// Plan de sondas del bucle de reparación por EIG (REQ-058).
///
/// Construye el modelo de [`repair_diagnostic_model`] con el `error_hint`
/// disponible y ordena `["syntax", "tests"]` con
/// [`rank_diagnostic_actions`] (verosimilitud por acción). Determinista:
/// misma entrada ⇒ mismo orden y mismos EIG.
pub fn plan_repair_diagnostic_probes(error_hint: Option<&str>) -> Vec<RankedAction> {
    let (a_by_action, b, beliefs) = repair_diagnostic_model(error_hint);
    let actions = vec![PROBE_SYNTAX.to_string(), PROBE_TESTS.to_string()];
    rank_diagnostic_actions(
        &actions,
        Some(&[0usize, 1usize]),
        None,
        Some(&a_by_action),
        Some(&b),
        Some(&beliefs),
    )
}

/// Ejecuta las sondas en el orden EIG dado hasta obtener evidencia de fallo.
///
/// `probe` recibe el nombre de la sonda y devuelve `Some(error)` si esa
/// sonda encontró evidencia, `None` si no aporta nada. Devuelve
/// `(sonda, error)` de la **primera** sonda con evidencia — la de mayor
/// EIG, que es la que el bucle debe ejecutar antes de gastar tokens.
pub fn run_diagnostic_in_order<F>(ranked: &[RankedAction], mut probe: F) -> Option<(String, String)>
where
    F: FnMut(&str) -> Option<String>,
{
    for action in ranked {
        if let Some(err) = probe(&action.action) {
            return Some((action.action.clone(), err));
        }
    }
    None
}

/// Calibración de `B` del router de reparación ligada al adaptador activo
/// (REQ-058; identidad/hash como en REQ-051/REQ-048).
///
/// `invalidated = true` significa que se descartó una calibración previa
/// porque el adaptador activo cambió (otro `adapter_id` o `adapter_sha256`):
/// la evidencia no se hereda entre adaptadores.
#[cfg(feature = "active-inference")]
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct AdapterCalibration {
    pub adapter_id: String,
    pub adapter_sha256: String,
    pub invalidated: bool,
    pub b: Vec<Vec<Vec<f64>>>,
    pub observations: Vec<usize>,
    pub actions: Vec<usize>,
}

/// Recalibra `B` tras desplegar un adaptador, vía
/// `ActiveInferenceEngine::learn_parameters` (REQ-058).
///
/// - Si en `path` hay una calibración del **mismo** adaptador
///   (`adapter_id` + `adapter_sha256`), su `B` y su evidencia se reutilizan
///   como punto de partida y la nueva evidencia se acumula encima.
/// - Si el adaptador cambió, la calibración previa se descarta
///   (`invalidated = true`): la evidencia de un adaptador no se hereda a
///   otro (coherente con REQ-048/REQ-051).
/// - El resultado (incluida la `B` aprendida) se persiste en `path` en
///   JSON con la identidad del adaptador.
///
/// Nota honesta: `learn` solo puede actualizar `B` a partir del segundo
/// paso (usa el estado/acción previos), y `B` identidad permanece
/// identidad tras la normalización; el mecanismo se verifica con `B` no
/// trivial en el test unitario.
#[cfg(feature = "active-inference")]
#[allow(clippy::too_many_arguments)]
pub fn recalibrate_after_adapter(
    adapter_id: &str,
    adapter_sha256: &str,
    base_a: &[Vec<f64>],
    base_b: &[Vec<Vec<f64>>],
    base_c: &[f64],
    base_d: &[f64],
    observations: &[usize],
    actions: &[usize],
    path: &std::path::Path,
) -> Result<AdapterCalibration, String> {
    let stored: Option<AdapterCalibration> = std::fs::read_to_string(path)
        .ok()
        .and_then(|s| serde_json::from_str(&s).ok());
    let same_adapter = stored
        .as_ref()
        .map(|s| s.adapter_id == adapter_id && s.adapter_sha256 == adapter_sha256)
        .unwrap_or(false);
    let (prev_b, mut all_obs, mut all_act, invalidated) = match stored {
        Some(s) if same_adapter => (Some(s.b), s.observations, s.actions, false),
        Some(_) => (None, Vec::new(), Vec::new(), true),
        None => (None, Vec::new(), Vec::new(), false),
    };

    let mut engine = crate::active_inference::ActiveInferenceEngine::new(
        base_a.to_vec(),
        prev_b.unwrap_or_else(|| base_b.to_vec()),
        base_c.to_vec(),
        base_d.to_vec(),
    )?;
    all_obs.extend_from_slice(observations);
    all_act.extend_from_slice(actions);
    engine.learn_parameters(&all_obs, &all_act);
    // `learn_parameters` muta el modelo del agente (copia interna): leer
    // `agent.model.b`, no `engine.model.b` (snapshot sin aprender).
    let learned_b = engine.agent.model.b.clone();

    let calibration = AdapterCalibration {
        adapter_id: adapter_id.to_string(),
        adapter_sha256: adapter_sha256.to_string(),
        invalidated,
        b: learned_b,
        observations: all_obs,
        actions: all_act,
    };
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)
            .map_err(|e| format!("no se pudo crear {}: {e}", parent.display()))?;
    }
    let json = serde_json::to_string_pretty(&calibration).map_err(|e| e.to_string())?;
    std::fs::write(path, json).map_err(|e| format!("no se pudo persistir calibración: {e}"))?;
    Ok(calibration)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::planner::VerificationScope;
    use crate::verification_engine::VerificationResult;
    use std::time::Duration;

    fn result(
        level: VerificationLevel,
        passed: bool,
        in_scope: bool,
        details: &str,
    ) -> VerificationResult {
        VerificationResult {
            level,
            passed,
            score: if passed { 100.0 } else { 0.0 },
            details: details.to_string(),
            artifacts: Vec::new(),
            duration: Duration::from_millis(1),
            executed: true,
            in_scope,
        }
    }

    fn report(results: Vec<VerificationResult>) -> VerificationReport {
        let mut report = VerificationReport {
            task_id: "t".into(),
            spec_id: None,
            verification_scope: VerificationScope::default(),
            results,
            overall_verdict: VerificationVerdict::Failed,
            summary: String::new(),
            created_at: "2026-12-06T00:00:00Z".into(),
            total_duration: Duration::from_millis(1),
        };
        report.compute_verdict();
        report
    }

    #[test]
    fn maps_levels_to_existing_repair_strategies() {
        let signals = classify_report(&report(vec![
            result(VerificationLevel::Syntax, false, true, "unexpected token"),
            result(VerificationLevel::Lint, false, true, "unused import"),
            result(
                VerificationLevel::SecurityScan,
                false,
                false,
                "hardcoded secret",
            ),
        ]));
        assert_eq!(signals.len(), 3);
        assert_eq!(signals[0].strategy, RepairStrategy::ApplySuggestedFix);
        assert_eq!(signals[1].strategy, RepairStrategy::AutoFixTool);
        assert_eq!(signals[2].strategy, RepairStrategy::RestoreCheckpoint);
        assert!(!signals[2].in_scope);
    }

    #[test]
    fn hash_is_stable_across_whitespace_changes() {
        let a = error_hash(VerificationLevel::UnitTests, "assert 1 == 2\n  in test_x");
        let b = error_hash(VerificationLevel::UnitTests, "assert  1 == 2 in test_x");
        assert_eq!(a, b);
        assert_eq!(a.len(), 16);
        let c = error_hash(VerificationLevel::UnitTests, "other failure");
        assert_ne!(a, c);
    }

    #[test]
    fn successful_report_has_no_signals() {
        let signals = classify_report(&report(vec![result(
            VerificationLevel::Syntax,
            true,
            true,
            "ok",
        )]));
        assert!(signals.is_empty());
        assert_eq!(render_signals(&signals), "Sin fallos que enrutar.");
    }

    /// REQ-058: con modelo A/B, la acción que revela la causa (observación
    /// = estado) debe rankear primera con EIG = ln 2, por encima de una
    /// acción que no observa nada (EIG = 0). Falsable: un orden por
    /// entropía de respuesta o por orden de entrada pondría "ciega" antes.
    #[test]
    fn ranks_diagnostic_action_by_exact_eig() {
        // 2 causas equiprobables. Acción 0 ("observar"): B identidad y
        // A identidad ⇒ la observación revela la causa (EIG = ln 2).
        // Acción 1 ("ciega"): B colapsa a un estado fijo ⇒ tras ella no
        // queda incertidumbre que resolver (EIG = 0).
        let a = vec![vec![1.0, 0.0], vec![0.0, 1.0]];
        let identity = vec![vec![1.0, 0.0], vec![0.0, 1.0]];
        let collapsed = vec![vec![1.0, 1.0], vec![0.0, 0.0]];
        let b = vec![identity, collapsed];
        let beliefs = vec![0.5, 0.5];

        let ranked = rank_diagnostic_actions(
            &["ciega".to_string(), "observar".to_string()],
            Some(&[1usize, 0usize]),
            Some(&a),
            None,
            Some(&b),
            Some(&beliefs),
        );
        assert_eq!(ranked[0].action, "observar");
        assert!(
            (ranked[0].eig - std::f64::consts::LN_2).abs() < 1e-9,
            "EIG(observar) debe ser ln2, fue {}",
            ranked[0].eig
        );
        assert_eq!(ranked[1].action, "ciega");
        assert_eq!(ranked[1].eig, 0.0, "EIG(ciega) debe ser 0 exacto");
    }

    /// Sin modelo no se inventa ranking: orden de entrada y EIG 0.0.
    #[test]
    fn ranking_without_model_preserves_input_order() {
        let ranked = rank_diagnostic_actions(
            &["a".to_string(), "b".to_string(), "c".to_string()],
            None,
            None,
            None,
            None,
            None,
        );
        let names: Vec<&str> = ranked.iter().map(|r| r.action.as_str()).collect();
        assert_eq!(names, vec!["a", "b", "c"]);
        assert!(ranked.iter().all(|r| r.eig == 0.0));
    }

    /// REQ-058: el plan de sondas se ordena por EIG y **cambia con la pista
    /// del error** — la sonda de mayor EIG primero. Falsable: un orden fijo
    /// `syntax → tests` (el código anterior) incumple el caso de pista de
    /// lógica, donde `tests` debe rankear primera; un ranking por orden de
    /// entrada incumple el caso neutro si el caller pasa `tests` primero.
    #[test]
    fn probe_plan_ranks_by_eig_and_flips_with_error_hint() {
        // Sin pista (creencia neutra): sintaxis es la sonda más informativa
        // y conserva el comportamiento por defecto del bucle actual.
        let balanced = plan_repair_diagnostic_probes(None);
        assert_eq!(balanced.len(), 2);
        assert_eq!(balanced[0].action, PROBE_SYNTAX);
        assert!(
            balanced[0].eig > balanced[1].eig && balanced[1].eig > 0.0,
            "ambas sondas deben tener EIG > 0 y syntax primero: {balanced:?}"
        );

        // Pista de sintaxis ⇒ syntax sigue primera con más margen.
        let syntax_hint = plan_repair_diagnostic_probes(Some(
            "File \"a.py\", line 3\nSyntaxError: invalid syntax",
        ));
        assert_eq!(syntax_hint[0].action, PROBE_SYNTAX);
        assert!(syntax_hint[0].eig > syntax_hint[1].eig);

        // Pista de fallo de tests/lógica ⇒ tests es la sonda de mayor EIG:
        // aquí un orden fijo syntax-first ejecutaría la sonda equivocada.
        let logic_hint = plan_repair_diagnostic_probes(Some(
            "test_math failed: AssertionError: assert 1 + 1 == 3",
        ));
        assert_eq!(
            logic_hint[0].action, PROBE_TESTS,
            "con pista de lógica, tests debe ser la primera sonda: {logic_hint:?}"
        );
        assert!(logic_hint[0].eig > logic_hint[1].eig);

        // Determinismo (Regla 15): misma entrada ⇒ mismo orden y EIG.
        assert_eq!(
            plan_repair_diagnostic_probes(Some("test_math failed: AssertionError")),
            logic_hint
        );
        // Creencias declaradas, no inventadas: pista ⇒ sesgo, sin pista ⇒ neutra.
        assert_eq!(prior_beliefs_from_hint(None), vec![0.5, 0.5]);
        assert_eq!(
            prior_beliefs_from_hint(Some("SyntaxError: invalid syntax")),
            vec![0.85, 0.15]
        );
        assert_eq!(
            prior_beliefs_from_hint(Some("panic: assertion failed")),
            vec![0.15, 0.85]
        );
        assert_eq!(
            prior_beliefs_from_hint(Some("syntax ok, assert failed")),
            vec![0.5, 0.5],
            "empate de pistas ⇒ creencia neutra"
        );
    }

    /// REQ-058: ejecución en orden EIG — la sonda de mayor EIG corre
    /// primero y el bucle **para en la primera evidencia**. Falsable:
    /// si se ignora el orden (hardcodear `syntax → tests`), el primer caso
    /// falla porque `syntax` se ejecutaría antes que `tests`.
    #[test]
    fn diagnostic_execution_follows_eig_order_and_stops_on_evidence() {
        let ranked =
            plan_repair_diagnostic_probes(Some("test_math failed: AssertionError: assert 1 == 2"));
        assert_eq!(ranked[0].action, PROBE_TESTS);

        // La primera sonda (tests) aporta evidencia ⇒ no se ejecuta la segunda.
        let mut calls: Vec<String> = Vec::new();
        let found = run_diagnostic_in_order(&ranked, |probe| {
            calls.push(probe.to_string());
            if probe == PROBE_TESTS {
                Some("assert 1 == 2".to_string())
            } else {
                None
            }
        });
        assert_eq!(
            found,
            Some((PROBE_TESTS.to_string(), "assert 1 == 2".to_string()))
        );
        assert_eq!(
            calls,
            vec![PROBE_TESTS.to_string()],
            "debe parar en la primera evidencia y respetar el orden EIG"
        );

        // Si la primera no aporta nada, sigue con la siguiente en orden.
        let mut calls2: Vec<String> = Vec::new();
        let found2 = run_diagnostic_in_order(&ranked, |probe| {
            calls2.push(probe.to_string());
            if probe == PROBE_SYNTAX {
                Some("SyntaxError: invalid".to_string())
            } else {
                None
            }
        });
        assert_eq!(
            calls2,
            vec![PROBE_TESTS.to_string(), PROBE_SYNTAX.to_string()]
        );
        assert_eq!(
            found2,
            Some((PROBE_SYNTAX.to_string(), "SyntaxError: invalid".to_string()))
        );

        // Sin evidencia en ninguna sonda ⇒ None (nada que reparar).
        let none_found = run_diagnostic_in_order(&ranked, |_| None);
        assert!(none_found.is_none());
    }

    /// REQ-058: la recalibración de `B` queda ligada al identificador y
    /// hash del adaptador activo; un adaptador distinto invalida la
    /// evidencia previa, y el mismo la acumula. `learn_parameters` actualiza
    /// `B` (con `B` no trivial) vía el `learn()` del crate.
    #[test]
    #[cfg(feature = "active-inference")]
    fn calibration_is_tied_to_adapter_identity_and_updates_b() {
        let dir = std::env::temp_dir()
            .join("opencode")
            .join(format!("lai_calib_{}", uuid::Uuid::new_v4()));
        let path = dir.join("repair_calibration.json");

        let a = vec![vec![0.6, 0.4], vec![0.4, 0.6]];
        let b_base = vec![
            vec![vec![0.7, 0.3], vec![0.2, 0.8]],
            vec![vec![0.9, 0.1], vec![0.4, 0.6]],
        ];
        let c = vec![0.0, 0.0];
        let d = vec![0.5, 0.5];
        let obs = vec![0usize, 1, 0, 1];
        let acts = vec![0usize, 1, 0, 1];

        let first =
            recalibrate_after_adapter("v13", "sha-a", &a, &b_base, &c, &d, &obs, &acts, &path)
                .expect("calibración inicial debe funcionar");
        assert!(!first.invalidated, "primera calibración no invalida nada");
        assert_eq!(first.adapter_id, "v13");
        assert_eq!(first.adapter_sha256, "sha-a");
        let b_changed = first
            .b
            .iter()
            .zip(b_base.iter())
            .any(|(learned, base)| learned != base);
        assert!(
            b_changed,
            "learn_parameters debe actualizar B con B no trivial: {:?} vs {b_base:?}",
            first.b
        );

        // Mismo adaptador: la evidencia previa se conserva y acumula.
        let second =
            recalibrate_after_adapter("v13", "sha-a", &a, &b_base, &c, &d, &[0], &[1], &path)
                .expect("recalibración del mismo adaptador");
        assert!(!second.invalidated);
        assert!(
            second.observations.len() > first.observations.len(),
            "la evidencia del mismo adaptador debe acumularse"
        );

        // Adaptador distinto: invalida y arranca solo con la evidencia nueva.
        let third =
            recalibrate_after_adapter("v14", "sha-b", &a, &b_base, &c, &d, &[1], &[0], &path)
                .expect("recalibración de adaptador nuevo");
        assert!(
            third.invalidated,
            "cambiar adaptador debe invalidar la calibración previa"
        );
        assert_eq!(third.observations, vec![1usize]);
        assert_eq!(third.actions, vec![0usize]);

        // El archivo persistido conserva la identidad del último adaptador.
        let raw = std::fs::read_to_string(&path).expect("archivo de calibración");
        let parsed: serde_json::Value = serde_json::from_str(&raw).expect("JSON válido");
        assert_eq!(parsed["adapter_id"], "v14");
        assert_eq!(parsed["adapter_sha256"], "sha-b");

        let _ = std::fs::remove_dir_all(&dir);
    }
}
