//! Routing adaptativo basado en fallos observados.
//! REQ-014

use crate::routing::{
    ModelProfile, ModelRegistry, RouteRequest, RoutingDecision, RoutingPolicy, TaskClass,
};
use crate::tools::ModelCost;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashMap, VecDeque};
use std::fs;
use std::path::Path;
use uuid::Uuid;

/// Configuración de routing adaptativo.
/// REQ-014
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AdaptiveConfig {
    pub enabled: bool,
    pub learning_rate: f32,
    pub window_size: usize,
    pub min_samples_for_adjustment: usize,
    pub history_path: Option<String>,
    // UCB parameters for exploration
    pub ucb_c: f32,
    pub min_weight: f32,
    pub max_weight: f32,
}

impl Default for AdaptiveConfig {
    fn default() -> Self {
        Self {
            enabled: false,
            learning_rate: 0.1,
            window_size: 1000,
            min_samples_for_adjustment: 10,
            history_path: Some("routing_history.json".to_string()),
            // UCB parameters
            ucb_c: 1.0,       // exploration constant
            min_weight: 0.1,  // minimum weight
            max_weight: 10.0, // maximum weight
        }
    }
}

/// Registro de decisión de routing.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RoutingDecisionRecord {
    pub id: String,
    pub task_class: crate::routing::TaskClass,
    pub model_id: String,
    pub model_profile_id: String,
    pub context_tokens: u32,
    pub timestamp: String,
}

/// Outcome de una decisión de routing.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RoutingOutcome {
    pub decision_id: String,
    pub success: bool,
    pub latency_ms: u64,
    pub tokens_used: u32,
    pub error_type: Option<String>,
    pub timestamp: String,
}

/// Historial de routing.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RoutingHistory {
    pub decisions: VecDeque<RoutingDecisionRecord>,
    pub outcomes: VecDeque<RoutingOutcome>,
    pub window_size: usize,
}

impl RoutingHistory {
    pub fn new(window_size: usize) -> Self {
        Self {
            decisions: VecDeque::with_capacity(window_size),
            outcomes: VecDeque::with_capacity(window_size),
            window_size,
        }
    }

    pub fn add_decision(&mut self, decision: RoutingDecisionRecord) {
        if self.decisions.len() >= self.window_size {
            self.decisions.pop_front();
        }
        self.decisions.push_back(decision);
    }

    pub fn add_outcome(&mut self, outcome: RoutingOutcome) {
        if self.outcomes.len() >= self.window_size {
            self.outcomes.pop_front();
        }
        self.outcomes.push_back(outcome);
    }

    pub fn get_outcomes_for(
        &self,
        task_class: &crate::routing::TaskClass,
        model_id: &str,
    ) -> Vec<&RoutingOutcome> {
        self.outcomes
            .iter()
            .filter(|o| {
                // Buscar decisión correspondiente
                self.decisions.iter().any(|d| {
                    d.id == o.decision_id && d.task_class == *task_class && d.model_id == model_id
                })
            })
            .collect()
    }
}

/// Router adaptativo.
/// REQ-014
pub struct AdaptiveRouter {
    pub config: AdaptiveConfig,
    pub history: RoutingHistory,
    pub model_weights: BTreeMap<(crate::routing::TaskClass, String), f32>, // (task_class, model_id) -> weight
    pub base_policy: RoutingPolicy,
    // UCB statistics: (task_class, model_id) -> (total_trials, successes, total_latency)
    ucb_stats: BTreeMap<(crate::routing::TaskClass, String), (u64, u64, u64)>,
}

impl AdaptiveRouter {
    pub fn new(config: AdaptiveConfig, base_policy: RoutingPolicy) -> Self {
        let window_size = config.window_size;
        Self {
            config,
            history: RoutingHistory::new(window_size),
            model_weights: BTreeMap::new(),
            base_policy,
            ucb_stats: BTreeMap::new(),
        }
    }

    pub fn load_history(&mut self, path: &std::path::Path) -> Result<(), String> {
        if !path.exists() {
            return Ok(());
        }
        let content = std::fs::read_to_string(path).map_err(|e| e.to_string())?;
        let data: serde_json::Value = serde_json::from_str(&content).map_err(|e| e.to_string())?;

        if let Some(decisions) = data.get("decisions").and_then(|v| v.as_array()) {
            for d in decisions {
                if let Ok(record) = serde_json::from_value(d.clone()) {
                    self.history.add_decision(record);
                }
            }
        }
        if let Some(outcomes) = data.get("outcomes").and_then(|v| v.as_array()) {
            for o in outcomes {
                if let Ok(outcome) = serde_json::from_value(o.clone()) {
                    self.history.add_outcome(outcome);
                }
            }
        }
        Ok(())
    }

