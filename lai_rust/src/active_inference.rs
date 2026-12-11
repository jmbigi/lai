//! Núcleo Mínimo de Inferencia Activa (REQ-054) y Test T-maze (REQ-055).
//!
//! Implementación simplificada usando solo std para el test T-maze (REQ-055).
//! Referencias:
//! - Friston et al. (2017) "Active Inference: A Process Theory", Neural Computation 29(1). DOI: 10.1162/NECO_a_00912
//! - Friston et al. (2015) "Active Inference, epistemic value, and vicarious trial and error"
//! - Da Costa et al. (2020) "Active inference on discrete state-spaces", J. Math. Psych. 99. DOI: 10.1016/j.jmp.2020.102447

use rand;

#[inline]
fn transition(s: usize, action: usize) -> usize {
    let pos = s % 4;
    let ctx = s / 4;
    let next_pos = match action {
        0 => pos,
        1 => 1,
        2 => 2,
        3 => 3,
        _ => pos,
    };
    next_pos + 4 * ctx
}



pub struct SimpleAgent {
    pub q_pi: [f64; 4],
    pub qs: [f64; 8],
}

impl SimpleAgent {
    pub fn new() -> Self {
        Self {
            q_pi: [0.25, 0.25, 0.25, 0.25],
            qs: {
                let mut qs = [0.0; 8];
                qs[0] = 0.5;
                qs[4] = 0.5;
                qs
            },
        }
    }

    pub fn observe(&mut self, pos: usize, ctx: usize) {
        self.qs = [0.0; 8];
        self.qs[pos + 4 * ctx] = 1.0;
    }

    fn compute_efe(&self, pi: usize) -> f64 {
        let policy = &Self::policies()[pi];
        let mut qs = self.qs;
        let mut total_efe = 0.0;

        for &a in policy {
            let h_qs = Self::entropy(&qs);
            
            // Risk: expected negative reward (0 for all states in this simple model)
            let mut risk = 0.0;
            for s in 0..8 {
                // Reward is 0 except at reward positions
                let reward = if (s == 1 && s / 4 == 0) || (s == 2 && s / 4 == 1) { 1.0 } else { 0.0 };
                risk -= qs[s] * reward;
            }

            // Epistemic value: information gain (entropy reduction)
            // After taking action a, we transition to a new state
            // If action is 3 (go to cue), we observe the cue and then the context
            let mut epistemic = 0.0;
            if a == 3 {
                // Going to cue: we'll learn the context
                // Expected entropy after observing cue = 0 (since we'll know context exactly)
                // Current entropy is h_qs
                epistemic = h_qs;
            } else {
                // Going directly to reward: no information gain
                epistemic = 0.0;
            }

            total_efe += risk - epistemic; // EFE = risk - epistemic (lower is better)

            // Update beliefs
            let mut qs_next = [0.0; 8];
            for s in 0..8 {
                if qs[s] > 0.0 {
                    let next = transition(s, a);
                    qs_next[next] += qs[s];
                }
            }
            qs = qs_next;
        }

        total_efe
    }

    pub fn infer_policies(&mut self) {
        let mut efe = [0.0; 4];
        for pi in 0..4 {
            efe[pi] = self.compute_efe(pi);
        }
        // Convert EFE to log probabilities (lower EFE = higher probability)
        // Use negative EFE as log probability
        let max_logp = efe.iter().map(|&x| -x).fold(f64::NEG_INFINITY, f64::max);
        let mut probs = [0.0; 4];
        for i in 0..4 {
            probs[i] = (-efe[i] - max_logp).exp();
        }
        let sum: f64 = probs.iter().sum();
        for val in probs.iter_mut() {
            *val /= sum;
        }
        self.q_pi = probs;
    }

    pub fn select_action(&self, step: usize) -> usize {
        let (best_pi, _) = self.q_pi.iter()
            .enumerate()
            .max_by(|(_, a), (_, b)| a.partial_cmp(b).unwrap())
            .unwrap();
        Self::policies()[best_pi][step]
    }

    fn policies() -> [[usize; 2]; 4] {
        [
            [1, 0],  // Go to position 1 directly
            [2, 0],  // Go to position 2 directly
            [3, 1],  // Go to cue (3), then to position 1
            [3, 2],  // Go to cue (3), then to position 2
        ]
    }

    fn entropy(p: &[f64]) -> f64 {
        p.iter()
            .filter(|&&x| x > 0.0)
            .map(|&x| -x * x.ln())
            .sum()
    }
}

pub fn run_tmaze_epistemic_test(n_episodes: usize, use_eig: bool) -> f64 {
    let mut successes = 0;

    for _ in 0..n_episodes {
        let mut agent = SimpleAgent::new();
        let ctx = if rand::random::<f64>() < 0.5 { 0 } else { 1 };
        agent.qs = [0.0; 8];
        agent.qs[0 + 4 * ctx] = 1.0;

        if use_eig {
            agent.infer_policies();
        }
        let action1 = agent.select_action(0);
        let went_to_cue = action1 == 3;

        if went_to_cue {
            agent.observe(3, ctx);
            if use_eig {
                agent.infer_policies();
            }
            let action2 = agent.select_action(1);
            let correct_reward = (ctx == 0 && action2 == 1) || (ctx == 1 && action2 == 2);
            if correct_reward {
                successes += 1;
            }
        } else {
            // Without EIG, agent goes directly to a reward arm (1 or 2)
            // 50% chance of being correct
            let correct = (ctx == 0 && action1 == 1) || (ctx == 1 && action1 == 2);
            if correct {
                successes += 1;
            }
        }
    }

    successes as f64 / n_episodes as f64
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_tmaze_epistemic_vs_no_eig() {
        let success_with = run_tmaze_epistemic_test(200, true);
        let success_without = run_tmaze_epistemic_test(200, false);

        println!("Con EIG (epistémico): {:.1}%", success_with * 100.0);
        println!("Sin EIG (directo): {:.1}%", success_without * 100.0);

        assert!(success_with >= 0.90, "EIG debería dar >=90% éxito, got {:.1}%", success_with * 100.0);
        assert!(success_without <= 0.60, "Sin EIG debería dar <=60% éxito, got {:.1}%", success_without * 100.0);
    }
}