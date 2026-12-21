//! routing.rs - Registro de modelos y routing determinista por capacidad.
//!
//! REQ-007: seleccionar un perfil local capaz segun clase de tarea, riesgo,
//! contexto y presupuesto, con fallback explicito y sin inventar costes.

use serde::{Deserialize, Serialize};
use std::collections::HashSet;
use std::fmt;
use std::path::Path;

/// Clase de tarea que un perfil puede ejecutar.
#[derive(
    Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Hash, Ord, PartialOrd, Default,
)]
#[serde(rename_all = "snake_case")]
pub enum TaskClass {
    #[default]
    General,
    Planning,
    Decomposition,
    CodeEdit,
    CodeReview,
    Verification,
    Summarization,
    Extraction,
    Classification,
    ToolCalling,
}

impl TaskClass {
    pub fn all() -> Vec<Self> {
        vec![
            Self::Planning,
            Self::Decomposition,
            Self::CodeEdit,
            Self::CodeReview,
            Self::Verification,
            Self::Summarization,
            Self::Extraction,
            Self::Classification,
            Self::ToolCalling,
            Self::General,
        ]
    }

    pub fn name(&self) -> &'static str {
        match self {
            Self::Planning => "planning",
            Self::Decomposition => "decomposition",
            Self::CodeEdit => "code_edit",
            Self::CodeReview => "code_review",
            Self::Verification => "verification",
            Self::Summarization => "summarization",
            Self::Extraction => "extraction",
            Self::Classification => "classification",
            Self::ToolCalling => "tool_calling",
            Self::General => "general",
        }
    }
}

impl fmt::Display for TaskClass {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.name())
    }
}

/// Restriccion de la tarea: esquema cerrado o final abierto.
#[derive(Debug, Clone, Copy, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum TaskConstraint {
    #[default]
    SchemaBound,
    OpenEnded,
}

/// Riesgo declarado de un nodo o paso.
#[derive(Debug, Clone, Copy, Default, Serialize, Deserialize, PartialEq, Eq, PartialOrd, Ord)]
#[serde(rename_all = "snake_case")]
pub enum RiskLevel {
    Low,
    #[default]
    Medium,
    High,
    Critical,
}

impl RiskLevel {
    pub fn parse(value: &str) -> Self {
        match value.trim().to_ascii_lowercase().as_str() {
            "low" => Self::Low,
            "high" => Self::High,
            "critical" => Self::Critical,
            _ => Self::Medium,
        }
    }

    pub fn name(&self) -> &'static str {
        match self {
            Self::Low => "low",
            Self::Medium => "medium",
            Self::High => "high",
            Self::Critical => "critical",
        }
    }
}

impl fmt::Display for RiskLevel {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.name())
    }
}

/// Estado del presupuesto de una decision.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum BudgetStatus {
    Within,
    Exceeded,
    Unverifiable,
}

impl fmt::Display for BudgetStatus {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Within => f.write_str("within"),
            Self::Exceeded => f.write_str("exceeded"),
            Self::Unverifiable => f.write_str("unverifiable"),
        }
    }
}

/// Paradigma arquitectónico del modelo, usado para decidir en qué perfil de
/// enrutamiento encaja y qué comportamiento de inferencia se espera de él.
#[derive(Debug, Clone, Copy, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum ModelKind {
    #[default]
    General,
    /// Transformer denso (atención completa): buen ajuste fino y calidad en
    /// tareas de edición de código, pero coste O(n²) en secuencias largas.
    Dense,
    /// Mezcla de expertos: activa un subconjunto de parámetros por token,
    /// útil para descomposición y planificación con presupuesto ajustado.
    Moe,
    /// Modelos de espacios de estados (SSM) — por ejemplo Mamba. Adecuados
    /// para contextos largos y razonamiento secuencial con menor coste de
    /// memoria que un Transformer denso equivalente.
    Ssm,
}

impl ModelKind {
    pub fn name(&self) -> &'static str {
        match self {
            Self::General => "general",
            Self::Dense => "dense",
            Self::Moe => "moe",
            Self::Ssm => "ssm",
        }
    }

    pub fn parse(value: &str) -> Option<Self> {
        match value.trim().to_ascii_lowercase().as_str() {
            "general" => Some(Self::General),
            "dense" => Some(Self::Dense),
            "moe" => Some(Self::Moe),
            "ssm" | "mamba" => Some(Self::Ssm),
            _ => None,
        }
    }

    /// Criterio de enrutamiento por tipo de tarea: qué `TaskClass` este
    /// paradigma sirve de forma preferente (`None` = sin preferencia).
    pub fn preferred_for(&self) -> Option<TaskClass> {
        match self {
            Self::Dense => Some(TaskClass::CodeEdit),
            Self::Moe => Some(TaskClass::Decomposition),
            // Contextos largos con coste de memoria sublineal: resumen y
            // extracción sobre bases de código extensas.
            Self::Ssm => Some(TaskClass::Summarization),
            Self::General => None,
        }
    }

    /// Criterio de enrutamiento por longitud de secuencia: umbral de tokens
    /// a partir del cual el paradigma deja de ser preferente por su coste
    /// de atención; `None` = sin umbral conocido.
    pub fn attention_penalty_threshold_tokens(&self) -> Option<u32> {
        match self {
            Self::Dense => Some(16_384),
            _ => None,
        }
    }

    /// `true` si el paradigma aún no cuenta con evidencia local medida
    /// (Regla 11/12) y solo se usa de forma experimental.
    pub fn is_experimental(&self) -> bool {
        matches!(self, Self::Ssm)
    }
}

