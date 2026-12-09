use chrono;
use serde::{Deserialize, Serialize};
use std::fs;
/// Entrenamiento métricas y validación
///
/// Proporciona utilidades para rastrear, comparar y validar
/// resultados de entrenamiento LoRA/QLoRA.
///
/// REQ-050: Métricas de entrenamiento y validación.
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

/// Métricas de entrenamiento recolectadas durante el entrenamiento
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct TrainingMetrics {
    pub epoch_losses: Vec<f32>,
    pub validation_losses: Vec<f32>,
    pub learning_rates: Vec<f64>,
    pub epoch_times_secs: Vec<u64>,
    pub total_duration_secs: u64,
    pub peak_memory_mb: u32,
    pub final_train_loss: Option<f32>,
    pub final_val_loss: Option<f32>,
    pub best_val_loss: Option<f32>,
    pub best_epoch: usize,
    pub early_stopped: bool,
    pub early_stop_epoch: Option<usize>,
    pub convergence_epoch: Option<usize>,
    pub overfitting_detected: bool,
}

impl TrainingMetrics {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn record_epoch(
        &mut self,
        train_loss: f32,
        val_loss: Option<f32>,
        lr: f64,
        epoch_time: u64,
        memory_mb: u32,
    ) {
        self.epoch_losses.push(train_loss);
        if let Some(v) = val_loss {
            self.validation_losses.push(v);
            if self.best_val_loss.is_none() || v < self.best_val_loss.unwrap() {
                self.best_val_loss = Some(v);
                self.best_epoch = self.validation_losses.len() - 1;
            }
        }
        self.learning_rates.push(lr);
        self.epoch_times_secs.push(epoch_time);
        self.peak_memory_mb = self.peak_memory_mb.max(memory_mb);
    }

    pub fn finalize(
        &mut self,
        total_duration: Duration,
        early_stopped: bool,
        early_stop_epoch: Option<usize>,
        convergence_epoch: Option<usize>,
    ) {
        self.total_duration_secs = total_duration.as_secs();
        self.early_stopped = early_stopped;
        self.early_stop_epoch = early_stop_epoch;
        self.convergence_epoch = convergence_epoch;
        self.final_train_loss = self.epoch_losses.last().copied();
        self.final_val_loss = self.validation_losses.last().copied();
    }

    /// Detecta si el entrenamiento convergió (loss estabilizado)
    pub fn has_converged(&self, patience: usize, min_delta: f32) -> bool {
        if self.validation_losses.len() < patience + 1 {
            return false;
        }
        let recent = &self.validation_losses[self.validation_losses.len() - patience..];
        let max_loss = recent.iter().fold(f32::NEG_INFINITY, |a, &b| a.max(b));
        let min_loss = recent.iter().fold(f32::INFINITY, |a, &b| a.min(b));
        (max_loss - min_loss) < min_delta
    }

    /// Detecta overfitting (train loss baja pero val loss sube)
    pub fn is_overfitting(&self, window: usize, min_delta: f32) -> bool {
        if self.epoch_losses.len() < window + 1 || self.validation_losses.len() < window + 1 {
            return false;
        }
        let recent_train = &self.epoch_losses[self.epoch_losses.len() - window..];
        let recent_val = &self.validation_losses[self.validation_losses.len() - window..];

        let train_trend = recent_train.last().unwrap() - recent_train.first().unwrap();
        let val_trend = recent_val.last().unwrap() - recent_val.first().unwrap();

        // Train loss bajando pero val loss subiendo = overfitting
        train_trend < -min_delta && val_trend > min_delta
    }

    pub fn to_json(&self) -> serde_json::Value {
        serde_json::to_value(self).unwrap_or_default()
    }
}

/// Rastreador de entrenamiento en tiempo real
pub struct TrainingTracker {
    metrics: TrainingMetrics,
    start_time: Instant,
    epoch_start: Option<Instant>,
}

impl TrainingTracker {
    pub fn new(_config: Option<&serde_json::Value>) -> Self {
        Self {
            metrics: TrainingMetrics::new(),
            start_time: Instant::now(),
            epoch_start: None,
        }
    }

    pub fn start_epoch(&mut self) {
        self.epoch_start = Some(Instant::now());
    }

