//! Router de verificación → reparación.
//!
//! `VerificationEngine` produce un veredicto y resultados por nivel; hasta ahora
//! `cmd_verify` y `plan execute` se detenían ahí. Este módulo clasifica cada
//! fallo en una categoría determinista y propone la estrategia de reparación
//! ya existente en `repair_engine::RepairStrategy`, con un hash estable del
//! error para agrupar fallos idénticos entre intentos.
//!
//! No aplica cambios por sí solo: es la señal que un bucle de reparación
//! (humano o automático) puede consumir. Así no se simula una reparación que
//! no se ha ejecutado.

use crate::planner::VerificationLevel;
use crate::repair_engine::RepairStrategy;
use crate::verification_engine::{VerificationReport, VerificationVerdict};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

/// Fallo clasificado de un nivel de verificación.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FailureSignal {
    pub level: VerificationLevel,
    pub category: String,
    pub severity: String,
    /// El fallo cuenta para el veredicto acotado.
    pub in_scope: bool,
    pub strategy: RepairStrategy,
    /// SHA-256 truncado del detalle normalizado, para deduplicar intentos.
    pub error_hash: String,
    pub detail: String,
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

/// Clasifica los fallos de un informe. Devuelve lista vacía si no hay fallos.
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
            let (category, severity, strategy) = classify_level(result.level);
            FailureSignal {
                level: result.level,
                category: category.to_string(),
                severity: severity.to_string(),
                in_scope: result.in_scope,
                strategy,
                error_hash: error_hash(result.level, &result.details),
                detail: result.details.clone(),
            }
        })
        .collect()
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
}
