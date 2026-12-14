//! Routing adaptativo basado en evidencia observada.
//!
//! REQ-014: los pesos se calculan solo con resultados reales (outcomes de
//! routing y evidencia de medición/verificación). Sin evidencia, el peso es
//! neutral y la selección recae en el routing estático de `routing.rs`.
//! Cada ajuste y cada escalado queda registrado con timestamp y contexto.

use crate::routing::{
    ModelProfile, ModelRegistry, RouteRequest, RoutingDecision, RoutingPolicy, TaskClass,
};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, VecDeque};
use uuid::Uuid;

/// Peso neutral cuando no hay evidencia para un (modelo, task_class).
pub const NEUTRAL_WEIGHT: f32 = 0.5;

/// Configuración de routing adaptativo.
/// REQ-014
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct AdaptiveConfig {
    pub enabled: bool,
    /// Fuerza del prior en el suavizado: `1 / learning_rate` muestras
    /// equivalentes con media 0.5. No es una tasa de aprendizaje por paso.
    pub learning_rate: f32,
    pub window_size: usize,
    pub min_samples_for_adjustment: usize,
    pub history_path: Option<String>,
    /// Constante de exploración UCB. Se mantiene pequeña para no desplazar
    /// a un modelo con evidencia sólida solo por ser desconocido.
    pub ucb_c: f32,
    pub min_weight: f32,
    pub max_weight: f32,
    /// Si todos los pesos del conjunto capaz quedan por debajo de este
    /// umbral, se escala explícitamente al mayor perfil capaz.
    pub escalation_threshold: f32,
}

impl Default for AdaptiveConfig {
    fn default() -> Self {
        Self {
            enabled: false,
            learning_rate: 0.1,
            window_size: 1000,
            min_samples_for_adjustment: 10,
            history_path: Some("routing_history.json".to_string()),
            ucb_c: 0.1,
            min_weight: 0.0,
            max_weight: 1.0,
            escalation_threshold: 0.1,
        }
    }
}

impl AdaptiveConfig {
    fn validate(&self) -> Result<(), String> {
        if !self.learning_rate.is_finite() || self.learning_rate <= 0.0 {
            return Err("learning_rate debe ser un numero positivo".to_string());
        }
        if !self.ucb_c.is_finite() || self.ucb_c < 0.0 {
            return Err("ucb_c debe ser un numero no negativo".to_string());
        }
        if !self.min_weight.is_finite()
            || !self.max_weight.is_finite()
            || self.min_weight < 0.0
            || self.min_weight > self.max_weight
        {
            return Err("rango min_weight/max_weight invalido".to_string());
        }
        if !self.escalation_threshold.is_finite() || self.escalation_threshold < 0.0 {
            return Err("escalation_threshold debe ser un numero no negativo".to_string());
        }
        if self.window_size == 0 {
            return Err("window_size debe ser mayor que cero".to_string());
        }
        Ok(())
    }
}

/// Origen de una muestra de evidencia.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum EvidenceSource {
    Measurement,
    Verification,
    Manual,
}

/// Muestra agregada de evidencia para un (modelo, task_class).
///
/// `trials` y `successes` permiten representar tanto un outcome individual
/// como un `MeasurementResult` con varias corridas sin inventar muestras.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct EvidenceSample {
    pub id: String,
    pub task_class: TaskClass,
    /// Id del perfil de modelo (`ModelProfile.id`).
    pub model_id: String,
    pub trials: u32,
    pub successes: u32,
    pub latency_ms: u64,
    /// Energía medida por token (J/token, RAPL) cuando la medición la
    /// aporta. `None` = no medida; nunca se inventa un coste.
    #[serde(default)]
    pub energy_j_per_token: Option<f64>,
    pub source: EvidenceSource,
    pub context: String,
    pub timestamp: String,
}

impl EvidenceSample {
    fn validate(&self) -> Result<(), String> {
        if self.model_id.trim().is_empty() {
            return Err("EvidenceSample sin model_id".to_string());
        }
        if self.trials == 0 {
            return Err("EvidenceSample con trials=0".to_string());
        }
        if self.successes > self.trials {
            return Err(format!(
                "EvidenceSample invalida: successes {} > trials {}",
                self.successes, self.trials
            ));
        }
        if let Some(energy) = self.energy_j_per_token {
            if !energy.is_finite() || energy < 0.0 {
                return Err(format!(
                    "EvidenceSample invalida: energy_j_per_token debe ser finito y >= 0, recibido {energy}"
                ));
            }
        }
        Ok(())
    }
}

/// Registro de decisión de routing.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct RoutingDecisionRecord {
    pub id: String,
    pub task_class: TaskClass,
    /// Id del perfil de modelo (`ModelProfile.id`).
    pub model_id: String,
    pub model_profile_id: String,
    pub context_tokens: u32,
    pub timestamp: String,
    #[serde(default)]
    pub reason: String,
    /// Evidencia disponible para el perfil elegido en el momento de decidir.
    #[serde(default)]
    pub evidence_ids: Vec<String>,
}

/// Outcome de una decisión de routing.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct RoutingOutcome {
    pub decision_id: String,
    pub success: bool,
    pub latency_ms: u64,
    pub tokens_used: u32,
    pub error_type: Option<String>,
    pub timestamp: String,
}

/// Ajuste de peso calculado por `learn`.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct AdaptationRecord {
    pub timestamp: String,
    pub task_class: TaskClass,
    pub model_id: String,
    pub previous_weight: f32,
    pub new_weight: f32,
    pub trials: u64,
    pub successes: u64,
    pub avg_latency_ms: u64,
    pub reason: String,
    pub source_ids: Vec<String>,
}