impl fmt::Display for ModelKind {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.name())
    }
}

/// Perfil declarado de un modelo local o remoto autorizado.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct ModelProfile {
    pub id: String,
    pub endpoint: String,
    pub model: String,
    #[serde(default)]
    pub model_kind: ModelKind,
    #[serde(default)]
    pub parameter_count_b: Option<f64>,
    #[serde(default)]
    pub quantization: Option<String>,
    #[serde(default = "default_context_window")]
    pub context_window: u32,
    #[serde(default = "default_max_output_tokens")]
    pub max_output_tokens: u32,
    #[serde(default)]
    pub task_classes: Vec<TaskClass>,
    #[serde(default)]
    pub measured: bool,
    #[serde(default)]
    pub evidence: Option<String>,
    #[serde(default)]
    pub input_cost_usd_per_million: Option<f64>,
    #[serde(default)]
    pub output_cost_usd_per_million: Option<f64>,
    #[serde(default)]
    pub energy_wh_per_1k_tokens: Option<f64>,
    // Métricas reales medidas (Regla 11/12: honestidad, no cifras inventadas)
    #[serde(default)]
    pub measured_latency_ms: Option<u64>,
    #[serde(default)]
    pub measured_prompt_tokens_avg: Option<u32>,
    #[serde(default)]
    pub measured_completion_tokens_avg: Option<u32>,
    #[serde(default)]
    pub measured_energy_wh: Option<f64>,
    #[serde(default)]
    pub measured_success_rate: Option<f32>,
    #[serde(default)]
    pub measured_sample_size: Option<u32>,
    #[serde(default)]
    pub measured_timestamp: Option<String>,
}

fn default_context_window() -> u32 {
    32768
}

fn default_max_output_tokens() -> u32 {
    4096
}

impl ModelProfile {
    pub fn new(id: &str, endpoint: &str, model: &str) -> Self {
        Self {
            id: id.to_string(),
            endpoint: endpoint.to_string(),
            model: model.to_string(),
            model_kind: ModelKind::General,
            parameter_count_b: None,
            quantization: None,
            context_window: default_context_window(),
            max_output_tokens: default_max_output_tokens(),
            task_classes: vec![TaskClass::General],
            measured: false,
            evidence: None,
            input_cost_usd_per_million: None,
            output_cost_usd_per_million: None,
            energy_wh_per_1k_tokens: None,
            measured_latency_ms: None,
            measured_prompt_tokens_avg: None,
            measured_completion_tokens_avg: None,
            measured_energy_wh: None,
            measured_success_rate: None,
            measured_sample_size: None,
            measured_timestamp: None,
        }
    }

    pub fn with_parameters(mut self, parameter_count_b: f64) -> Self {
        self.parameter_count_b = Some(parameter_count_b);
        self
    }

    pub fn with_quantization(mut self, quantization: &str) -> Self {
        self.quantization = Some(quantization.to_string());
        self
    }

    pub fn with_model_kind(mut self, model_kind: ModelKind) -> Self {
        self.model_kind = model_kind;
        self
    }

    pub fn with_context(mut self, context_window: u32, max_output_tokens: u32) -> Self {
        self.context_window = context_window;
        self.max_output_tokens = max_output_tokens;
        self
    }

    pub fn with_task_classes(mut self, task_classes: Vec<TaskClass>) -> Self {
        self.task_classes = task_classes;
        self
    }

    pub fn with_evidence(mut self, evidence: &str) -> Self {
        self.evidence = Some(evidence.to_string());
        self
    }

    pub fn with_measured(mut self, evidence: &str) -> Self {
        self.measured = true;
        self.evidence = Some(evidence.to_string());
        self
    }

    pub fn with_costs(mut self, input_usd_per_million: f64, output_usd_per_million: f64) -> Self {
        self.input_cost_usd_per_million = Some(input_usd_per_million);
        self.output_cost_usd_per_million = Some(output_usd_per_million);
        self
    }

    pub fn with_energy(mut self, energy_wh_per_1k_tokens: f64) -> Self {
        self.energy_wh_per_1k_tokens = Some(energy_wh_per_1k_tokens);
        self
    }

    /// Actualiza las métricas medidas del perfil (Regla 11/12: solo datos reales).
    pub fn with_measured_metrics(
        mut self,
        latency_ms: u64,
        prompt_tokens_avg: u32,
        completion_tokens_avg: u32,
        energy_wh: Option<f64>,
        success_rate: f32,
        sample_size: u32,
    ) -> Self {
        self.measured = true;
        self.measured_latency_ms = Some(latency_ms);
        self.measured_prompt_tokens_avg = Some(prompt_tokens_avg);
        self.measured_completion_tokens_avg = Some(completion_tokens_avg);
        self.measured_energy_wh = energy_wh;
        self.measured_success_rate = Some(success_rate);
        self.measured_sample_size = Some(sample_size);
        self.measured_timestamp = Some(chrono::Utc::now().to_rfc3339());
        self
    }

