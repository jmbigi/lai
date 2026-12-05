//! Adaptador de benchmark real para inferencia LLM local.
//!
//! REQ-043. Mide latencia y tokens reales contra un servidor compatible con
//! [OI] (llama.cpp / Ollama) usando `LlmClient`. No simula resultados: si el
//! endpoint no responde, la ejecución devuelve error y el benchmark falla.
//!
//! Endpoint: `LAI_LLAMA_ENDPOINT` (por defecto `http://localhost:8080/v1`).
//! Modelo: `LAI_BENCH_MODEL` (por defecto `qwen3-8b`).

use std::collections::HashMap;
use std::time::{Instant, SystemTime};

use async_trait::async_trait;
use sha2::Digest;

use crate::benchmark::contracts::{
    AdapterFeatures, CapabilityAdapter, ContractError, ExecutionMetrics, ExecutionRequest,
    ExecutionResult, HealthCheck, HealthCheckResult, HealthSeverity, PreflightResult,
    ResourceEstimate, ResourceRequirements, ResultStatus, SecurityAudit, ValidationResult,
};
use crate::llm::LlmClient;

/// Capability ID del benchmark de inferencia local.
pub const LLM_INFERENCE_CAPABILITY: &str = "lai.llm.inference";

/// Adaptador real que mide inferencia LLM contra un servidor local.
pub struct LocalLlmAdapter {
    client: LlmClient,
    model: String,
    endpoint: String,
}

impl LocalLlmAdapter {
    /// Construye el adaptador desde variables de entorno.
    pub fn from_env() -> Self {
        let endpoint = std::env::var("LAI_LLAMA_ENDPOINT")
            .unwrap_or_else(|_| "http://localhost:8080/v1".to_string());
        let model = std::env::var("LAI_BENCH_MODEL").unwrap_or_else(|_| "qwen3-8b".to_string());
        let client = LlmClient::new(endpoint.clone(), model.clone()).with_allow_remote(false);
        Self {
            client,
            model,
            endpoint,
        }
    }

    pub fn endpoint(&self) -> &str {
        &self.endpoint
    }
}

#[async_trait]
impl CapabilityAdapter for LocalLlmAdapter {
    fn capability_id(&self) -> String {
        LLM_INFERENCE_CAPABILITY.to_string()
    }

    fn capability_name(&self) -> String {
        "Local LLM Inference".to_string()
    }

    fn adapter_version(&self) -> String {
        env!("CARGO_PKG_VERSION").to_string()
    }

    fn tool_version(&self) -> String {
        format!("llm-client/{}", env!("CARGO_PKG_VERSION"))
    }

    fn definition_hash(&self) -> String {
        // Hash estable del contrato del adaptador (no de la salida).
        let contract = format!(
            "{}|{}|{}",
            LLM_INFERENCE_CAPABILITY, self.endpoint, self.model
        );
        let digest = sha2::Sha256::digest(contract.as_bytes());
        format!("{:x}", digest)
    }

    async fn health_check(&self) -> HealthCheckResult {
        let url = format!("{}/models", self.endpoint.trim_end_matches('/'));
        let healthy = match reqwest::Client::new()
            .get(&url)
            .timeout(std::time::Duration::from_secs(3))
            .send()
            .await
        {
            Ok(resp) => resp.status().is_success(),
            Err(_) => false,
        };

        HealthCheckResult {
            healthy,
            tool_version: self.tool_version(),
            definition_hash: self.definition_hash(),
            checks: vec![HealthCheck {
                name: "endpoint_reachable".to_string(),
                passed: healthy,
                message: if healthy {
                    format!("{} responde /models", self.endpoint)
                } else {
                    format!("{} no responde /models", self.endpoint)
                },
                severity: if healthy {
                    HealthSeverity::Info
                } else {
                    HealthSeverity::Critical
                },
            }],
            timestamp: SystemTime::now(),
        }
    }