/// Escalado explícito por pesos por debajo del umbral.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct EscalationRecord {
    pub timestamp: String,
    pub task_class: TaskClass,
    pub from_model: String,
    pub to_model: String,
    pub max_weight: f32,
    pub threshold: f32,
    pub reason: String,
}

/// Registro de reparabilidad: ¿escalar de modelo A a B realmente corrigió el problema?
///
/// Clave: (task_class, modelo_primario, modelo_respaldo)
/// Valor: tasa de éxito de la escalada (cuántas veces B corrigió lo que A falló).
/// Responde a: "cuando la salida del SLM se marcó como de baja confianza,
/// si escalar a ese modelo de respaldo específico realmente corrigió el problema"
/// (Sugerencia 8 del roadmap / P1/P2 #12).
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct RepairabilityRecord {
    pub timestamp: String,
    pub task_class: TaskClass,
    pub primary_model: String,
    pub backup_model: String,
    pub escalated: bool,
    pub success: bool,
    /// Confianza del modelo primario (0.0-1.0), si se conoce
    pub primary_confidence: Option<f32>,
}

/// Historial de routing (ventana deslizante).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RoutingHistory {
    pub decisions: VecDeque<RoutingDecisionRecord>,
    pub outcomes: VecDeque<RoutingOutcome>,
    pub evidence: VecDeque<EvidenceSample>,
    pub adaptations: VecDeque<AdaptationRecord>,
    pub escalations: VecDeque<EscalationRecord>,
    pub repairability: VecDeque<RepairabilityRecord>,
    pub window_size: usize,
}

impl RoutingHistory {
    pub fn new(window_size: usize) -> Self {
        Self {
            decisions: VecDeque::with_capacity(window_size.min(10_000)),
            outcomes: VecDeque::with_capacity(window_size.min(10_000)),
            evidence: VecDeque::with_capacity(window_size.min(10_000)),
            adaptations: VecDeque::with_capacity(window_size.min(10_000)),
            escalations: VecDeque::with_capacity(window_size.min(10_000)),
            repairability: VecDeque::with_capacity(window_size.min(10_000)),
            window_size,
        }
    }

    fn push_limited<T>(queue: &mut VecDeque<T>, value: T, window_size: usize) {
        if window_size == 0 {
            return;
        }
        if queue.len() >= window_size {
            queue.pop_front();
        }
        queue.push_back(value);
    }

    pub fn add_decision(&mut self, decision: RoutingDecisionRecord) {
        Self::push_limited(&mut self.decisions, decision, self.window_size);
    }

    pub fn add_outcome(&mut self, outcome: RoutingOutcome) {
        Self::push_limited(&mut self.outcomes, outcome, self.window_size);
    }

    pub fn add_evidence(&mut self, evidence: EvidenceSample) {
        Self::push_limited(&mut self.evidence, evidence, self.window_size);
    }

    pub fn add_adaptation(&mut self, adaptation: AdaptationRecord) {
        Self::push_limited(&mut self.adaptations, adaptation, self.window_size);
    }

    pub fn add_escalation(&mut self, escalation: EscalationRecord) {
        Self::push_limited(&mut self.escalations, escalation, self.window_size);
    }

    pub fn add_repairability(&mut self, record: RepairabilityRecord) {
        Self::push_limited(&mut self.repairability, record, self.window_size);
    }

    pub fn get_repairability(
        &self,
        task_class: &TaskClass,
        primary: &str,
        backup: &str,
    ) -> Option<f32> {
        let relevant: Vec<&RepairabilityRecord> = self
            .repairability
            .iter()
            .filter(|r| {
                r.task_class == *task_class
                    && r.primary_model == primary
                    && r.backup_model == backup
                    && r.escalated
            })
            .collect();
        if relevant.is_empty() {
            return None;
        }
        let successes = relevant.iter().filter(|r| r.success).count() as f32;
        Some(successes / relevant.len() as f32)
    }

    pub fn get_outcomes_for(&self, task_class: TaskClass, model_id: &str) -> Vec<&RoutingOutcome> {
        self.outcomes
            .iter()
            .filter(|outcome| {
                self.decisions.iter().any(|decision| {
                    decision.id == outcome.decision_id
                        && decision.task_class == task_class
                        && decision.model_id == model_id
                })
            })
            .collect()
    }
}

#[derive(Debug, Clone)]
struct KeyStats {
    trials: u64,
    successes: u64,
    latency_sum: u64,
    /// Suma ponderada por trials de J/token medido; None si ninguna
    /// evidencia de la clave lo midió.
    energy_weighted_sum: f64,
    energy_trials: u64,
    source_ids: Vec<String>,
}

impl KeyStats {
    fn new() -> Self {
        Self {
            trials: 0,
            successes: 0,
            latency_sum: 0,
            energy_weighted_sum: 0.0,
            energy_trials: 0,
            source_ids: Vec::new(),
        }
    }

    fn avg_energy_j_per_token(&self) -> Option<f64> {
        if self.energy_trials == 0 {
            None
        } else {
            Some(self.energy_weighted_sum / self.energy_trials as f64)
        }
    }

    fn avg_latency_ms(&self) -> u64 {
        self.latency_sum.checked_div(self.trials).unwrap_or(0)
    }
}

/// Router adaptativo.
/// REQ-014
pub struct AdaptiveRouter {
    pub config: AdaptiveConfig,
    pub history: RoutingHistory,
    /// (task_class, perfil de modelo) -> peso empírico en [min_weight, max_weight].
    pub model_weights: BTreeMap<(TaskClass, String), f32>,
    pub base_policy: RoutingPolicy,
}

impl AdaptiveRouter {
    pub fn new(config: AdaptiveConfig, base_policy: RoutingPolicy) -> Self {
        let window_size = config.window_size.max(1);
        Self {
            config,
            history: RoutingHistory::new(window_size),
            model_weights: BTreeMap::new(),
            base_policy,
        }
    }