    /// Devuelve un `CostEstimate` basado en métricas reales si están disponibles,
    /// si no usa los coeficientes declarados (puede ser `None`).
    pub fn estimate_cost_measured(
        &self,
        prompt_tokens: u32,
        completion_tokens: u32,
    ) -> CostEstimate {
        // Si hay métricas medidas, usarlas para estimar energía
        let energy_wh = if let (Some(measured_energy), Some(measured_total)) = (
            self.measured_energy_wh,
            self.measured_prompt_tokens_avg
                .zip(self.measured_completion_tokens_avg)
                .map(|(p, c)| p + c),
        ) {
            let ratio = (prompt_tokens + completion_tokens) as f64 / measured_total as f64;
            Some(measured_energy * ratio)
        } else {
            // Fallback a coeficiente declarado
            self.energy_wh_per_1k_tokens
                .map(|energy| energy * (prompt_tokens + completion_tokens) as f64 / 1000.0)
        };

        let usd = match (
            self.input_cost_usd_per_million,
            self.output_cost_usd_per_million,
        ) {
            (Some(input), Some(output)) => Some(
                (prompt_tokens as f64 * input + completion_tokens as f64 * output) / 1_000_000.0,
            ),
            _ => None,
        };

        CostEstimate {
            prompt_tokens,
            completion_tokens,
            total_tokens: prompt_tokens + completion_tokens,
            usd,
            energy_wh,
        }
    }

    pub fn supports(&self, task_class: TaskClass) -> bool {
        self.task_classes.contains(&task_class)
    }

    pub fn is_local(&self) -> bool {
        crate::llm::is_local_url(&self.endpoint)
    }

    /// Capacidad de prompt que queda despues de reservar la salida.
    pub fn capacity_tokens(&self, utilization: f64) -> u32 {
        let utilization = utilization.clamp(0.0, 1.0);
        let usable = (self.context_window as f64 * utilization).floor() as u32;
        usable.saturating_sub(self.max_output_tokens)
    }

    pub fn estimate_cost(&self, prompt_tokens: u32, completion_tokens: u32) -> CostEstimate {
        let total_tokens = prompt_tokens.saturating_add(completion_tokens);
        let usd = match (
            self.input_cost_usd_per_million,
            self.output_cost_usd_per_million,
        ) {
            (Some(input), Some(output)) => Some(
                (prompt_tokens as f64 * input + completion_tokens as f64 * output) / 1_000_000.0,
            ),
            _ => None,
        };
        let energy_wh = self
            .energy_wh_per_1k_tokens
            .map(|energy| energy * total_tokens as f64 / 1000.0);
        CostEstimate {
            prompt_tokens,
            completion_tokens,
            total_tokens,
            usd,
            energy_wh,
        }
    }
}

/// Peticion de routing.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct RouteRequest {
    pub task_class: TaskClass,
    #[serde(default)]
    pub constraint: TaskConstraint,
    #[serde(default)]
    pub risk: RiskLevel,
    pub estimated_prompt_tokens: u32,
    pub estimated_completion_tokens: u32,
    #[serde(default)]
    pub requires_reasoning: bool,
}

impl RouteRequest {
    pub fn total_tokens(&self) -> u32 {
        self.estimated_prompt_tokens
            .saturating_add(self.estimated_completion_tokens)
    }

    /// Una tarea abierta, de razonamiento o de riesgo alto exige el mayor
    /// perfil capaz; el resto puede usar el menor perfil capaz.
    pub fn needs_large_model(&self) -> bool {
        self.constraint == TaskConstraint::OpenEnded
            || self.requires_reasoning
            || self.risk >= RiskLevel::High
    }
}

/// Politica de routing. Los limites opcionales se declaran de forma explicita.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct RoutingPolicy {
    #[serde(default = "default_max_parameters_b")]
    pub default_max_parameters_b: f64,
    #[serde(default)]
    pub require_measured: bool,
    #[serde(default)]
    pub max_prompt_tokens: Option<u32>,
    #[serde(default)]
    pub max_total_tokens: Option<u32>,
    #[serde(default)]
    pub max_energy_wh: Option<f64>,
    #[serde(default)]
    pub allow_remote: bool,
}

fn default_max_parameters_b() -> f64 {
    12.0
}

/// Calidad mínima medida para aceptar un sustituto pequeño en
/// `measured_small_substitute` (H4, 2026-12-17). Configurable por el llamador.
pub const DEFAULT_MIN_MEASURED_SUCCESS_RATE: f32 = 0.60;

impl Default for RoutingPolicy {
    fn default() -> Self {
        Self {
            default_max_parameters_b: default_max_parameters_b(),
            require_measured: false,
            max_prompt_tokens: None,
            max_total_tokens: None,
            max_energy_wh: None,
            allow_remote: false,
        }
    }
}

impl RoutingPolicy {
    fn validate(&self) -> Result<(), String> {
        if !self.default_max_parameters_b.is_finite() || self.default_max_parameters_b <= 0.0 {
            return Err("default_max_parameters_b debe ser un numero positivo".to_string());
        }
        if let Some(max) = self.max_energy_wh {
            if !max.is_finite() || max < 0.0 {
                return Err("max_energy_wh debe ser un numero no negativo".to_string());
            }
        }
        Ok(())
    }
}

/// Coste estimado de una peticion. `None` significa "sin datos", no cero.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct CostEstimate {
    pub prompt_tokens: u32,
    pub completion_tokens: u32,
    pub total_tokens: u32,
    pub usd: Option<f64>,
    pub energy_wh: Option<f64>,
}

/// Decision de routing con su justificacion y su fallback explicito.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct RoutingDecision {
    pub request: RouteRequest,
    pub selected: ModelProfile,
    pub fallback: Option<ModelProfile>,
    pub reason: String,
    pub estimated: CostEstimate,
    pub budget_status: BudgetStatus,
    pub warnings: Vec<String>,
}

/// Escalado explicito hacia el perfil de fallback.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Escalation {
    pub from: String,
    pub to: ModelProfile,
    pub reason: String,
}

