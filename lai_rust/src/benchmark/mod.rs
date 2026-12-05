/// Benchmark Module for lai
///
/// Provides standardized benchmarking framework for all capabilities:
/// - Mandatory contracts for adapters
/// - Benchmark runner with statistical analysis
/// - Baseline comparison
/// - Standard benchmark configurations
pub mod contracts;
pub mod cpg_adapter;
pub mod framework;
pub mod llm_adapter;
pub mod memory;
pub mod property_adapter;
pub mod rapl;
pub mod retrieval_adapter;

pub use cpg_adapter::{is_joern_cpg_capability, real_adapter_for_cpg, JoernCpgAdapter};
pub use llm_adapter::{is_local_llm_capability, real_adapter_for, LocalLlmAdapter};
pub use memory::{
    measure_memory, measure_memory_async, MemoryMetrics, MemoryMonitor, MemorySummary,
};
pub use property_adapter::{
    is_hypothesis_testing_capability, real_adapter_for_property, HypothesisTestingAdapter,
};
pub use rapl::{energy_per_1k_tokens, measure_with_rapl, RaplMonitor, RaplSnapshot};
pub use retrieval_adapter::{
    is_hybrid_rag_capability, real_adapter_for_retrieval, HybridRagAdapter,
};

pub use contracts::{
    AdapterFeatures, AuditEntry, AuditEvent, AuditSeverity, CapabilityAdapter, ContractError,
    DependencyCheck, DependencyVerification, Evidence, EvidenceSource, EvidenceType,
    ExecutionBudget, ExecutionContext, ExecutionMetrics, ExecutionRequest, ExecutionResult,
    HealthCheck, HealthCheckResult, HealthSeverity, HistogramBucket, HistogramData, IdentityCheck,
    IdentityVerification, IntegrityContract, MeasurementContract, MetricsSnapshot, NetworkPolicy,
    PreflightResult, ProvenanceVerification, ResourceEstimate, ResourceRequirements, ResultStatus,
    SecurityAudit, SecurityContext, ValidationIssue, ValidationResult, ValidationSeverity,
    VerificationStatus,
};

pub use framework::{
    standard_benchmarks, AggregateMetrics, BenchCommands, BenchmarkBaseline, BenchmarkComparison,
    BenchmarkConfig, BenchmarkEnvironment, BenchmarkError, BenchmarkResult, BenchmarkRunner,
    BenchmarkSuite, BenchmarkTestCase, ComparisonRecommendation, IterationResult, OutputFormat,
    SuccessCriteria, SuiteResult, TestCaseResult,
};