    /// Carga decisiones, outcomes, evidencia, ajustes y pesos.
    ///
    /// Es compatible con historiales antiguos que solo tenían
    /// `decisions`/`outcomes`.
    pub fn load_history(&mut self, path: &std::path::Path) -> Result<(), String> {
        if !path.exists() {
            return Ok(());
        }
        let content = std::fs::read_to_string(path)
            .map_err(|e| format!("No se pudo leer {}: {}", path.display(), e))?;
        let data: HistoryFile = serde_json::from_str(&content)
            .map_err(|e| format!("Historial invalido en {}: {}", path.display(), e))?;

        for decision in data.decisions {
            self.history.add_decision(decision);
        }
        for outcome in data.outcomes {
            self.history.add_outcome(outcome);
        }
        for evidence in data.evidence {
            self.history.add_evidence(evidence);
        }
        for adaptation in data.adaptations {
            self.history.add_adaptation(adaptation);
        }
        for escalation in data.escalations {
            self.history.add_escalation(escalation);
        }
        for record in data.weights {
            self.model_weights
                .insert((record.task_class, record.model_id), record.weight);
        }

        Ok(())
    }

    pub fn save_history(&self, path: &std::path::Path) -> Result<(), String> {
        let weights: Vec<WeightRecord> = self
            .model_weights
            .iter()
            .map(|((task_class, model_id), weight)| WeightRecord {
                task_class: *task_class,
                model_id: model_id.clone(),
                weight: *weight,
            })
            .collect();
        let data = HistoryFile {
            version: 1,
            decisions: self.history.decisions.iter().cloned().collect(),
            outcomes: self.history.outcomes.iter().cloned().collect(),
            evidence: self.history.evidence.iter().cloned().collect(),
            adaptations: self.history.adaptations.iter().cloned().collect(),
            escalations: self.history.escalations.iter().cloned().collect(),
            weights,
        };
        let content = serde_json::to_string_pretty(&data)
            .map_err(|e| format!("Error serializando historial: {}", e))?;
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)
                .map_err(|e| format!("No se pudo crear {}: {}", parent.display(), e))?;
        }
        std::fs::write(path, content)
            .map_err(|e| format!("No se pudo escribir {}: {}", path.display(), e))
    }

    /// Registra una decisión de routing.
    pub fn record_decision(
        &mut self,
        request: &RouteRequest,
        decision: &RoutingDecision,
    ) -> String {
        if !self.config.enabled {
            return String::new();
        }

        let decision_id = Uuid::new_v4().to_string();
        let evidence_ids: Vec<String> = self
            .history
            .evidence
            .iter()
            .rev()
            .filter(|evidence| {
                evidence.task_class == request.task_class
                    && evidence.model_id == decision.selected.id
            })
            .take(10)
            .map(|evidence| evidence.id.clone())
            .collect();
        let record = RoutingDecisionRecord {
            id: decision_id.clone(),
            task_class: request.task_class,
            model_id: decision.selected.id.clone(),
            model_profile_id: decision.selected.id.clone(),
            context_tokens: request.estimated_prompt_tokens,
            timestamp: chrono::Utc::now().to_rfc3339(),
            reason: decision.reason.clone(),
            evidence_ids,
        };
        self.history.add_decision(record);
        decision_id
    }

    /// Registra el resultado de una decisión.
    pub fn record_outcome(
        &mut self,
        decision_id: String,
        success: bool,
        latency_ms: u64,
        tokens_used: u32,
        error_type: Option<String>,
    ) {
        if !self.config.enabled {
            return;
        }

        let outcome = RoutingOutcome {
            decision_id,
            success,
            latency_ms,
            tokens_used,
            error_type,
            timestamp: chrono::Utc::now().to_rfc3339(),
        };
        self.history.add_outcome(outcome);
    }

    /// Registra evidencia externa (medición, verificación o manual).
    pub fn record_evidence(&mut self, evidence: EvidenceSample) -> Result<(), String> {
        if !self.config.enabled {
            return Err("routing adaptativo deshabilitado: no se registra evidencia".to_string());
        }
        evidence.validate()?;
        self.history.add_evidence(evidence);
        Ok(())
    }

    /// Registra un escalado explícito.
    pub fn record_escalation(&mut self, escalation: EscalationRecord) {
        if self.config.enabled {
            self.history.add_escalation(escalation);
        }
    }

    /// Registra la reparabilidad de una escalada (P1/P2 #12).
    ///
    /// Cuando un modelo primario falla y se escala a un modelo de respaldo,
    /// se registra si la escalada realmente corrigió el problema.
    /// Clave: (task_class, primary_model, backup_model).
    pub fn record_repairability(
        &mut self,
        task_class: TaskClass,
        primary_model: String,
        backup_model: String,
        success: bool,
        primary_confidence: Option<f32>,
    ) {
        if !self.config.enabled {
            return;
        }
        let record = RepairabilityRecord {
            timestamp: chrono::Utc::now().to_rfc3339(),
            task_class,
            primary_model,
            backup_model,
            escalated: true,
            success,
            primary_confidence,
        };
        self.history.add_repairability(record);
    }

    fn collect_stats(&self) -> BTreeMap<(TaskClass, String), KeyStats> {
        let mut stats: BTreeMap<(TaskClass, String), KeyStats> = BTreeMap::new();

        for outcome in &self.history.outcomes {
            if let Some(decision) = self
                .history
                .decisions
                .iter()
                .find(|decision| decision.id == outcome.decision_id)
            {
                let entry = stats
                    .entry((decision.task_class, decision.model_id.clone()))
                    .or_insert_with(KeyStats::new);
                entry.trials += 1;
                if outcome.success {
                    entry.successes += 1;
                }
                entry.latency_sum += outcome.latency_ms;
                entry.source_ids.push(decision.id.clone());
            }
        }

        for evidence in &self.history.evidence {
            let entry = stats
                .entry((evidence.task_class, evidence.model_id.clone()))
                .or_insert_with(KeyStats::new);
            entry.trials += u64::from(evidence.trials);
            entry.successes += u64::from(evidence.successes);
            entry.latency_sum += evidence.latency_ms * u64::from(evidence.trials);
            if let Some(energy) = evidence.energy_j_per_token {
                if energy.is_finite() && energy >= 0.0 {
                    entry.energy_weighted_sum += energy * f64::from(evidence.trials);
                    entry.energy_trials += u64::from(evidence.trials);
                }
            }
            entry.source_ids.push(evidence.id.clone());
        }

        stats
    }

    /// Aprende de la evidencia acumulada y ajusta pesos.
    ///
    /// El peso es una probabilidad de éxito suavizada con un prior neutral
    /// (media 0.5) y penalizada si la latencia media supera 5 s. No se
    /// inventan muestras: sin evidencia suficiente se conserva el peso neutral.
    pub fn learn(&mut self) {
        if !self.config.enabled || self.config.validate().is_err() {
            return;
        }

        let stats = self.collect_stats();
        let prior_strength = (1.0 / f64::from(self.config.learning_rate.max(0.01))).max(1.0);

        for ((task_class, model_id), key_stats) in stats {
            if key_stats.trials < self.config.min_samples_for_adjustment as u64 {
                continue;
            }

            let trials = key_stats.trials as f64;
            let successes = key_stats.successes as f64;
            let success_rate = (successes + 0.5 * prior_strength) / (trials + prior_strength);
            let avg_latency = key_stats.avg_latency_ms();
            let latency_factor = if avg_latency > 5_000 { 0.9 } else { 1.0 };
            let empirical = (success_rate * latency_factor) as f32;
            let new_weight = empirical.clamp(self.config.min_weight, self.config.max_weight);

            let key = (task_class, model_id.clone());
            let previous_weight = self
                .model_weights
                .get(&key)
                .copied()
                .unwrap_or(NEUTRAL_WEIGHT);

            if (new_weight - previous_weight).abs() <= 1e-4 {
                continue;
            }

            self.model_weights.insert(key, new_weight);
            let source_ids: Vec<String> = key_stats.source_ids.into_iter().rev().take(20).collect();
            self.history.add_adaptation(AdaptationRecord {
                timestamp: chrono::Utc::now().to_rfc3339(),
                task_class,
                model_id,
                previous_weight,
                new_weight,
                trials: key_stats.trials,
                successes: key_stats.successes,
                avg_latency_ms: avg_latency,
                reason: format!(
                    "exitos {}/{}; latencia media {} ms; prior {:.1} muestras; fuentes {}",
                    key_stats.successes,
                    key_stats.trials,
                    avg_latency,
                    prior_strength,
                    source_ids.len()
                ),
                source_ids,
            });
        }
    }

    /// Peso empírico aprendido; neutral si no hay evidencia suficiente.
    pub fn get_weight(&self, task_class: &TaskClass, model_id: &str) -> f32 {
        self.model_weights
            .get(&(*task_class, model_id.to_string()))
            .copied()
            .unwrap_or(NEUTRAL_WEIGHT)
            .clamp(self.config.min_weight, self.config.max_weight)
    }

    /// Score UCB usado solo para ordenar candidatos: peso + exploración.
    pub fn score(&self, task_class: &TaskClass, model_id: &str) -> f32 {
        let stats = self.collect_stats();
        let total_trials: u64 = stats
            .iter()
            .filter(|((class, _), _)| class == task_class)
            .map(|(_, key_stats)| key_stats.trials)
            .sum();
        if total_trials == 0 {
            return self.get_weight(task_class, model_id);
        }

        let node_trials = stats
            .get(&(*task_class, model_id.to_string()))
            .map(|key_stats| key_stats.trials)
            .unwrap_or(0);
        let bonus = f64::from(self.config.ucb_c)
            * (((total_trials as f64) + 1.0).ln() / ((node_trials as f64) + 1.0)).sqrt();
        self.get_weight(task_class, model_id) + bonus as f32
    }

    /// Estadísticas acumuladas: (trials, successes, avg_latency_ms).
    pub fn stats_for(&self, task_class: &TaskClass, model_id: &str) -> Option<(u64, u64, u64)> {
        self.collect_stats()
            .get(&(*task_class, model_id.to_string()))
            .map(|key_stats| {
                (
                    key_stats.trials,
                    key_stats.successes,
                    key_stats.avg_latency_ms(),
                )
            })
    }
}

