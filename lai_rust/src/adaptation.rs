//! Motor de adaptación: convierte mediciones y verificaciones reales en
//! evidencia para el routing adaptativo.
//!
//! REQ-014. No inventa resultados: cada `MeasurementRecord` sale de un
//! `MeasurementResult` persistido y cada `VerificationRecord` de una
//! verificación ejecutada.

use crate::adaptive_routing::{AdaptiveRouter, EvidenceSample, EvidenceSource};
use crate::measurement::{load_all_measurements, MeasurementResult};
use crate::routing::TaskClass;
use crate::verification_engine::{VerificationReport, VerificationVerdict};
use serde::{Deserialize, Serialize};
use std::path::Path;
use uuid::Uuid;

/// Registro de medición agregada listo para alimentar el routing.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct MeasurementRecord {
    pub id: String,
    /// Id del perfil de modelo (`ModelProfile.id`).
    pub model_id: String,
    pub task_class: TaskClass,
    pub trials: u32,
    pub successes: u32,
    pub latency_ms: u64,
    /// Energía medida por token (J/token) derivada de la energía RAPL
    /// total y los tokens reales de las corridas; `None` si no se midió.
    #[serde(default)]
    pub energy_j_per_token: Option<f64>,
    pub timestamp: String,
    pub context: String,
}

impl MeasurementRecord {
    /// Convierte un resultado real de `MeasurementEngine` en evidencia.
    ///
    /// Exige las corridas individuales: sin ellas no se pueden contar
    /// éxitos/fallos reales y no se inventan a partir de `success_rate`.
    /// El id es determinista para que reingerir el mismo archivo no duplique
    /// evidencia.
    pub fn from_result(result: &MeasurementResult) -> Result<Self, String> {
        if result.runs.is_empty() {
            return Err(format!(
                "Medición de '{}' sin corridas individuales: no se puede derivar evidencia",
                result.model_id
            ));
        }
        let trials = u32::try_from(result.runs.len())
            .map_err(|_| "Medición con demasiadas corridas".to_string())?;
        let successes = result.runs.iter().filter(|run| run.success).count() as u32;

        // J/token solo desde energía REAL medida (RAPL); el coeficiente
        // declarado del perfil no se presenta como medición.
        let energy_j_per_token = result.energy_wh_estimate.and_then(|wh| {
            let total_tokens: u64 = result
                .runs
                .iter()
                .map(|run| u64::from(run.prompt_tokens) + u64::from(run.completion_tokens))
                .sum();
            if total_tokens == 0 || !wh.is_finite() || wh < 0.0 {
                None
            } else {
                Some(wh * 3600.0 / total_tokens as f64)
            }
        });

        Ok(Self {
            id: format!(
                "measurement:{}:{:?}:{}",
                result.model_id, result.task_class, result.timestamp
            ),
            model_id: result.model_id.clone(),
            task_class: result.task_class,
            trials,
            successes: successes.min(trials),
            latency_ms: result.latency_ms_avg,
            energy_j_per_token,
            timestamp: result.timestamp.clone(),
            context: format!(
                "measurement: p50={} ms, p95={} ms, muestras={}",
                result.latency_ms_p50, result.latency_ms_p95, result.sample_size
            ),
        })
    }

    fn validate(&self) -> Result<(), String> {
        if self.model_id.trim().is_empty() {
            return Err("MeasurementRecord sin model_id".to_string());
        }
        if self.trials == 0 {
            return Err("MeasurementRecord sin trials".to_string());
        }
        if self.successes > self.trials {
            return Err(format!(
                "MeasurementRecord invalido: successes {} > trials {}",
                self.successes, self.trials
            ));
        }
        if let Some(energy) = self.energy_j_per_token {
            if !energy.is_finite() || energy < 0.0 {
                return Err(format!(
                    "MeasurementRecord invalido: energy_j_per_token debe ser finito y >= 0, recibido {energy}"
                ));
            }
        }
        Ok(())
    }
}

/// Registro de una verificación por nodo.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct VerificationRecord {
    pub id: String,
    /// Id del perfil de modelo (`ModelProfile.id`).
    pub model_id: String,
    pub task_class: TaskClass,
    pub success: bool,
    pub latency_ms: u64,
    pub timestamp: String,
    pub context: String,
}

impl VerificationRecord {
    pub fn new(
        model_id: impl Into<String>,
        task_class: TaskClass,
        success: bool,
        latency_ms: u64,
        context: impl Into<String>,
    ) -> Self {
        Self {
            id: Uuid::new_v4().to_string(),
            model_id: model_id.into(),
            task_class,
            success,
            latency_ms,
            timestamp: chrono::Utc::now().to_rfc3339(),
            context: context.into(),
        }
    }