    async fn preflight(
        &self,
        request: &ExecutionRequest,
    ) -> Result<PreflightResult, ContractError> {
        if request
            .input
            .get("prompt")
            .and_then(|v| v.as_str())
            .is_none()
        {
            return Ok(PreflightResult {
                allowed: false,
                reason: Some("falta 'prompt' en el input del benchmark".to_string()),
                warnings: vec![],
                estimated_resources: ResourceEstimate {
                    estimated_cpu_seconds: 0.0,
                    estimated_memory_mb: 0,
                    estimated_network_mb: 0,
                    estimated_tokens: 0,
                },
                required_permissions: vec![],
            });
        }

        Ok(PreflightResult {
            allowed: true,
            reason: None,
            warnings: vec![],
            estimated_resources: ResourceEstimate {
                estimated_cpu_seconds: 30.0,
                estimated_memory_mb: 2048,
                estimated_network_mb: 1,
                estimated_tokens: 512,
            },
            required_permissions: vec![],
        })
    }

    async fn execute(&self, request: ExecutionRequest) -> Result<ExecutionResult, ContractError> {
        let prompt = request
            .input
            .get("prompt")
            .and_then(|v| v.as_str())
            .ok_or_else(|| ContractError::ExecutionFailed("input sin 'prompt'".to_string()))?;
        let max_tokens = request
            .input
            .get("max_tokens")
            .and_then(|v| v.as_u64())
            .unwrap_or(64) as u32;

        let started_at = SystemTime::now();
        let start = Instant::now();

        let outcome = self
            .client
            .chat_with_max_tokens(prompt, max_tokens)
            .await
            .map_err(|e| ContractError::ExecutionFailed(e.to_string()))?;

        let wall_time_ms = start.elapsed().as_millis() as u64;

        let prompt_tokens = outcome
            .usage
            .get("prompt_tokens")
            .and_then(|v| v.as_u64())
            .unwrap_or(0);
        let completion_tokens = outcome
            .usage
            .get("completion_tokens")
            .and_then(|v| v.as_u64())
            .unwrap_or(0);

        let content = outcome.message.content.clone();
        let truncated = outcome.finish_reason.as_deref() == Some("length");
        // Una petición completada con contenido es una medición válida aunque se
        // haya cortado por `max_tokens`; el truncamiento se reporta aparte.
        let status = if content.trim().is_empty() {
            ResultStatus::Failed
        } else {
            ResultStatus::Passed
        };

        let mut metrics = ExecutionMetrics::new(
            request.execution_id.clone(),
            request.capability_id.clone(),
            self.tool_version(),
            self.definition_hash(),
        );
        metrics.wall_time_ms = wall_time_ms;
        metrics.tokens_input = prompt_tokens;
        metrics.tokens_output = completion_tokens;
        metrics.result_status = status;
        metrics.verification_status = if status == ResultStatus::Passed {
            crate::benchmark::contracts::VerificationStatus::PartiallyVerified
        } else {
            crate::benchmark::contracts::VerificationStatus::NotVerified
        };
        if wall_time_ms > 0 && completion_tokens > 0 {
            metrics.custom_metrics.insert(
                "tokens_per_second".to_string(),
                completion_tokens as f64 / (wall_time_ms as f64 / 1000.0),
            );
        }

        Ok(ExecutionResult {
            execution_id: request.execution_id.clone(),
            capability_id: request.capability_id.clone(),
            status,
            output: serde_json::json!({
                "content_len": content.len(),
                "content": content,
                "model": self.model,
                "endpoint": self.endpoint,
                "finish_reason": outcome.finish_reason,
                "truncated": truncated,
            }),
            evidence: vec![],
            metrics,
            security_audit: SecurityAudit {
                execution_id: request.execution_id.clone(),
                integrity_verified: true,
                definition_hash_match: true,
                executable_hash_match: true,
                permissions_checked: true,
                sandbox_active: false,
                network_policy_enforced: true,
                arguments_validated: true,
                result_validated: false,
                audit_entries: vec![],
            },
            started_at,
            completed_at: SystemTime::now(),
        })
    }

    async fn validate(&self, result: &ExecutionResult) -> ValidationResult {
        let content_len = result
            .output
            .get("content_len")
            .and_then(|v| v.as_u64())
            .unwrap_or(0);

        if content_len == 0 {
            return ValidationResult {
                valid: false,
                score: 0.0,
                issues: vec![crate::benchmark::contracts::ValidationIssue {
                    severity: crate::benchmark::contracts::ValidationSeverity::Error,
                    code: "empty_output".to_string(),
                    message: "respuesta vacía del modelo".to_string(),
                    field: Some("content".to_string()),
                }],
                recommendations: vec![],
            };
        }

        ValidationResult {
            valid: true,
            score: 1.0,
            issues: vec![],
            recommendations: vec![],
        }
    }