    pub fn end_epoch(&mut self, train_loss: f32, val_loss: Option<f32>, lr: f64, memory_mb: u32) {
        if let Some(start) = self.epoch_start {
            let epoch_time = start.elapsed().as_secs();
            self.metrics
                .record_epoch(train_loss, val_loss, lr, epoch_time, memory_mb);
        }
    }

    pub fn finalize(
        &mut self,
        _early_stopped: bool,
        _early_stop_epoch: Option<usize>,
        _convergence_epoch: Option<usize>,
    ) {
        let total_duration = self.start_time.elapsed();
        self.metrics.finalize(
            std::time::Duration::from_secs(total_duration.as_secs()),
            false,
            None,
            None,
        );
    }

    pub fn metrics(&self) -> &TrainingMetrics {
        &self.metrics
    }

    pub fn metrics_mut(&mut self) -> &mut TrainingMetrics {
        &mut self.metrics
    }

    pub fn get_summary(&self) -> TrainingSummary {
        TrainingSummary {
            total_epochs: self.metrics.epoch_losses.len(),
            total_duration_secs: self.metrics.total_duration_secs,
            final_train_loss: self.metrics.final_train_loss,
            final_val_loss: self.metrics.final_val_loss,
            best_val_loss: self.metrics.best_val_loss,
            best_epoch: self.metrics.best_epoch,
            early_stopped: self.metrics.early_stopped,
            early_stop_epoch: self.metrics.early_stop_epoch,
            converged: self.metrics.convergence_epoch.is_some(),
            overfitting_detected: self.metrics.is_overfitting(5, 0.001),
            peak_memory_mb: self.metrics.peak_memory_mb,
            avg_epoch_time_secs: if self.metrics.epoch_times_secs.is_empty() {
                0.0
            } else {
                self.metrics.epoch_times_secs.iter().sum::<u64>() as f64
                    / self.metrics.epoch_times_secs.len() as f64
            },
        }
    }
}

/// Resumen de entrenamiento para reportes
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TrainingSummary {
    pub total_epochs: usize,
    pub total_duration_secs: u64,
    pub final_train_loss: Option<f32>,
    pub final_val_loss: Option<f32>,
    pub best_val_loss: Option<f32>,
    pub best_epoch: usize,
    pub early_stopped: bool,
    pub early_stop_epoch: Option<usize>,
    pub converged: bool,
    pub overfitting_detected: bool,
    pub peak_memory_mb: u32,
    pub avg_epoch_time_secs: f64,
}

/// Comparador de resultados de entrenamiento
pub struct TrainingComparator;

impl TrainingComparator {
    /// Compara dos resultados de entrenamiento
    pub fn compare(a: &TrainingMetrics, b: &TrainingMetrics) -> ComparisonResult {
        let mut result = ComparisonResult::default();

        // Comparar loss final
        if let (Some(a_loss), Some(b_loss)) = (a.final_train_loss, b.final_train_loss) {
            result.train_loss_diff = a_loss - b_loss;
            result.a_better_train = a_loss < b_loss;
        }

        if let (Some(a_loss), Some(b_loss)) = (a.final_val_loss, b.final_val_loss) {
            result.val_loss_diff = a_loss - b_loss;
            result.a_better_val = a_loss < b_loss;
        }

        if let (Some(a_best), Some(b_best)) = (a.best_val_loss, b.best_val_loss) {
            result.best_val_diff = a_best - b_best;
            result.a_better_best_val = a_best < b_best;
        }

        result.a_faster = a.total_duration_secs < b.total_duration_secs;
        result.a_less_memory = a.peak_memory_mb < b.peak_memory_mb;
        result.a_fewer_epochs = a.epoch_losses.len() < b.epoch_losses.len();

        result
    }

