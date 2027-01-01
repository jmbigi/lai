//! telemetry.rs - Observabilidad y telemetría (v5.0).
//! REQ-042: Métricas y observabilidad del workspace
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::sync::Mutex;
use std::time::{Duration, Instant};

#[derive(Debug, Clone)]
pub struct TelemetryConfig {
    pub level: String,
    pub log_dir: Option<std::path::PathBuf>,
    pub json_output: bool,
    pub console_output: bool,
    pub debug_artifacts: bool,
    pub debug_artifacts_dir: Option<std::path::PathBuf>,
}

#[derive(Debug, Clone)]
pub struct Telemetry {
    pub config: TelemetryConfig,
    pub request_counter: u64,
    pub tool_call_counter: u64,
    pub llm_call_counter: u64,
    pub error_counter: u64,
    pub session_id: String,
    pub start_time: Instant,
    pub events: Vec<TelemetryEvent>,
}

impl Telemetry {
    pub fn init(config: TelemetryConfig) -> Result<(), String> {
        let t = Telemetry {
            config,
            request_counter: 0,
            tool_call_counter: 0,
            llm_call_counter: 0,
            error_counter: 0,
            session_id: uuid::Uuid::new_v4().to_string(),
            start_time: Instant::now(),
            events: Vec::new(),
        };
        *TELEMETRY.lock().unwrap() = Some(t);
        Ok(())
    }

    pub fn instance() -> &'static Mutex<Option<Telemetry>> {
        &TELEMETRY
    }

    pub fn metrics(&self) -> TelemetryMetrics {
        TelemetryMetrics {
            requests: self.request_counter,
            tool_calls: self.tool_call_counter,
            llm_calls: self.llm_call_counter,
            errors: self.error_counter,
            uptime: self.start_time.elapsed(),
        }
    }

    pub fn inc_requests(&mut self) {
        self.request_counter += 1;
    }
    pub fn inc_tool_calls(&mut self) {
        self.tool_call_counter += 1;
    }
    pub fn inc_llm_calls(&mut self) {
        self.llm_call_counter += 1;
    }
    pub fn inc_errors(&mut self) {
        self.error_counter += 1;
    }
    pub fn record_event(&mut self, event: TelemetryEvent) {
        // Persistencia JSONL opt-in: con `LAI_LOG_DIR` cada evento se anexa a
        // `<log_dir>/telemetry.jsonl` en el momento (no se pierde si el proceso
        // sale con exit(1) desde una puerta de aceptación). Sin log_dir no se
        // toca el disco.
        if let Some(dir) = &self.config.log_dir {
            persist_event_jsonl(dir, &event);
        }
        self.events.push(event);
        if self.events.len() > 10_000 {
            self.events.drain(0..self.events.len() - 10_000);
        }
    }
}

/// Anexa un evento como una línea JSON a `<dir>/telemetry.jsonl`.
fn persist_event_jsonl(dir: &std::path::Path, event: &TelemetryEvent) -> bool {
    if std::fs::create_dir_all(dir).is_err() {
        return false;
    }
    let Ok(mut line) = serde_json::to_string(event) else {
        return false;
    };
    line.push('\n');
    use std::io::Write as _;
    let path = dir.join("telemetry.jsonl");
    let mut file = match std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(&path)
    {
        Ok(f) => f,
        Err(_) => return false,
    };
    file.write_all(line.as_bytes()).is_ok()
}

impl Default for TelemetryConfig {
    fn default() -> Self {
        Self {
            level: std::env::var("RUST_LOG").unwrap_or_else(|_| "info".to_string()),
            log_dir: std::env::var("LAI_LOG_DIR")
                .ok()
                .map(std::path::PathBuf::from),
            json_output: std::env::var("LAI_LOG_JSON").is_ok(),
            console_output: true,
            debug_artifacts: std::env::var("LAI_DEBUG_ARTIFACTS").is_ok(),
            debug_artifacts_dir: std::env::var("LAI_DEBUG_TESTS")
                .ok()
                .map(std::path::PathBuf::from),
        }
    }
}

impl Default for Telemetry {
    fn default() -> Self {
        Self {
            config: TelemetryConfig::default(),
            request_counter: 0,
            tool_call_counter: 0,
            llm_call_counter: 0,
            error_counter: 0,
            session_id: uuid::Uuid::new_v4().to_string(),
            start_time: Instant::now(),
            events: Vec::new(),
        }
    }
}