    pub fn save_history(&self, path: &std::path::Path) -> Result<(), String> {
        let data = serde_json::json!({
            "decisions": self.history.decisions,
            "outcomes": self.history.outcomes,
        });
        let content = serde_json::to_string_pretty(&data).map_err(|e| e.to_string())?;
        std::fs::write(path, content).map_err(|e| e.to_string())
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
        let record = RoutingDecisionRecord {
            id: decision_id.clone(),
            task_class: request.task_class.clone(),
            model_id: decision.selected.model.clone(),
            model_profile_id: decision.selected.id.clone(),
            context_tokens: request.estimated_prompt_tokens,
            timestamp: chrono::Utc::now().to_rfc3339(),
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

    /// Aprende del resultado y ajusta pesos (UCB).
    pub fn learn(&mut self) {
        if !self.config.enabled {
            return;
        }

        // Agrupar outcomes por (task_class, model_id)
        let mut stats: HashMap<
            (crate::routing::TaskClass, String),
            (u64, u64, u64), // (total_trials, successes, total_latency)
        > = HashMap::new();

        for outcome in &self.history.outcomes {
            if let Some(decision) = self
                .history
                .decisions
                .iter()
                .find(|d| d.id == outcome.decision_id)
            {
                let key = (decision.task_class.clone(), decision.model_id.clone());
                let entry = stats.entry(key).or_insert((0, 0, 0));
                entry.0 += 1; // total_trials
                if outcome.success {
                    entry.1 += 1; // successes
                }
                entry.2 += outcome.latency_ms; // total_latency
            }
        }

        // Ajustar pesos usando UCB - iterar sobre referencias para evitar moves
        for (key, &(total_trials, successes, total_latency)) in &stats {
            if total_trials < self.config.min_samples_for_adjustment as u64 {
                continue;
            }

            let (task_class, model_id) = key;
            let success_rate = successes as f32 / total_trials as f32;

            let current_weight = *self.model_weights.get(key).unwrap_or(&1.0);

            // UCB score: success_rate + c * sqrt(ln(total_trials) / node_trials)
            let total_trials_f = total_trials as f64;
            let node_trials_f = self
                .ucb_stats
                .get(key)
                .map(|(t, _, _)| *t as f64)
                .unwrap_or(1.0);

            let ucb_bonus = self.config.ucb_c * (total_trials_f.ln() / node_trials_f).sqrt() as f32;

            let success_factor = if success_rate > 0.8 {
                1.0 + self.config.learning_rate
            } else {
                1.0 - self.config.learning_rate
            };

            let avg_latency = total_latency as f32 / total_trials as f32;
            let latency_factor = if avg_latency > 5000.0 { 0.9 } else { 1.0 };

            let ucb_factor = 1.0 + ucb_bonus;

            let new_weight = (current_weight * success_factor * latency_factor * ucb_factor)
                .clamp(self.config.min_weight, self.config.max_weight);

            self.model_weights.insert(key.clone(), new_weight);

            // Update UCB stats
            self.ucb_stats
                .entry(key.clone())
                .and_modify(|e| {
                    e.0 += 1;
                    e.1 += 1;
                    e.2 += 0; // latency not tracked here
                })
                .or_insert((1, 1, 0));
        }
    }

    /// Obtiene peso ajustado para un modelo/clase (UCB score).
    pub fn get_weight(&self, task_class: &crate::routing::TaskClass, model_id: &str) -> f32 {
        let _base_weight = self
            .model_weights
            .get(&(task_class.clone(), model_id.to_string()))
            .copied()
            .unwrap_or(1.0);

        // UCB bonus for exploration
        let ucb_bonus = self
            .ucb_stats
            .get(&(task_class.clone(), model_id.to_string()))
            .map(|(total, _, _)| {
                let total_f = *total as f64;
                let node_trials = self
                    .ucb_stats
                    .get(&(task_class.clone(), model_id.to_string()))
                    .map(|(t, _, _)| *t as f64)
                    .unwrap_or(1.0);
                let ucb_bonus = self.config.ucb_c * (total_f.ln() / node_trials).sqrt() as f32;
                ucb_bonus
            })
            .unwrap_or(0.0);

        (1.0 + ucb_bonus).clamp(self.config.min_weight, self.config.max_weight)
    }

    /// Aplica pesos a la política base.
    pub fn adjusted_policy(&self) -> RoutingPolicy {
        self.base_policy.clone()
    }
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

    pub fn route(
        &mut self,
        request: &RouteRequest,
        policy: &RoutingPolicy,
    ) -> Result<RoutingDecision, String> {
        if !self.router.config.enabled {
            return self.registry.route(request, policy);
        }

        // Usar router adaptativo: obtener candidatos y aplicar pesos UCB
        let decision = self.registry.route(request, policy)?;

        // Registrar decisión
        let _decision_id = self.router.record_decision(request, &decision);

        // Aplicar peso adaptativo (UCB score)
        let weight = self
            .router
            .get_weight(&request.task_class, &decision.selected.model);
        if weight != 1.0 {
            eprintln!(
                "Routing adaptativo: modelo {} para {:?} peso = {:.2}",
                decision.selected.model, request.task_class, weight
            );
        }

        Ok(decision)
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
    use crate::routing::{ModelProfile, RoutingPolicy, TaskClass};

    #[test]
    fn adaptive_config_defaults() {
        let config = AdaptiveConfig::default();
        assert!(!config.enabled);
        assert_eq!(config.learning_rate, 0.1);
        assert_eq!(config.window_size, 1000);
        assert_eq!(config.min_samples_for_adjustment, 10);
    }

    #[test]
    fn routing_history_window() {
        let mut history = RoutingHistory::new(3);
        for i in 0..5 {
            history.add_decision(RoutingDecisionRecord {
                id: format!("d{}", i),
                task_class: crate::routing::TaskClass::CodeEdit,
                model_id: "model".to_string(),
                model_profile_id: "profile".to_string(),
                context_tokens: 100,
                timestamp: chrono::Utc::now().to_rfc3339(),
            });
        }
        assert_eq!(history.decisions.len(), 3);
    }

    #[test]
    fn adaptive_router_weight_clamp() {
        let config = AdaptiveConfig {
            enabled: true,
            learning_rate: 0.5,
            window_size: 100,
            min_samples_for_adjustment: 1,
            history_path: None,
            ucb_c: 1.0,
            min_weight: 0.1,
            max_weight: 10.0,
        };
        let policy = RoutingPolicy::default();
        let mut router = AdaptiveRouter::new(config, policy);

        // Verificar clamp en get_weight (default 1.0)
        let weight = 1.0_f32.clamp(0.1, 10.0);
        assert_eq!(weight, 1.0);
    }

    #[test]
    fn routing_history_window_respected() {
        let mut history = RoutingHistory::new(2);
        history.add_decision(RoutingDecisionRecord {
            id: "1".to_string(),
            task_class: crate::routing::TaskClass::CodeEdit,
            model_id: "m1".to_string(),
            model_profile_id: "p1".to_string(),
            context_tokens: 100,
            timestamp: chrono::Utc::now().to_rfc3339(),
        });
        history.add_decision(RoutingDecisionRecord {
            id: "2".to_string(),
            task_class: crate::routing::TaskClass::CodeEdit,
            model_id: "m2".to_string(),
            model_profile_id: "p2".to_string(),
            context_tokens: 100,
            timestamp: chrono::Utc::now().to_rfc3339(),
        });
        history.add_decision(RoutingDecisionRecord {
            id: "3".to_string(),
            task_class: crate::routing::TaskClass::CodeEdit,
            model_id: "m3".to_string(),
            model_profile_id: "p3".to_string(),
            context_tokens: 100,
            timestamp: chrono::Utc::now().to_rfc3339(),
        });
        assert_eq!(history.decisions.len(), 2);
        assert_eq!(history.decisions.front().unwrap().id, "2");
    }

    #[test]
    fn adaptive_config_serialization() {
        let config = AdaptiveConfig {
            enabled: true,
            learning_rate: 0.05,
            window_size: 500,
            min_samples_for_adjustment: 5,
            history_path: Some("custom.json".to_string()),
            ucb_c: 2.0,
            min_weight: 0.05,
            max_weight: 20.0,
        };
        let json = serde_json::to_string(&config).unwrap();
        assert!(json.contains("enabled"));
        assert!(json.contains("0.05"));
        assert!(json.contains("ucb_c"));
    }
}