impl RoutingDecision {
    pub fn escalation(&self) -> Option<Escalation> {
        self.fallback.as_ref().map(|to| Escalation {
            from: self.selected.id.clone(),
            to: to.clone(),
            reason: format!(
                "escalado explicito desde '{}' hacia '{}'",
                self.selected.id, to.id
            ),
        })
    }
}

/// Registro validado de perfiles de modelo.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct ModelRegistry {
    pub profiles: Vec<ModelProfile>,
}

#[derive(Debug, Deserialize)]
struct RegistryFile {
    profiles: Vec<ModelProfile>,
}

impl ModelRegistry {
    pub fn new(profiles: Vec<ModelProfile>) -> Result<Self, String> {
        let registry = Self { profiles };
        registry.validate()?;
        Ok(registry)
    }

    pub fn load(path: &Path) -> Result<Self, String> {
        let content = std::fs::read_to_string(path)
            .map_err(|e| format!("No se pudo leer {}: {}", path.display(), e))?;
        let profiles = match serde_json::from_str::<RegistryFile>(&content) {
            Ok(file) => file.profiles,
            Err(file_error) => {
                serde_json::from_str::<Vec<ModelProfile>>(&content).map_err(|array_error| {
                    format!(
                        "JSON de registro invalido en {}: {}; tampoco es un array: {}",
                        path.display(),
                        file_error,
                        array_error
                    )
                })?
            }
        };
        Self::new(profiles)
    }

    /// Elige un sustituto pequeño y **medido** para tareas acotadas de
    /// `auto` (REQ-007 desplegado con freno, 2026-12-14).
    ///
    /// Devuelve `Some(profile)` solo si se cumplen TODAS las condiciones:
    /// tarea acotada (no abierta, sin razonamiento, riesgo ≤ medio),
    /// perfil local, `measured == true`, capaz para la clase, con
    /// parámetros declarados y estrictamente menor que el modelo actual,
    /// y con `measured_success_rate` conocido y ≥ el mínimo exigido
    /// (`DEFAULT_MIN_MEASURED_SUCCESS_RATE` = 0.60). Un perfil medido sin
    /// tasa de éxito registrada no sustituye: evita elegir un modelo pequeño
    /// con calidad desconocida o baja por ser más barato (H1–H4 de routing).
    /// En cualquier otro caso devuelve `None` y el llamador conserva su
    /// modelo: nunca cambia de modelo en silencio ni por un perfil sin
    /// medir. La batería pre-registrada falsó el despliegue por defecto
    /// al 1.7b (0/6 aceptadas); por eso esto exige opt-in del llamador.
    pub fn measured_small_substitute(
        &self,
        request: &RouteRequest,
        current_model: &str,
        current_params_b: Option<f64>,
    ) -> Option<ModelProfile> {
        self.measured_small_substitute_with_min_success(
            request,
            current_model,
            current_params_b,
            DEFAULT_MIN_MEASURED_SUCCESS_RATE,
        )
    }

    /// Igual que `measured_small_substitute` con un mínimo explícito de tasa
    /// de éxito medida en `[0.0, 1.0]` (p. ej. configurable por
    /// `LAI_ROUTE_MIN_SUCCESS_RATE`).
    pub fn measured_small_substitute_with_min_success(
        &self,
        request: &RouteRequest,
        current_model: &str,
        current_params_b: Option<f64>,
        min_measured_success_rate: f32,
    ) -> Option<ModelProfile> {
        if !min_measured_success_rate.is_finite()
            || !(0.0..=1.0).contains(&min_measured_success_rate)
        {
            return None;
        }
        if request.needs_large_model() || request.risk >= RiskLevel::High {
            return None;
        }
        let current = current_params_b.unwrap_or(f64::INFINITY);
        let mut best: Option<ModelProfile> = None;
        for profile in &self.profiles {
            if !profile.measured || !profile.is_local() || !profile.supports(request.task_class) {
                continue;
            }
            if profile.model == current_model {
                continue;
            }
            let Some(success_rate) = profile.measured_success_rate else {
                continue;
            };
            if success_rate < min_measured_success_rate {
                continue;
            }
            let Some(size) = profile.parameter_count_b else {
                continue;
            };
            if size >= current || !size.is_finite() || size <= 0.0 {
                continue;
            }
            let replace = match &best {
                None => true,
                Some(prev) => {
                    size < prev.parameter_count_b.unwrap_or(f64::INFINITY)
                        || (size == prev.parameter_count_b.unwrap_or(f64::INFINITY)
                            && profile.id < prev.id)
                }
            };
            if replace {
                best = Some(profile.clone());
            }
        }
        best
    }