    /// Compara múltiples entrenamientos y retorna el mejor
    pub fn find_best<'a>(
        results: &'a [(&'a str, &'a TrainingMetrics)],
    ) -> Option<(&'a str, &'a TrainingMetrics)> {
        results
            .iter()
            .filter(|(_, m)| m.final_val_loss.is_some())
            .min_by(|a, b| {
                a.1.final_val_loss
                    .unwrap()
                    .partial_cmp(&b.1.final_val_loss.unwrap())
                    .unwrap()
            })
            .map(|(name, metrics)| (*name, *metrics))
    }

    /// Genera reporte de comparación
    pub fn generate_report(results: &[(&str, &TrainingMetrics)]) -> String {
        let mut report = String::from("## Training Comparison Report\n\n");
        report.push_str(
            "| Model | Train Loss | Val Loss | Best Val | Epochs | Time (s) | Memory (MB) |\n",
        );
        report.push_str(
            "|-------|------------|----------|----------|--------|----------|-------------|\n",
        );

        for (name, metrics) in results {
            let train_loss = metrics
                .final_train_loss
                .map(|v| format!("{:.4}", v))
                .unwrap_or("N/A".to_string());
            let val_loss = metrics
                .final_val_loss
                .map(|v| format!("{:.4}", v))
                .unwrap_or("N/A".to_string());
            let best_val = metrics
                .best_val_loss
                .map(|v| format!("{:.4}", v))
                .unwrap_or("N/A".to_string());
            let epochs = metrics.epoch_losses.len();
            let time = metrics.total_duration_secs;
            let mem = metrics.peak_memory_mb;

            report.push_str(&format!(
                "| {} | {} | {} | {} | {} | {} | {} |\n",
                name, train_loss, val_loss, best_val, epochs, time, mem
            ));
        }

        if let Some((best_name, best_metrics)) = Self::find_best(results) {
            report.push_str(&format!(
                "\n**Best model: {}** (val loss: {:.4})\n",
                best_name,
                best_metrics.final_val_loss.unwrap_or(0.0)
            ));
        }

        report
    }
}

/// Comparador de resultados de entrenamiento
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct ComparisonResult {
    pub train_loss_diff: f32,
    pub val_loss_diff: f32,
    pub best_val_diff: f32,
    pub a_better_train: bool,
    pub a_better_val: bool,
    pub a_better_best_val: bool,
    pub a_faster: bool,
    pub a_less_memory: bool,
    pub a_fewer_epochs: bool,
}

/// Guardar/cargar métricas de entrenamiento
impl TrainingMetrics {
    pub fn save_to_file(&self, path: &Path) -> Result<(), String> {
        let json = serde_json::to_string_pretty(self).map_err(|e| e.to_string())?;
        fs::write(path, json).map_err(|e| e.to_string())
    }

    pub fn load_from_file(path: &Path) -> Result<Self, String> {
        let content = fs::read_to_string(path).map_err(|e| e.to_string())?;
        serde_json::from_str(&content).map_err(|e| e.to_string())
    }
}

/// Validación de resultados de entrenamiento contra benchmarks
pub struct TrainingValidator;

impl TrainingValidator {
    /// Valida que un modelo entrenado cumple umbrales mínimos
    pub fn validate_against_thresholds(
        metrics: &TrainingMetrics,
        thresholds: &ValidationThresholds,
    ) -> ValidationResult {
        let mut result = ValidationResult::default();

        if let Some(val_loss) = metrics.final_val_loss {
            if val_loss > thresholds.max_val_loss {
                result.errors.push(format!(
                    "Val loss {:.4} exceeds threshold {:.4}",
                    val_loss, thresholds.max_val_loss
                ));
            } else {
                result.checks_passed.push("val_loss".to_string());
            }
        }

        if let Some(train_loss) = metrics.final_train_loss {
            if train_loss > thresholds.max_train_loss {
                result.errors.push(format!(
                    "Train loss {:.4} exceeds threshold {:.4}",
                    train_loss, thresholds.max_train_loss
                ));
            } else {
                result.checks_passed.push("train_loss".to_string());
            }
        }

        if metrics.early_stopped && !thresholds.allow_early_stop {
            result.warnings.push("Training early stopped".to_string());
        }

        if metrics.is_overfitting(5, 0.001) {
            result.warnings.push("Overfitting detected".to_string());
        }

        if metrics.total_duration_secs > thresholds.max_duration_secs {
            result.warnings.push(format!(
                "Training took {}s, max allowed {}",
                metrics.total_duration_secs, thresholds.max_duration_secs
            ));
        }

        if metrics.peak_memory_mb > thresholds.max_memory_mb {
            result.warnings.push(format!(
                "Peak memory {}MB exceeds {}MB",
                metrics.peak_memory_mb, thresholds.max_memory_mb
            ));
        }

        result.passed = result.errors.is_empty();
        result
    }

