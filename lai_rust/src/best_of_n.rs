//! Best-of-N con **selector real** (A3).
//!
//! El plan 2.0 distingue dos cosas que suelen confundirse:
//!
//! - `pass@N`: ¿existe al menos un candidato correcto? Es un límite optimista,
//!   asume un oráculo que ya sabe cuál es el bueno.
//! - `best@N`: ¿el **selector** elige un candidato correcto sin conocer la
//!   solución? Es lo que de verdad importa en producción.
//!
//! Aquí el selector es el contrato: se generan N candidatos, se verifican y se
//! elige el primero que pasa. No hay puntuación inventada ni heurística del
//! modelo: la elección es determinista y explicable.
//!
//! Si `pass@N` es alto pero `best@N` no, generar más candidatos no ayuda: falta
//! un selector mejor (o el contrato es demasiado laxo).

use crate::contract::Contract;
use crate::specialist_data::CandidateGenerator;
use anyhow::Result;

/// Resultado de una tarea.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TaskSelection {
    pub task_id: String,
    pub candidates: usize,
    /// Al menos un candidato pasó el contrato.
    pub any_passed: bool,
    /// Índice elegido por el selector (0-based), si hubo alguno válido.
    pub selected: Option<usize>,
    /// El elegido pasó el contrato.
    pub selected_passed: bool,
    /// Motivos de descarte por candidato, para diagnóstico.
    pub rejected: Vec<String>,
}

/// Agregado sobre varias tareas.
#[derive(Debug, Clone, PartialEq)]
pub struct BestOfNReport {
    pub tasks: usize,
    pub n: usize,
    pub candidates_generated: usize,
    /// Fracción de tareas con al menos un candidato válido.
    pub pass_at_n: f64,
    /// Fracción de tareas donde el selector acertó.
    pub best_at_n: f64,
    /// `pass@N - best@N`: lo que se pierde por no saber elegir.
    pub selection_gap: f64,
    pub per_task: Vec<TaskSelection>,
}

impl BestOfNReport {
    pub fn render(&self) -> String {
        format!(
            "Tareas: {} (N={})\n  candidatos generados: {}\n  pass@{n}: {:.1}%\n  best@{n}: {:.1}%\n  brecha de selección: {:.1}%",
            self.tasks,
            self.n,
            self.candidates_generated,
            self.pass_at_n * 100.0,
            self.best_at_n * 100.0,
            self.selection_gap * 100.0,
            n = self.n
        )
    }
}

/// Genera N candidatos y elige el primero que cumple el contrato.
///
/// `verify` se inyecta para poder probar el selector sin ejecutar Python.
pub async fn select_for_task(
    task_id: &str,
    prompt: &str,
    n: usize,
    generator: &dyn CandidateGenerator,
    verify: &dyn Fn(&str) -> Result<bool>,
) -> TaskSelection {
    let mut rejected = Vec::new();
    let mut candidates = 0usize;
    let mut any_passed = false;
    let mut selected = None;
    let mut selected_passed = false;

    for i in 0..n {
        let code = match generator.generate(prompt).await {
            Ok(code) => code,
            Err(e) => {
                rejected.push(format!("candidato {}: {e}", i + 1));
                continue;
            }
        };
        candidates += 1;
        match verify(&code) {
            Ok(true) => {
                any_passed = true;
                if selected.is_none() {
                    selected = Some(i);
                    selected_passed = true;
                    // El selector determinista se queda con el primero válido.
                    break;
                }
            }
            Ok(false) => rejected.push(format!("candidato {}: contrato fallido", i + 1)),
            Err(e) => rejected.push(format!("candidato {}: error de verificación: {e}", i + 1)),
        }
    }

    TaskSelection {
        task_id: task_id.to_string(),
        candidates,
        any_passed,
        selected,
        selected_passed,
        rejected,
    }
}