#[derive(Debug, Serialize, Deserialize)]
struct HistoryFile {
    #[serde(default = "default_history_version")]
    version: u32,
    #[serde(default)]
    decisions: Vec<RoutingDecisionRecord>,
    #[serde(default)]
    outcomes: Vec<RoutingOutcome>,
    #[serde(default)]
    evidence: Vec<EvidenceSample>,
    #[serde(default)]
    adaptations: Vec<AdaptationRecord>,
    #[serde(default)]
    escalations: Vec<EscalationRecord>,
    #[serde(default)]
    weights: Vec<WeightRecord>,
}

fn default_history_version() -> u32 {
    1
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct WeightRecord {
    task_class: TaskClass,
    model_id: String,
    weight: f32,
}

/// Resultado de una decisión adaptativa.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AdaptiveDecision {
    pub decision: RoutingDecision,
    pub decision_id: String,
    pub score: f32,
    pub escalated: bool,
    /// Modelo de respaldo (backup) que se habría usado si escalaba
    pub fallback_model: Option<String>,
    pub rationale: String,
    pub evidence_ids: Vec<String>,
}

/// Wrapper para ModelRegistry con routing adaptativo.
pub struct AdaptiveModelRegistry {
    pub registry: ModelRegistry,
    pub router: AdaptiveRouter,
}