static TELEMETRY: Mutex<Option<Telemetry>> = Mutex::new(None);

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TelemetryEvent {
    pub timestamp: String,
    pub session_id: String,
    pub task_id: Option<String>,
    #[serde(flatten)]
    pub kind: TelemetryEventKind,
    pub data: serde_json::Value,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "type")]
pub enum TelemetryEventKind {
    TaskStart {
        task_type: String,
        description: String,
    },
    TaskEnd {
        success: bool,
        duration_ms: u64,
        summary: String,
    },
    ToolCall {
        tool: String,
        definition_hash: Option<String>,
        policy_decision: bool,
        args: serde_json::Value,
        result: Option<serde_json::Value>,
        duration_ms: u64,
        success: bool,
        error: Option<String>,
        #[serde(default)]
        profile: Option<String>,
    },
    LlmCall {
        model: String,
        prompt_tokens: Option<u64>,
        completion_tokens: Option<u64>,
        cache_n: Option<u64>,
        prompt_n: Option<u64>,
        duration_ms: u64,
        success: bool,
        error: Option<String>,
    },
    /// Diagnóstico de la pila de serving/tool calling (L4): separa fallos de
    /// plantilla/parser/reintentos de la capacidad del modelo. No incluye
    /// prompts, respuestas completas ni datos sensibles.
    ServingDiagnostic { diagnostics: serde_json::Value },
    Error {
        error_type: String,
        message: String,
        context: HashMap<String, serde_json::Value>,
        recoverable: bool,
    },
    Checkpoint {
        checkpoint_id: String,
        description: String,
        files: Vec<String>,
        state_snapshot: serde_json::Value,
    },
    PolicyDecision {
        tool: String,
        allowed: bool,
        reason: String,
        policy: String,
    },
    ContextChange {
        change_type: String,
        files_added: Vec<String>,
        files_removed: Vec<String>,
        token_delta: i64,
    },
    RepairCycle {
        cycle: u32,
        phase: String,
        issues_found: u32,
        issues_fixed: u32,
        success: bool,
    },
    Verification {
        verifier: String,
        level: u32,
        passed: bool,
        details: String,
        artifacts: Vec<String>,
    },
    /// Paso de inferencia activa (REQ-059): VFE/EFE/EIG por paso.
    FreeEnergyStep {
        step: u64,
        free_energy: f64,
        expected_free_energy: Vec<f64>,
        eig: Vec<f64>,
        action: usize,
    },
    /// Consulta a la memoria (REQ-040, Tema 15): hit-rate por tier.
    MemoryLookup {
        hits: u32,
        hit: bool,
        /// Hits devueltos por tier (`episodic`, `semantic`, ...); solo se
        /// incluyen tiers con al menos un hit.
        hits_by_tier: HashMap<String, u32>,
    },
}

#[derive(Debug, Clone, Serialize)]
pub struct TelemetryMetrics {
    pub requests: u64,
    pub tool_calls: u64,
    pub llm_calls: u64,
    pub errors: u64,
    pub uptime: Duration,
}

#[derive(Debug, Clone, Serialize)]
pub struct CacheHitRateStats {
    pub total_llm_calls: u64,
    pub calls_with_cache_data: u64,
    pub total_prompt_tokens: u64,
    pub total_cache_tokens: u64,
    pub cache_hit_rate: Option<f64>,
}

/// Aplica una mutación a la telemetría global si está inicializada.
///
/// **Por qué existe:** las versiones anteriores hacían
/// `if let Some(mut t) = TELEMETRY.lock().unwrap().take() { … *TELEMETRY.lock().unwrap() = Some(t); }`.
/// El guard del `if let` vive hasta el final del bloque, así que el segundo
/// `lock()` bloqueaba el mismo mutex y el proceso se colgaba para siempre en la
/// primera llamada a `record_*`. Medido el 2026-11-27: `lai verify` no
/// terminaba nunca.
fn with_telemetry<F: FnOnce(&mut Telemetry)>(f: F) {
    let mut guard = TELEMETRY.lock().unwrap();
    if let Some(telemetry) = guard.as_mut() {
        f(telemetry);
    }
}

