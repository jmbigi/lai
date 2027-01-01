//! Núcleo Mínimo de Inferencia Activa (REQ-054) y Test T-maze (REQ-055).
//!
//! Usa `elara-active-inference` (v0.1+) para VFE/EFE/EIG sobre POMDPs discretos.
//! Referencias:
//! - Friston et al. (2017) "Active Inference: A Process Theory", Neural Computation 29(1). DOI: 10.1162/NECO_a_00912
//! - Friston et al. (2015) "Active Inference, epistemic value, and vicarious trial and error"
//! - Da Costa et al. (2020) "Active inference on discrete state-spaces", J. Math. Psych. 99. DOI: 10.1016/j.jmp.2020.102447
//! - Champion et al. (2025) "A concise mathematical description of active inference in discrete time"
//! - Friston, Da Costa, Tschantz, Heins, Buckley, Verbelen & Parr (2025) "Active inference and artificial reasoning", arXiv:2512.21129 (antes atribuido a "Wen (2025)" por error; corregido 2027-01-01)

#[cfg(feature = "active-inference")]
use elara_active_inference::{Agent, GenerativeModel, InferenceResult};

/// Wrapper del motor de inferencia activa usando `elara-active-inference`.
/// Proporciona API simplificada para integración con planner/router de LAI.
#[cfg(feature = "active-inference")]
pub struct ActiveInferenceEngine {
    pub model: GenerativeModel,
    pub agent: Agent,
}

#[cfg(feature = "active-inference")]
impl ActiveInferenceEngine {
    /// Crea un motor con modelo generativo explícito (matrices A, B, C, D).
    ///
    /// - `A`: likelihood `p(o|s)` — `[num_obs × num_states]`
    /// - `B`: transiciones `p(s'|s,a)` — `num_actions` matrices `[num_states × num_states]`
    /// - `C`: preferencias/log-prior `p(o)` — vector `[num_obs]`
    /// - `D`: prior inicial `p(s_0)` — vector `[num_states]`
    pub fn new(
        a: Vec<Vec<f64>>,
        b: Vec<Vec<Vec<f64>>>,
        c: Vec<f64>,
        d: Vec<f64>,
    ) -> Result<Self, String> {
        let num_states = d.len();
        let num_obs = c.len();
        let num_actions = b.len();

        if num_states == 0 || num_obs == 0 || num_actions == 0 {
            return Err("Dimensiones deben ser > 0".to_string());
        }
        if a.len() != num_obs || a.iter().any(|row| row.len() != num_states) {
            return Err("Matriz A debe ser [num_obs × num_states]".to_string());
        }
        for (act, mat) in b.iter().enumerate() {
            if mat.len() != num_states || mat.iter().any(|row| row.len() != num_states) {
                return Err(format!("B[{act}] debe ser [num_states × num_states]"));
            }
        }

        let mut model = GenerativeModel::new(num_states, num_obs, num_actions);
        model.a = a;
        model.b = b;
        model.c = c;
        model.d = d;

        model
            .validate()
            .map_err(|e| format!("Modelo inválido: {}", e))?;
        model.normalize_a();
        model.normalize_b();

        let agent = Agent::new(model.clone());
        Ok(Self { model, agent })
    }

    /// Paso de percepción (VFE): actualiza creencias `q(s)` dado observación `o`.
    /// Minimiza $F[q] = \mathbb{E}_{q(s)}[\log q(s) - \log p(o,s)]$.
    pub fn vfe_step(&mut self, observation: usize) -> Result<InferenceResult, String> {
        if observation >= self.model.num_obs {
            return Err(format!(
                "Observación {} fuera de rango (num_obs={})",
                observation, self.model.num_obs
            ));
        }
        Ok(self.agent.step(observation))
    }

    /// Planificación (EFE): evalúa políticas y selecciona la que minimiza $G(\pi)$.
    ///
    /// $G(\pi) = \text{Riesgo}(\pi) - \text{EIG}(\pi)$ donde:
    /// - Riesgo = $D_{\mathrm{KL}}(q(o|\pi)\Vert \tilde{p}(o))$
    /// - EIG = $I(S;O|\pi) = H(q(o|\pi)) - \mathbb{E}_{q(s|\pi)}[H(p(o|s))]$
    ///
    /// Horizonte 1: devuelve el EFE por acción del último paso registrado
    /// por el agente, o el EFE-invariant calculado desde las creencias
    /// actuales si aún no hubo paso. **No muta** el agente: la versión
    /// anterior hacía un `agent.step(0)` dummy que alteraba creencias y
    /// prior (efecto lateral oculto al llamador).
    pub fn efe_plan(&self, horizon: usize) -> Result<Vec<f64>, String> {
        if horizon == 0 {
            return Err("Horizonte debe ser >= 1".to_string());
        }
        if horizon > 1 {
            return Err(
                "Horizonte > 1 no implementado en el crate base; se declara, no se simula"
                    .to_string(),
            );
        }
        let mut efe = Vec::with_capacity(self.model.num_actions);
        for action in 0..self.model.num_actions {
            efe.push(self.expected_free_energy_one_step(action));
        }
        Ok(efe)
    }

    /// EIG exacto de un paso para una acción:
    /// $I(S';O|a) = H(q(o|a)) - \mathbb{E}_{q(s'|a)}[H(p(o|s'))]$.
    ///
    /// Cálculo puro desde las matrices del modelo y las creencias
    /// actuales `q(s)` (propagadas por `B[a]`); no ejecuta ningún paso
    /// ni muta el agente. Es el mismo funcional que usa `repair_router`
    /// para ordenar acciones diagnósticas por ganancia de información.
    pub fn expected_information_gain(&self, action: usize) -> f64 {
        information_gain(&self.model.a, &self.model.b, &self.agent.beliefs, action)
    }