impl AdaptiveModelRegistry {
    pub fn new(registry: ModelRegistry, router: AdaptiveRouter) -> Self {
        Self { registry, router }
    }

    /// Selecciona un perfil real entre los capaces.
    ///
    /// - Tareas abiertas/riesgo alto conservan la restricción al mayor perfil.
    /// - Sin evidencia, el score empata y se usa la decisión estática.
    /// - Si todos los pesos del conjunto capaz están bajo el umbral, se
    ///   escala explícitamente al mayor perfil y se registra el motivo.
    pub fn route(
        &mut self,
        request: &RouteRequest,
        policy: &RoutingPolicy,
    ) -> Result<AdaptiveDecision, String> {
        if !self.router.config.enabled {
            let decision = self.registry.route(request, policy)?;
            return Ok(AdaptiveDecision {
                decision,
                decision_id: String::new(),
                score: NEUTRAL_WEIGHT,
                escalated: false,
                fallback_model: None,
                rationale: "routing adaptativo deshabilitado: se usa routing estatico".to_string(),
                evidence_ids: Vec::new(),
            });
        }

        let mut candidates = self.registry.capable_profiles(request, policy)?;
        candidates.sort_by(|a, b| {
            let a_size = a.parameter_count_b.unwrap_or(f64::INFINITY);
            let b_size = b.parameter_count_b.unwrap_or(f64::INFINITY);
            a_size.total_cmp(&b_size).then_with(|| a.id.cmp(&b.id))
        });
        let baseline = self.registry.route(request, policy)?;

        let pool: Vec<ModelProfile> = if request.needs_large_model() {
            let max_size = candidates
                .iter()
                .map(|profile| profile.parameter_count_b.unwrap_or(f64::INFINITY))
                .fold(f64::NEG_INFINITY, f64::max);
            let largest: Vec<ModelProfile> = candidates
                .iter()
                .filter(|profile| profile.parameter_count_b.unwrap_or(f64::INFINITY) == max_size)
                .cloned()
                .collect();
            if largest.is_empty() {
                vec![baseline.selected.clone()]
            } else {
                largest
            }
        } else {
            candidates.clone()
        };

        // Calcular coste máximo entre candidatos para normalizar
        let max_cost_usd: f64 = pool
            .iter()
            .filter_map(|p| p.estimate_cost(1000, 1000).usd)
            .fold(0.0f64, f64::max);

        let scores: BTreeMap<String, f32> = pool
            .iter()
            .map(|profile| {
                let base_score = self.router.score(&request.task_class, &profile.id);
                // Factor de tasa de aceptación observada (measured_success_rate)
                let acceptance = profile.measured_success_rate.unwrap_or(1.0);
                // Factor de coste: modelos más baratos obtienen mayor score
                let cost_usd = profile.estimate_cost(1000, 1000).usd.unwrap_or(0.0);
                let cost_factor = if max_cost_usd > 0.0 {
                    1.0 - (cost_usd / max_cost_usd) * 0.3
                } else {
                    1.0
                };
                let adjusted = base_score * acceptance * cost_factor as f32;
                (profile.id.clone(), adjusted)
            })
            .collect();

        let all_below_threshold = pool.len() > 1
            && pool.iter().all(|profile| {
                self.router.get_weight(&request.task_class, &profile.id)
                    < self.router.config.escalation_threshold
            });

        let (selected, escalated, rationale) = if all_below_threshold {
            let selected = candidates.last().expect("candidates no esta vacio").clone();
            let max_weight = pool
                .iter()
                .map(|profile| self.router.get_weight(&request.task_class, &profile.id))
                .fold(f32::NEG_INFINITY, f32::max);
            self.router.record_escalation(EscalationRecord {
                timestamp: chrono::Utc::now().to_rfc3339(),
                task_class: request.task_class,
                from_model: baseline.selected.id.clone(),
                to_model: selected.id.clone(),
                max_weight,
                threshold: self.router.config.escalation_threshold,
                reason: format!(
                    "todos los pesos del conjunto capaz estan por debajo de {:.2}; se escala al mayor perfil",
                    self.router.config.escalation_threshold
                ),
            });
            (
                selected,
                true,
                "escalado explicito: todos los pesos estan por debajo del umbral".to_string(),
            )
        } else {
            let mut ranked: Vec<&ModelProfile> = pool.iter().collect();
            ranked.sort_by(|a, b| {
                let score_a = scores.get(&a.id).copied().unwrap_or(NEUTRAL_WEIGHT);
                let score_b = scores.get(&b.id).copied().unwrap_or(NEUTRAL_WEIGHT);
                score_b
                    .total_cmp(&score_a)
                    .then_with(|| {
                        a.parameter_count_b
                            .unwrap_or(f64::INFINITY)
                            .total_cmp(&b.parameter_count_b.unwrap_or(f64::INFINITY))
                    })
                    .then_with(|| a.id.cmp(&b.id))
            });
            let best = *ranked.first().expect("pool no esta vacio");
            let baseline_in_pool = pool
                .iter()
                .find(|profile| profile.id == baseline.selected.id);
            // Desempate energético (Tema 8/10): entre candidatos con peso
            // de precisión empatado (<= 0.02), gana el de menor J/token
            // MEDIDO. Fuera del margen manda la precisión; sin energía
            // medida en ambos, orden actual. Nunca sacrifica precisión
            // sustancial por vatios.
            const ENERGY_TIE_MARGIN: f32 = 0.02;
            let energy_of = |id: &str| {
                self.router
                    .collect_stats()
                    .get(&(request.task_class, id.to_string()))
                    .and_then(|stats| stats.avg_energy_j_per_token())
            };
            let best_energy = energy_of(&best.id);
            let baseline_energy = baseline_in_pool.and_then(|profile| energy_of(&profile.id));
            let energy_pick = ranked
                .iter()
                .filter(|profile| {
                    let weight = self.router.get_weight(&request.task_class, &profile.id);
                    let best_weight = self.router.get_weight(&request.task_class, &best.id);
                    (weight - best_weight).abs() <= ENERGY_TIE_MARGIN
                })
                .filter_map(|profile| energy_of(&profile.id).map(|energy| (energy, *profile)))
                .min_by(|a, b| a.0.total_cmp(&b.0))
                .map(|(_, profile)| profile);

            let selected = match baseline_in_pool {
                Some(baseline_profile)
                    if (scores.get(&best.id).copied().unwrap_or(NEUTRAL_WEIGHT)
                        - scores
                            .get(&baseline_profile.id)
                            .copied()
                            .unwrap_or(NEUTRAL_WEIGHT))
                    .abs()
                        <= 0.05 =>
                {
                    // Dentro del empate con la decisión estática, el
                    // desempate energético solo actúa si el baseline no
                    // tiene energía medida o cuesta más que la alternativa.
                    match (energy_pick, baseline_energy) {
                        (Some(pick), Some(base_e)) if pick.id != baseline_profile.id => {
                            let pick_weight = self.router.get_weight(&request.task_class, &pick.id);
                            let base_weight = self
                                .router
                                .get_weight(&request.task_class, &baseline_profile.id);
                            if (pick_weight - base_weight).abs() <= ENERGY_TIE_MARGIN
                                && energy_of(&pick.id).unwrap_or(f64::INFINITY) < base_e
                            {
                                pick
                            } else {
                                baseline_profile
                            }
                        }
                        _ => baseline_profile,
                    }
                }
                _ => match energy_pick {
                    Some(pick)
                        if (self.router.get_weight(&request.task_class, &pick.id)
                            - self.router.get_weight(&request.task_class, &best.id))
                        .abs()
                            <= ENERGY_TIE_MARGIN
                            && best_energy.is_some() =>
                    {
                        pick
                    }
                    _ => best,
                },
            };
            let score = scores.get(&selected.id).copied().unwrap_or(NEUTRAL_WEIGHT);
            let weight = self.router.get_weight(&request.task_class, &selected.id);
            (
                selected.clone(),
                false,
                format!(
                    "routing adaptativo: score {:.3} (peso {:.3}, exploracion UCB c={:.2})",
                    score, weight, self.router.config.ucb_c
                ),
            )
        };

        let fallback = pool
            .iter()
            .filter(|profile| profile.id != selected.id)
            .max_by(|a, b| {
                let score_a = scores.get(&a.id).copied().unwrap_or(NEUTRAL_WEIGHT);
                let score_b = scores.get(&b.id).copied().unwrap_or(NEUTRAL_WEIGHT);
                score_a.total_cmp(&score_b).then_with(|| b.id.cmp(&a.id))
            })
            .cloned()
            .or_else(|| {
                candidates
                    .iter()
                    .rev()
                    .find(|profile| profile.id != selected.id)
                    .cloned()
            });

        let fallback_for_decision = fallback.clone();
        let fallback_for_return = fallback.clone();
        let mut decision = ModelRegistry::build_decision(
            request,
            policy,
            selected.clone(),
            fallback_for_decision,
            rationale.clone(),
        );
        decision.warnings.push(format!(
            "routing adaptativo: peso {:.3}, score {:.3}",
            self.router.get_weight(&request.task_class, &selected.id),
            scores.get(&selected.id).copied().unwrap_or(NEUTRAL_WEIGHT)
        ));
        if escalated {
            decision
                .warnings
                .push("escalado explicito registrado en routing_history.json".to_string());
        }

        let decision_id = self.router.record_decision(request, &decision);
        let evidence_ids = self
            .router
            .history
            .evidence
            .iter()
            .rev()
            .filter(|evidence| {
                evidence.task_class == request.task_class && evidence.model_id == selected.id
            })
            .take(10)
            .map(|evidence| evidence.id.clone())
            .collect();

        Ok(AdaptiveDecision {
            decision,
            decision_id,
            score: scores.get(&selected.id).copied().unwrap_or(NEUTRAL_WEIGHT),
            escalated,
            fallback_model: fallback_for_return.as_ref().map(|p| p.id.clone()),
            rationale,
            evidence_ids,
        })
    }

