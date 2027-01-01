//! REQ-056 — LLM local como proponente de modelos del mundo con refutación.
//!
//! Bucle real (no test sintético): texto de tarea → LLM local → matrices
//! A/B/C/D propuestas → [`GenerativeMatrices::validate`] →
//! [`ActiveInferenceEngine`] → `efe_plan(1)` no vacío → evidencia observada →
//! veredicto (`aceptado` / `refutado`) → reconsulta con la evidencia
//! acumulada.
//!
//! Referencias primarias verificadas (Regla 17/24):
//! - Friston, Da Costa, Tschantz, Heins, Buckley, Verbelen & Parr (2025)
//!   "Active inference and artificial reasoning", arXiv:2512.21129 — modelos
//!   generativos con BMR + information gain; el bucle hipótesis→refutación
//!   con reconsulta.
//! - El documento REQ-056 atribuía ese arXiv a "Wen (2025)"; la atribución
//!   se corrigió el 2027-01-01 tras verificar el metadato del preprint.
//!
//! Límites declarados (Regla 22/24): este bucle **no** está integrado en
//! `auto` ni en `plan execute`; es el subcomando `lai hypothesize` (o
//! llamadas a [`run_world_model_loop`]). Sin medición de ahorro de tokens.

use crate::active_inference::{ActiveInferenceEngine, GenerativeMatrices};
use std::fmt::Write as _;

#[cfg(test)]
use std::collections::VecDeque;

/// Umbral de refutación pre-registrado (Regla 18): un modelo se refuta si la
/// probabilidad predicha para la observación real es **menor** que la
/// uniforme `1/num_obs` (predice peor que azar).
pub const REFUTATION_RULE: &str = "P(o_real) < 1/num_obs";

/// Fuente de propuestas (LLM local en producción, doble falso en tests).
#[allow(async_fn_in_trait)]
pub trait ProposalSource {
    /// Genera la propuesta de modelo para `prompt` (JSON A/B/C/D).
    async fn proponer(&mut self, prompt: &str) -> Result<String, String>;
}

/// Proponente real: cliente LLM local (endpoint local verificado por el
/// llamador con `check_endpoint`, Regla 4).
pub struct LocalProposer<'a> {
    pub llm: &'a mut crate::llm::LlmClient,
}

impl ProposalSource for LocalProposer<'_> {
    async fn proponer(&mut self, prompt: &str) -> Result<String, String> {
        self.llm.chat(prompt).await.map_err(|e| e.to_string())
    }
}

/// Veredicto de una ronda del bucle (REQ-056).
#[derive(Debug, Clone, PartialEq)]
pub enum Verdict {
    /// El modelo pasó la comparación con la evidencia observada.
    Aceptado {
        /// VFE acumulada tras el paso `vfe_step`.
        vfe: f64,
    },
    /// La predicción contradice la observación (peor que azar): reconsulta.
    Refutado {
        razon: String,
        predicted_p: f64,
        observation: usize,
    },
    /// Propuesta inválida: error explícito, **nunca** aceptada (P1.19/P1.26).
    Rechazado { error: String },
    /// Sin observación con qué comparar: solo planificación.
    SinEvidencia,
}

impl Verdict {
    /// Descripción en una línea para evidencia acumulada / CLI.
    pub fn describe(&self) -> String {
        match self {
            Verdict::Aceptado { vfe } => format!("aceptado (VFE acumulada {vfe:.4})"),
            Verdict::Refutado {
                razon,
                predicted_p,
                observation,
            } => format!("{razon} (P predicha {predicted_p:.4}, observación {observation})"),
            Verdict::Rechazado { error } => format!("rechazado: {error}"),
            Verdict::SinEvidencia => "sin evidencia".to_string(),
        }
    }
}

/// Resultado del bucle.
#[derive(Debug)]
pub struct LoopResult {
    /// Rondas ejecutadas (1..=max_rounds).
    pub rounds: u32,
    /// Veredicto final.
    pub verdict: Verdict,
    /// EFE por acción de la última ronda aceptada (`efe_plan(1)`).
    pub efe: Vec<f64>,
    /// Evidencia acumulada (refutaciones) usada en reconsultas.
    pub evidencia: Vec<String>,
}

