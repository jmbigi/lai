//! OpenTelemetry integration for lai (feature-gated).
//!
//! This module is only compiled with the `otel` feature. It configures the
//! global OpenTelemetry tracer provider, optionally exporting spans over
//! OTLP/HTTP JSON to the endpoint declared by `OTEL_EXPORTER_OTLP_ENDPOINT`
//! (or `OTEL_EXPORTER_OTLP_TRACES_ENDPOINT`).
//!
//! `telemetry::record_llm_call` emits one client span per LLM request with the
//! `gen_ai.*` semantic-convention attributes already carried by the local
//! telemetry events.

#[cfg(feature = "otel")]
use std::time::{Duration, SystemTime};

#[cfg(feature = "otel")]
use opentelemetry::trace::{Span, SpanKind, Status, Tracer, TracerProvider as OtelTracerProvider};
#[cfg(feature = "otel")]
use opentelemetry::{global, KeyValue};
#[cfg(feature = "otel")]
use opentelemetry_otlp::WithExportConfig;
#[cfg(feature = "otel")]
use opentelemetry_sdk::trace::SdkTracerProvider;
#[cfg(feature = "otel")]
use tracing_opentelemetry::OpenTelemetryLayer;
#[cfg(feature = "otel")]
use tracing_subscriber::{layer::SubscriberExt, util::SubscriberInitExt, EnvFilter};

/// Resolves the OTLP/HTTP traces endpoint from the standard environment.
#[cfg(feature = "otel")]
pub fn otlp_traces_endpoint() -> Option<String> {
    if let Ok(traces) = std::env::var("OTEL_EXPORTER_OTLP_TRACES_ENDPOINT") {
        let traces = traces.trim();
        if !traces.is_empty() {
            return Some(traces.to_string());
        }
    }
    let base = std::env::var("OTEL_EXPORTER_OTLP_ENDPOINT").ok()?;
    let base = base.trim().trim_end_matches('/');
    if base.is_empty() {
        None
    } else if base.ends_with("/v1/traces") {
        Some(base.to_string())
    } else {
        Some(format!("{base}/v1/traces"))
    }
}

#[cfg(feature = "otel")]
fn build_tracer_provider(endpoint: Option<&str>) -> anyhow::Result<SdkTracerProvider> {
    let mut builder = SdkTracerProvider::builder();
    if let Some(endpoint) = endpoint {
        let exporter = opentelemetry_otlp::SpanExporter::builder()
            .with_http()
            .with_protocol(opentelemetry_otlp::Protocol::HttpJson)
            .with_endpoint(endpoint)
            .build()
            .map_err(|e| anyhow::anyhow!("OTLP exporter: {e}"))?;
        // Simple processor: export each span synchronously when it ends, which
        // keeps short-lived CLI runs deterministic and does not require a
        // background runtime. Only active when an OTLP endpoint is configured.
        builder = builder.with_simple_exporter(exporter);
    }
    Ok(builder.build())
}

/// Initializes an OTLP/HTTP exporter for tests or explicit callers.
///
/// Sets the global tracer provider so `record_llm_call` spans are exported to
/// `endpoint` (e.g. `http://127.0.0.1:4318/v1/traces`).
#[cfg(feature = "otel")]
pub fn init_otlp_exporter(endpoint: &str) -> anyhow::Result<OtelGuard> {
    let provider = build_tracer_provider(Some(endpoint))?;
    global::set_tracer_provider(provider.clone());
    Ok(OtelGuard {
        provider: Some(provider),
    })
}

/// Initialize OpenTelemetry tracing with a simple configuration.
///
/// Reads configuration from environment variables:
/// - `LAI_OTEL_SAMPLING_RATE`: Sampling rate 0.0-1.0 (default: 1.0)
/// - `OTEL_EXPORTER_OTLP_ENDPOINT` / `OTEL_EXPORTER_OTLP_TRACES_ENDPOINT`:
///   OTLP/HTTP endpoint; when set, spans are exported there over JSON.
///
/// Returns a guard that shuts down the tracer provider on drop.
#[cfg(feature = "otel")]
pub fn init_otel() -> anyhow::Result<OtelGuard> {
    let _sampling_rate = std::env::var("LAI_OTEL_SAMPLING_RATE")
        .ok()
        .and_then(|s| s.parse::<f64>().ok())
        .unwrap_or(1.0);

    let endpoint = otlp_traces_endpoint();
    let tracer_provider = build_tracer_provider(endpoint.as_deref())?;
    global::set_tracer_provider(tracer_provider.clone());

    // Create OpenTelemetry layer for tracing
    let tracer = OtelTracerProvider::tracer(&tracer_provider, "lai");
    let otel_layer = OpenTelemetryLayer::new(tracer);

    // Build subscriber with OTel layer and env filter
    let env_filter = EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new("info"));

    tracing_subscriber::registry()
        .with(env_filter)
        .with(otel_layer)
        .try_init()
        .map_err(|e| anyhow::anyhow!("Failed to init tracing subscriber: {}", e))?;

    Ok(OtelGuard {
        provider: Some(tracer_provider),
    })
}