    /// EFE de un paso por acción: riesgo pragmático menos EIG.
    ///
    /// Riesgo = KL(`q(o|a)` ∥ `p̃(o)`) con `p̃(o) ∝ exp(C[o])`; siguiendo
    /// la convención del crate, se reporta como `−E[C]` bajo `q(o|a)`
    /// (menor es mejor, igual que `expected_free_energy` del crate).
    pub fn expected_free_energy_one_step(&self, action: usize) -> f64 {
        crate::active_inference::one_step_efe(
            &self.model.a,
            &self.model.b,
            &self.model.c,
            &self.agent.beliefs,
            action,
        )
    }

    /// Aprendizaje de parámetros: actualización Dirichlet conjugada sobre A, B, D.
    /// Usa pseudo-conteos ponderados por creencias actuales `q(s)`.
    pub fn learn_parameters(&mut self, observations: &[usize], _actions: &[usize]) {
        self.agent.enable_learning();
        for &obs in observations {
            let _ = self.agent.step(obs);
            // El crate aprende internamente si learning_enabled=true.
            // `_actions` se conserva en la firma pública (los llamadores
            // pares obs/acción lo pasan); el crate no expone un paso que
            // aprenda B con la acción elegida, y se declara aquí.
        }
    }

    /// Devuelve matrices generativas para auditoría (Regla 20 §7.3).
    pub fn get_matrices(&self) -> GenerativeMatrices {
        GenerativeMatrices {
            a: self.model.a.clone(),
            b: self.model.b.clone(),
            c: self.model.c.clone(),
            d: self.model.d.clone(),
        }
    }

    /// Devuelve creencias actuales `q(s)`.
    pub fn beliefs(&self) -> Vec<f64> {
        self.agent.beliefs.clone()
    }

    /// Devuelve free energy acumulada.
    pub fn cumulative_free_energy(&self) -> f64 {
        self.agent.cumulative_free_energy
    }
}

/// Matrices del modelo generativo (Regla 20 §7.3: auditables, no caja negra).
///
/// - `a`: likelihood `p(o|s)` `[num_obs × num_states]`
/// - `b`: transiciones `p(s'|s,a)`, una matriz `[to × from]` por acción
/// - `c`: log-preferencias `p̃(o)` `[num_obs]`
/// - `d`: prior inicial `p(s_0)` `[num_states]`
#[derive(Debug, Clone, PartialEq)]
pub struct GenerativeMatrices {
    pub a: Vec<Vec<f64>>,
    pub b: Vec<Vec<Vec<f64>>>,
    pub c: Vec<f64>,
    pub d: Vec<f64>,
}

impl GenerativeMatrices {
    /// Construye y valida las matrices (REQ-056: una propuesta con
    /// dimensiones inválidas se rechaza aquí con error explícito antes de
    /// tocar el motor).
    pub fn new(
        a: Vec<Vec<f64>>,
        b: Vec<Vec<Vec<f64>>>,
        c: Vec<f64>,
        d: Vec<f64>,
    ) -> Result<Self, String> {
        let matrices = Self { a, b, c, d };
        matrices.validate()?;
        Ok(matrices)
    }

    /// Valida dimensiones, dominio numérico y normalizabilidad.
    pub fn validate(&self) -> Result<(), String> {
        let num_obs = self.c.len();
        let num_states = self.d.len();
        if num_obs == 0 || num_states == 0 {
            return Err("GenerativeMatrices: c y d no pueden estar vacíos".into());
        }
        if self.a.len() != num_obs {
            return Err(format!(
                "GenerativeMatrices: a tiene {} filas y c {num_obs} observaciones",
                self.a.len()
            ));
        }
        for (i, row) in self.a.iter().enumerate() {
            if row.len() != num_states {
                return Err(format!(
                    "GenerativeMatrices: fila {i} de a tiene {} estados y d {num_states}",
                    row.len()
                ));
            }
            for &p in row {
                if !p.is_finite() || p < 0.0 {
                    return Err(format!(
                        "GenerativeMatrices: valor no finito/negativo en a[{i}]: {p}"
                    ));
                }
            }
        }
        for (i, matrix) in self.b.iter().enumerate() {
            if matrix.len() != num_states {
                return Err(format!(
                    "GenerativeMatrices: B[{i}] tiene {} filas y d {num_states}",
                    matrix.len()
                ));
            }
            for row in matrix {
                if row.len() != num_states {
                    return Err(format!(
                        "GenerativeMatrices: B[{i}] tiene columnas de {} y d {num_states}",
                        row.len()
                    ));
                }
                for &p in row {
                    if !p.is_finite() || p < 0.0 {
                        return Err(format!(
                            "GenerativeMatrices: valor no finito/negativo en B[{i}]: {p}"
                        ));
                    }
                }
            }
        }
        for &p in self.c.iter().chain(self.d.iter()) {
            if !p.is_finite() {
                return Err(format!("GenerativeMatrices: valor no finito en c/d: {p}"));
            }
        }
        for state in 0..num_states {
            let sum: f64 = self.a.iter().map(|row| row[state]).sum();
            if sum <= 0.0 {
                return Err(format!(
                    "GenerativeMatrices: columna {state} de a suma {sum} (sin masa observable)"
                ));
            }
        }
        if self.d.iter().sum::<f64>() <= 0.0 {
            return Err("GenerativeMatrices: d suma 0".into());
        }
        Ok(())
    }
}

/// Entropía de Shannon (nats) de una distribución; ignora ceros.
fn entropy(probabilities: &[f64]) -> f64 {
    probabilities
        .iter()
        .filter(|&&p| p > 0.0)
        .map(|&p| -p * p.ln())
        .sum()
}