/// Prompt de propuesta; en reconsultas incluye la evidencia acumulada.
pub fn build_proposal_prompt(tarea: &str, evidencia: &[String]) -> String {
    let mut prompt = String::from(
        "Eres un proponente LOCAL de modelos del mundo para inferencia activa.\n\
         Propón UN modelo generativo discreto como JSON con claves \"a\", \"b\", \"c\", \"d\":\n\
         - \"a\": matriz [num_obs][num_states] de p(o|s): filas no negativas,\n\
           cada columna con suma > 0\n\
         - \"b\": lista de matrices [num_states][num_states] de p(s'|s,a),\n\
           columnas con suma > 0\n\
         - \"c\": vector [num_obs] de preferencias (reales)\n\
         - \"d\": vector [num_states] de prior inicial, suma > 0\n\
         Responde SOLO con el JSON.\n\n\
         TAREA:\n",
    );
    prompt.push_str(tarea);
    if !evidencia.is_empty() {
        prompt.push_str(
            "\n\nEVIDENCIA OBSERVADA (refutaciones anteriores; tu modelo debe acomodarla):\n",
        );
        for (i, e) in evidencia.iter().enumerate() {
            let _ = writeln!(prompt, "{}. {e}", i + 1);
        }
    }
    prompt
}

/// Extrae el primer objeto JSON balanceado (en bloque cercado o llaves sueltas).
fn extract_json(text: &str) -> Result<String, String> {
    if let Some(fence) = text.find("```") {
        let after = &text[fence + 3..];
        let after = after
            .strip_prefix("json")
            .or_else(|| after.strip_prefix("JSON"))
            .unwrap_or(after);
        let end = after.find("```").ok_or("Cercado ``` sin cierre")?;
        return Ok(after[..end].trim().to_string());
    }
    let start = text.find('{').ok_or("Respuesta sin objeto JSON {")?;
    let end = text.rfind('}').ok_or("Respuesta sin cierre JSON }")?;
    if end < start {
        return Err("Llaves JSON fuera de orden".to_string());
    }
    Ok(text[start..=end].to_string())
}

fn f64_vec(value: &serde_json::Value, key: &str) -> Result<Vec<f64>, String> {
    value
        .get(key)
        .and_then(|v| v.as_array())
        .and_then(|items| {
            items
                .iter()
                .map(|item| item.as_f64())
                .collect::<Option<Vec<f64>>>()
        })
        .ok_or_else(|| format!("propuesta sin vector \"{key}\" numérico"))
}

fn f64_matrix(value: &serde_json::Value, key: &str) -> Result<Vec<Vec<f64>>, String> {
    value
        .get(key)
        .and_then(|v| v.as_array())
        .and_then(|rows| {
            rows.iter()
                .map(|row| {
                    row.as_array().and_then(|cells| {
                        cells
                            .iter()
                            .map(|cell| cell.as_f64())
                            .collect::<Option<Vec<f64>>>()
                    })
                })
                .collect::<Option<Vec<Vec<f64>>>>()
        })
        .ok_or_else(|| format!("propuesta sin matriz \"{key}\" numérica"))
}

