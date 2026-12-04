//! lai - Local AI Code Assistant Library
//!
//! v5.0 Architecture: Deterministic engineering, controlled autonomy, supply-chain security, bounded verifiability, measured efficiency.

pub mod adaptation;
pub mod adaptive_routing;
pub mod aggregation;
pub mod baseline;
pub mod benchmark;
pub mod change_engine;
pub mod commands;
pub mod context;
pub mod context_budget;
pub mod contracts;
pub mod decomposition;
pub mod diagnostic_engine;
pub mod estimate;
pub mod hierarchy;
pub mod init_wizard;
pub mod llm;
pub mod mcp_server;
pub mod measurement;
pub mod memory_store;
pub mod orchestration;
#[cfg(feature = "otel")]
pub mod otel;
pub mod planner;
pub mod policy;
pub mod quality;
#[cfg(feature = "ml")]
pub mod quantization;
pub mod repair_engine;
pub mod repomap;
pub mod routing;
pub mod sandbox;
pub mod services;
pub mod specialist;
pub mod subagent_executor;
pub mod telemetry;
pub mod tools;
#[cfg(feature = "ml")]
pub mod training;
pub mod tui;
pub mod verification;
pub mod verification_engine;
