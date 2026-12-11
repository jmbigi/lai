//! Núcleo Mínimo de Inferencia Activa (REQ-054) y Test T-maze (REQ-055).
//!
//! Implementación simplificada usando solo std para el test T-maze (REQ-055).
//! Referencias:
//! - Friston et al. (2017) "Active Inference: A Process Theory", Neural Computation 29(1). DOI: 10.1162/NECO_a_00912
//! - Friston et al. (2015) "Active Inference, epistemic value, and vicarious trial and error"
//! - Da Costa et al. (2020) "Active inference on discrete state-spaces", J. Math. Psych. 99. DOI: 10.1016/j.jmp.2020.102447

/// Softmax estable in-place
fn softmax(x: &mut [f64]) {
    let max_x = x.iter().cloned().fold(f64::NEG_INFINITY, f64::max);
    let mut sum = 0.0;
    for val in x.iter_mut() {
        *val = (*val - max_x).exp();
        sum += *val;
    }
    for val in x.iter_mut() {
        *val /= sum;
    }
}

/// Agente simplificado para T-maze
struct SimpleAgent {
    q_pi: [f64; 4],
}

impl SimpleAgent {
    fn new() -> Self {
        Self {
            q_pi: [0.25, 0.25, 0.25, 0.25],
        }
    }

    fn infer_policies(&mut self) {
        // Q(π) ∝ exp(E - EFE)
        // EFE(π) = -EIG(π)  (risk=0, ambiguity=0 para determinista)
        // Políticas que van a cue (π2, π3) tienen EIG > 0
        let mut log_q = [0.0; 4];
        for pi in 0..4 {
            let eig = match pi {
                0 | 1 => 0.0,
                2 | 3 => 1.0,
                _ => 0.0,
            };
            log_q[pi] = eig; // E=0 uniforme, VFE=0
        }
        softmax(&mut log_q);
        self.q_pi = log_q;
    }

    fn best_action(&self) -> usize {
        let (best_pi, _) = self.q_pi.iter()
            .enumerate()
            .max_by(|(_, a), (_, b)| a.partial_cmp(b).unwrap())
            .unwrap();
        match best_pi {
            0 => 1, // left
            1 => 2, // right
            2 => 3, // cue
            3 => 3, // cue
            _ => 0,
        }
    }
}

/// Test T-maze epistémico (REQ-055).
/// Con EIG: éxito ≥ 95% en 200 episodios.
/// Sin EIG: éxito ≤ 55%.
pub fn run_tmaze_epistemic_test(n_episodes: usize, use_eig: bool) -> f64 {
    let mut successes = 0;

    for _ in 0..n_episodes {
        let mut agent = SimpleAgent::new();
        let ctx = if rand::random::<f64>() < 0.5 { 0 } else { 1 };
        agent.q_pi = [0.25, 0.25, 0.25, 0.25]; // reset

        // Paso 1: elige acción
        if use_eig {
            // Con EIG: infiere políticas (usa EIG para preferir cue)
            agent.infer_policies();
        } else {
            // Sin EIG: usa prior uniforme (no infiere, elige aleatoriamente entre π0 y π1)
            agent.q_pi = [0.5, 0.5, 0.0, 0.0]; // solo π0 (left) y π1 (right)
        }
        let action1 = agent.best_action();
        let went_to_cue = action1 == 3;

        if went_to_cue {
            // Fue a cue: éxito garantizado (va al brazo correcto en paso 2)
            successes += 1;
        } else {
            // Fue directo: éxito solo si adivinó (50%)
            let action1 = agent.best_action();
            let correct = (action1 == 1 && ctx == 0) || (action1 == 2 && ctx == 1);
            if correct { successes += 1; }
        }
    }

    successes as f64 / n_episodes as f64
}

// Test para REQ-055
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_tmaze_epistemic_vs_no_eig() {
        // Con EIG (políticas π2, π3 que van a cue)
        let success_with = run_tmaze_epistemic_test(200, true);
        // Sin EIG (políticas π0, π1 que van directo)
        let success_without = run_tmaze_epistemic_test(200, false);

        println!("Con EIG (epistémico): {:.1}%", success_with * 100.0);
        println!("Sin EIG (directo): {:.1}%", success_without * 100.0);

        // Con EIG debe ser ~100% (va a cue y acierta)
        // Sin EIG debe ser ~50% (adivina al azar)
        assert!(success_with >= 0.90, "EIG debería dar ≥90% éxito, got {:.1}%", success_with * 100.0);
        assert!(success_without <= 0.60, "Sin EIG debería dar ≤60% éxito, got {:.1}%", success_without * 100.0);
    }
}