/// Get cache hit-rate statistics from telemetry events.
pub fn get_cache_hit_rate_stats() -> CacheHitRateStats {
    let guard = TELEMETRY.lock().unwrap();
    if let Some(telemetry) = guard.as_ref() {
        let mut total_llm_calls = 0u64;
        let mut calls_with_cache_data = 0u64;
        let mut total_prompt_tokens = 0u64;
        let mut total_cache_tokens = 0u64;

        for event in &telemetry.events {
            if let TelemetryEventKind::LlmCall {
                prompt_tokens,
                completion_tokens: _,
                cache_n,
                prompt_n,
                ..
            } = &event.kind
            {
                total_llm_calls += 1;
                if let Some(p) = prompt_tokens {
                    total_prompt_tokens += p;
                }
                if let Some(c) = cache_n {
                    calls_with_cache_data += 1;
                    total_cache_tokens += c;
                }
                // Also count prompt_n if cache_n is not present but prompt_n is
                if cache_n.is_none() && prompt_n.is_some() {
                    calls_with_cache_data += 1;
                }
            }
        }

        let cache_hit_rate = if total_prompt_tokens > 0 {
            Some(total_cache_tokens as f64 / total_prompt_tokens as f64)
        } else {
            None
        };

        CacheHitRateStats {
            total_llm_calls,
            calls_with_cache_data,
            total_prompt_tokens,
            total_cache_tokens,
            cache_hit_rate,
        }
    } else {
        CacheHitRateStats {
            total_llm_calls: 0,
            calls_with_cache_data: 0,
            total_prompt_tokens: 0,
            total_cache_tokens: 0,
            cache_hit_rate: None,
        }
    }
}

/// Métricas de hit-rate de memoria (REQ-040, Tema 15): global y por tier.
#[derive(Debug, Clone, Serialize)]
pub struct MemoryHitRateStats {
    pub lookups: u64,
    pub lookups_with_hits: u64,
    pub hit_rate: Option<f64>,
    pub total_hits: u64,
    pub hits_by_tier: HashMap<String, u64>,
}

/// Agrega hit-rate de memoria a partir de eventos (pura: testeable sin el
/// estado global de telemetría).
pub fn aggregate_memory_hit_rate(events: &[TelemetryEvent]) -> MemoryHitRateStats {
    let mut lookups = 0u64;
    let mut lookups_with_hits = 0u64;
    let mut total_hits = 0u64;
    let mut hits_by_tier: HashMap<String, u64> = HashMap::new();
    for event in events {
        if let TelemetryEventKind::MemoryLookup {
            hits,
            hit,
            hits_by_tier: tiers,
        } = &event.kind
        {
            lookups += 1;
            if *hit {
                lookups_with_hits += 1;
            }
            total_hits += u64::from(*hits);
            for (tier, n) in tiers {
                *hits_by_tier.entry(tier.clone()).or_insert(0) += u64::from(*n);
            }
        }
    }
    MemoryHitRateStats {
        lookups,
        lookups_with_hits,
        hit_rate: if lookups > 0 {
            Some(lookups_with_hits as f64 / lookups as f64)
        } else {
            None
        },
        total_hits,
        hits_by_tier,
    }
}

/// Hit-rate de memoria de la sesión actual (sin eventos ⇒ `hit_rate: None`).
pub fn get_memory_hit_rate_stats() -> MemoryHitRateStats {
    let guard = TELEMETRY.lock().unwrap();
    match guard.as_ref() {
        Some(t) => aggregate_memory_hit_rate(&t.events),
        None => aggregate_memory_hit_rate(&[]),
    }
}

/// Registra una consulta a memoria con sus hits por tier (REQ-040, Tema 15).
/// `hit` se deriva de los hits: una consulta sin resultados es un miss real,
/// no un dato ausente.
pub fn record_memory_lookup(task_id: &str, hits_by_tier: &HashMap<String, u32>) {
    let hits: u32 = hits_by_tier.values().sum();
    with_telemetry(|t| {
        let event = TelemetryEvent {
            timestamp: now(),
            session_id: t.session_id.clone(),
            task_id: Some(task_id.to_string()),
            kind: TelemetryEventKind::MemoryLookup {
                hits,
                hit: hits > 0,
                hits_by_tier: hits_by_tier.clone(),
            },
            data: serde_json::json!({}),
        };
        t.record_event(event);
    });
}

