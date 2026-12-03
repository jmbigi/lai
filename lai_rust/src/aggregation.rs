//! Agregación semántica de resultados de subagentes en nodos padre.
//! REQ-011

use crate::hierarchy::HierarchyNode;
use crate::llm::{LlmClient, Message};
use crate::routing::{RiskLevel, RouteRequest, TaskClass, TaskConstraint};
use crate::telemetry::{end_task_span, record_llm_call, task_span};
use crate::tools::ModelCost;
use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;
use std::time::Duration;
use uuid::Uuid;

/// Solicitud de agregación para un nodo padre.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AggregationRequest {
    pub parent_task: String,
    pub children_outputs: Vec<String>,
    pub context_budget: u32,
}

/// Resultado de la agregación.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AggregationResult {
    pub summary: String,
    pub key_findings: Vec<String>,
    pub confidence: f32,
    pub cost: ModelCost,
}

/// Respuesta estructurada esperada del LLM.
#[derive(Debug, Clone, Serialize, Deserialize)]
struct AggregationResponse {
    pub summary: String,
    pub key_findings: Vec<String>,
    pub confidence: f32,
}

/// Validador 100% determinista (sin LLM).
/// REQ-011: validación estricta de respuesta de agregación.
pub struct DeterministicAggregationValidator {
    max_summary_chars: usize,
    max_finding_chars: usize,
    max_findings: usize,
}

impl DeterministicAggregationValidator {
    pub fn new() -> Self {
        Self {
            max_summary_chars: 5000,
            max_finding_chars: 200,
            max_findings: 10,
        }
    }

    pub fn validate(&self, response: &AggregationResponse) -> Result<(), String> {
        if response.summary.trim().is_empty() {
            return Err("Summary vacío".to_string());
        }
        if response.summary.len() > self.max_summary_chars {
            return Err(format!(
                "Summary excede {} caracteres",
                self.max_summary_chars
            ));
        }
        if response.key_findings.is_empty() {
            return Err("key_findings vacío: se requiere al menos 1 hallazgo".to_string());
        }
        if response.key_findings.len() > self.max_findings {
            return Err(format!(
                "Demasiados key_findings: {} > {}",
                response.key_findings.len(),
                self.max_findings
            ));
        }
        for (i, finding) in response.key_findings.iter().enumerate() {
            if finding.trim().is_empty() {
                return Err(format!("key_findings[{}] vacío", i));
            }
            if finding.len() > self.max_finding_chars {
                return Err(format!(
                    "key_findings[{}] excede {} caracteres",
                    i, self.max_finding_chars
                ));
            }
        }
        if !(0.0..=1.0).contains(&response.confidence) {
            return Err(format!(
                "confidence {} fuera de rango [0.0, 1.0]",
                response.confidence
            ));
        }
        Ok(())
    }
}

impl Default for DeterministicAggregationValidator {
    fn default() -> Self {
        Self::new()
    }
}

/// Agregador: usa LLM local + validador determinista.
/// REQ-011
pub struct Aggregator {
    pub llm_client: LlmClient,
    pub model_name: String,
    pub validator: DeterministicAggregationValidator,
    pub max_retries: u32,
}

impl Aggregator {
    pub fn new(llm_client: LlmClient, validator: DeterministicAggregationValidator) -> Self {
        let model_name = llm_client.model().to_string();
        Self {
            llm_client,
            model_name,
            validator,
            max_retries: 2,
        }
    }

    pub fn with_max_retries(mut self, max_retries: u32) -> Self {
        self.max_retries = max_retries;
        self
    }

