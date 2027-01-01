//! lai - Local AI Code Assistant Library
//!
//! v5.0 Architecture: Deterministic engineering, controlled autonomy, supply-chain security, bounded verifiability, measured efficiency.

pub mod acceptance;
pub mod acp_server;
pub mod active_inference;
pub mod adaptation;
pub mod adaptive_routing;
pub mod admission;
pub mod aggregation;
pub mod baseline;
pub mod benchmark;
pub mod best_of_n;
pub mod budget_store;
pub mod cache;
pub mod change_engine;
pub mod checkpoint_store;
pub mod commands;
pub mod context;
pub mod context_budget;
pub mod contract;
pub mod contracts;
pub mod dataset_pipeline;
pub mod decomposition;
pub mod derived_evidence;
pub mod diagnostic_engine;
pub mod error_ledger;
pub mod estimate;
pub mod external_verifiers;
pub mod forgetting_audit;
pub mod forgetting_control;
pub mod hierarchy;
pub mod init_wizard;
#[cfg(target_os = "linux")]
pub mod landlock;
#[cfg(target_os = "linux")]
pub mod landlock_guard;

/// Stub para plataformas sin Landlock: misma API, no confina nada y lo declara.
#[cfg(not(target_os = "linux"))]
pub mod landlock_guard {
    /// Guard inerte: en esta plataforma no hay Landlock.
    pub struct WriteConfiner;

    impl WriteConfiner {
        pub fn new(_allowed: &[std::path::PathBuf]) -> std::io::Result<Option<Self>> {
            Ok(None)
        }

        pub fn attach(&self, _command: &mut std::process::Command) -> std::io::Result<()> {
            Ok(())
        }
    }

    pub fn enabled_from_env() -> bool {
        false
    }

    pub fn required_from_env() -> bool {
        false
    }

    /// En esta plataforma no hay Landlock; se declara explícitamente.
    pub fn supported_abi() -> Option<i32> {
        None
    }
}
pub mod llm;
pub mod localizer;
pub mod mcp_server;
pub mod measurement;
pub mod memory_store;
pub mod orchestration;
#[cfg(feature = "otel")]
pub mod otel;
pub mod patch_refiner;
pub mod planner;
pub mod policy;
pub mod quality;
pub mod quantization;
pub mod repair_engine;
pub mod repair_router;
pub mod repomap;
pub mod routing;
pub mod sandbox;
pub mod sandbox_crossplatform;
pub mod services;
pub mod session_budget;
pub mod specialist;
pub mod specialist_data;
pub mod stagnation;
pub mod subagent_executor;
pub mod swebench_cli;
pub mod telemetry;
pub mod test_manifest;
pub mod token_audit;
pub mod token_budget;
pub mod tokenizer;
pub mod tool_classifier;
pub mod tool_rag;
pub mod tools;
pub mod training;
pub mod training_metrics;
pub mod training_pipeline;
pub mod tui;
pub mod verification;
pub mod verification_cache;
pub mod verification_engine;
pub mod verify_clean;
pub mod verify_signing;
/// REQ-056: bucle LLM proponente de modelos del mundo (requiere el motor
/// de inferencia activa `active-inference`, que es el que lo hace real).
#[cfg(feature = "active-inference")]
pub mod world_model;
pub mod write_scope;