    /// Deriva la evidencia de un `VerificationReport` ya ejecutado.
    pub fn from_report(
        model_id: impl Into<String>,
        task_class: TaskClass,
        report: &VerificationReport,
    ) -> Self {
        let success = matches!(
            report.overall_verdict,
            VerificationVerdict::Success | VerificationVerdict::SuccessWithDeclaredGaps
        );
        Self::new(
            model_id,
            task_class,
            success,
            report.total_duration.as_millis() as u64,
            report.summary.clone(),
        )
    }
}

/// Motor que ingiere evidencia y ajusta el router.
pub struct AdaptationEngine {
    pub router: AdaptiveRouter,
    pub ingested_measurements: u32,
    pub ingested_verifications: u32,
}

impl AdaptationEngine {
    pub fn new(router: AdaptiveRouter) -> Self {
        Self {
            router,
            ingested_measurements: 0,
            ingested_verifications: 0,
        }
    }

    /// Ingesta una medición. Devuelve `false` si ya estaba registrada, para
    /// que repetir `lai routing adapt` sea idempotente.
    pub fn ingest_measurement(&mut self, record: &MeasurementRecord) -> Result<bool, String> {
        record.validate()?;
        if self
            .router
            .history
            .evidence
            .iter()
            .any(|evidence| evidence.id == record.id)
        {
            return Ok(false);
        }
        self.router.record_evidence(EvidenceSample {
            id: record.id.clone(),
            task_class: record.task_class,
            model_id: record.model_id.clone(),
            trials: record.trials,
            successes: record.successes,
            latency_ms: record.latency_ms,
            energy_j_per_token: record.energy_j_per_token,
            source: EvidenceSource::Measurement,
            context: record.context.clone(),
            timestamp: record.timestamp.clone(),
        })?;
        self.ingested_measurements += 1;
        Ok(true)
    }

    pub fn ingest_verification(&mut self, record: &VerificationRecord) -> Result<(), String> {
        if record.model_id.trim().is_empty() {
            return Err("VerificationRecord sin model_id".to_string());
        }
        self.router.record_evidence(EvidenceSample {
            id: record.id.clone(),
            task_class: record.task_class,
            model_id: record.model_id.clone(),
            trials: 1,
            successes: u32::from(record.success),
            latency_ms: record.latency_ms,
            energy_j_per_token: None,
            source: EvidenceSource::Verification,
            context: record.context.clone(),
            timestamp: record.timestamp.clone(),
        })?;
        self.ingested_verifications += 1;
        Ok(())
    }

    /// Ingesta todos los `MeasurementResult` persistidos en un directorio.
    ///
    /// Un archivo inválido devuelve error con su ruta; no se ignora en
    /// silencio para no aprender de datos corruptos.
    pub fn ingest_measurements_from_dir(&mut self, dir: &Path) -> Result<usize, String> {
        let results = load_all_measurements(dir)?;
        let mut ingested = 0;
        for result in &results {
            let record = MeasurementRecord::from_result(result)?;
            if self.ingest_measurement(&record)? {
                ingested += 1;
            }
        }
        Ok(ingested)
    }

    pub fn learn(&mut self) {
        self.router.learn();
    }

    pub fn save_history(&self, path: &Path) -> Result<(), String> {
        self.router.save_history(path)
    }