    /// Ejecuta la agregación con reintentos guiados por validador.
    pub async fn aggregate(
        &mut self,
        request: AggregationRequest,
    ) -> Result<AggregationResult, String> {
        let task_id = format!("aggregate-{}", Uuid::new_v4());
        let start_time = std::time::Instant::now();
        task_span(&task_id, "aggregation", &request.parent_task);

        let mut last_errors = Vec::new();

        for attempt in 0..=self.max_retries {
            let prompt = self.build_prompt(&request, &last_errors);

            let outcome = self
                .llm_client
                .chat_with_native_tools(
                    vec![Message {
                        role: "user".to_string(),
                        content: prompt,
                        tool_calls: None,
                        tool_call_id: None,
                        name: None,
                    }],
                    None,
                    None,
                )
                .await
                .map_err(|e| format!("LLM error en agregación: {}", e))?;

            record_llm_call(
                &task_id,
                &self.model_name,
                outcome.usage.get("prompt_tokens").and_then(|v| v.as_u64()),
                outcome
                    .usage
                    .get("completion_tokens")
                    .and_then(|v| v.as_u64()),
                Duration::from_millis(
                    outcome
                        .timings
                        .as_ref()
                        .and_then(|v| v.get("total_ms"))
                        .and_then(|v| v.as_u64())
                        .unwrap_or(0),
                ),
                true,
                None,
            );

            let response_text = outcome.message.content;
            let parsed: Result<AggregationResponse, _> = serde_json::from_str(&response_text);

            match parsed {
                Ok(resp) => {
                    if let Err(e) = self.validator.validate(&resp) {
                        last_errors = vec![e];
                        continue;
                    }

                    let step_cost = ModelCost {
                        input_tokens: outcome
                            .usage
                            .get("prompt_tokens")
                            .and_then(|v| v.as_u64())
                            .unwrap_or(0) as u64,
                        output_tokens: outcome
                            .usage
                            .get("completion_tokens")
                            .and_then(|v| v.as_u64())
                            .unwrap_or(0) as u64,
                        cache_creation_tokens: outcome
                            .usage
                            .get("cache_creation_tokens")
                            .and_then(|v| v.as_u64())
                            .unwrap_or(0) as u64,
                        cache_read_tokens: outcome
                            .usage
                            .get("cache_read_tokens")
                            .and_then(|v| v.as_u64())
                            .unwrap_or(0) as u64,
                        total_cost_usd: 0.0,
                    };

                    end_task_span(
                        &task_id,
                        true,
                        start_time.elapsed(),
                        "Aggregation successful",
                    );
                    return Ok(AggregationResult {
                        summary: resp.summary,
                        key_findings: resp.key_findings,
                        confidence: resp.confidence,
                        cost: step_cost,
                    });
                }
                Err(e) => {
                    last_errors = vec![format!("JSON inválido: {}", e)];
                }
            }
        }

        end_task_span(
            &task_id,
            false,
            start_time.elapsed(),
            &format!("Aggregation failed after {} attempts", self.max_retries + 1),
        );
        Err(format!(
            "Agregación falló tras {} intentos. Últimos errores: {}",
            self.max_retries + 1,
            last_errors.join("; ")
        ))
    }

    fn build_prompt(&self, request: &AggregationRequest, previous_errors: &[String]) -> String {
        let children_text = request
            .children_outputs
            .iter()
            .enumerate()
            .map(|(i, o)| format!("HIJO {}:\n{}", i + 1, o))
            .collect::<Vec<_>>()
            .join("\n\n---\n\n");

        let mut prompt = format!(
            r#"Eres un sintetizador que combina los resultados de subagentes en una respuesta coherente para el nodo padre.

TAREA PADRE: {}
PRESUPUESTO DE CONTEXTO: {} tokens

RESULTADOS DE SUBAGENTES HIJOS:
{}

ESQUEMA DE SALIDA (JSON estricto, SIN markdown, SIN texto extra):
{{
  "summary": "síntesis coherente de todos los resultados",
  "key_findings": ["hallazgo clave 1", "hallazgo clave 2"],
  "confidence": 0.85
}}

REGLAS:
1. summary: síntesis coherente y concisa (máx 5000 chars).
2. key_findings: array de 1-10 hallazgos clave (cada uno máx 200 chars).
3. confidence: float en [0.0, 1.0] indicando certeza de la síntesis.
4. NO añadas texto extra fuera del JSON."#,
            request.parent_task, request.context_budget, children_text
        );

        if !previous_errors.is_empty() {
            prompt.push_str(&format!(
                "\n\nERRORES PREVIOS (corrige):\n{}\n",
                previous_errors.join("\n")
            ));
        }

        prompt
    }
}