    /// Valida contra un baseline (modelo previo)
    pub fn validate_against_baseline(
        current: &TrainingMetrics,
        baseline: &TrainingMetrics,
        thresholds: &ValidationThresholds,
    ) -> ValidationResult {
        let mut result = Self::validate_against_thresholds(current, thresholds);

        let comparison = TrainingComparator::compare(baseline, current);

        if !comparison.a_better_val {
            result
                .warnings
                .push("Validation loss worse than baseline".to_string());
        }

        if comparison.a_faster {
            result.checks_passed.push("faster_training".to_string());
        }

        if comparison.a_less_memory {
            result.checks_passed.push("less_memory".to_string());
        }

        result
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ValidationThresholds {
    pub max_val_loss: f32,
    pub max_train_loss: f32,
    pub max_duration_secs: u64,
    pub max_memory_mb: u32,
    pub allow_early_stop: bool,
    pub min_improvement: f32,
}

impl Default for ValidationThresholds {
    fn default() -> Self {
        Self {
            max_val_loss: 2.0,
            max_train_loss: 3.0,
            max_duration_secs: 7200, // 2 hours
            max_memory_mb: 8192,     // 8GB
            allow_early_stop: true,
            min_improvement: 0.01,
        }
    }
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct ValidationResult {
    pub passed: bool,
    pub errors: Vec<String>,
    pub warnings: Vec<String>,
    pub checks_passed: Vec<String>,
}

impl ValidationResult {
    pub fn is_valid(&self) -> bool {
        self.passed && self.errors.is_empty()
    }

    pub fn summary(&self) -> String {
        format!(
            "Validation: {} | Errors: {} | Warnings: {} | Checks: {}",
            if self.passed { "PASSED" } else { "FAILED" },
            self.errors.len(),
            self.warnings.len(),
            self.checks_passed.len()
        )
    }
}

/// Persistencia de resultados de entrenamiento con metadatos
pub struct TrainingResultStore {
    base_path: PathBuf,
}

impl TrainingResultStore {
    pub fn new(base_path: PathBuf) -> Self {
        fs::create_dir_all(&base_path).ok();
        Self { base_path }
    }

    pub fn save(
        &self,
        run_id: &str,
        metrics: &TrainingMetrics,
        config: Option<&serde_json::Value>,
    ) -> Result<(), String> {
        let run_dir = self.base_path.join(run_id);
        fs::create_dir_all(&run_dir).map_err(|e| e.to_string())?;

        // Guardar métricas
        metrics.save_to_file(&run_dir.join("metrics.json"))?;

        // Guardar config si existe
        if let Some(config) = config {
            fs::write(
                run_dir.join("config.json"),
                serde_json::to_string_pretty(config).unwrap(),
            )
            .map_err(|e| e.to_string())?;
        }

        // Guardar metadata
        let metadata = serde_json::json!({
            "timestamp": chrono::Utc::now().to_rfc3339(),
            "run_id": run_id,
        });
        fs::write(
            run_dir.join("metadata.json"),
            serde_json::to_string_pretty(&metadata).unwrap(),
        )
        .map_err(|e| e.to_string())?;

        Ok(())
    }

    pub fn load(
        &self,
        run_id: &str,
    ) -> Result<(TrainingMetrics, Option<serde_json::Value>), String> {
        let run_dir = self.base_path.join(run_id);
        let metrics = TrainingMetrics::load_from_file(&run_dir.join("metrics.json"))?;
        let config = if run_dir.join("config.json").exists() {
            let content =
                fs::read_to_string(run_dir.join("config.json")).map_err(|e| e.to_string())?;
            Some(serde_json::from_str(&content).unwrap())
        } else {
            None
        };
        Ok((metrics, config))
    }

    pub fn list_runs(&self) -> Result<Vec<String>, String> {
        let entries = fs::read_dir(&self.base_path).map_err(|e| e.to_string())?;
        let mut results = Vec::new();
        for entry in entries {
            let entry = entry.map_err(|e| e.to_string())?;
            let ft = entry.file_type().map_err(|e| e.to_string())?;
            if ft.is_dir() {
                results.push(entry.file_name().to_string_lossy().to_string());
            }
        }
        Ok(results)
    }

    pub fn compare_runs(&self, run_ids: &[&str]) -> Result<String, String> {
        let mut results = Vec::new();
        for run_id in run_ids {
            if let Ok((metrics, _)) = self.load(run_id) {
                results.push((run_id.to_string(), metrics));
            }
        }
        Ok(TrainingComparator::generate_report(
            &results
                .iter()
                .map(|(n, m)| (n.as_str(), m))
                .collect::<Vec<_>>(),
        ))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_training_metrics_basic() {
        let mut metrics = TrainingMetrics::new();
        metrics.record_epoch(1.0, Some(0.8), 0.001, 10, 100);
        metrics.record_epoch(0.8, Some(0.7), 0.001, 10, 100);
        metrics.record_epoch(0.6, Some(0.6), 0.001, 10, 100);
        metrics.finalize(std::time::Duration::from_secs(30), false, None, None);

        assert_eq!(metrics.epoch_losses.len(), 3);
        assert!(metrics.best_val_loss.is_some());
        assert_eq!(metrics.best_epoch, 2);
    }

    #[test]
    fn test_overfitting_detection() {
        let mut metrics = TrainingMetrics::new();
        // Train loss bajando, val loss subiendo = overfitting
        metrics.record_epoch(1.0, Some(0.8), 0.001, 10, 100);
        metrics.record_epoch(0.8, Some(0.7), 0.001, 10, 100);
        metrics.record_epoch(0.6, Some(0.75), 0.001, 10, 100); // val sube
        metrics.record_epoch(0.4, Some(0.9), 0.001, 10, 100); // val sube más
        metrics.finalize(std::time::Duration::from_secs(40), false, None, None);

        assert!(metrics.is_overfitting(3, 0.001));
    }

    #[test]
    fn test_convergence_detection() {
        let mut metrics = TrainingMetrics::new();
        // Loss estabilizado
        for _ in 0..10 {
            metrics.record_epoch(0.5, Some(0.5), 0.001, 10, 100);
        }
        metrics.finalize(std::time::Duration::from_secs(100), false, None, None);

        assert!(metrics.has_converged(5, 0.01));
    }

    #[test]
    fn test_training_tracker() {
        let mut tracker = TrainingTracker::new(None);
        tracker.start_epoch();
        std::thread::sleep(std::time::Duration::from_millis(10));
        tracker.end_epoch(1.0, Some(0.8), 0.001, 100);

        tracker.finalize(false, None, None);
        let summary = tracker.get_summary();
        assert_eq!(summary.total_epochs, 1);
    }

    #[test]
    fn test_comparison() {
        let mut a = TrainingMetrics::new();
        a.record_epoch(1.0, Some(0.8), 0.001, 10, 100);
        a.record_epoch(0.8, Some(0.7), 0.001, 10, 100);
        a.finalize(std::time::Duration::from_secs(20), false, None, None);

        let mut b = TrainingMetrics::new();
        b.record_epoch(1.2, Some(0.9), 0.001, 10, 100);
        b.record_epoch(1.0, Some(0.8), 0.001, 10, 100);
        b.finalize(std::time::Duration::from_secs(25), false, None, None);

        let comparison = TrainingComparator::compare(&a, &b);
        assert!(comparison.a_better_val); // a tiene val loss menor
        assert!(comparison.a_faster); // a más rápido
    }

    #[test]
    fn test_training_validator() {
        let metrics = TrainingMetrics {
            final_val_loss: Some(1.5),
            final_train_loss: Some(1.0),
            total_duration_secs: 3600,
            peak_memory_mb: 2048,
            early_stopped: false,
            overfitting_detected: false,
            ..Default::default()
        };

        let thresholds = ValidationThresholds::default();
        let result = TrainingValidator::validate_against_thresholds(&metrics, &thresholds);
        assert!(result.passed);

        // Test failure case
        let bad_metrics = TrainingMetrics {
            final_val_loss: Some(3.0), // Exceeds threshold
            ..metrics.clone()
        };
        let result = TrainingValidator::validate_against_thresholds(&bad_metrics, &thresholds);
        assert!(!result.passed);
        assert!(result.errors.iter().any(|e| e.contains("Val loss")));
    }
}