    /// Carga `LAI_MODEL_REGISTRY`, luego `lai_models.json` (cwd y, si no,
    /// junto al ejecutable), o crea un perfil sintetico unico marcado
    /// como no medido. La búsqueda junto al ejecutable evita que el
    /// routing dependa silenciosamente del directorio desde el que se
    /// invoca lai (medido 2026-12-14: desde /tmp el registro no aparecía
    /// y el sustituto medido no se elegía).
    pub fn from_env_or_single(base_url: &str, model: &str) -> Result<Self, String> {
        if let Ok(path) = std::env::var("LAI_MODEL_REGISTRY") {
            let path = path.trim();
            if !path.is_empty() {
                return Self::load(Path::new(path));
            }
        }

        let local_registry = Path::new("lai_models.json");
        if local_registry.exists() {
            return Self::load(local_registry);
        }
        if let Ok(exe) = std::env::current_exe() {
            if let Some(dir) = exe.parent() {
                // Junto al ejecutable y hacia la raíz del repo: debug es
                // lai_rust/target/debug/ (tres niveles: debug→target→lai_rust→raíz).
                let mut candidates = vec![dir.join("lai_models.json")];
                let mut ancestor = dir.to_path_buf();
                for _ in 0..3 {
                    if !ancestor.pop() {
                        break;
                    }
                    candidates.push(ancestor.join("lai_models.json"));
                }
                for candidate in &candidates {
                    if candidate.exists() {
                        return Self::load(candidate);
                    }
                }
            }
        }

        let context_window = std::env::var("LAI_CONTEXT_WINDOW")
            .ok()
            .and_then(|value| value.parse::<u32>().ok())
            .filter(|value| *value >= 1024)
            .unwrap_or(32768);
        let max_output_tokens = 4096.min(context_window);
        // El id del perfil sintético es el nombre de modelo solicitado para que
        // `lai measure <model>` y `lai calibrate <model>` encuentren el perfil.
        let profile = ModelProfile::new(model, base_url, model)
            .with_context(context_window, max_output_tokens)
            .with_task_classes(TaskClass::all())
            .with_evidence("Perfil sintetico: no hay registro de modelos ni evidencia de medicion");
        Self::new(vec![profile])
    }

    pub fn profiles(&self) -> &[ModelProfile] {
        &self.profiles
    }

    fn validate(&self) -> Result<(), String> {
        if self.profiles.is_empty() {
            return Err("El registro de modelos no puede estar vacio".to_string());
        }

        let mut seen = HashSet::new();
        for profile in &self.profiles {
            if profile.id.trim().is_empty() {
                return Err("Un perfil tiene id vacio".to_string());
            }
            if !seen.insert(profile.id.clone()) {
                return Err(format!("Id de perfil duplicado: {}", profile.id));
            }
            if profile.endpoint.trim().is_empty() {
                return Err(format!("El perfil '{}' tiene endpoint vacio", profile.id));
            }
            if profile.model.trim().is_empty() {
                return Err(format!("El perfil '{}' tiene modelo vacio", profile.id));
            }
            if profile.context_window < 1024 {
                return Err(format!(
                    "El perfil '{}' declara context_window < 1024",
                    profile.id
                ));
            }
            if profile.max_output_tokens == 0 || profile.max_output_tokens > profile.context_window
            {
                return Err(format!(
                    "El perfil '{}' declara max_output_tokens invalido",
                    profile.id
                ));
            }
            if profile.task_classes.is_empty() {
                return Err(format!(
                    "El perfil '{}' no declara task_classes",
                    profile.id
                ));
            }
            if let Some(value) = profile.parameter_count_b {
                if !value.is_finite() || value <= 0.0 {
                    return Err(format!(
                        "El perfil '{}' declara parameter_count_b invalido",
                        profile.id
                    ));
                }
            }
            for value in [
                profile.input_cost_usd_per_million,
                profile.output_cost_usd_per_million,
                profile.energy_wh_per_1k_tokens,
            ]
            .into_iter()
            .flatten()
            {
                if !value.is_finite() || value < 0.0 {
                    return Err(format!(
                        "El perfil '{}' declara un valor negativo o no finito",
                        profile.id
                    ));
                }
            }
        }

        Ok(())
    }

    /// Perfiles que cumplen capacidad, clases, contexto y política local-only.
    ///
    /// Es la base compartida por el routing estático y el adaptativo: ambos
    /// deben elegir únicamente entre perfiles capaces.
    pub(crate) fn capable_profiles(
        &self,
        request: &RouteRequest,
        policy: &RoutingPolicy,
    ) -> Result<Vec<ModelProfile>, String> {
        policy.validate()?;

        if request.total_tokens() == 0 {
            return Err("RouteRequest no declara tokens estimados".to_string());
        }

        let total_tokens = request.total_tokens();
        let candidates: Vec<ModelProfile> = self
            .profiles
            .iter()
            .filter(|profile| profile.supports(request.task_class))
            .filter(|profile| policy.allow_remote || profile.is_local())
            .filter(|profile| profile.context_window >= total_tokens)
            .filter(|profile| profile.max_output_tokens >= request.estimated_completion_tokens)
            .filter(|profile| !policy.require_measured || profile.measured)
            .cloned()
            .collect();

        if candidates.is_empty() {
            return Err(format!(
                "No hay modelo capaz para task_class={}, constraint={:?}, riesgo={}, tokens={} (local_only={})",
                request.task_class,
                request.constraint,
                request.risk,
                total_tokens,
                !policy.allow_remote
            ));
        }

        Ok(candidates)
    }