pub fn record_policy_decision(
    task_id: &str,
    tool: &str,
    allowed: bool,
    reason: &str,
    policy: &str,
) {
    with_telemetry(|t| {
        let event = TelemetryEvent {
            timestamp: now(),
            session_id: t.session_id.clone(),
            task_id: Some(task_id.to_string()),
            kind: TelemetryEventKind::PolicyDecision {
                tool: tool.to_string(),
                allowed,
                reason: reason.to_string(),
                policy: policy.to_string(),
            },
            data: serde_json::json!({}),
        };
        t.record_event(event);
    });
}

#[allow(clippy::too_many_arguments)]
pub fn record_tool_call(
    task_id: &str,
    tool: &str,
    definition_hash: Option<String>,
    policy_decision: bool,
    args: serde_json::Value,
    result: Option<serde_json::Value>,
    duration: Duration,
    success: bool,
    error: Option<String>,
    profile: Option<String>,
) {
    with_telemetry(|t| {
        t.inc_tool_calls();
        let event = TelemetryEvent {
            timestamp: now(),
            session_id: t.session_id.clone(),
            task_id: Some(task_id.to_string()),
            kind: TelemetryEventKind::ToolCall {
                tool: tool.to_string(),
                definition_hash,
                policy_decision,
                args,
                result,
                duration_ms: duration.as_millis() as u64,
                success,
                error,
                profile,
            },
            data: serde_json::json!({}),
        };
        t.record_event(event);
    });
}

// Firma con los campos del evento de telemetría; refactor a struct pendiente.
#[allow(clippy::too_many_arguments)]
pub fn record_llm_call(
    task_id: &str,
    model: &str,
    prompt_tokens: Option<u64>,
    completion_tokens: Option<u64>,
    cache_n: Option<u64>,
    prompt_n: Option<u64>,
    duration: Duration,
    success: bool,
    error: Option<String>,
) {
    #[cfg(feature = "otel")]
    crate::otel::record_llm_span(
        task_id,
        model,
        prompt_tokens,
        completion_tokens,
        duration,
        success,
        error.as_deref(),
    );
    with_telemetry(|t| {
        t.inc_llm_calls();
        let event = TelemetryEvent {
            timestamp: now(),
            session_id: t.session_id.clone(),
            task_id: Some(task_id.to_string()),
            kind: TelemetryEventKind::LlmCall {
                model: model.to_string(),
                prompt_tokens,
                completion_tokens,
                cache_n,
                prompt_n,
                duration_ms: duration.as_millis() as u64,
                success,
                error,
            },
            data: gen_ai_attributes(model, prompt_tokens, completion_tokens),
        };
        t.record_event(event);
    });
}

/// Atributos `gen_ai.*` de OpenTelemetry para una llamada al modelo.
///
/// Se guardan en `data` sin cambiar el esquema del evento: así un exportador
/// OTLP puede mapearlos a los nombres estándar sin romper a los consumidores
/// actuales de `TelemetryEventKind::LlmCall`.
/// Referencia: OpenTelemetry GenAI semantic conventions.
pub fn gen_ai_attributes(
    model: &str,
    prompt_tokens: Option<u64>,
    completion_tokens: Option<u64>,
) -> serde_json::Value {
    serde_json::json!({
        "gen_ai.operation.name": "chat",
        "gen_ai.request.model": model,
        "gen_ai.response.model": model,
        "gen_ai.usage.input_tokens": prompt_tokens,
        "gen_ai.usage.output_tokens": completion_tokens,
    })
}

/// Registra un diagnóstico estructurado de serving/tool calling. `diagnostics`
/// debe contener solo metadatos no sensibles (backend, formato, estado,
/// reintentos, clase de error), nunca contenido de prompts o respuestas.
pub fn record_serving_diagnostic(task_id: &str, model: &str, diagnostics: serde_json::Value) {
    with_telemetry(|t| {
        let event = TelemetryEvent {
            timestamp: now(),
            session_id: t.session_id.clone(),
            task_id: Some(task_id.to_string()),
            kind: TelemetryEventKind::ServingDiagnostic {
                diagnostics: diagnostics.clone(),
            },
            data: serde_json::json!({
                "model": model,
                "diagnostics": diagnostics,
            }),
        };
        t.record_event(event);
    });
}