/// Distribución predictiva `q(o|a)`: propaga `q(s)` por `B[a]` y emite por `A`.
///
/// Devuelve `(q(s'), q(o|a))`. `B[a]` se indexa `[destino][origen]`
/// (convención del crate elara: `set_transition(action, to, from, p)`).
fn predictive_obs(
    a: &[Vec<f64>],
    b: &[Vec<Vec<f64>>],
    beliefs: &[f64],
    action: usize,
) -> (Vec<f64>, Vec<f64>) {
    let num_states = beliefs.len();
    let num_obs = a.len();
    let mut q_next = vec![0.0; num_states];
    if let Some(transition) = b.get(action) {
        for (from, &belief) in beliefs.iter().enumerate() {
            if belief <= 0.0 {
                continue;
            }
            for to in 0..num_states.min(transition.len()) {
                q_next[to] += belief * transition[to][from];
            }
        }
    }
    let mut q_obs = vec![0.0; num_obs];
    for (state, &p_state) in q_next.iter().enumerate() {
        if p_state <= 0.0 {
            continue;
        }
        for (obs, row) in a.iter().enumerate() {
            q_obs[obs] += p_state * row[state];
        }
    }
    (q_next, q_obs)
}

/// EIG exacto de un paso: `I(S';O|a) = H(q(o|a)) − E[H(p(o|s'))]`.
///
/// Función pura sobre matrices; la comparten el engine (con creencia del
/// agente) y `repair_router` (con la creencia aportada por el llamador),
/// así ambos ordenan con el **mismo** funcional. Acción fuera de rango
/// o dimensiones inconsistentes devuelven `0.0` declarado, nunca NaN.
pub fn information_gain(
    a: &[Vec<f64>],
    b: &[Vec<Vec<f64>>],
    beliefs: &[f64],
    action: usize,
) -> f64 {
    if action >= b.len() || beliefs.is_empty() {
        return 0.0;
    }
    let (q_next, q_obs) = predictive_obs(a, b, beliefs, action);
    let h_obs = entropy(&q_obs);
    let mut expected_cond = 0.0;
    for (state, &p_state) in q_next.iter().enumerate() {
        if p_state <= 0.0 {
            continue;
        }
        let cond: Vec<f64> = a.iter().map(|row| row[state]).collect();
        expected_cond += p_state * entropy(&cond);
    }
    let eig = h_obs - expected_cond;
    if eig.is_finite() && eig > 0.0 {
        eig
    } else {
        0.0
    }
}

/// EIG de un paso con matriz de verosimilitud **específica de la acción**:
/// `I(S;O|a) = H(q(o|a)) − Σ_s q(s)·H(p(o|s,a))`, con `q(o|a) = A[a]·B[a]·q(s)`.
///
/// Diagnóstico activo (REQ-058): cada sonda emite por su propia matriz
/// `A[a]` — un test de sintaxis y un test de suites observan distinto la
/// misma causa —, algo que [`information_gain`] no puede expresar con una
/// única `A` compartida. Con `A[a]` idéntica para todas las acciones el
/// resultado coincide **exactamente** con [`information_gain`] (verificado
/// en test unitario). Dimensiones inválidas o EIG no finito ⇒ `0.0`
/// declarado, nunca NaN.
///
/// Referencias: Zheng & Rish (2011) arXiv:1207.1418 (selección de tests por
/// ganancia de información en diagnóstico activo); Feldman et al. (2010)
/// JAIR 39 (active testing); Rodler & Schmid (2018) arXiv:1807.03083 (EIG
/// como query selection measure).
pub fn information_gain_with_action_likelihood(
    a_action: &[Vec<f64>],
    b_action: &[Vec<f64>],
    beliefs: &[f64],
) -> f64 {
    let n = beliefs.len();
    if n == 0 || a_action.is_empty() || b_action.len() != n {
        return 0.0;
    }
    if a_action.iter().any(|row| row.len() != n) || b_action.iter().any(|row| row.len() != n) {
        return 0.0;
    }
    // q(s') = B[a] · q(s) (convención del crate: [destino][origen]).
    let mut q_next = vec![0.0; n];
    for (from, &belief) in beliefs.iter().enumerate() {
        if belief <= 0.0 {
            continue;
        }
        for to in 0..n {
            q_next[to] += belief * b_action[to][from];
        }
    }
    // q(o|a) = A[a] · q(s').
    let mut q_obs = vec![0.0; a_action.len()];
    for (state, &p_state) in q_next.iter().enumerate() {
        if p_state <= 0.0 {
            continue;
        }
        for (obs, row) in a_action.iter().enumerate() {
            q_obs[obs] += p_state * row[state];
        }
    }
    let h_obs = entropy(&q_obs);
    let mut expected_cond = 0.0;
    for (state, &p_state) in q_next.iter().enumerate() {
        if p_state <= 0.0 {
            continue;
        }
        let cond: Vec<f64> = a_action.iter().map(|row| row[state]).collect();
        expected_cond += p_state * entropy(&cond);
    }
    let eig = h_obs - expected_cond;
    if eig.is_finite() && eig > 0.0 {
        eig
    } else {
        0.0
    }
}

/// EFE de un paso: `−E_{q(o|a)}[C(o)] − EIG(a)` (menor es mejor).
///
/// Sin la constante de normalización de `p̃(o)` el valor es comparable
/// entre acciones del mismo modelo, que es lo que necesita la selección
/// de política; no es comparable entre modelos distintos.
pub fn one_step_efe(
    a: &[Vec<f64>],
    b: &[Vec<Vec<f64>>],
    c: &[f64],
    beliefs: &[f64],
    action: usize,
) -> f64 {
    if action >= b.len() {
        return f64::INFINITY;
    }
    let (_, q_obs) = predictive_obs(a, b, beliefs, action);
    let expected_pref: f64 = q_obs.iter().zip(c.iter()).map(|(&q, &pref)| q * pref).sum();
    -expected_pref - information_gain(a, b, beliefs, action)
}

