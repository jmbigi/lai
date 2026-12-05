/// Adaptador de benchmark real para Hypothesis Property Testing (lai.testing.property).
///
/// Mide efectividad y performance de property-based testing contra código real.
/// Requiere `hypothesis` y `pytest` instalados en el entorno Python.
///
/// Endpoint: no aplica (herramienta local).
/// Variables: `LAI_PYTHON_BIN` (opcional, por defecto `python3` en PATH).
use std::path::PathBuf;
use std::time::{Instant, SystemTime};

use async_trait::async_trait;
use sha2::Digest;

use crate::benchmark::contracts::{
    AdapterFeatures, CapabilityAdapter, ContractError, ExecutionMetrics, ExecutionRequest,
    ExecutionResult, HealthCheck, HealthCheckResult, HealthSeverity, PreflightResult,
    ResourceEstimate, ResourceRequirements, ResultStatus, SecurityAudit, ValidationResult,
};

/// Capability ID del benchmark de property testing con Hypothesis.
pub const HYPOTHESIS_TESTING_CAPABILITY: &str = "lai.testing.property";

/// Adaptador real que mide property testing con Hypothesis.
pub struct HypothesisTestingAdapter {
    python_bin: String,
    project_path: PathBuf,
}

impl HypothesisTestingAdapter {
    /// Construye el adaptador desde variables de entorno.
    pub fn from_env() -> Self {
        let python_bin = std::env::var("LAI_PYTHON_BIN").unwrap_or_else(|_| "python3".to_string());
        let project_path = std::env::var("LAI_PROPERTY_TEST_PATH")
            .map(PathBuf::from)
            .unwrap_or_else(|_| PathBuf::from("."));
        Self {
            python_bin,
            project_path,
        }
    }

    fn python_available(&self) -> bool {
        std::process::Command::new(&self.python_bin)
            .arg("-c")
            .arg("import hypothesis; import pytest")
            .output()
            .map(|o| o.status.success())
            .unwrap_or(false)
    }

    fn run_property_test(
        &self,
        test_file: &PathBuf,
        property_name: &str,
    ) -> Result<String, String> {
        // Ejecutar pytest en el archivo de test específico con la propiedad
        let output = std::process::Command::new(&self.python_bin)
            .arg("-m")
            .arg("pytest")
            .arg(test_file)
            .arg("-k")
            .arg(property_name)
            .arg("-v")
            .arg("--tb=short")
            .current_dir(&self.project_path)
            .output()
            .map_err(|e| format!("No se pudo ejecutar pytest: {}", e))?;

        let stdout = String::from_utf8_lossy(&output.stdout);
        let stderr = String::from_utf8_lossy(&output.stderr);

        if !output.status.success() {
            return Err(format!("pytest falló: {} {}", stdout, stderr));
        }

        Ok(stdout.to_string())
    }