pub fn record_error(
    task_id: Option<&str>,
    error_type: &str,
    message: &str,
    context: HashMap<String, serde_json::Value>,
    recoverable: bool,
) {
    with_telemetry(|t| {
        t.inc_errors();
        let event = TelemetryEvent {
            timestamp: now(),
            session_id: t.session_id.clone(),
            task_id: task_id.map(|s| s.to_string()),
            kind: TelemetryEventKind::Error {
                error_type: error_type.to_string(),
                message: message.to_string(),
                context,
                recoverable,
            },
            data: serde_json::json!({}),
        };
        t.record_event(event);
    });
}

pub fn record_checkpoint(
    task_id: &str,
    checkpoint_id: &str,
    description: &str,
    files: Vec<String>,
    state_snapshot: serde_json::Value,
) {
    with_telemetry(|t| {
        let event = TelemetryEvent {
            timestamp: now(),
            session_id: t.session_id.clone(),
            task_id: Some(task_id.to_string()),
            kind: TelemetryEventKind::Checkpoint {
                checkpoint_id: checkpoint_id.to_string(),
                description: description.to_string(),
                files,
                state_snapshot,
            },
            data: serde_json::json!({}),
        };
        t.record_event(event);
    });
}

pub fn record_repair_cycle(
    task_id: &str,
    cycle: u32,
    phase: &str,
    issues_found: u32,
    issues_fixed: u32,
    success: bool,
) {
    with_telemetry(|t| {
        let event = TelemetryEvent {
            timestamp: now(),
            session_id: t.session_id.clone(),
            task_id: Some(task_id.to_string()),
            kind: TelemetryEventKind::RepairCycle {
                cycle,
                phase: phase.to_string(),
                issues_found,
                issues_fixed,
                success,
            },
            data: serde_json::json!({}),
        };
        t.record_event(event);
    });
}

pub fn record_verification(
    task_id: &str,
    verifier: &str,
    level: u32,
    passed: bool,
    details: String,
    artifacts: Vec<String>,
) {
    with_telemetry(|t| {
        let event = TelemetryEvent {
            timestamp: now(),
            session_id: t.session_id.clone(),
            task_id: Some(task_id.to_string()),
            kind: TelemetryEventKind::Verification {
                verifier: verifier.to_string(),
                level,
                passed,
                details,
                artifacts,
            },
            data: serde_json::json!({}),
        };
        t.record_event(event);
    });
}

pub fn task_span(task_id: &str, task_type: &str, description: &str) {
    with_telemetry(|t| {
        t.inc_requests();
        let event = TelemetryEvent {
            timestamp: now(),
            session_id: t.session_id.clone(),
            task_id: Some(task_id.to_string()),
            kind: TelemetryEventKind::TaskStart {
                task_type: task_type.to_string(),
                description: description.to_string(),
            },
            data: serde_json::json!({}),
        };
        t.record_event(event);
    });
}

/// Registra un paso de inferencia activa como evento (REQ-059).
pub fn record_free_energy_step(
    task_id: &str,
    step: u64,
    free_energy: f64,
    expected_free_energy: Vec<f64>,
    eig: Vec<f64>,
    action: usize,
) {
    with_telemetry(|t| {
        let event = TelemetryEvent {
            timestamp: now(),
            session_id: t.session_id.clone(),
            task_id: Some(task_id.to_string()),
            kind: TelemetryEventKind::FreeEnergyStep {
                step,
                free_energy,
                expected_free_energy,
                eig,
                action,
            },
            data: serde_json::json!({}),
        };
        t.record_event(event);
    });
}