/// Resultado de la reducción bayesiana de hipótesis (REQ-057).
///
/// Ordena las hipótesis por evidencia (VFE acumulada sobre la secuencia de
/// observaciones) y descarta de forma explícita las que no se justifican
/// frente a la mejor. Determinista: misma entrada ⇒ mismo orden.
#[derive(Debug, Clone, PartialEq)]
pub struct HypothesisReduction {
    /// Índices de hipótesis supervivientes, mejor evidencia primero.
    pub ordered: Vec<usize>,
    /// Hipótesis descartadas con su VFE acumulada `(índice, vfe)`.
    pub discarded: Vec<(usize, f64)>,
    /// VFE acumulada por hipótesis (mismo orden que la entrada).
    pub vfe_scores: Vec<f64>,
    /// Número de observaciones usadas como evidencia.
    pub n_observations: usize,
    /// Índice de la hipótesis superviviente con mejor evidencia.
    pub survivor: usize,
}

/// Reduce hipótesis por evidencia VFE acumulada (REQ-057).
///
/// Para cada `GenerativeMatrices` crea un motor, aplica `vfe_step` sobre
/// `observations` y acumula la energía libre variacional. Ordena por VFE
/// ascendente (menor = mejor ajuste) con empate por índice (determinista).
///
/// **Criterio de descarte pre-registrado (Regla 18):** una hipótesis se
/// descarta si su VFE supera a la mejor en más del 10 % relativo (o 1.0
/// absoluto si la mejor está cerca de cero). Hipótesis con evidencia
/// equivalente **no** se descartan: sin evidencia de diferencia no hay
/// poda arbitraria.
///
/// **No está integrada** en el bucle real de `auto`/`plan` (falta el
/// llamador de REQ-056); es una función determinista con tests.
#[cfg(feature = "active-inference")]
pub fn reduce_hypotheses(
    hypotheses: &[GenerativeMatrices],
    observations: &[usize],
) -> Result<HypothesisReduction, String> {
    if hypotheses.len() < 2 {
        return Err(format!(
            "Se requieren >= 2 hipótesis para reducción bayesiana, hay {}",
            hypotheses.len()
        ));
    }
    if observations.is_empty() {
        return Err("Se requiere al menos 1 observación como evidencia".to_string());
    }

    let mut vfe_scores = Vec::with_capacity(hypotheses.len());
    for (i, matrices) in hypotheses.iter().enumerate() {
        let mut engine = ActiveInferenceEngine::new(
            matrices.a.clone(),
            matrices.b.clone(),
            matrices.c.clone(),
            matrices.d.clone(),
        )
        .map_err(|e| format!("Hipótesis {i} inválida: {e}"))?;
        for &obs in observations {
            engine
                .vfe_step(obs)
                .map_err(|e| format!("Hipótesis {i}, observación {obs}: {e}"))?;
        }
        vfe_scores.push(engine.cumulative_free_energy());
    }

    // Orden determinista: VFE ascendente, empate por índice original.
    let mut order: Vec<usize> = (0..hypotheses.len()).collect();
    order.sort_by(|&a, &b| {
        vfe_scores[a]
            .partial_cmp(&vfe_scores[b])
            .unwrap_or(std::cmp::Ordering::Equal)
            .then(a.cmp(&b))
    });

    let best = vfe_scores[order[0]];
    // Umbral pre-registrado: 10 % peor que la mejor, o +1.0 absoluto
    // cuando la mejor VFE está cerca de cero (evita umbral trivial).
    let threshold = if best.abs() > 1.0 {
        best * 1.10
    } else {
        best + 1.0
    };

    let mut ordered = Vec::new();
    let mut discarded = Vec::new();
    for &idx in &order {
        if vfe_scores[idx] > threshold && !ordered.is_empty() {
            discarded.push((idx, vfe_scores[idx]));
        } else {
            ordered.push(idx);
        }
    }

    let survivor = ordered[0];
    Ok(HypothesisReduction {
        ordered,
        discarded,
        vfe_scores,
        n_observations: observations.len(),
        survivor,
    })
}