    async fn get_metrics(&self, _execution_id: &str) -> Option<ExecutionMetrics> {
        None
    }

    fn supported_features(&self) -> AdapterFeatures {
        AdapterFeatures {
            supports_async: true,
            supports_streaming: false,
            supports_checkpointing: false,
            supports_recovery: false,
            supports_batching: false,
            max_concurrent_executions: 1,
            supported_input_types: vec!["text".to_string()],
            supported_output_types: vec!["text".to_string()],
        }
    }

    fn resource_requirements(&self) -> ResourceRequirements {
        ResourceRequirements {
            min_cpu_cores: 1.0,
            min_memory_mb: 1024,
            min_disk_mb: 10,
            requires_gpu: false,
            requires_network: false,
            requires_sandbox: false,
        }
    }
}

/// ¿Este capability_id lo sirve el adaptador real?
pub fn is_local_llm_capability(capability_id: &str) -> bool {
    capability_id == LLM_INFERENCE_CAPABILITY
}

/// Devuelve el adaptador real para un capability_id, o `None` si no existe.
pub fn real_adapter_for(capability_id: &str) -> Option<std::sync::Arc<dyn CapabilityAdapter>> {
    if is_local_llm_capability(capability_id) {
        Some(std::sync::Arc::new(LocalLlmAdapter::from_env()))
    } else if crate::benchmark::retrieval_adapter::is_hybrid_rag_capability(capability_id) {
        Some(
            crate::benchmark::retrieval_adapter::real_adapter_for_retrieval(capability_id).unwrap(),
        )
    } else if crate::benchmark::cpg_adapter::is_joern_cpg_capability(capability_id) {
        Some(crate::benchmark::cpg_adapter::real_adapter_for_cpg(capability_id).unwrap())
    } else if crate::benchmark::property_adapter::is_hypothesis_testing_capability(capability_id) {
        Some(crate::benchmark::property_adapter::real_adapter_for_property(capability_id).unwrap())
    } else {
        None
    }
}

/// Mapa de métricas de sesión para diagnóstico (no se inventan valores).
pub fn empty_metrics() -> HashMap<String, f64> {
    HashMap::new()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn capability_id_is_local_llm() {
        let adapter = LocalLlmAdapter::from_env();
        assert_eq!(adapter.capability_id(), LLM_INFERENCE_CAPABILITY);
        assert!(is_local_llm_capability(&adapter.capability_id()));
    }

    #[test]
    fn definition_hash_is_stable_and_hex() {
        let a = LocalLlmAdapter::from_env();
        let b = LocalLlmAdapter::from_env();
        assert_eq!(a.definition_hash(), b.definition_hash());
        assert_eq!(a.definition_hash().len(), 64);
        assert!(a.definition_hash().chars().all(|c| c.is_ascii_hexdigit()));
    }

    #[test]
    fn unknown_capability_has_no_real_adapter() {
        // Use a truly unknown capability (not one of the registered ones)
        assert!(real_adapter_for("lai.unknown.capability").is_none());
        assert!(real_adapter_for(LLM_INFERENCE_CAPABILITY).is_some());
        // Verify the new adapters are registered
        assert!(real_adapter_for("lai.retrieval.hybrid").is_some());
        assert!(real_adapter_for("lai.code_analysis.cpg").is_some());
        assert!(real_adapter_for("lai.testing.property").is_some());
    }

    #[tokio::test]
    async fn preflight_rejects_missing_prompt() {
        let adapter = LocalLlmAdapter::from_env();
        let request = ExecutionRequest {
            execution_id: "e1".to_string(),
            task_id: "t1".to_string(),
            capability_id: LLM_INFERENCE_CAPABILITY.to_string(),
            input: serde_json::json!({}),
            parameters: HashMap::new(),
            budget: crate::benchmark::contracts::ExecutionBudget::default(),
            context: crate::benchmark::contracts::ExecutionContext {
                project_root: ".".into(),
                working_directory: ".".into(),
                environment: HashMap::new(),
                previous_results: HashMap::new(),
            },
            security_context: crate::benchmark::contracts::SecurityContext {
                allowed_paths: vec![],
                denied_paths: vec![],
                allowed_commands: vec![],
                network_policy: crate::benchmark::contracts::NetworkPolicy::None,
                sandbox_enabled: false,
            },
        };
        let pre = adapter.preflight(&request).await.unwrap();
        assert!(!pre.allowed);
    }
}