/// Parsea y valida la propuesta del LLM (REQ-056 criterio 2: matrices
/// inválidas ⇒ error explícito, jamás aceptadas).
pub fn parse_proposed_model(text: &str) -> Result<GenerativeMatrices, String> {
    let json = extract_json(text)?;
    let value: serde_json::Value =
        serde_json::from_str(&json).map_err(|e| format!("JSON inválido: {e}"))?;
    let a = f64_matrix(&value, "a")?;
    let b = value
        .get("b")
        .and_then(|v| v.as_array())
        .map(|matrices| {
            matrices
                .iter()
                .map(|matrix| {
                    matrix
                        .as_array()
                        .and_then(|rows| {
                            rows.iter()
                                .map(|row| {
                                    row.as_array().and_then(|cells| {
                                        cells
                                            .iter()
                                            .map(|cell| cell.as_f64())
                                            .collect::<Option<Vec<f64>>>()
                                    })
                                })
                                .collect::<Option<Vec<Vec<f64>>>>()
                        })
                        .ok_or_else(|| "propuesta sin matriz B numérica".to_string())
                })
                .collect::<Result<Vec<Vec<Vec<f64>>>, String>>()
        })
        .ok_or_else(|| "propuesta sin clave \"b\"".to_string())??;
    let c = f64_vec(&value, "c")?;
    let d = f64_vec(&value, "d")?;
    GenerativeMatrices::new(a, b, c, d)
}

/// Predicción marginal `q(o)` con las creencias actuales del motor.
pub fn predicted_observation(engine: &ActiveInferenceEngine) -> Vec<f64> {
    let matrices = engine.get_matrices();
    let beliefs = engine.beliefs();
    let total_beliefs: f64 = beliefs.iter().sum();
    let mut q = vec![0.0; matrices.c.len()];
    for (state, &belief) in beliefs.iter().enumerate() {
        if belief <= 0.0 || total_beliefs <= 0.0 {
            continue;
        }
        let weight = belief / total_beliefs;
        for (obs, row) in matrices.a.iter().enumerate() {
            if let Some(&p) = row.get(state) {
                q[obs] += weight * p;
            }
        }
    }
    let total: f64 = q.iter().sum();
    if total > 0.0 {
        for p in q.iter_mut() {
            *p /= total;
        }
    } else {
        let uniform = 1.0 / q.len().max(1) as f64;
        for p in q.iter_mut() {
            *p = uniform;
        }
    }
    q
}

/// Compara la predicción con la observación real y ejecuta `vfe_step`
/// (criterio 1 del REQ: `vfe_step` queda en la ruta de código).
pub fn evaluate_verdict(
    engine: &mut ActiveInferenceEngine,
    observation: usize,
) -> Result<Verdict, String> {
    let predicted = predicted_observation(engine);
    if predicted.is_empty() {
        return Err("modelo sin observaciones".to_string());
    }
    if observation >= predicted.len() {
        return Err(format!(
            "observación {observation} fuera de rango (num_obs={})",
            predicted.len()
        ));
    }
    let predicted_p = predicted[observation];
    let uniform = 1.0 / predicted.len() as f64;
    // vfe_step ANTES de decidir no altera q(o): predicted ya está calculado.
    engine.vfe_step(observation)?;
    if predicted_p < uniform {
        Ok(Verdict::Refutado {
            razon: format!(
                "predicción contradice la evidencia ({REFUTATION_RULE}): \
                 P={predicted_p:.4} < uniforme={uniform:.4}"
            ),
            predicted_p,
            observation,
        })
    } else {
        Ok(Verdict::Aceptado {
            vfe: engine.cumulative_free_energy(),
        })
    }
}