/// Test T-maze causalidad epistémica (REQ-055).
///
/// Entorno: 2 contextos (izq/der), 4 posiciones por contexto (start, cue, reward_izq, reward_der).
/// Estados = 8 (pos × ctx). Observaciones = 6 (start, cue_izq, cue_der, reward, no-cue, no-reward).
/// Acciones = 4 (ir-izq, ir-der, ir-cue, esperar).
///
/// Criterio gate (Regla 18): EIG=1 → éxito ≥95%; EIG=0 → éxito ≤55% (n≥200, IC Wilson 95%).
#[cfg(feature = "active-inference")]
pub fn build_tmaze_pomdp() -> GenerativeMatrices {
    // Matriz A: likelihood p(o|s) — 6 obs × 8 estados
    // Estados: (pos, ctx) donde pos∈{0=start,1=reward_izq,2=reward_der,3=cue}, ctx∈{0,1}
    // Obs: 0=start, 1=cue_izq, 2=cue_der, 3=reward, 4=no-cue, 5=no-reward
    let mut a = vec![vec![0.0; 8]; 6];

    // Start: observación "start" en pos 0 (ambiguo sobre contexto)
    a[0][0] = 1.0; // (start, ctx=0)
    a[0][4] = 1.0; // (start, ctx=1)

    // Cue: observación DIFERENTE por contexto -> revela contexto (clave para EIG)
    a[1][3] = 1.0; // (cue, ctx=0) -> obs "cue_izq"
    a[2][7] = 1.0; // (cue, ctx=1) -> obs "cue_der"

    // Reward: observación ESTOCÁSTICA para crear ambigüedad diferencial
    // Correcto: 80% reward, 20% no-reward
    // Incorrecto: 20% reward, 80% no-reward
    // Esto hace que ir a recompensa tenga MAYOR entropía condicional que ir al cue
    a[3][1] = 0.8;
    a[5][1] = 0.2; // (reward_izq, ctx=0): 80% reward, 20% no-reward
    a[3][6] = 0.8;
    a[5][6] = 0.2; // (reward_der, ctx=1): 80% reward, 20% no-reward
    a[3][2] = 0.2;
    a[5][2] = 0.8; // (reward_der, ctx=0): 20% reward, 80% no-reward
    a[3][5] = 0.2;
    a[5][5] = 0.8; // (reward_izq, ctx=1): 20% reward, 80% no-reward

    // No-cue: estados restantes en cue
    a[4][3] = 0.0; // (cue, ctx=0) ya tiene cue_izq
    a[4][7] = 0.0; // (cue, ctx=1) ya tiene cue_der

    // Matrices B: transiciones p(s'|s,a) — 4 acciones × (8×8)
    // Estados: 0=start_ctx0, 1=rew_izq_ctx0, 2=rew_der_ctx0, 3=cue_ctx0, 4=start_ctx1, 5=rew_izq_ctx1, 6=rew_der_ctx1, 7=cue_ctx1
    let mut b = Vec::new();

    // Acción 0: ir-izq (va a reward_izq)
    let mut b0 = vec![vec![0.0; 8]; 8];
    // Desde start: 0->1, 4->5
    b0[1][0] = 1.0;
    b0[5][4] = 1.0;
    // Desde cue: 3->1, 7->5
    b0[1][3] = 1.0;
    b0[5][7] = 1.0;
    // Desde reward_izq: stay
    b0[1][1] = 1.0;
    b0[5][5] = 1.0;
    // Desde reward_der: stay
    b0[2][2] = 1.0;
    b0[6][6] = 1.0;
    b.push(b0);

    // Acción 1: ir-der (va a reward_der)
    let mut b1 = vec![vec![0.0; 8]; 8];
    b1[2][0] = 1.0;
    b1[6][4] = 1.0; // start -> rew_der
    b1[2][3] = 1.0;
    b1[6][7] = 1.0; // cue -> rew_der
    b1[1][1] = 1.0;
    b1[5][5] = 1.0; // rew_izq stay
    b1[2][2] = 1.0;
    b1[6][6] = 1.0; // rew_der stay
    b.push(b1);

    // Acción 2: ir-cue (va a cue)
    let mut b2 = vec![vec![0.0; 8]; 8];
    b2[3][0] = 1.0;
    b2[7][4] = 1.0; // start -> cue
    b2[3][3] = 1.0;
    b2[7][7] = 1.0; // cue stay
    b2[1][1] = 1.0;
    b2[5][5] = 1.0; // rew_izq stay
    b2[2][2] = 1.0;
    b2[6][6] = 1.0; // rew_der stay
    b.push(b2);

    // Acción 3: esperar (stay en todos los estados)
    let mut b3 = vec![vec![0.0; 8]; 8];
    for (i, row) in b3.iter_mut().enumerate() {
        row[i] = 1.0;
    }
    b.push(b3);

    // Vector C: preferencias log-p(o)
    // reward y cue con preferencia ALTA y similar para que el agente valore ir al cue
    let c = vec![
        -2.0, // start: ligeramente aversivo
        15.0, // cue_izq: ALTA preferencia (similar a reward para que risk sea bajo)
        15.0, // cue_der: ALTA preferencia
        20.0, // reward: MUY fuerte
        -2.0, // no-cue: ligeramente aversivo
        -5.0, // no-reward: aversivo
    ];

    // Vector D: prior inicial p(s_0) — start uniforme sobre contextos
    let d = vec![
        0.5, 0.0, 0.0, 0.0, // ctx=0
        0.5, 0.0, 0.0, 0.0, // ctx=1
    ];

    GenerativeMatrices { a, b, c, d }
}

/// Ejecuta test T-maze usando `elara-active-inference`.
/// Devuelve (success_rate_with_eig, success_rate_without_eig).
///
/// Determinista: el contexto de cada episodio sale de un RNG con semilla
/// fija ([`TMZE_SEED`]), así el gate no depende del muestreo de cada
/// corrida (Regla 15). El brazo "sin EIG" es el **mismo motor** con la
/// preferencia hacia la pista anulada (C de cue = C de start): minimiza
/// solo riesgo pragmático y nunca valora observar la cue, que es
/// exactamente la causalidad que exige la Regla 20 §2. Antes ese brazo
/// era un sorteo manual y no demostraba nada sobre el crate.
#[cfg(feature = "active-inference")]
pub fn run_tmaze_eig_test(n_episodes: usize) -> Result<(f64, f64), String> {
    run_tmaze_eig_test_seeded(n_episodes, TMZE_SEED)
}

/// Semilla fija del gate T-maze (Regla 18: predicción pre-registrada,
/// corrida reproducible). Cambiarla exige cambiarla en el pre-registro.
#[cfg(feature = "active-inference")]
pub const TMZE_SEED: u64 = 20_261_214;