fn estimate_tokens(texts: &[&str]) -> u32 {
    let total_chars: usize = texts.iter().map(|s| s.len()).sum();
    (total_chars / 4).max(256) as u32
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::llm::{ChatOutcome, LlmClient, Message};
    use crate::tools::ModelCost;

    // Mock LlmClient para tests deterministas
    struct MockLlmClient {
        response: String,
    }

    impl MockLlmClient {
        fn new(response: String) -> Self {
            Self { response }
        }
    }

    // Nota: tests reales usan mock LlmClient; aquí tests de validador

    #[test]
    fn validator_accepts_valid_response() {
        let validator = DeterministicAggregationValidator::new();
        let resp = AggregationResponse {
            summary: "Síntesis exitosa".to_string(),
            key_findings: vec!["Hallazgo 1".to_string(), "Hallazgo 2".to_string()],
            confidence: 0.85,
        };
        assert!(validator.validate(&resp).is_ok());
    }

    #[test]
    fn validator_rejects_empty_summary() {
        let validator = DeterministicAggregationValidator::new();
        let resp = AggregationResponse {
            summary: "".to_string(),
            key_findings: vec!["Hallazgo 1".to_string()],
            confidence: 0.5,
        };
        assert!(validator.validate(&resp).is_err());
    }

    #[test]
    fn validator_rejects_empty_findings() {
        let validator = DeterministicAggregationValidator::new();
        let resp = AggregationResponse {
            summary: "Resumen".to_string(),
            key_findings: vec![],
            confidence: 0.5,
        };
        assert!(validator.validate(&resp).is_err());
    }

    #[test]
    fn validator_rejects_confidence_out_of_range() {
        let validator = DeterministicAggregationValidator::new();
        let resp = AggregationResponse {
            summary: "Resumen".to_string(),
            key_findings: vec!["Hallazgo".to_string()],
            confidence: 1.5,
        };
        assert!(validator.validate(&resp).is_err());
    }

    #[test]
    fn validator_rejects_negative_confidence() {
        let validator = DeterministicAggregationValidator::new();
        let resp = AggregationResponse {
            summary: "Resumen".to_string(),
            key_findings: vec!["Hallazgo".to_string()],
            confidence: -0.1,
        };
        assert!(validator.validate(&resp).is_err());
    }

    #[test]
    fn validator_rejects_too_many_findings() {
        let validator = DeterministicAggregationValidator::new();
        let resp = AggregationResponse {
            summary: "Resumen".to_string(),
            key_findings: (0..15).map(|i| format!("Hallazgo {}", i)).collect(),
            confidence: 0.5,
        };
        assert!(validator.validate(&resp).is_err());
    }

    #[test]
    fn validator_rejects_long_finding() {
        let validator = DeterministicAggregationValidator::new();
        let long_finding = "a".repeat(250);
        let resp = AggregationResponse {
            summary: "Resumen".to_string(),
            key_findings: vec![long_finding],
            confidence: 0.5,
        };
        assert!(validator.validate(&resp).is_err());
    }

    #[test]
    fn validator_accepts_boundary_confidence() {
        let validator = DeterministicAggregationValidator::new();
        for c in [0.0, 1.0] {
            let resp = AggregationResponse {
                summary: "Resumen".to_string(),
                key_findings: vec!["Hallazgo".to_string()],
                confidence: c,
            };
            assert!(
                validator.validate(&resp).is_ok(),
                "confidence {} should be valid",
                c
            );
        }
    }

    #[test]
    fn model_cost_serialization() {
        let cost = ModelCost {
            input_tokens: 100,
            output_tokens: 50,
            cache_creation_tokens: 0,
            cache_read_tokens: 0,
            total_cost_usd: 0.0,
        };
        let json = serde_json::to_string(&cost).unwrap();
        assert!(json.contains("100"));
        assert!(json.contains("50"));
    }
}
