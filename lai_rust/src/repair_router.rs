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
/// - Con modelo (`a`, `b`, `beliefs`): EIG exacto vía
///   [`crate::active_inference::information_gain`], el mismo funcional
///   del engine; `action_indices[i]` es la acción POMDP de `actions[i]`.
/// - Sin modelo (algún slice `None` o longitudes distintas): se conserva
///   el orden de entrada y `eig = 0.0` en todas, declarado en el resultado
///   — nunca se inventa un ranking.
pub fn rank_diagnostic_actions(
    actions: &[String],
    action_indices: Option<&[usize]>,
    a: Option<&[Vec<f64>]>,
    b: Option<&[Vec<Vec<f64>>]>,
    beliefs: Option<&[f64]>,
) -> Vec<RankedAction> {
    let model = match (action_indices, a, b, beliefs) {
        (Some(idx), Some(a), Some(b), Some(beliefs))
            if idx.len() == actions.len() && !beliefs.is_empty() =>
        {
            Some((idx, a, b, beliefs))
        }
        _ => None,
    };

    let mut ranked: Vec<RankedAction> = actions
        .iter()
        .enumerate()
        .map(|(i, name)| RankedAction {
            action: name.clone(),
            eig: match model {
                Some((idx, a, b, beliefs)) => {
                    crate::active_inference::information_gain(a, b, beliefs, idx[i])
                }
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
        );
        let names: Vec<&str> = ranked.iter().map(|r| r.action.as_str()).collect();
        assert_eq!(names, vec!["a", "b", "c"]);
        assert!(ranked.iter().all(|r| r.eig == 0.0));
    }
}