    /// Construye una decisión con coste, estado de presupuesto y warnings.
    ///
    /// La usan tanto el routing estático como el adaptativo para no duplicar
    /// las reglas de coste/energía y para que ninguna decisión adaptativa
    /// pueda saltarse las comprobaciones de presupuesto.
    pub(crate) fn build_decision(
        request: &RouteRequest,
        policy: &RoutingPolicy,
        selected: ModelProfile,
        fallback: Option<ModelProfile>,
        reason: String,
    ) -> RoutingDecision {
        let total_tokens = request.total_tokens();
        let needs_large = request.needs_large_model();
        let estimated = selected.estimate_cost(
            request.estimated_prompt_tokens,
            request.estimated_completion_tokens,
        );

        let mut warnings = Vec::new();
        if !selected.measured {
            warnings.push(format!(
                "el perfil '{}' no tiene medicion registrada",
                selected.id
            ));
        }
        if selected.parameter_count_b.is_none() {
            warnings.push(format!(
                "el perfil '{}' no declara numero de parametros",
                selected.id
            ));
        }
        if !selected.is_local() {
            warnings.push(format!(
                "el perfil '{}' usa un endpoint remoto autorizado explicitamente",
                selected.id
            ));
        }
        if fallback.is_none() {
            warnings.push(format!(
                "el perfil '{}' no tiene fallback distinto",
                selected.id
            ));
        }
        if !needs_large
            && selected
                .parameter_count_b
                .map(|size| size > policy.default_max_parameters_b)
                .unwrap_or(false)
        {
            warnings.push(format!(
                "el perfil '{}' supera el limite de {}B porque no habia uno menor capaz",
                selected.id, policy.default_max_parameters_b
            ));
        }

        let mut budget_status = BudgetStatus::Within;
        if policy
            .max_prompt_tokens
            .is_some_and(|max| request.estimated_prompt_tokens > max)
        {
            budget_status = BudgetStatus::Exceeded;
        }
        if policy
            .max_total_tokens
            .is_some_and(|max| total_tokens > max)
        {
            budget_status = BudgetStatus::Exceeded;
        }
        if let Some(max_energy) = policy.max_energy_wh {
            match estimated.energy_wh {
                Some(energy) if energy > max_energy => budget_status = BudgetStatus::Exceeded,
                None if budget_status != BudgetStatus::Exceeded => {
                    budget_status = BudgetStatus::Unverifiable;
                    warnings.push(
                        "presupuesto energetico declarado pero el perfil no tiene coeficiente de energia"
                            .to_string(),
                    );
                }
                _ => {}
            }
        }

        RoutingDecision {
            request: request.clone(),
            selected,
            fallback,
            reason,
            estimated,
            budget_status,
            warnings,
        }
    }

    /// Selecciona un perfil de forma determinista. Sin candidatos devuelve Err.
    pub fn route(
        &self,
        request: &RouteRequest,
        policy: &RoutingPolicy,
    ) -> Result<RoutingDecision, String> {
        let mut candidates = self.capable_profiles(request, policy)?;

        candidates.sort_by(|a, b| {
            let a_size = a.parameter_count_b.unwrap_or(f64::INFINITY);
            let b_size = b.parameter_count_b.unwrap_or(f64::INFINITY);
            a_size.total_cmp(&b_size).then_with(|| a.id.cmp(&b.id))
        });

        let (selected, fallback, reason) = choose_static(&candidates, request, policy);
        Ok(Self::build_decision(
            request, policy, selected, fallback, reason,
        ))
    }
}