    pub fn record_outcome(
        &mut self,
        decision_id: String,
        success: bool,
        latency_ms: u64,
        tokens_used: u32,
        error_type: Option<String>,
    ) {
        self.router
            .record_outcome(decision_id, success, latency_ms, tokens_used, error_type);
        self.router.learn();
    }

    pub fn save_history(&self, path: &std::path::Path) -> Result<(), String> {
        self.router.save_history(path)
    }

    pub fn load_history(&mut self, path: &std::path::Path) -> Result<(), String> {
        self.router.load_history(path)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::routing::{RiskLevel, TaskConstraint};

    fn profile(id: &str, size: f64) -> ModelProfile {
        ModelProfile::new(id, "http://localhost:8080/v1", id)
            .with_parameters(size)
            .with_context(32768, 4096)
            .with_task_classes(TaskClass::all())
    }

    fn registry() -> ModelRegistry {
        ModelRegistry::new(vec![profile("small", 3.0), profile("large", 30.0)]).unwrap()
    }

    fn request() -> RouteRequest {
        RouteRequest {
            task_class: TaskClass::CodeEdit,
            constraint: TaskConstraint::SchemaBound,
            risk: RiskLevel::Low,
            estimated_prompt_tokens: 1000,
            estimated_completion_tokens: 500,
            requires_reasoning: false,
        }
    }

    fn config(min_samples: usize) -> AdaptiveConfig {
        AdaptiveConfig {
            enabled: true,
            min_samples_for_adjustment: min_samples,
            ..AdaptiveConfig::default()
        }
    }

    fn record_evidence_with_energy(
        router: &mut AdaptiveRouter,
        model_id: &str,
        successes: u32,
        trials: u32,
        energy_j_per_token: Option<f64>,
    ) {
        router
            .record_evidence(EvidenceSample {
                id: Uuid::new_v4().to_string(),
                task_class: TaskClass::CodeEdit,
                model_id: model_id.to_string(),
                trials,
                successes,
                latency_ms: 100,
                energy_j_per_token,
                source: EvidenceSource::Measurement,
                context: "test-energy".to_string(),
                timestamp: chrono::Utc::now().to_rfc3339(),
            })
            .unwrap();
    }

    fn record_evidence(router: &mut AdaptiveRouter, model_id: &str, successes: u32, trials: u32) {
        router
            .record_evidence(EvidenceSample {
                id: Uuid::new_v4().to_string(),
                task_class: TaskClass::CodeEdit,
                model_id: model_id.to_string(),
                trials,
                successes,
                latency_ms: 100,
                energy_j_per_token: None,
                source: EvidenceSource::Measurement,
                context: "test".to_string(),
                timestamp: chrono::Utc::now().to_rfc3339(),
            })
            .unwrap();
    }

    #[test]
    fn adaptive_config_defaults() {
        let config = AdaptiveConfig::default();
        assert!(!config.enabled);
        assert_eq!(config.learning_rate, 0.1);
        assert_eq!(config.window_size, 1000);
        assert_eq!(config.min_samples_for_adjustment, 10);
        assert!(config.escalation_threshold > 0.0);
    }

    #[test]
    fn history_window_respected() {
        let mut history = RoutingHistory::new(2);
        for i in 0..3 {
            history.add_decision(RoutingDecisionRecord {
                id: format!("d{}", i),
                task_class: TaskClass::CodeEdit,
                model_id: "small".to_string(),
                model_profile_id: "small".to_string(),
                context_tokens: 100,
                timestamp: chrono::Utc::now().to_rfc3339(),
                reason: "test".to_string(),
                evidence_ids: Vec::new(),
            });
        }
        assert_eq!(history.decisions.len(), 2);
        assert_eq!(history.decisions.front().unwrap().id, "d1");
    }

    #[test]
    fn learn_increases_weight_with_successes() {
        let mut router = AdaptiveRouter::new(config(5), RoutingPolicy::default());
        record_evidence(&mut router, "small", 10, 10);
        router.learn();
        assert!(router.get_weight(&TaskClass::CodeEdit, "small") > NEUTRAL_WEIGHT);
    }

    #[test]
    fn learn_decreases_weight_with_failures() {
        let mut router = AdaptiveRouter::new(config(5), RoutingPolicy::default());
        record_evidence(&mut router, "small", 0, 10);
        router.learn();
        assert!(router.get_weight(&TaskClass::CodeEdit, "small") < NEUTRAL_WEIGHT);
    }

    #[test]
    fn learn_ignores_below_min_samples() {
        let mut router = AdaptiveRouter::new(config(10), RoutingPolicy::default());
        record_evidence(&mut router, "small", 1, 1);
        router.learn();
        assert_eq!(
            router.get_weight(&TaskClass::CodeEdit, "small"),
            NEUTRAL_WEIGHT
        );
    }

    #[test]
    fn get_weight_uses_learned_value() {
        let mut router = AdaptiveRouter::new(config(5), RoutingPolicy::default());
        record_evidence(&mut router, "small", 10, 10);
        router.learn();
        let learned = router.get_weight(&TaskClass::CodeEdit, "small");
        assert!((learned - NEUTRAL_WEIGHT).abs() > 1e-3);
        assert_eq!(
            router
                .model_weights
                .get(&(TaskClass::CodeEdit, "small".to_string())),
            Some(&learned)
        );
    }

    #[test]
    fn ucb_score_gives_exploration_bonus_to_unseen_model() {
        let mut router = AdaptiveRouter::new(config(5), RoutingPolicy::default());
        // 3/5 éxitos dejan el peso explorado por debajo del neutral (0.5); el
        // bonus UCB es lo que hace que el modelo no visto puntúe por encima.
        record_evidence(&mut router, "small", 3, 5);
        router.learn();
        let small_score = router.score(&TaskClass::CodeEdit, "small");
        let unseen_score = router.score(&TaskClass::CodeEdit, "large");
        assert!(unseen_score > small_score);
        assert!(unseen_score > NEUTRAL_WEIGHT);
    }

    #[test]
    fn adaptive_selection_prefers_better_weight() {
        let mut router = AdaptiveRouter::new(config(5), RoutingPolicy::default());
        record_evidence(&mut router, "large", 10, 10);
        record_evidence(&mut router, "small", 0, 10);
        router.learn();
        let mut adaptive = AdaptiveModelRegistry::new(registry(), router);
        let decision = adaptive
            .route(&request(), &RoutingPolicy::default())
            .unwrap();
        assert_eq!(decision.decision.selected.id, "large");
        assert!(!decision.escalated);
    }

    #[test]
    fn cold_start_preserves_static_routing() {
        let router = AdaptiveRouter::new(config(10), RoutingPolicy::default());
        let mut adaptive = AdaptiveModelRegistry::new(registry(), router);
        let decision = adaptive
            .route(&request(), &RoutingPolicy::default())
            .unwrap();
        assert_eq!(decision.decision.selected.id, "small");
        assert_eq!(decision.score, NEUTRAL_WEIGHT);
    }

    #[test]
    fn explicit_escalation_when_all_weights_below_threshold() {
        let mut router = AdaptiveRouter::new(config(2), RoutingPolicy::default());
        record_evidence(&mut router, "small", 0, 100);
        record_evidence(&mut router, "large", 0, 100);
        router.learn();
        assert!(router
            .model_weights
            .values()
            .all(|weight| *weight < router.config.escalation_threshold));
        let mut adaptive = AdaptiveModelRegistry::new(registry(), router);
        let decision = adaptive
            .route(&request(), &RoutingPolicy::default())
            .unwrap();
        assert!(decision.escalated);
        assert_eq!(decision.decision.selected.id, "large");
        assert_eq!(adaptive.router.history.escalations.len(), 1);
    }

    #[test]
    fn open_ended_request_stays_on_largest_model() {
        let mut router = AdaptiveRouter::new(config(5), RoutingPolicy::default());
        record_evidence(&mut router, "small", 10, 10);
        record_evidence(&mut router, "large", 0, 10);
        router.learn();
        let mut adaptive = AdaptiveModelRegistry::new(registry(), router);
        let mut req = request();
        req.constraint = TaskConstraint::OpenEnded;
        let decision = adaptive.route(&req, &RoutingPolicy::default()).unwrap();
        assert_eq!(decision.decision.selected.id, "large");
    }

    #[test]
    fn history_round_trip_preserves_weights_and_records() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("history.json");
        let mut router = AdaptiveRouter::new(config(5), RoutingPolicy::default());
        record_evidence(&mut router, "small", 10, 10);
        router.learn();
        let baseline = registry()
            .route(&request(), &RoutingPolicy::default())
            .unwrap();
        let decision_id = router.record_decision(&request(), &baseline);
        router.record_outcome(decision_id, true, 100, 50, None);
        router.save_history(&path).unwrap();

        let mut loaded = AdaptiveRouter::new(config(5), RoutingPolicy::default());
        loaded.load_history(&path).unwrap();
        assert_eq!(loaded.history.evidence.len(), 1);
        assert_eq!(loaded.history.outcomes.len(), 1);
        assert_eq!(loaded.history.adaptations.len(), 1);
        assert_eq!(
            loaded.get_weight(&TaskClass::CodeEdit, "small"),
            router.get_weight(&TaskClass::CodeEdit, "small")
        );
    }