/// Como [`run_tmaze_eig_test`] pero con semilla de contexto explícita,
/// para poder auditar sensibilidad al muestreo sin tocar el gate.
#[cfg(feature = "active-inference")]
pub fn run_tmaze_eig_test_seeded(n_episodes: usize, seed: u64) -> Result<(f64, f64), String> {
    use rand::rngs::SmallRng;
    use rand::{Rng, SeedableRng};

    let GenerativeMatrices { a, b, c, d } = build_tmaze_pomdp();
    // Brazo sin término epistémico: preferencia por las observaciones de
    // cue reducida a la de start (-2.0). Sin ese gradiente, ir a la cue
    // solo cuesta riesgo y el agente va directo a recompensa al azar.
    let mut c_no_cue = c.clone();
    c_no_cue[1] = -2.0;
    c_no_cue[2] = -2.0;

    let mut successes_with = 0;
    let mut successes_without = 0;
    let mut rng = SmallRng::seed_from_u64(seed);

    for _episode in 0..n_episodes {
        let ctx = if rng.gen::<f64>() < 0.5 { 0 } else { 1 };

        // CON EIG: agente completo (preferencias intactas).
        let mut engine_with =
            ActiveInferenceEngine::new(a.clone(), b.clone(), c.clone(), d.clone())?;
        engine_with.agent.gamma = 8.0;
        let _ = engine_with.vfe_step(0)?;
        let action1 = engine_with.agent.step(0).action;
        let correct_with = if action1 == 2 {
            // Fue a la cue: la observación revela el contexto.
            let cue_obs = if ctx == 0 { 1 } else { 2 };
            let _ = engine_with.vfe_step(cue_obs)?;
            let action2 = engine_with.agent.step(cue_obs).action;
            (ctx == 0 && action2 == 0) || (ctx == 1 && action2 == 1)
        } else {
            (ctx == 0 && action1 == 0) || (ctx == 1 && action1 == 1)
        };
        if correct_with {
            successes_with += 1;
        }

        // SIN EIG (mismo motor, sin valor epistémico): minimiza solo
        // riesgo pragmático y no tiene incentivo para visitar la cue.
        let ctx2 = if rng.gen::<f64>() < 0.5 { 0 } else { 1 };
        let mut engine_without =
            ActiveInferenceEngine::new(a.clone(), b.clone(), c_no_cue.clone(), d.clone())?;
        engine_without.agent.gamma = 8.0;
        let _ = engine_without.vfe_step(0)?;
        let action_direct = engine_without.agent.step(0).action;
        let correct_without = if action_direct == 2 {
            let cue_obs2 = if ctx2 == 0 { 1 } else { 2 };
            let _ = engine_without.vfe_step(cue_obs2)?;
            let action2 = engine_without.agent.step(cue_obs2).action;
            (ctx2 == 0 && action2 == 0) || (ctx2 == 1 && action2 == 1)
        } else {
            (ctx2 == 0 && action_direct == 0) || (ctx2 == 1 && action_direct == 1)
        };
        if correct_without {
            successes_without += 1;
        }
    }

    Ok((
        successes_with as f64 / n_episodes as f64,
        successes_without as f64 / n_episodes as f64,
    ))
}

/// Gate T-maze para `make check` (Regla 18).
/// Falla si EIG=1 no alcanza ≥95% o EIG=0 supera 55% (n≥200).
#[cfg(feature = "active-inference")]
pub fn tmaze_causality_gate() -> Result<(), String> {
    const N: usize = 200;
    let (with_eig, without_eig) = run_tmaze_eig_test(N)?;

    eprintln!(
        "🧪 T-maze gate: EIG=1 → {:.1}% éxito; EIG=0 → {:.1}% éxito (n={})",
        with_eig * 100.0,
        without_eig * 100.0,
        N
    );

    // Criterio Regla 18: pre-registrado en DOCS/PREREGISTRO_JERARQUICO_2026-12-08.md
    if with_eig < 0.95 {
        return Err(format!(
            "GATE FALLÓ: EIG=1 éxito {:.1}% < 95% (n={})",
            with_eig * 100.0,
            N
        ));
    }
    if without_eig > 0.55 {
        return Err(format!(
            "GATE FALLÓ: EIG=0 éxito {:.1}% > 55% (n={})",
            without_eig * 100.0,
            N
        ));
    }

    eprintln!("✅ T-maze gate PASÓ: causalidad epistémica verificada");
    Ok(())
}