/// Elección determinista del routing estático.
fn choose_static(
    candidates: &[ModelProfile],
    request: &RouteRequest,
    policy: &RoutingPolicy,
) -> (ModelProfile, Option<ModelProfile>, String) {
    if request.needs_large_model() {
        let selected = candidates.last().expect("candidates no esta vacio").clone();
        let fallback = candidates
            .iter()
            .find(|profile| profile.id != selected.id)
            .cloned();
        (
            selected,
            fallback,
            "tarea abierta, de razonamiento o de riesgo alto: se elige el mayor perfil capaz"
                .to_string(),
        )
    } else {
        let limit = policy.default_max_parameters_b;
        let selected = candidates
            .iter()
            .find(|profile| {
                profile
                    .parameter_count_b
                    .map(|size| size <= limit)
                    .unwrap_or(false)
            })
            .unwrap_or_else(|| candidates.first().expect("candidates no esta vacio"))
            .clone();
        let fallback = candidates
            .iter()
            .rev()
            .find(|profile| profile.id != selected.id)
            .cloned();
        let reason = if selected
            .parameter_count_b
            .map(|size| size <= limit)
            .unwrap_or(false)
        {
            format!("menor perfil capaz dentro del limite de {}B", limit)
        } else {
            format!(
                "ningun perfil dentro del limite de {}B; se usa el menor disponible",
                limit
            )
        };
        (selected, fallback, reason)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn local_profile(id: &str, size: f64, classes: Vec<TaskClass>) -> ModelProfile {
        ModelProfile::new(id, "http://localhost:8080/v1", id)
            .with_parameters(size)
            .with_context(32768, 4096)
            .with_task_classes(classes)
    }

    fn request(class: TaskClass, constraint: TaskConstraint, risk: RiskLevel) -> RouteRequest {
        RouteRequest {
            task_class: class,
            constraint,
            risk,
            estimated_prompt_tokens: 1000,
            estimated_completion_tokens: 500,
            requires_reasoning: false,
        }
    }

    #[test]
    fn selects_smallest_capable_for_schema_bound_task() {
        let registry = ModelRegistry::new(vec![
            local_profile("large", 30.0, TaskClass::all()),
            local_profile("small", 3.0, TaskClass::all()),
        ])
        .unwrap();
        let decision = registry
            .route(
                &request(
                    TaskClass::CodeEdit,
                    TaskConstraint::SchemaBound,
                    RiskLevel::Low,
                ),
                &RoutingPolicy::default(),
            )
            .unwrap();
        assert_eq!(decision.selected.id, "small");
        assert_eq!(decision.fallback.as_ref().unwrap().id, "large");
        assert!(decision.escalation().is_some());
    }

    #[test]
    fn selects_largest_for_open_ended_task() {
        let registry = ModelRegistry::new(vec![
            local_profile("small", 3.0, TaskClass::all()),
            local_profile("large", 30.0, TaskClass::all()),
        ])
        .unwrap();
        let decision = registry
            .route(
                &request(
                    TaskClass::Planning,
                    TaskConstraint::OpenEnded,
                    RiskLevel::Medium,
                ),
                &RoutingPolicy::default(),
            )
            .unwrap();
        assert_eq!(decision.selected.id, "large");
        assert_eq!(decision.fallback.as_ref().unwrap().id, "small");
    }

    fn small_request() -> RouteRequest {
        RouteRequest {
            task_class: TaskClass::CodeEdit,
            constraint: TaskConstraint::SchemaBound,
            risk: RiskLevel::Low,
            estimated_prompt_tokens: 1000,
            estimated_completion_tokens: 500,
            requires_reasoning: false,
        }
    }

    fn measured_profile(id: &str, size: f64, measured: bool) -> ModelProfile {
        let mut profile = local_profile(id, size, vec![TaskClass::CodeEdit]);
        if measured {
            profile = profile.with_measured_metrics(100, 1000, 500, None, 0.75, 20);
        }
        profile
    }

    /// Pre-registro 2026-12-14: sin `measured:true` NO hay sustituto,
    /// aunque el perfil sea pequeño y capaz. Es el freno que evita
    /// desplegar por defecto lo que la batería falsó.
    #[test]
    fn small_substitute_requires_measured_profile() {
        let registry = ModelRegistry::new(vec![
            measured_profile("small-unmeasured", 1.7, false),
            measured_profile("current-8b", 8.0, true),
        ])
        .unwrap();
        assert!(
            registry
                .measured_small_substitute(&small_request(), "current-8b", Some(8.0))
                .is_none(),
            "un perfil sin medir nunca debe sustituir al actual"
        );
    }

    #[test]
    fn small_substitute_picks_smallest_measured_local() {
        let registry = ModelRegistry::new(vec![
            measured_profile("mid-3b", 3.0, true),
            measured_profile("small-1.7b", 1.7, true),
            measured_profile("current-8b", 8.0, true),
        ])
        .unwrap();
        let chosen = registry
            .measured_small_substitute(&small_request(), "current-8b", Some(8.0))
            .expect("debe elegir el menor medido");
        assert_eq!(chosen.id, "small-1.7b");
    }

    #[test]
    fn small_substitute_rejects_low_measured_success_rate() {
        let low = local_profile("low-0.5b", 0.5, vec![TaskClass::CodeEdit])
            .with_measured_metrics(300, 1000, 500, None, 0.10, 30);
        let mid = local_profile("mid-1.5b", 1.5, vec![TaskClass::CodeEdit])
            .with_measured_metrics(900, 1000, 500, None, 0.967, 30);
        let registry =
            ModelRegistry::new(vec![low, mid, measured_profile("current-8b", 8.0, true)]).unwrap();
        let chosen = registry
            .measured_small_substitute(&small_request(), "current-8b", Some(8.0))
            .expect("debe elegir 1.5b y excluir 0.5b de baja calidad");
        assert_eq!(chosen.id, "mid-1.5b");
        assert_eq!(chosen.measured_success_rate, Some(0.967));
        assert!(registry
            .measured_small_substitute_with_min_success(
                &small_request(),
                "current-8b",
                Some(8.0),
                0.05
            )
            .is_some());
        assert!(registry
            .measured_small_substitute_with_min_success(
                &small_request(),
                "current-8b",
                Some(8.0),
                1.01
            )
            .is_none());
    }

    #[test]
    fn small_substitute_requires_known_success_rate_when_measured() {
        let unknown_rate = local_profile("small-1.5b", 1.5, vec![TaskClass::CodeEdit])
            .with_measured("medido sin tasa de éxito");
        let registry = ModelRegistry::new(vec![
            unknown_rate,
            measured_profile("current-8b", 8.0, true),
        ])
        .unwrap();
        assert!(
            registry
                .measured_small_substitute(&small_request(), "current-8b", Some(8.0))
                .is_none(),
            "un perfil sin measured_success_rate no debe sustituir"
        );
    }

    #[test]
    fn small_substitute_refuses_large_or_risky_tasks() {
        let registry = ModelRegistry::new(vec![measured_profile("small-1.7b", 1.7, true)]).unwrap();
        let mut open = small_request();
        open.constraint = TaskConstraint::OpenEnded;
        assert!(registry
            .measured_small_substitute(&open, "current-8b", Some(8.0))
            .is_none());
        let mut risky = small_request();
        risky.risk = RiskLevel::High;
        assert!(registry
            .measured_small_substitute(&risky, "current-8b", Some(8.0))
            .is_none());
        let mut reasoning = small_request();
        reasoning.requires_reasoning = true;
        assert!(registry
            .measured_small_substitute(&reasoning, "current-8b", Some(8.0))
            .is_none());
    }

    #[test]
    fn filters_remote_endpoints_by_default() {
        let remote = ModelProfile::new("remote", "https://api.example.com/v1", "remote-model")
            .with_parameters(7.0)
            .with_task_classes(TaskClass::all());
        let registry = ModelRegistry::new(vec![remote]).unwrap();
        let error = registry
            .route(
                &request(
                    TaskClass::General,
                    TaskConstraint::SchemaBound,
                    RiskLevel::Low,
                ),
                &RoutingPolicy::default(),
            )
            .unwrap_err();
        assert!(error.contains("No hay modelo capaz"));
    }

    #[test]
    fn allows_remote_only_with_explicit_policy() {
        let remote = ModelProfile::new("remote", "https://api.example.com/v1", "remote-model")
            .with_parameters(7.0)
            .with_task_classes(TaskClass::all());
        let registry = ModelRegistry::new(vec![remote]).unwrap();
        let policy = RoutingPolicy {
            allow_remote: true,
            ..RoutingPolicy::default()
        };
        let decision = registry
            .route(
                &request(
                    TaskClass::General,
                    TaskConstraint::SchemaBound,
                    RiskLevel::Low,
                ),
                &policy,
            )
            .unwrap();
        assert_eq!(decision.selected.id, "remote");
        assert!(decision
            .warnings
            .iter()
            .any(|warning| warning.contains("remoto")));
    }

    #[test]
    fn returns_error_when_no_profile_supports_the_class() {
        let registry =
            ModelRegistry::new(vec![local_profile("small", 3.0, vec![TaskClass::CodeEdit])])
                .unwrap();
        let error = registry
            .route(
                &request(
                    TaskClass::Planning,
                    TaskConstraint::OpenEnded,
                    RiskLevel::High,
                ),
                &RoutingPolicy::default(),
            )
            .unwrap_err();
        assert!(error.contains("No hay modelo capaz"));
    }

    #[test]
    fn require_measured_filters_unmeasured_profiles() {
        let small = local_profile("small", 3.0, TaskClass::all());
        let large = local_profile("large", 30.0, TaskClass::all()).with_measured("test");
        let registry = ModelRegistry::new(vec![small, large]).unwrap();
        let policy = RoutingPolicy {
            require_measured: true,
            ..RoutingPolicy::default()
        };
        let decision = registry
            .route(
                &request(
                    TaskClass::CodeEdit,
                    TaskConstraint::SchemaBound,
                    RiskLevel::Low,
                ),
                &policy,
            )
            .unwrap();
        assert_eq!(decision.selected.id, "large");
    }

    #[test]
    fn context_insufficient_returns_error() {
        let profile = ModelProfile::new("tiny", "http://localhost:8080/v1", "tiny")
            .with_parameters(1.0)
            .with_context(2048, 512)
            .with_task_classes(TaskClass::all());
        let registry = ModelRegistry::new(vec![profile]).unwrap();
        let mut req = request(
            TaskClass::General,
            TaskConstraint::SchemaBound,
            RiskLevel::Low,
        );
        req.estimated_prompt_tokens = 4000;
        req.estimated_completion_tokens = 1000;
        let error = registry.route(&req, &RoutingPolicy::default()).unwrap_err();
        assert!(error.contains("No hay modelo capaz"));
    }

    #[test]
    fn energy_budget_without_coefficient_is_unverifiable() {
        let registry =
            ModelRegistry::new(vec![local_profile("small", 3.0, TaskClass::all())]).unwrap();
        let policy = RoutingPolicy {
            max_energy_wh: Some(1.0),
            ..RoutingPolicy::default()
        };
        let decision = registry
            .route(
                &request(
                    TaskClass::General,
                    TaskConstraint::SchemaBound,
                    RiskLevel::Low,
                ),
                &policy,
            )
            .unwrap();
        assert_eq!(decision.budget_status, BudgetStatus::Unverifiable);
        assert!(decision
            .warnings
            .iter()
            .any(|warning| warning.contains("energia")));
    }

    #[test]
    fn energy_budget_can_be_exceeded() {
        let profile = local_profile("small", 3.0, TaskClass::all()).with_energy(10.0);
        let registry = ModelRegistry::new(vec![profile]).unwrap();
        let policy = RoutingPolicy {
            max_energy_wh: Some(1.0),
            ..RoutingPolicy::default()
        };
        let decision = registry
            .route(
                &request(
                    TaskClass::General,
                    TaskConstraint::SchemaBound,
                    RiskLevel::Low,
                ),
                &policy,
            )
            .unwrap();
        assert_eq!(decision.budget_status, BudgetStatus::Exceeded);
        assert_eq!(decision.estimated.energy_wh, Some(15.0));
    }

    #[test]
    fn usd_is_none_without_rates_and_computed_with_rates() {
        let no_rates = local_profile("small", 3.0, TaskClass::all());
        assert_eq!(no_rates.estimate_cost(1000, 500).usd, None);

        let with_rates = no_rates.with_costs(1.0, 2.0);
        let estimate = with_rates.estimate_cost(1_000_000, 500_000);
        assert_eq!(estimate.usd, Some(2.0));
        assert_eq!(estimate.total_tokens, 1_500_000);
    }

    #[test]
    fn registry_rejects_duplicate_ids() {
        let error = ModelRegistry::new(vec![
            local_profile("same", 3.0, TaskClass::all()),
            local_profile("same", 7.0, TaskClass::all()),
        ])
        .unwrap_err();
        assert!(error.contains("duplicado"));
    }

    #[test]
    fn registry_json_round_trip() {
        let registry =
            ModelRegistry::new(vec![local_profile("small", 3.0, TaskClass::all())]).unwrap();
        let json = serde_json::to_string(&registry).unwrap();
        let decoded: ModelRegistry = serde_json::from_str(&json).unwrap();
        assert_eq!(registry, decoded);
    }

    #[test]
    fn capacity_reserves_output_tokens() {
        let profile =
            ModelProfile::new("p", "http://localhost:8080/v1", "p").with_context(10_000, 2_000);
        assert_eq!(profile.capacity_tokens(0.75), 5_500);
    }
}