    #[test]
    fn outcome_without_matching_decision_is_ignored() {
        let mut router = AdaptiveRouter::new(config(1), RoutingPolicy::default());
        router.record_outcome("missing".to_string(), true, 100, 10, None);
        router.learn();
        assert!(router.model_weights.is_empty());
    }

    #[test]
    fn energy_tiebreak_prefers_cheaper_model_on_equal_weight() {
        // Misma evidencia de precisión; J/token invertido a propósito:
        // el estático elige "small" (menor), pero "small" cuesta 10x
        // más por token. Sin desempate energético ganaría "small" por la
        // rama baseline; con él debe ganar "large" (barato medido).
        let mut router = AdaptiveRouter::new(config(5), RoutingPolicy::default());
        record_evidence_with_energy(&mut router, "small", 10, 10, Some(0.010));
        record_evidence_with_energy(&mut router, "large", 10, 10, Some(0.001));
        router.learn();
        let w_small = router.get_weight(&TaskClass::CodeEdit, "small");
        let w_large = router.get_weight(&TaskClass::CodeEdit, "large");
        assert!(
            (w_small - w_large).abs() <= 0.02,
            "precondición del empate: small={w_small} large={w_large}"
        );
        let mut adaptive = AdaptiveModelRegistry::new(registry(), router);
        let decision = adaptive
            .route(&request(), &RoutingPolicy::default())
            .unwrap();
        assert_eq!(
            decision.decision.selected.id, "large",
            "con precisión empatada debe ganar el J/token medido menor"
        );
    }