    pub fn load_history(&mut self, path: &Path) -> Result<(), String> {
        self.router.load_history(path)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::adaptive_routing::{AdaptiveConfig, EvidenceSource};
    use crate::measurement::{MeasurementResult, MeasurementRun};
    use crate::planner::VerificationScope;
    use crate::routing::{RoutingPolicy, TaskClass};
    use crate::verification_engine::VerificationResult;

    fn router(min_samples: usize) -> AdaptiveRouter {
        AdaptiveRouter::new(
            AdaptiveConfig {
                enabled: true,
                min_samples_for_adjustment: min_samples,
                ..AdaptiveConfig::default()
            },
            RoutingPolicy::default(),
        )
    }

    fn measurement_result(success_rate: f32) -> MeasurementResult {
        let successful = (success_rate * 10.0).round() as usize;
        let runs = (0..10)
            .map(|index| MeasurementRun {
                run_id: format!("run-{}", index),
                timestamp: chrono::Utc::now().to_rfc3339(),
                prompt_tokens: 100,
                completion_tokens: 50,
                latency_ms: 200,
                success: index < successful,
                error: if index < successful {
                    None
                } else {
                    Some("fallo".to_string())
                },
            })
            .collect();
        MeasurementResult {
            model_id: "small".to_string(),
            task_class: TaskClass::CodeEdit,
            runs,
            latency_ms_avg: 200,
            latency_ms_p50: 200,
            latency_ms_p95: 200,
            prompt_tokens_avg: 100,
            completion_tokens_avg: 50,
            success_rate,
            sample_size: successful as u32,
            timestamp: chrono::Utc::now().to_rfc3339(),
            energy_wh_estimate: None,
        }
    }

    #[test]
    fn measurement_record_preserves_trials_and_successes() {
        let result = measurement_result(0.7);
        let record = MeasurementRecord::from_result(&result).unwrap();
        assert_eq!(record.trials, 10);
        assert_eq!(record.successes, 7);
        assert!(record.validate().is_ok());
    }

    #[test]
    fn measurement_without_runs_is_rejected() {
        let mut result = measurement_result(1.0);
        result.runs.clear();
        assert!(MeasurementRecord::from_result(&result).is_err());
    }

    #[test]
    fn ingest_measurement_updates_router_weight() {
        let mut engine = AdaptationEngine::new(router(5));
        let record = MeasurementRecord::from_result(&measurement_result(1.0)).unwrap();
        assert!(engine.ingest_measurement(&record).unwrap());
        engine.learn();
        assert!(
            engine.router.get_weight(&TaskClass::CodeEdit, "small")
                > crate::adaptive_routing::NEUTRAL_WEIGHT
        );
        assert_eq!(engine.ingested_measurements, 1);
    }

    #[test]
    fn ingest_verification_records_failure() {
        let mut engine = AdaptationEngine::new(router(1));
        engine
            .ingest_verification(&VerificationRecord::new(
                "small",
                TaskClass::CodeEdit,
                false,
                500,
                "test falló",
            ))
            .unwrap();
        engine.learn();
        assert!(
            engine.router.get_weight(&TaskClass::CodeEdit, "small")
                < crate::adaptive_routing::NEUTRAL_WEIGHT
        );
        assert_eq!(engine.ingested_verifications, 1);
    }

    #[test]
    fn verification_record_from_report_uses_verdict() {
        let report = VerificationReport {
            task_id: "task".to_string(),
            spec_id: None,
            verification_scope: VerificationScope::default(),
            results: Vec::<VerificationResult>::new(),
            overall_verdict: VerificationVerdict::SuccessWithDeclaredGaps,
            summary: "ok con gaps".to_string(),
            created_at: chrono::Utc::now().to_rfc3339(),
            total_duration: std::time::Duration::from_millis(250),
        };
        let record = VerificationRecord::from_report("small", TaskClass::Verification, &report);
        assert!(record.success);
        assert_eq!(record.latency_ms, 250);
    }

    #[test]
    fn invalid_measurement_record_is_rejected() {
        let record = MeasurementRecord {
            id: "bad".to_string(),
            model_id: "small".to_string(),
            task_class: TaskClass::CodeEdit,
            trials: 1,
            successes: 2,
            latency_ms: 100,
            energy_j_per_token: None,
            timestamp: chrono::Utc::now().to_rfc3339(),
            context: "bad".to_string(),
        };
        let mut engine = AdaptationEngine::new(router(1));
        assert!(engine.ingest_measurement(&record).is_err());
        assert_eq!(engine.ingested_measurements, 0);
    }

    #[test]
    fn ingest_measurements_from_dir_reads_real_files() {
        let dir = tempfile::tempdir().unwrap();
        let result = measurement_result(1.0);
        let path = dir.path().join("small_code_edit_test.json");
        std::fs::write(&path, serde_json::to_string(&result).unwrap()).unwrap();

        let mut engine = AdaptationEngine::new(router(5));
        let count = engine.ingest_measurements_from_dir(dir.path()).unwrap();
        assert_eq!(count, 1);
        // Reingerir el mismo archivo no duplica la evidencia.
        let count_again = engine.ingest_measurements_from_dir(dir.path()).unwrap();
        assert_eq!(count_again, 0);
        assert_eq!(engine.router.history.evidence.len(), 1);
        engine.learn();
        assert!(engine
            .router
            .stats_for(&TaskClass::CodeEdit, "small")
            .is_some());
    }

    #[test]
    fn evidence_source_serialization_is_stable() {
        let json = serde_json::to_string(&EvidenceSource::Verification).unwrap();
        assert_eq!(json, "\"verification\"");
    }
}