/// Anexa una línea JSON a `<log_dir>/free_energy_trace.jsonl` (REQ-059).
///
/// Devuelve `false` sin escribir cuando no hay `log_dir` configurado
/// (destino declarado por `TelemetryConfig`/env `LAI_LOG_DIR`): la
/// ausencia de destino no es un error silencioso, es un no-op visible
/// para el llamador. El archivo se crea/añade; nunca se trunca.
pub fn append_free_energy_trace(
    log_dir: Option<&std::path::Path>,
    step: u64,
    free_energy: f64,
    expected_free_energy: &[f64],
    eig: &[f64],
    action: usize,
) -> bool {
    let Some(dir) = log_dir else {
        return false;
    };
    if std::fs::create_dir_all(dir).is_err() {
        return false;
    }
    let line = serde_json::json!({
        "timestamp": now(),
        "step": step,
        "free_energy": free_energy,
        "expected_free_energy": expected_free_energy,
        "eig": eig,
        "action": action,
    });
    let Ok(mut text) = serde_json::to_string(&line) else {
        return false;
    };
    text.push('\n');
    use std::io::Write;
    let path = dir.join("free_energy_trace.jsonl");
    let mut file = match std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(&path)
    {
        Ok(f) => f,
        Err(_) => return false,
    };
    file.write_all(text.as_bytes()).is_ok()
}

/// `log_dir` configurado en la telemetría global (REQ-059).
///
/// Devuelve `None` si no hay telemetría inicializada o si `log_dir` no
/// está puesto (`LAI_LOG_DIR`/`TelemetryConfig`): el llamador debe
/// tratar `None` como «no escribir», igual que `append_free_energy_trace`.
pub fn current_log_dir() -> Option<std::path::PathBuf> {
    let guard = TELEMETRY.lock().ok()?;
    guard.as_ref().and_then(|t| t.config.log_dir.clone())
}

pub fn end_task_span(task_id: &str, success: bool, duration: Duration, summary: &str) {
    with_telemetry(|t| {
        let event = TelemetryEvent {
            timestamp: now(),
            session_id: t.session_id.clone(),
            task_id: Some(task_id.to_string()),
            kind: TelemetryEventKind::TaskEnd {
                success,
                duration_ms: duration.as_millis() as u64,
                summary: summary.to_string(),
            },
            data: serde_json::json!({}),
        };
        t.record_event(event);
    });
}