    #[test]
    fn energy_never_overrides_clear_precision_gap() {
        // small es 10x más barato pero mucho peor: no debe ganar.
        let mut router = AdaptiveRouter::new(config(5), RoutingPolicy::default());
        record_evidence_with_energy(&mut router, "small", 0, 20, Some(0.0005));
        record_evidence_with_energy(&mut router, "large", 20, 20, Some(0.010));
        router.learn();
        let mut adaptive = AdaptiveModelRegistry::new(registry(), router);
        let decision = adaptive
            .route(&request(), &RoutingPolicy::default())
            .unwrap();
        assert_eq!(decision.decision.selected.id, "large");
    }

    #[test]
    fn invalid_energy_evidence_is_rejected() {
        let mut router = AdaptiveRouter::new(config(5), RoutingPolicy::default());
        let err = router.record_evidence(EvidenceSample {
            id: "bad-energy".to_string(),
            task_class: TaskClass::CodeEdit,
            model_id: "small".to_string(),
            trials: 1,
            successes: 1,
            latency_ms: 100,
            energy_j_per_token: Some(f64::NAN),
            source: EvidenceSource::Measurement,
            context: "test".to_string(),
            timestamp: chrono::Utc::now().to_rfc3339(),
        });
        assert!(err.is_err(), "NaN en J/token debe rechazarse");
        assert!(router.history.evidence.is_empty());
    }

    #[test]
    fn disabled_router_does_not_record() {
        let mut router = AdaptiveRouter::new(AdaptiveConfig::default(), RoutingPolicy::default());
        assert!(router
            .record_evidence(EvidenceSample {
                id: "e".to_string(),
                task_class: TaskClass::CodeEdit,
                model_id: "small".to_string(),
                trials: 1,
                successes: 1,
                latency_ms: 100,
                energy_j_per_token: None,
                source: EvidenceSource::Verification,
                context: "test".to_string(),
                timestamp: chrono::Utc::now().to_rfc3339(),
            })
            .is_err());
        assert!(router.history.evidence.is_empty());
    }
}