/// Bucle REQ-056: propone → valida → planifica (`efe_plan(1)`) → si hay
/// observación, evalúa refutación y reconsulta con evidencia acumulada.
///
/// - Matrices inválidas ⇒ `Verdict::Rechazado` con error explícito (nunca
///   `Aceptado`).
/// - Predicción peor que azar ⇒ `Verdict::Refutado` y la ronda siguiente
///   recibe la evidencia en el prompt.
/// - Sin `observacion` ⇒ `Verdict::SinEvidencia` con EFE no vacío.
pub async fn run_world_model_loop<P: ProposalSource + ?Sized>(
    proposer: &mut P,
    tarea: &str,
    observacion: Option<usize>,
    max_rounds: u32,
) -> Result<LoopResult, String> {
    if max_rounds == 0 {
        return Err("max_rounds debe ser >= 1".to_string());
    }
    let mut evidencia: Vec<String> = Vec::new();
    let mut last_refutacion: Option<Verdict> = None;
    let mut last_efe: Vec<f64> = Vec::new();

    for round in 1..=max_rounds {
        let prompt = build_proposal_prompt(tarea, &evidencia);
        let raw = proposer.proponer(&prompt).await?;
        let matrices = match parse_proposed_model(&raw) {
            Ok(matrices) => matrices,
            Err(error) => {
                return Ok(LoopResult {
                    rounds: round,
                    verdict: Verdict::Rechazado {
                        error: format!("ronda {round}: propuesta inválida: {error}"),
                    },
                    efe: last_efe,
                    evidencia,
                });
            }
        };
        let mut engine =
            match ActiveInferenceEngine::new(matrices.a, matrices.b, matrices.c, matrices.d) {
                Ok(engine) => engine,
                Err(error) => {
                    return Ok(LoopResult {
                        rounds: round,
                        verdict: Verdict::Rechazado {
                            error: format!("ronda {round}: motor rechazó el modelo: {error}"),
                        },
                        efe: last_efe,
                        evidencia,
                    });
                }
            };
        let efe = engine
            .efe_plan(1)
            .map_err(|error| format!("ronda {round}: efe_plan(1) falló: {error}"))?;
        if efe.is_empty() {
            return Err(format!("ronda {round}: efe_plan(1) devolvió lista vacía"));
        }
        last_efe = efe.clone();

        let Some(observation) = observacion else {
            return Ok(LoopResult {
                rounds: round,
                verdict: Verdict::SinEvidencia,
                efe,
                evidencia,
            });
        };

        match evaluate_verdict(&mut engine, observation)? {
            verdict @ Verdict::Aceptado { .. } => {
                return Ok(LoopResult {
                    rounds: round,
                    verdict,
                    efe,
                    evidencia,
                });
            }
            verdict @ Verdict::Refutado { .. } => {
                // Reconsulta: la evidencia entra en el prompt de la próxima ronda.
                evidencia.push(format!("ronda {round}: {}", verdict.describe()));
                last_refutacion = Some(verdict);
            }
            otro => {
                return Ok(LoopResult {
                    rounds: round,
                    verdict: otro,
                    efe,
                    evidencia,
                });
            }
        }
    }

    Ok(LoopResult {
        rounds: max_rounds,
        verdict: last_refutacion.unwrap_or(Verdict::SinEvidencia),
        efe: last_efe,
        evidencia,
    })
}

/// Proponente falso para tests (REQ-056 criterio 4: proponente que devuelve
/// matrices inválidas o predice lo contrario no puede quedar `Aceptado`).
#[cfg(test)]
pub struct FakeProposer {
    pub responses: VecDeque<Result<String, String>>,
    pub prompts: Vec<String>,
}

#[cfg(test)]
impl ProposalSource for FakeProposer {
    async fn proponer(&mut self, prompt: &str) -> Result<String, String> {
        self.prompts.push(prompt.to_string());
        self.responses
            .pop_front()
            .unwrap_or_else(|| Err("FakeProposer: sin respuestas".to_string()))
    }
}

#[cfg(test)]
mod world_model_tests {
    use super::*;
    use serde_json::json;

    /// Modelo válido de 2 obs × 2 estados × 1 acción con A claramente
    /// sesgada hacia `sesgo` (0 o 1): predice `sesgo` con prob. alta.
    fn biased_model_json(sesgo: usize) -> String {
        let a = if sesgo == 0 {
            json!([[0.95, 0.10], [0.05, 0.90]])
        } else {
            json!([[0.10, 0.05], [0.90, 0.95]])
        };
        json!({
            "a": a,
            "b": [ [[1.0, 0.0], [0.0, 1.0]] ],
            "c": [0.0, 0.0],
            "d": [0.8, 0.2]
        })
        .to_string()
    }