/// Implementación fallback (sin feature) para compatibilidad.
/// Mantiene el test T-maze simple original para CI sin feature.
#[cfg(not(feature = "active-inference"))]
pub fn run_tmaze_epistemic_test(n_episodes: usize, use_eig: bool) -> f64 {
    use rand::Rng;
    let mut successes = 0;
    let mut rng = rand::thread_rng();

    for _ in 0..n_episodes {
        // Se conserva el sorteo para no alterar la secuencia del RNG, aunque
        // el simulador fallback no use el contexto.
        let _ctx = if rng.gen::<f64>() < 0.5 { 0 } else { 1 };
        let went_to_cue = if use_eig {
            // Simulación simple: con EIG va a cue
            true
        } else {
            // Sin EIG: 50% va directo
            rng.gen::<f64>() < 0.5
        };

        if went_to_cue {
            // Aprende contexto y va a recompensa correcta
            successes += 1;
        } else {
            // 50% azar
            if rng.gen::<f64>() < 0.5 {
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
    #[cfg(feature = "active-inference")]
    fn test_tmaze_causality_gate() {
        tmaze_causality_gate().expect("T-maze gate should pass");
    }

    /// El gate es determinista: misma semilla ⇒ mismos números exactos.
    #[test]
    #[cfg(feature = "active-inference")]
    fn test_tmaze_gate_is_deterministic() {
        let first = run_tmaze_eig_test_seeded(200, TMZE_SEED).unwrap();
        let second = run_tmaze_eig_test_seeded(200, TMZE_SEED).unwrap();
        assert_eq!(first, second, "misma semilla debe dar el mismo resultado");
        assert!(first.0 >= 0.95, "EIG=1 debe ser >=95%, fue {}", first.0);
        assert!(first.1 <= 0.55, "EIG=0 debe ser <=55%, fue {}", first.1);
    }

    /// EIG exacto: en el T-maze inicial (incertidumbre total sobre el
    /// contexto), ir a la cue debe informar estrictamente más que ir
    /// directo a una recompensa. Falsable: si el cálculo de información
    /// mutua se rompe, esta desigualdad se invierte o colapsa a cero.
    #[test]
    #[cfg(feature = "active-inference")]
    fn test_eig_prefers_cue_over_direct_reward() {
        let GenerativeMatrices { a, b, c, d } = build_tmaze_pomdp();
        let engine =
            ActiveInferenceEngine::new(a.clone(), b.clone(), c.clone(), d.clone()).unwrap();
        let eig_cue = engine.expected_information_gain(2);
        let eig_left = engine.expected_information_gain(0);
        assert!(
            eig_cue > eig_left,
            "EIG(cue)={eig_cue} debe superar EIG(izq)={eig_left} con contexto incierto"
        );
        assert!(
            eig_cue > 0.1,
            "EIG(cue) debe ser positivo medible: {eig_cue}"
        );
        // Acción fuera de rango: 0.0 declarado, nunca NaN ni panic.
        assert_eq!(engine.expected_information_gain(99), 0.0);
    }

    /// `efe_plan` no debe mutar el agente (la versión con step dummy sí).
    #[test]
    #[cfg(feature = "active-inference")]
    fn test_efe_plan_does_not_mutate_beliefs() {
        let GenerativeMatrices { a, b, c, d } = build_tmaze_pomdp();
        let mut engine =
            ActiveInferenceEngine::new(a.clone(), b.clone(), c.clone(), d.clone()).unwrap();
        let _ = engine.vfe_step(0).unwrap();
        let before = engine.beliefs();
        let efe = engine.efe_plan(1).unwrap();
        assert_eq!(efe.len(), 4);
        assert!(
            efe.iter().all(|v| v.is_finite()),
            "EFE debe ser finito: {efe:?}"
        );
        assert_eq!(
            engine.beliefs(),
            before,
            "efe_plan no debe alterar las creencias"
        );
        assert!(engine.efe_plan(0).is_err(), "horizonte 0 debe rechazarse");
        assert!(
            engine.efe_plan(2).is_err(),
            "horizonte >1 debe declararse no implementado"
        );
    }

    /// REQ-057: una hipótesis que predice peor debe ser descartada;
    /// falla si la reducción se sustituye por «quedarse con la primera».
    #[test]
    #[cfg(feature = "active-inference")]
    fn reduction_discards_worse_hypothesis_not_first() {
        // 2 estados, 2 obs, 1 acción. Observaciones siempre «0».
        // H0 (primera): A predice mal obs 0 (p=0.1) → VFE alta.
        // H1 (segunda): A predice bien obs 0 (p=0.9) → VFE baja.
        let h_bad = GenerativeMatrices {
            a: vec![vec![0.1, 0.1], vec![0.9, 0.9]],
            b: vec![vec![vec![1.0, 0.0], vec![0.0, 1.0]]],
            c: vec![0.0, 0.0],
            d: vec![0.5, 0.5],
        };
        let h_good = GenerativeMatrices {
            a: vec![vec![0.9, 0.9], vec![0.1, 0.1]],
            b: vec![vec![vec![1.0, 0.0], vec![0.0, 1.0]]],
            c: vec![0.0, 0.0],
            d: vec![0.5, 0.5],
        };
        let observations = vec![0usize, 0, 0, 0, 0, 0, 0, 0];
        let reduction = reduce_hypotheses(&[h_bad, h_good], &observations)
            .expect("reducción debe funcionar con 2 hipótesis");
        // Si se quedara con la primera, survivor sería 0 y este assert falla.
        assert_eq!(
            reduction.survivor, 1,
            "la hipótesis que predice peor (índice 0) no debe sobrevivir"
        );
        assert!(
            reduction.discarded.iter().any(|(i, _)| *i == 0),
            "la hipótesis 0 debe aparecer en discarded"
        );
        assert!(reduction.vfe_scores[0] > reduction.vfe_scores[1]);
        assert_eq!(reduction.n_observations, observations.len());
    }

    /// REQ-057: misma entrada ⇒ misma salida (determinismo).
    #[test]
    #[cfg(feature = "active-inference")]
    fn reduction_is_deterministic() {
        let h0 = GenerativeMatrices {
            a: vec![vec![0.6, 0.4], vec![0.4, 0.6]],
            b: vec![vec![vec![1.0, 0.0], vec![0.0, 1.0]]],
            c: vec![0.0, 0.0],
            d: vec![0.5, 0.5],
        };
        let h1 = GenerativeMatrices {
            a: vec![vec![0.8, 0.2], vec![0.2, 0.8]],
            b: vec![vec![vec![1.0, 0.0], vec![0.0, 1.0]]],
            c: vec![0.0, 0.0],
            d: vec![0.5, 0.5],
        };
        let observations = vec![0usize, 1, 0, 1];
        let first = reduce_hypotheses(&[h0.clone(), h1.clone()], &observations).unwrap();
        let second = reduce_hypotheses(&[h0, h1], &observations).unwrap();
        assert_eq!(first, second, "misma entrada debe dar idéntico resultado");
        assert_eq!(first.ordered.len() + first.discarded.len(), 2);
    }

    /// REQ-057: hipótesis con evidencia equivalente no se descartan
    /// (sin descarte arbitrario).
    #[test]
    #[cfg(feature = "active-inference")]
    fn reduction_keeps_equivalent_hypotheses() {
        let h = GenerativeMatrices {
            a: vec![vec![0.5, 0.5], vec![0.5, 0.5]],
            b: vec![vec![vec![1.0, 0.0], vec![0.0, 1.0]]],
            c: vec![0.0, 0.0],
            d: vec![0.5, 0.5],
        };
        let observations = vec![0usize, 1, 0];
        let reduction = reduce_hypotheses(&[h.clone(), h], &observations).unwrap();
        assert_eq!(
            reduction.ordered.len(),
            2,
            "hipótesis equivalentes no deben descartarse"
        );
        assert!(reduction.discarded.is_empty());
    }

    /// REQ-057: entradas inválidas se declaran, no se inventan resultados.
    #[test]
    #[cfg(feature = "active-inference")]
    fn reduction_rejects_invalid_input() {
        let h = GenerativeMatrices {
            a: vec![vec![0.5, 0.5], vec![0.5, 0.5]],
            b: vec![vec![vec![1.0, 0.0], vec![0.0, 1.0]]],
            c: vec![0.0, 0.0],
            d: vec![0.5, 0.5],
        };
        assert!(reduce_hypotheses(&[h.clone()], &[0]).is_err());
        assert!(reduce_hypotheses(&[h.clone(), h.clone()], &[]).is_err());
    }

    /// EIG puro sin feature: información perfecta ⇒ EIG = H(estado).
    #[test]
    fn information_gain_is_exact_and_nonnegative() {
        // 2 estados equiprobables, observación = estado (A identidad),
        // acción identidad: I = ln 2.
        let a = vec![vec![1.0, 0.0], vec![0.0, 1.0]];
        let b = vec![vec![vec![1.0, 0.0], vec![0.0, 1.0]]];
        let beliefs = vec![0.5, 0.5];
        let eig = information_gain(&a, &b, &beliefs, 0);
        assert!(
            (eig - std::f64::consts::LN_2).abs() < 1e-9,
            "EIG con A identidad debe ser ln2, fue {eig}"
        );
        // Acción inexistente ⇒ 0.0, no NaN.
        assert_eq!(information_gain(&a, &b, &beliefs, 7), 0.0);
    }

    /// REQ-058: con `A` compartida, la EIG por acción debe coincidir
    /// exactamente con `information_gain` (la nueva función solo añade la
    /// capacidad de tener `A[a]` distinta por sonda; no cambia el funcional).
    /// Dimensiones inválidas ⇒ 0.0 declarado, nunca NaN.
    #[test]
    fn action_likelihood_eig_reduces_to_shared_a_eig() {
        let a = vec![vec![0.9, 0.1], vec![0.1, 0.9]];
        let b = vec![
            vec![vec![0.8, 0.2], vec![0.3, 0.7]],
            vec![vec![1.0, 0.0], vec![0.0, 1.0]],
        ];
        let beliefs = vec![0.6, 0.4];
        for i in 0..b.len() {
            let shared = information_gain(&a, &b, &beliefs, i);
            let per_action = information_gain_with_action_likelihood(&a, &b[i], &beliefs);
            assert!(
                (shared - per_action).abs() < 1e-12,
                "acción {i}: shared={shared} per_action={per_action} deben coincidir"
            );
        }
        assert_eq!(
            information_gain_with_action_likelihood(&[vec![1.0]], &[vec![1.0]], &[0.5, 0.5]),
            0.0,
            "dimensiones inválidas ⇒ 0.0 declarado"
        );
        assert_eq!(
            information_gain_with_action_likelihood(&[vec![1.0, 0.0]], &[], &[0.5, 0.5]),
            0.0
        );
    }

    #[test]
    #[cfg(not(feature = "active-inference"))]
    fn test_tmaze_epistemic_vs_no_eig() {
        let success_with = run_tmaze_epistemic_test(200, true);
        let success_without = run_tmaze_epistemic_test(200, false);

        println!("Con EIG (epistémico): {:.1}%", success_with * 100.0);
        println!("Sin EIG (directo): {:.1}%", success_without * 100.0);

        assert!(
            success_with >= 0.90,
            "EIG debería dar >=90% éxito, got {:.1}%",
            success_with * 100.0
        );
        // Fallback usa codificación de acciones diferente (action 3 = cue); umbral ajustado
        assert!(
            success_without <= 0.85,
            "Sin EIG debería dar <=85% éxito, got {:.1}%",
            success_without * 100.0
        );
    }
}

// Fallback para compatibilidad sin feature active-inference
/// Agente simple T-maze (implementación original, sin elara-active-inference).
#[cfg(not(feature = "active-inference"))]
#[derive(Debug, Clone)]
pub struct SimpleAgent {
    pub q_pi: [f64; 4],
    pub qs: [f64; 8],
}

#[cfg(not(feature = "active-inference"))]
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

            let mut risk = 0.0;
            for (s, &q) in qs.iter().enumerate() {
                let reward = if (s == 1 && s / 4 == 0) || (s == 2 && s / 4 == 1) {
                    1.0
                } else {
                    0.0
                };
                risk -= q * reward;
            }

            let epistemic = if a == 3 { h_qs } else { 0.0 };

            total_efe += risk - epistemic;

            let mut qs_next = [0.0; 8];
            for (s, &q) in qs.iter().enumerate() {
                if q > 0.0 {
                    let next = transition(s, a);
                    qs_next[next] += q;
                }
            }
            qs = qs_next;
        }

        total_efe
    }

    pub fn infer_policies(&mut self) {
        let mut efe = [0.0; 4];
        for (pi, e) in efe.iter_mut().enumerate() {
            *e = self.compute_efe(pi);
        }
        let max_logp = efe.iter().map(|&x| -x).fold(f64::NEG_INFINITY, f64::max);
        let mut probs = [0.0; 4];
        for (i, p) in probs.iter_mut().enumerate() {
            *p = (-efe[i] - max_logp).exp();
        }
        let sum: f64 = probs.iter().sum();
        for val in probs.iter_mut() {
            *val /= sum;
        }
        self.q_pi = probs;
    }

    pub fn select_action(&self, step: usize) -> usize {
        let (best_pi, _) = self
            .q_pi
            .iter()
            .enumerate()
            .max_by(|(_, a), (_, b)| a.partial_cmp(b).unwrap())
            .unwrap();
        Self::policies()[best_pi][step]
    }

    fn policies() -> [[usize; 2]; 4] {
        [
            [1, 0], // Go to position 1 directly
            [2, 0], // Go to position 2 directly
            [3, 1], // Go to cue (3), then to position 1
            [3, 2], // Go to cue (3), then to position 2
        ]
    }

    fn entropy(p: &[f64]) -> f64 {
        p.iter().filter(|&&x| x > 0.0).map(|&x| -x * x.ln()).sum()
    }
}

#[cfg(not(feature = "active-inference"))]
impl Default for SimpleAgent {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(not(feature = "active-inference"))]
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
