//! OpenTelemetry integration for lai (feature-gated).
//!
//! This module is only compiled with the `otel` feature. It sets up
//! OpenTelemetry tracing and integrates with the existing `tracing` subscriber.
//! Uses the default SDK tracer provider; production OTLP export can be added
//! when dependency conflicts are resolved.

#[cfg(feature = "otel")]
use {
    opentelemetry::trace::TracerProvider,
    opentelemetry_sdk::trace::{RandomIdGenerator, Sampler, SdkTracerProvider},
    tracing_opentelemetry::OpenTelemetryLayer,
    tracing_subscriber::{layer::SubscriberExt, util::SubscriberInitExt, EnvFilter},
};

/// Initialize OpenTelemetry tracing with a simple configuration.
///
/// Reads configuration from environment variables:
/// - `LAI_OTEL_SAMPLING_RATE`: Sampling rate 0.0-1.0 (default: 1.0)
///
/// Returns a guard that shuts down the tracer provider on drop.
#[cfg(feature = "otel")]
pub fn init_otel() -> anyhow::Result<OtelGuard> {
    let sampling_rate = std::env::var("LAI_OTEL_SAMPLING_RATE")
        .ok()
        .and_then(|s| s.parse::<f64>().ok())
        .unwrap_or(1.0);

    // Build tracer provider without external exporter (avoids version conflicts)
    let tracer_provider = SdkTracerProvider::builder()
        .with_id_generator(RandomIdGenerator::default())
        .with_sampler(Sampler::TraceIdRatioBased(sampling_rate))
        .build();

    let tracer = TracerProvider::tracer(&tracer_provider, "lai");

    // Create OpenTelemetry layer for tracing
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
        if std::env::var("LAI_OTEL_ENABLED").is_ok() {
            return init_otel().map(OtelGuard);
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