    #[test]
    fn parse_rejects_invalid_dimensions_with_explicit_error() {
        // Criterio 2: matrices inválidas ⇒ error explícito, nunca aceptadas.
        let bad = json!({
            "a": [[1.0, 2.0]],
            "b": [ [[1.0]] ],
            "c": [0.0],
            "d": [1.0]
        })
        .to_string();
        let err = parse_proposed_model(&bad).unwrap_err();
        assert!(err.contains("estados"), "error debe ser explícito: {err}");

        let missing = "no soy json".to_string();
        assert!(parse_proposed_model(&missing).is_err());
    }

    #[test]
    fn validate_rejects_bad_domain() {
        assert!(GenerativeMatrices::new(
            vec![vec![-1.0, 1.0], vec![1.0, -1.0]],
            vec![vec![vec![1.0, 0.0], vec![0.0, 1.0]]],
            vec![0.0, 0.0],
            vec![0.5, 0.5],
        )
        .is_err());
        // Columna de A sin masa observable.
        assert!(GenerativeMatrices::new(
            vec![vec![0.0, 1.0], vec![0.0, 1.0]],
            vec![vec![vec![1.0, 0.0], vec![0.0, 1.0]]],
            vec![0.0, 0.0],
            vec![0.5, 0.5],
        )
        .is_err());
        assert!(GenerativeMatrices::new(
            vec![vec![1.0, 0.0], vec![0.0, 1.0]],
            vec![vec![vec![1.0, 0.0], vec![0.0, 1.0]]],
            vec![0.0, 0.0],
            vec![0.5, 0.5],
        )
        .is_ok());
    }

    #[tokio::test]
    async fn fake_proposer_with_invalid_model_is_rechazado_never_aceptado() {
        // Criterio 4: proponente falso con matrices inválidas.
        let mut fake = FakeProposer {
            responses: VecDeque::from([Ok(
                json!({"a": [[1.0]], "b": [[[1.0]]], "d": [0.5]}).to_string()
            )]),
            prompts: Vec::new(),
        };
        let result = run_world_model_loop(&mut fake, "tarea", Some(0), 3)
            .await
            .expect("bucle debe terminar con veredicto");
        match &result.verdict {
            Verdict::Rechazado { error } => {
                assert!(!error.is_empty(), "error explícito requerido");
            }
            otro => panic!("esperaba Rechazado, got {otro:?}"),
        }
        assert_ne!(result.verdict, Verdict::Aceptado { vfe: 0.0 });
    }

    #[tokio::test]
    async fn contradicted_model_is_refuted_and_reconsulted_with_evidence() {
        // Criterio 4: modelo que predice lo contrario ⇒ Refutado, y la
        // reconsulta (ronda 2) lleva la evidencia acumulada en el prompt.
        let mut fake = FakeProposer {
            responses: VecDeque::from([
                // Predice obs 1 (sesgo=1) pero la observación real es 0.
                Ok(biased_model_json(1)),
                // Reconsulta: modelo corregido predice obs 0.
                Ok(biased_model_json(0)),
            ]),
            prompts: Vec::new(),
        };
        let result = run_world_model_loop(&mut fake, "tarea X", Some(0), 3)
            .await
            .expect("bucle debe terminar");
        assert!(matches!(result.verdict, Verdict::Aceptado { .. }));
        assert_eq!(result.rounds, 2);
        assert_eq!(result.evidencia.len(), 1, "una refutación acumulada");
        assert!(
            fake.prompts.len() >= 2,
            "debe haber reconsulta: {} prompts",
            fake.prompts.len()
        );
        assert!(
            fake.prompts[1].contains("EVIDENCIA OBSERVADA"),
            "la reconsulta debe incluir evidencia"
        );
        assert!(
            fake.prompts[1].contains("contradice la evidencia"),
            "la evidencia debe describir la refutación: {}",
            fake.prompts[1]
        );
        assert!(fake.prompts[1].contains("tarea X"), "la tarea se repite");
    }

    #[tokio::test]
    async fn persistent_contradiction_ends_refuted_not_aceptado() {
        // Si el proponente nunca corrige: veredicto final Refutado.
        let mut fake = FakeProposer {
            responses: VecDeque::from([Ok(biased_model_json(1)), Ok(biased_model_json(1))]),
            prompts: Vec::new(),
        };
        let result = run_world_model_loop(&mut fake, "tarea", Some(0), 2)
            .await
            .expect("bucle debe terminar");
        assert!(matches!(result.verdict, Verdict::Refutado { .. }));
        assert_eq!(result.rounds, 2);
        assert_eq!(result.evidencia.len(), 2);
    }