/// Ejecuta Best-of-N sobre varias tareas y agrega `pass@N`/`best@N`.
#[allow(clippy::too_many_arguments)]
pub async fn run_best_of_n(
    tasks: &[(String, String)],
    contract: &Contract,
    n: usize,
    generator: &dyn CandidateGenerator,
    verify: &dyn Fn(&str) -> Result<bool>,
) -> BestOfNReport {
    let mut per_task = Vec::new();
    let mut candidates_generated = 0usize;
    let mut pass = 0usize;
    let mut best = 0usize;

    for (id, prompt) in tasks {
        let _ = contract; // el contrato vive en `verify`; se mantiene por claridad
        let selection = select_for_task(id, prompt, n, generator, verify).await;
        candidates_generated += selection.candidates;
        if selection.any_passed {
            pass += 1;
        }
        if selection.selected_passed {
            best += 1;
        }
        per_task.push(selection);
    }

    let total = tasks.len().max(1);
    let pass_at_n = pass as f64 / total as f64;
    let best_at_n = best as f64 / total as f64;
    BestOfNReport {
        tasks: tasks.len(),
        n,
        candidates_generated,
        pass_at_n,
        best_at_n,
        selection_gap: pass_at_n - best_at_n,
        per_task,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Mutex;

    struct Queue {
        responses: Mutex<Vec<&'static str>>,
    }

    #[async_trait::async_trait]
    impl CandidateGenerator for Queue {
        async fn generate(&self, _prompt: &str) -> Result<String> {
            let mut q = self.responses.lock().unwrap();
            if q.is_empty() {
                anyhow::bail!("sin respuestas")
            } else {
                Ok(q.remove(0).to_string())
            }
        }
    }

    /// Verificador: acepta solo el código que contiene "GOOD".
    fn verify(code: &str) -> Result<bool> {
        Ok(code.contains("GOOD"))
    }

    #[tokio::test]
    async fn selector_picks_the_first_valid_candidate() {
        let gen = Queue {
            responses: Mutex::new(vec!["BAD1", "BAD2", "GOOD", "GOOD2"]),
        };
        let sel = select_for_task("t", "prompt", 4, &gen, &verify).await;
        assert!(sel.any_passed);
        assert_eq!(sel.selected, Some(2), "debe elegir el tercero (índice 2)");
        assert!(sel.selected_passed);
        assert_eq!(sel.candidates, 3, "se detiene al encontrar el válido");
    }

    #[tokio::test]
    async fn selector_reports_failure_when_nothing_is_valid() {
        let gen = Queue {
            responses: Mutex::new(vec!["BAD1", "BAD2"]),
        };
        let sel = select_for_task("t", "prompt", 2, &gen, &verify).await;
        assert!(!sel.any_passed);
        assert_eq!(sel.selected, None);
        assert!(!sel.selected_passed);
        assert_eq!(sel.rejected.len(), 2);
    }

    #[tokio::test]
    async fn best_at_n_equals_pass_at_n_when_selector_is_perfect() {
        // Si el selector siempre elige bien, la brecha es 0.
        let gen = Queue {
            responses: Mutex::new(vec!["GOOD", "GOOD"]),
        };
        let tasks = vec![
            ("a".to_string(), "p".to_string()),
            ("b".to_string(), "p".to_string()),
        ];
        let report = run_best_of_n(&tasks, &Contract::default(), 2, &gen, &verify).await;
        assert_eq!(report.pass_at_n, 1.0);
        assert_eq!(report.best_at_n, 1.0);
        assert_eq!(report.selection_gap, 0.0);
    }

    #[tokio::test]
    async fn metrics_distinguish_generation_from_selection() {
        // Una tarea resoluble y otra no: pass@2 = 0.5, best@2 = 0.5.
        let gen = Queue {
            responses: Mutex::new(vec!["BAD", "GOOD", "BAD", "BAD"]),
        };
        let tasks = vec![
            ("a".to_string(), "p".to_string()),
            ("b".to_string(), "p".to_string()),
        ];
        let report = run_best_of_n(&tasks, &Contract::default(), 2, &gen, &verify).await;
        assert_eq!(report.tasks, 2);
        assert_eq!(report.pass_at_n, 0.5);
        assert_eq!(report.best_at_n, 0.5);
    }

    #[tokio::test]
    async fn a_failing_generator_does_not_panic() {
        let gen = Queue {
            responses: Mutex::new(vec![]),
        };
        let sel = select_for_task("t", "p", 3, &gen, &verify).await;
        assert!(!sel.any_passed);
        assert_eq!(sel.candidates, 0);
    }
}