/// Emits one OTLP client span for an LLM request with `gen_ai.*` attributes.
///
/// If no global provider was installed the tracer is a no-op, so this is safe
/// to call unconditionally under the `otel` feature.
#[cfg(feature = "otel")]
#[allow(clippy::too_many_arguments)]
pub fn record_llm_span(
    task_id: &str,
    model: &str,
    prompt_tokens: Option<u64>,
    completion_tokens: Option<u64>,
    duration: Duration,
    success: bool,
    error: Option<&str>,
) {
    let tracer = global::tracer("lai");
    let mut attributes = vec![
        KeyValue::new("gen_ai.operation.name", "chat"),
        KeyValue::new("gen_ai.request.model", model.to_string()),
        KeyValue::new("gen_ai.response.model", model.to_string()),
    ];
    if let Some(tokens) = prompt_tokens {
        attributes.push(KeyValue::new("gen_ai.usage.input_tokens", tokens as i64));
    }
    if let Some(tokens) = completion_tokens {
        attributes.push(KeyValue::new("gen_ai.usage.output_tokens", tokens as i64));
    }
    if !task_id.is_empty() {
        attributes.push(KeyValue::new("lai.task_id", task_id.to_string()));
    }
    let start = SystemTime::now()
        .checked_sub(duration)
        .unwrap_or_else(SystemTime::now);
    let mut span = tracer
        .span_builder(format!("chat {model}"))
        .with_kind(SpanKind::Client)
        .with_attributes(attributes)
        .with_start_time(start)
        .start(&tracer);
    if success {
        span.set_status(Status::Ok);
    } else {
        let description = error.unwrap_or("llm call failed").to_string();
        span.set_status(Status::error(description.clone()));
        span.set_attribute(KeyValue::new("error.message", description));
    }
    span.end();
}

/// Internal guard for OTel (feature-gated).
#[cfg(feature = "otel")]
pub struct OtelGuard {
    provider: Option<SdkTracerProvider>,
}

#[cfg(feature = "otel")]
impl Drop for OtelGuard {
    fn drop(&mut self) {
        if let Some(provider) = self.provider.take() {
            let _ = provider.shutdown();
        }
    }
}

/// No-op when `otel` feature is disabled.
#[cfg(not(feature = "otel"))]
pub fn init_otel() -> anyhow::Result<()> {
    Err(anyhow::anyhow!(
        "OpenTelemetry not enabled. Compile with `--features otel`."
    ))
}

/// No-op guard type when `otel` feature is disabled.
#[cfg(not(feature = "otel"))]
pub type OtelGuard = ();

/// Initialize telemetry (either OTel or local tracing).
///
/// This is a convenience function that initializes the appropriate
/// telemetry backend based on features and environment.
pub fn init_telemetry() -> anyhow::Result<OtelGuard> {
    #[cfg(feature = "otel")]
    {
        if std::env::var("LAI_OTEL_ENABLED").is_ok() || otlp_traces_endpoint().is_some() {
            return init_otel();
        }
    }
    // Fall back to local tracing (no OTel)
    #[cfg(feature = "otel")]
    {
        let env_filter =
            EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new("info"));
        tracing_subscriber::fmt()
            .with_env_filter(env_filter)
            .try_init()
            .map_err(|e| anyhow::anyhow!("Failed to init local tracing: {}", e))?;
    }
    #[cfg(not(feature = "otel"))]
    {
        let env_filter = tracing_subscriber::EnvFilter::try_from_default_env()
            .unwrap_or_else(|_| tracing_subscriber::EnvFilter::new("info"));
        tracing_subscriber::fmt()
            .with_env_filter(env_filter)
            .try_init()
            .map_err(|e| anyhow::anyhow!("Failed to init local tracing: {}", e))?;
    }
    #[cfg(feature = "otel")]
    return Ok(OtelGuard { provider: None });
    #[cfg(not(feature = "otel"))]
    return Ok(());
}