    #[tokio::test]
    async fn valid_model_without_observation_reports_nonempty_efe() {
        let mut fake = FakeProposer {
            responses: VecDeque::from([Ok(biased_model_json(0))]),
            prompts: Vec::new(),
        };
        let result = run_world_model_loop(&mut fake, "tarea", None, 3)
            .await
            .expect("bucle debe terminar");
        assert_eq!(result.verdict, Verdict::SinEvidencia);
        assert!(!result.efe.is_empty(), "efe_plan(1) no vacío");
        assert_eq!(result.efe.len(), 1, "una acción ⇒ un valor EFE");
        assert!(result.evidencia.is_empty());
    }

    #[test]
    fn evaluate_verdict_refutes_worse_than_chance_and_accepts_plausible() {
        let matrices = GenerativeMatrices::new(
            vec![vec![0.95, 0.10], vec![0.05, 0.90]],
            vec![vec![vec![1.0, 0.0], vec![0.0, 1.0]]],
            vec![0.0, 0.0],
            vec![0.5, 0.5],
        )
        .unwrap();
        let mut engine =
            ActiveInferenceEngine::new(matrices.a, matrices.b, matrices.c, matrices.d).unwrap();
        // Predice obs 0 con ~0.525 ≥ uniforme 0.5 ⇒ aceptado.
        let verdict = evaluate_verdict(&mut engine, 0).unwrap();
        assert!(matches!(verdict, Verdict::Aceptado { .. }));
        // Fuera de rango ⇒ error explícito.
        assert!(evaluate_verdict(&mut engine, 7).is_err());
    }

    #[test]
    fn predicted_observation_is_a_distribution() {
        let matrices = GenerativeMatrices::new(
            vec![vec![0.95, 0.10], vec![0.05, 0.90]],
            vec![vec![vec![1.0, 0.0], vec![0.0, 1.0]]],
            vec![0.0, 0.0],
            vec![0.5, 0.5],
        )
        .unwrap();
        let engine =
            ActiveInferenceEngine::new(matrices.a, matrices.b, matrices.c, matrices.d).unwrap();
        let q = predicted_observation(&engine);
        assert_eq!(q.len(), 2);
        let sum: f64 = q.iter().sum();
        assert!((sum - 1.0).abs() < 1e-9, "q(o) debe sumar 1: {sum}");
        assert!(q[0] > q[1], "con d=[.5,.5] predice obs0: {q:?}");
    }

    #[test]
    fn prompt_contains_task_and_accumulated_evidence() {
        let base = build_proposal_prompt("tarea", &[]);
        assert!(base.contains("tarea"));
        assert!(!base.contains("EVIDENCIA OBSERVADA"));
        let con_evidencia = build_proposal_prompt("tarea", &["ronda 1: refutado".into()]);
        assert!(con_evidencia.contains("EVIDENCIA OBSERVADA"));
        assert!(con_evidencia.contains("ronda 1: refutado"));
    }

    #[tokio::test]
    async fn proposer_transport_error_is_propagated() {
        let mut fake = FakeProposer {
            responses: VecDeque::from([Err("endpoint caído".to_string())]),
            prompts: Vec::new(),
        };
        let err = run_world_model_loop(&mut fake, "tarea", None, 1)
            .await
            .unwrap_err();
        assert!(err.contains("endpoint caído"));
    }

    #[test]
    fn zero_rounds_is_rejected() {
        let mut fake = FakeProposer {
            responses: VecDeque::new(),
            prompts: Vec::new(),
        };
        let result = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .unwrap()
            .block_on(run_world_model_loop(&mut fake, "t", None, 0));
        assert!(result.unwrap_err().contains("max_rounds"));
    }
}