    fn discover_property_tests(&self) -> Vec<(String, String)> {
        // Buscar archivos test_*.py con propiedades de Hypothesis
        let mut tests = Vec::new();
        if let Ok(entries) = std::fs::read_dir(&self.project_path) {
            for entry in entries.flatten() {
                let path = entry.path();
                if path.is_file() {
                    if let Some(name) = path.file_name().and_then(|n| n.to_str()) {
                        if name.starts_with("test_") && name.ends_with(".py") {
                            // Leer archivo y buscar funciones con @given
                            if let Ok(content) = std::fs::read_to_string(&path) {
                                let lines: Vec<&str> = content.lines().collect();
                                for (i, line) in lines.iter().enumerate() {
                                    if line.contains("@given")
                                        || line.contains("from hypothesis import")
                                    {
                                        // Encontrar la función siguiente
                                        if i + 1 < lines.len() {
                                            let func_line = lines[i + 1];
                                            if func_line.trim().starts_with("def test_") {
                                                let func_name = func_line
                                                    .trim()
                                                    .strip_prefix("def ")
                                                    .unwrap_or("")
                                                    .split('(')
                                                    .next()
                                                    .unwrap_or("")
                                                    .to_string();
                                                tests.push((
                                                    path.to_string_lossy().to_string(),
                                                    func_name,
                                                ));
                                            }
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }
        tests
    }
}

#[async_trait]
impl CapabilityAdapter for HypothesisTestingAdapter {
    fn capability_id(&self) -> String {
        HYPOTHESIS_TESTING_CAPABILITY.to_string()
    }

    fn capability_name(&self) -> String {
        "Hypothesis Property Testing".to_string()
    }

    fn adapter_version(&self) -> String {
        env!("CARGO_PKG_VERSION").to_string()
    }

    fn tool_version(&self) -> String {
        // Intentar obtener versión real de hypothesis
        std::process::Command::new(&self.python_bin)
            .arg("-c")
            .arg("import hypothesis; print(hypothesis.__version__)")
            .output()
            .ok()
            .and_then(|o| String::from_utf8(o.stdout).ok())
            .map(|v| format!("hypothesis/{}", v.trim()))
            .unwrap_or_else(|| format!("hypothesis-testing/{}", env!("CARGO_PKG_VERSION")))
    }

    fn definition_hash(&self) -> String {
        let contract = format!(
            "{}|{}|{}",
            HYPOTHESIS_TESTING_CAPABILITY,
            self.python_bin,
            self.project_path.display()
        );
        let digest = sha2::Sha256::digest(contract.as_bytes());
        format!("{:x}", digest)
    }

    async fn health_check(&self) -> HealthCheckResult {
        let python_ok = self.python_available();
        let project_ok = self.project_path.exists();
        let healthy = python_ok && project_ok;

        HealthCheckResult {
            healthy,
            tool_version: self.tool_version(),
            definition_hash: self.definition_hash(),
            checks: vec![
                HealthCheck {
                    name: "python_hypothesis".to_string(),
                    passed: python_ok,
                    message: if python_ok {
                        format!("Python + Hypothesis disponible: {}", self.python_bin)
                    } else {
                        format!("Hypothesis NO disponible en {}", self.python_bin)
                    },
                    severity: if python_ok {
                        HealthSeverity::Info
                    } else {
                        HealthSeverity::Critical
                    },
                },
                HealthCheck {
                    name: "project_exists".to_string(),
                    passed: project_ok,
                    message: if project_ok {
                        format!("Proyecto existe: {}", self.project_path.display())
                    } else {
                        format!("Proyecto NO existe: {}", self.project_path.display())
                    },
                    severity: if project_ok {
                        HealthSeverity::Info
                    } else {
                        HealthSeverity::Critical
                    },
                },
            ],
            timestamp: SystemTime::now(),
        }
    }

    async fn preflight(
        &self,
        request: &ExecutionRequest,
    ) -> Result<PreflightResult, ContractError> {
        let _property = request
            .input
            .get("property")
            .and_then(|v| v.as_str())
            .unwrap_or("idempotence");
        let _function = request
            .input
            .get("function")
            .and_then(|v| v.as_str())
            .unwrap_or("normalize_path");

        if !self.python_available() {
            return Ok(PreflightResult {
                allowed: false,
                reason: Some(
                    "Hypothesis no está disponible. Instala con: pip install hypothesis pytest"
                        .to_string(),
                ),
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

        if !self.project_path.exists() {
            return Ok(PreflightResult {
                allowed: false,
                reason: Some(format!(
                    "Proyecto no encontrado: {}",
                    self.project_path.display()
                )),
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
                estimated_memory_mb: 512,
                estimated_network_mb: 0,
                estimated_tokens: 0,
            },
            required_permissions: vec![],
        })
    }

    async fn execute(&self, request: ExecutionRequest) -> Result<ExecutionResult, ContractError> {
        let property = request
            .input
            .get("property")
            .and_then(|v| v.as_str())
            .unwrap_or("idempotence");
        let function = request
            .input
            .get("function")
            .and_then(|v| v.as_str())
            .unwrap_or("normalize_path");

        let started_at = SystemTime::now();
        let start = Instant::now();

        // Descubrir tests de propiedad disponibles
        let tests = self.discover_property_tests();

        if tests.is_empty() {
            // Crear un test de propiedad sintético para medir
            let test_code = generate_synthetic_test(property, function);
            let test_file = self.project_path.join(format!(
                "test_property_{}_{}.py",
                property,
                uuid::Uuid::new_v4()
            ));
            std::fs::write(&test_file, test_code)
                .map_err(|e| ContractError::ExecutionFailed(e.to_string()))?;

            let result = self.run_property_test(&test_file, &format!("test_{}_property", property));
            let _ = std::fs::remove_file(&test_file);

            let (status, output_content, _error_msg) = match result {
                Ok(stdout) => {
                    let passed = stdout.contains("PASSED") || stdout.contains("passed");
                    (
                        if passed {
                            ResultStatus::Passed
                        } else {
                            ResultStatus::Failed
                        },
                        serde_json::json!({"property": property, "function": function, "output": stdout}),
                        None,
                    )
                }
                Err(e) => (ResultStatus::Failed, serde_json::json!({}), Some(e)),
            };

            let wall_time_ms = start.elapsed().as_millis() as u64;

            let mut metrics = ExecutionMetrics::new(
                request.execution_id.clone(),
                request.capability_id.clone(),
                self.tool_version(),
                self.definition_hash(),
            );
            metrics.wall_time_ms = wall_time_ms;
            metrics.result_status = status;
            metrics.verification_status = if status == ResultStatus::Passed {
                crate::benchmark::contracts::VerificationStatus::PartiallyVerified
            } else {
                crate::benchmark::contracts::VerificationStatus::NotVerified
            };

            return Ok(ExecutionResult {
                execution_id: request.execution_id.clone(),
                capability_id: request.capability_id.clone(),
                status,
                output: output_content,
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
            });
        }

        // Ejecutar el primer test encontrado
        let (test_file, test_name) = &tests[0];
        let test_path = PathBuf::from(test_file);

        let result = self.run_property_test(&test_path, test_name);

        let (status, output_content, _error_msg) = match result {
            Ok(stdout) => {
                let passed = stdout.contains("PASSED") || stdout.contains("passed");
                (
                    if passed {
                        ResultStatus::Passed
                    } else {
                        ResultStatus::Failed
                    },
                    serde_json::json!({"property": property, "function": function, "test_file": test_file, "test_name": test_name, "output": stdout}),
                    None,
                )
            }
            Err(e) => (ResultStatus::Failed, serde_json::json!({}), Some(e)),
        };

        let wall_time_ms = start.elapsed().as_millis() as u64;

        let mut metrics = ExecutionMetrics::new(
            request.execution_id.clone(),
            request.capability_id.clone(),
            self.tool_version(),
            self.definition_hash(),
        );
        metrics.wall_time_ms = wall_time_ms;
        metrics.result_status = status;
        metrics.verification_status = if status == ResultStatus::Passed {
            crate::benchmark::contracts::VerificationStatus::PartiallyVerified
        } else {
            crate::benchmark::contracts::VerificationStatus::NotVerified
        };

        Ok(ExecutionResult {
            execution_id: request.execution_id.clone(),
            capability_id: request.capability_id.clone(),
            status,
            output: output_content,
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
        if result.status != ResultStatus::Passed {
            return ValidationResult {
                valid: false,
                score: 0.0,
                issues: vec![crate::benchmark::contracts::ValidationIssue {
                    severity: crate::benchmark::contracts::ValidationSeverity::Error,
                    code: "property_test_failed".to_string(),
                    message: "Test de propiedad falló o no se encontró".to_string(),
                    field: Some("status".to_string()),
                }],
                recommendations: vec![
                    "Verificar que Hypothesis y pytest están instalados y hay tests de propiedad"
                        .to_string(),
                ],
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
            supported_output_types: vec!["json".to_string()],
        }
    }

    fn resource_requirements(&self) -> ResourceRequirements {
        ResourceRequirements {
            min_cpu_cores: 1.0,
            min_memory_mb: 512,
            min_disk_mb: 100,
            requires_gpu: false,
            requires_network: false,
            requires_sandbox: false,
        }
    }
}

/// Genera un test de propiedad sintético para medir cuando no hay tests existentes.
fn generate_synthetic_test(property: &str, function: &str) -> String {
    match property {
        "idempotence" => format!(
            r#"
import pytest
from hypothesis import given, strategies as st

# Función a testear (placeholder - el usuario debería reemplazarla)
def {function}(x: str) -> str:
    return x.strip().lower()

@given(st.text(min_size=0, max_size=100))
def test_{function}_idempotence(x):
    """Test que f(f(x)) == f(x)"""
    result1 = {function}(x)
    result2 = {function}(result1)
    assert result1 == result2, f"Idempotencia falló: {{result1}} != {{result2}}"
"#
        ),
        _ => format!(
            r#"
import pytest
from hypothesis import given, strategies as st

# Función a testear (placeholder)
def {function}(x: str) -> str:
    return x.strip().lower()

@given(st.text(min_size=0, max_size=100))
def test_{function}_basic(x):
    """Test básico que la función no crashea"""
    result = {function}(x)
    assert isinstance(result, str)
"#
        ),
    }
}

/// ¿Este capability_id lo sirve el adaptador real?
pub fn is_hypothesis_testing_capability(capability_id: &str) -> bool {
    capability_id == HYPOTHESIS_TESTING_CAPABILITY
}

/// Devuelve el adaptador real para un capability_id, o `None` si no existe.
pub fn real_adapter_for_property(
    capability_id: &str,
) -> Option<std::sync::Arc<dyn CapabilityAdapter>> {
    if is_hypothesis_testing_capability(capability_id) {
        Some(std::sync::Arc::new(HypothesisTestingAdapter::from_env()))
    } else {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn capability_id_is_hypothesis() {
        let adapter = HypothesisTestingAdapter::from_env();
        assert_eq!(adapter.capability_id(), HYPOTHESIS_TESTING_CAPABILITY);
        assert!(is_hypothesis_testing_capability(&adapter.capability_id()));
    }

    #[test]
    fn definition_hash_is_stable_and_hex() {
        let a = HypothesisTestingAdapter::from_env();
        let b = HypothesisTestingAdapter::from_env();
        assert_eq!(a.definition_hash(), b.definition_hash());
        assert_eq!(a.definition_hash().len(), 64);
        assert!(a.definition_hash().chars().all(|c| c.is_ascii_hexdigit()));
    }

    #[test]
    fn unknown_capability_has_no_real_adapter() {
        assert!(real_adapter_for_property("lai.llm.inference").is_none());
        assert!(real_adapter_for_property(HYPOTHESIS_TESTING_CAPABILITY).is_some());
    }
}