fn now() -> String {
    chrono::Utc::now().to_rfc3339_opts(chrono::SecondsFormat::Millis, true)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Regresión del deadlock: antes, el guard del `if let` mantenía el mutex
    /// y el segundo `lock()` colgaba el proceso. Si este test termina, el
    /// registro de eventos no se bloquea.
    #[test]
    fn recording_events_does_not_deadlock() {
        Telemetry::init(TelemetryConfig::default()).unwrap();

        task_span("t1", "test", "recording");
        record_tool_call(
            "t1",
            "read_file",
            None,
            true,
            serde_json::json!({"path": "a.rs"}),
            None,
            Duration::from_millis(1),
            true,
            None,
            None,
        );
        record_verification("t1", "Syntax", 1, true, "ok".into(), vec![]);
        record_error(None, "Test", "boom", HashMap::new(), true);
        end_task_span("t1", true, Duration::from_millis(2), "done");

        let guard = Telemetry::instance().lock().unwrap();
        let telemetry = guard.as_ref().expect("telemetría inicializada");
        let metrics = telemetry.metrics();
        assert_eq!(metrics.requests, 1);
        assert_eq!(metrics.tool_calls, 1);
        assert_eq!(metrics.errors, 1);
        assert_eq!(telemetry.events.len(), 5);
    }

    /// REQ-059: sin log_dir no se escribe nada y se devuelve false
    /// (no-op declarado, no error silencioso ni archivo inventado).
    #[test]
    fn free_energy_trace_without_dir_is_declared_noop() {
        assert!(!append_free_energy_trace(None, 0, 1.0, &[0.0], &[0.0], 0));
    }

    #[test]
    fn gen_ai_attributes_follow_the_semconv_names() {
        let data = gen_ai_attributes("qwen2.5-coder:7b", Some(120), Some(34));
        assert_eq!(data["gen_ai.operation.name"], "chat");
        assert_eq!(data["gen_ai.request.model"], "qwen2.5-coder:7b");
        assert_eq!(data["gen_ai.usage.input_tokens"], 120);
        assert_eq!(data["gen_ai.usage.output_tokens"], 34);
        // Un token count desconocido queda en null, no se inventa 0.
        let unknown = gen_ai_attributes("m", None, None);
        assert!(unknown["gen_ai.usage.input_tokens"].is_null());
        assert!(unknown["gen_ai.usage.output_tokens"].is_null());
    }

    /// Con `log_dir`, cada evento de telemetría se anexa a telemetry.jsonl
    /// (una línea JSON válida por evento, sin truncar las anteriores).
    #[test]
    fn telemetry_events_append_jsonl_when_log_dir_is_set() {
        let dir = tempfile::tempdir().unwrap();
        let mut telemetry = Telemetry {
            config: TelemetryConfig {
                log_dir: Some(dir.path().to_path_buf()),
                ..TelemetryConfig::default()
            },
            ..Telemetry::default()
        };
        let session_id = telemetry.session_id.clone();
        let mk = |task_id: &str, kind: TelemetryEventKind| TelemetryEvent {
            timestamp: now(),
            session_id: session_id.clone(),
            task_id: Some(task_id.to_string()),
            kind,
            data: serde_json::json!({}),
        };
        telemetry.record_event(mk(
            "t1",
            TelemetryEventKind::TaskStart {
                task_type: "auto".into(),
                description: "demo".into(),
            },
        ));
        telemetry.record_event(mk(
            "t1",
            TelemetryEventKind::TaskEnd {
                success: true,
                duration_ms: 5,
                summary: "ok".into(),
            },
        ));

        let content = std::fs::read_to_string(dir.path().join("telemetry.jsonl")).unwrap();
        let lines: Vec<&str> = content.lines().collect();
        assert_eq!(lines.len(), 2, "deben existir 2 líneas: {content:?}");
        let first: TelemetryEvent = serde_json::from_str(lines[0]).unwrap();
        assert!(matches!(first.kind, TelemetryEventKind::TaskStart { .. }));
        let second: TelemetryEvent = serde_json::from_str(lines[1]).unwrap();
        assert!(matches!(
            second.kind,
            TelemetryEventKind::TaskEnd { success: true, .. }
        ));
    }

    /// REQ-059: con log_dir se anexa una línea JSONL válida por paso y
    /// la segunda llamada no trunca la primera.
    #[test]
    fn free_energy_trace_appends_jsonl_lines() {
        let dir = tempfile::tempdir().unwrap();
        assert!(append_free_energy_trace(
            Some(dir.path()),
            0,
            2.5,
            &[1.0, -1.0],
            &[0.69, 0.0],
            0
        ));
        assert!(append_free_energy_trace(
            Some(dir.path()),
            1,
            1.5,
            &[0.5, -0.5],
            &[0.2, 0.1],
            1
        ));
        let content = std::fs::read_to_string(dir.path().join("free_energy_trace.jsonl")).unwrap();
        let lines: Vec<&str> = content.lines().collect();
        assert_eq!(
            lines.len(),
            2,
            "deben existir 2 líneas anexadas: {content:?}"
        );
        let first: serde_json::Value = serde_json::from_str(lines[0]).unwrap();
        assert_eq!(first["step"], 0);
        assert_eq!(first["action"], 0);
        let second: serde_json::Value = serde_json::from_str(lines[1]).unwrap();
        assert_eq!(second["step"], 1);
        assert_eq!(second["action"], 1);
    }

    #[test]
    fn memory_hit_rate_aggregates_overall_and_by_tier() {
        let mk = |hits: u32, tiers: &[(&str, u32)]| TelemetryEvent {
            timestamp: now(),
            session_id: "s".to_string(),
            task_id: Some("t".to_string()),
            kind: TelemetryEventKind::MemoryLookup {
                hits,
                hit: hits > 0,
                hits_by_tier: tiers.iter().map(|(k, v)| (k.to_string(), *v)).collect(),
            },
            data: serde_json::json!({}),
        };
        let events = vec![
            mk(2, &[("episodic", 2)]),
            mk(0, &[]),
            mk(1, &[("semantic", 1)]),
        ];
        let stats = aggregate_memory_hit_rate(&events);
        assert_eq!(stats.lookups, 3);
        assert_eq!(stats.lookups_with_hits, 2);
        assert_eq!(stats.total_hits, 3);
        assert!((stats.hit_rate.unwrap() - 2.0 / 3.0).abs() < 1e-9);
        assert_eq!(stats.hits_by_tier.get("episodic"), Some(&2));
        assert_eq!(stats.hits_by_tier.get("semantic"), Some(&1));
        // Sin eventos no se inventa un 0 %: hit_rate es None.
        let empty = aggregate_memory_hit_rate(&[]);
        assert_eq!(empty.lookups, 0);
        assert!(empty.hit_rate.is_none());
    }
}
