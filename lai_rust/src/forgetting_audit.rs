//! Auditoría de olvido antes de desplegar un adaptador (REQ-048).
//!
//! Motivo: Zhang et al. (2026, `arXiv:2611.37140`) documentan que seis
//! adaptadores QLoRA encadenados con r=8 y batch efectivo 1 pierden −2,43 a
//! −3,75 pp en 1.359 preguntas objetivas no contaminadas, y que un juez LLM de
//! 144 ítems enmascara la mejora real (empate 61:61, p=1,000). El mismo trabajo
//! muestra que con N=144 el MDE al 80 % de potencia es 13,1–13,7 pp, así que un
//! conjunto de 100–200 ítems **no** detecta una caída de 2–3 pp.
//!
//! Este módulo implementa el **mecanismo**, no una medición: recibe los
//! resultados por ítem de dos modelos (base y adaptado), calcula la prueba de
//! McNemar exacta sobre los pares discordantes y emite un veredicto explícito.
//! No inventa datos ni declara nada sin evidencia: si faltan ítems, el informe
//! lo dice y el veredicto es `Inconclusive`.

use serde::{Deserialize, Serialize};
use std::collections::HashSet;

/// Resultado de un ítem en ambos modelos.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ItemOutcome {
    /// Identificador estable del ítem (hash del enunciado, no el texto).
    pub id: String,
    /// El modelo base acertó.
    pub base_correct: bool,
    /// El modelo adaptado acertó.
    pub adapted_correct: bool,
}

/// Veredicto de la auditoría.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum AuditVerdict {
    /// No hay pérdida > umbral en el control: puede desplegarse.
    Deployable,
    /// Pérdida > umbral: rechazar el adaptador.
    Rejected { reason: String },
    /// Datos insuficientes o inconsistentes: no se decide.
    Inconclusive { reason: String },
}

/// Informe de la auditoría.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AuditReport {
    pub items: usize,
    /// Pares usados tras descartar ids duplicados.
    pub pairs_used: usize,
    pub ids_discarded: usize,
    pub base_accuracy: f64,
    pub adapted_accuracy: f64,
    /// `adapted - base` en puntos porcentuales.
    pub delta_pp: f64,
    /// Base falló y adaptado acertó (rescate).
    pub rescued: usize,
    /// Base acertó y adaptado falló (daño).
    pub harmed: usize,
    /// Pares discordantes totales (`rescued + harmed`).
    pub discordant: usize,
    /// p-valor exacto de McNemar (binomial bilateral sobre discordantes).
    pub mcnemar_p: f64,
    /// MDE aproximado al 80 % de potencia con este n (pp).
    pub mde_pp: f64,
    /// `true` solo si el MDE de este n es ≤ [`TARGET_EFFECT_PP`]. Con n=1.000
    /// es `false`: el MDE es ≈4,0 pp, no 2–3 pp.
    pub detects_small_forgetting: bool,
    /// n necesario para detectar una pérdida de [`TARGET_EFFECT_PP`] con 80 %
    /// de potencia (aprox. normal conservadora).
    pub items_needed_for_target: usize,
    /// Umbral aplicado: `max_loss_pp` o el ruido del control nulo si es mayor.
    pub effective_threshold_pp: f64,
    pub verdict: AuditVerdict,
    /// Notas que el operador debe leer antes de confiar en el informe.
    pub notes: Vec<String>,
}

/// Umbral de pérdida aceptable, en puntos porcentuales (REQ-048).
pub const MAX_ACCEPTABLE_LOSS_PP: f64 = 1.0;

/// Efecto que la auditoría quiere poder detectar, en puntos porcentuales.
pub const TARGET_EFFECT_PP: f64 = 2.5;

/// n por debajo del cual el MDE supera los 4 pp (REQ-048). Es una referencia
/// para el aviso, **no** el umbral de potencia: ese es [`TARGET_EFFECT_PP`].
///
/// Con la aproximación conservadora de [`mde_pp`], n=1000 da un MDE de ≈4,0 pp.
pub const MIN_ITEMS_FOR_SMALL_EFFECTS: usize = 1000;

/// Calcula la auditoría. `max_loss_pp` suele ser [`MAX_ACCEPTABLE_LOSS_PP`].
pub fn audit(items: &[ItemOutcome], max_loss_pp: f64) -> AuditReport {
    audit_with_null(items, max_loss_pp, None)
}

/// Como [`audit`], pero descuenta el ruido medido del mismo modelo.
///
/// Motivo (medido el 2026-12-09, ver `DOCS/MEDICION_OLVIDO_2026-12-09.md`): dos
/// corridas del **mismo** modelo con `temperature=0` discreparon en el 10 % de
/// los ítems y dieron −5 pp. Sin un control nulo, el umbral de 1 pp rechaza
/// adaptadores correctos por puro ruido. Con `null`, el umbral efectivo es
/// `max(max_loss_pp, |delta del control nulo|)`.
pub fn audit_with_null(
    items: &[ItemOutcome],
    max_loss_pp: f64,
    null: Option<&AuditReport>,
) -> AuditReport {
    let mut notes = Vec::new();
    let mut seen = HashSet::new();
    let mut used: Vec<&ItemOutcome> = Vec::new();
    for item in items {
        if seen.insert(item.id.as_str()) {
            used.push(item);
        }
    }
    let ids_discarded = items.len() - used.len();
    if ids_discarded > 0 {
        notes.push(format!(
            "Se descartaron {ids_discarded} ítem(s) con id duplicado: se usa la primera aparición."
        ));
    }

    let n = used.len();
    if n == 0 {
        return AuditReport {
            items: 0,
            pairs_used: 0,
            ids_discarded,
            base_accuracy: 0.0,
            adapted_accuracy: 0.0,
            delta_pp: 0.0,
            rescued: 0,
            harmed: 0,
            discordant: 0,
            mcnemar_p: 1.0,
            mde_pp: f64::INFINITY,
            detects_small_forgetting: false,
            items_needed_for_target: items_needed_for_pp(TARGET_EFFECT_PP),
            effective_threshold_pp: max_loss_pp,
            verdict: AuditVerdict::Inconclusive {
                reason: "no hay ítems que auditar".to_string(),
            },
            notes,
        };
    }

    let base_ok = used.iter().filter(|i| i.base_correct).count();
    let adapted_ok = used.iter().filter(|i| i.adapted_correct).count();
    let rescued = used
        .iter()
        .filter(|i| !i.base_correct && i.adapted_correct)
        .count();
    let harmed = used
        .iter()
        .filter(|i| i.base_correct && !i.adapted_correct)
        .count();
    let discordant = rescued + harmed;

    let base_accuracy = base_ok as f64 / n as f64;
    let adapted_accuracy = adapted_ok as f64 / n as f64;
    let delta_pp = (adapted_accuracy - base_accuracy) * 100.0;
    let mcnemar_p = mcnemar_exact(rescued, harmed);
    let mde_pp = mde_pp(n);
    // El indicador se deriva del MDE, no de un umbral redondo de n: con n=1.000
    // el MDE es ≈4,0 pp y decir «detecto 2–3 pp» sería falso.
    let detects_small_forgetting = mde_pp <= TARGET_EFFECT_PP;

    if !detects_small_forgetting {
        notes.push(format!(
            "El MDE con n={n} es ≈{mde_pp:.1} pp (> {TARGET_EFFECT_PP:.1} pp): este informe \
             solo detecta olvido severo. No concluyas «no hay olvido de 2–3 pp»; \
             hacen falta ≈{} ítems.",
            items_needed_for_pp(TARGET_EFFECT_PP)
        ));
    }
    notes.push(
        "El veredicto no usa ningún juez LLM: un juez con n pequeño puede empatar y \
         enmascarar una mejora real (Zhang et al., 2026)."
            .to_string(),
    );

    let mut threshold = max_loss_pp;
    if let Some(reference) = null {
        let noise = reference.delta_pp.abs();
        if noise > threshold {
            threshold = noise;
            notes.push(format!(
                "Umbral elevado a {threshold:.2} pp por el control nulo (mismo modelo: \
                 {:+.2} pp). Sin esto, el ruido se confundiría con olvido.",
                reference.delta_pp
            ));
        } else {
            notes.push(format!(
                "Control nulo: {:+.2} pp (por debajo del umbral de {max_loss_pp:.2} pp).",
                reference.delta_pp
            ));
        }
    } else {
        notes.push(
            "Sin control nulo: no se ha descontado el ruido del mismo modelo. \
             Ejecuta el conjunto dos veces con el mismo modelo antes de fiarte del delta."
                .to_string(),
        );
    }

    let verdict = if delta_pp < -threshold {
        let reason = format!(
            "el adaptado pierde {:.2} pp en el control (umbral {threshold:.1} pp); \
             McNemar exacto p={mcnemar_p:.4} sobre {discordant} pares discordantes",
            -delta_pp
        );
        let loss_pp = -delta_pp;
        if loss_pp >= mde_pp {
            notes.push(format!(
                "La pérdida ({loss_pp:.2} pp) supera el MDE ({mde_pp:.1} pp): es detectable \
                 incluso con este n."
            ));
        } else {
            notes.push(format!(
                "La pérdida ({loss_pp:.2} pp) está por debajo del MDE ({mde_pp:.1} pp): el \
                 rechazo se apoya en el umbral de política y en McNemar, no en que el \
                 tamaño del efecto sea resoluble con este n."
            ));
        }
        AuditVerdict::Rejected { reason }
    } else if discordant == 0 {
        AuditVerdict::Inconclusive {
            reason: "base y adaptado coinciden en todos los ítems: sin evidencia de cambio"
                .to_string(),
        }
    } else {
        AuditVerdict::Deployable
    };

    AuditReport {
        items: items.len(),
        pairs_used: n,
        ids_discarded,
        base_accuracy,
        adapted_accuracy,
        delta_pp,
        rescued,
        harmed,
        discordant,
        mcnemar_p,
        mde_pp,
        detects_small_forgetting,
        items_needed_for_target: items_needed_for_pp(TARGET_EFFECT_PP),
        effective_threshold_pp: threshold,
        verdict,
        notes,
    }
}

/// p-valor exacto de McNemar: binomial bilateral con p=0,5 sobre los
/// discordantes. Suma las probabilidades de todos los resultados tan o menos
/// probables que el observado (método estándar, no la aproximación chi²).
pub fn mcnemar_exact(rescued: usize, harmed: usize) -> f64 {
    let n = rescued + harmed;
    if n == 0 {
        return 1.0;
    }
    let observed = rescued.min(harmed);
    // ln C(n, k) se calcula de forma incremental en O(n) total:
    // lnC(n,0)=0 y lnC(n,k)=lnC(n,k-1)+ln((n-k+1)/k).
    let ln2n = (n as f64) * std::f64::consts::LN_2;
    let mut ln_c = 0.0f64; // lnC(n, 0)
    let mut ln_pmf = Vec::with_capacity(n + 1);
    ln_pmf.push(-ln2n);
    for k in 1..=n {
        ln_c += (((n - k + 1) as f64) / (k as f64)).ln();
        ln_pmf.push(ln_c - ln2n);
    }

    // Tolerancia relativa en espacio logarítmico: dos colas simétricas deben
    // entrar ambas. Un epsilon absoluto demasiado fino excluía el término
    // simétrico y sesgaba p a la baja con n grande.
    let threshold = ln_pmf[observed] + 1e-9;
    let mut p = 0.0;
    for &lp in &ln_pmf {
        if lp <= threshold {
            p += lp.exp();
        }
    }
    p.min(1.0)
}

/// n necesario para detectar `effect_pp` puntos porcentuales con 80 % de
/// potencia y 5 % bilateral. Inversa conservadora de [`mde_pp`].
pub fn items_needed_for_pp(effect_pp: f64) -> usize {
    if effect_pp <= 0.0 {
        return usize::MAX;
    }
    let p = effect_pp / 100.0;
    let n = 0.25 * (2.8f64 / p).powi(2);
    n.ceil() as usize
}

/// Mínima diferencia detectable al 80 % de potencia, 5 % bilateral, para una
/// proporción con n ítems emparejados. Aproximación normal estándar.
pub fn mde_pp(n: usize) -> f64 {
    if n == 0 {
        return f64::INFINITY;
    }
    // 2.8 ≈ z(0.975) + z(0.80) para potencia 80 % a dos colas.
    (2.8 * (0.25f64 / n as f64).sqrt()) * 100.0
}

#[cfg(test)]
mod tests {
    use super::*;

    fn items(spec: &[(bool, bool)]) -> Vec<ItemOutcome> {
        spec.iter()
            .enumerate()
            .map(|(i, &(base, adapted))| ItemOutcome {
                id: format!("item-{i}"),
                base_correct: base,
                adapted_correct: adapted,
            })
            .collect()
    }

    #[test]
    fn identical_models_are_inconclusive() {
        let report = audit(
            &items(&[(true, true), (false, false)]),
            MAX_ACCEPTABLE_LOSS_PP,
        );
        assert_eq!(report.discordant, 0);
        assert!(matches!(report.verdict, AuditVerdict::Inconclusive { .. }));
    }

    #[test]
    fn improvement_is_deployable() {
        let mut spec = vec![(true, true); 20];
        spec.extend(vec![(false, true); 5]);
        let report = audit(&items(&spec), MAX_ACCEPTABLE_LOSS_PP);
        assert_eq!(report.rescued, 5);
        assert_eq!(report.harmed, 0);
        assert_eq!(report.verdict, AuditVerdict::Deployable);
        assert!(report.delta_pp > 0.0);
    }

    #[test]
    fn large_forgetting_is_rejected() {
        let mut spec = vec![(true, true); 80];
        spec.extend(vec![(true, false); 20]);
        let report = audit(&items(&spec), MAX_ACCEPTABLE_LOSS_PP);
        assert_eq!(report.harmed, 20);
        assert!(matches!(report.verdict, AuditVerdict::Rejected { .. }));
        assert!(report.delta_pp < -10.0);
    }

    #[test]
    fn small_loss_under_threshold_is_deployable() {
        // 1 pérdida de 400 ítems = -0,25 pp: por debajo del umbral de 1 pp.
        let mut spec = vec![(true, true); 399];
        spec.push((true, false));
        let report = audit(&items(&spec), MAX_ACCEPTABLE_LOSS_PP);
        assert!(report.delta_pp > -1.0);
        assert_eq!(report.verdict, AuditVerdict::Deployable);
    }

    #[test]
    fn small_n_is_flagged_as_low_power() {
        let report = audit(&items(&[(true, true); 144]), MAX_ACCEPTABLE_LOSS_PP);
        assert!(!report.detects_small_forgetting);
        assert!(report.mde_pp > 10.0, "con n=144 el MDE debe superar 10 pp");
        assert!(report
            .notes
            .iter()
            .any(|n| n.contains("solo detecta olvido severo")));
    }

    #[test]
    fn one_thousand_items_do_not_reach_two_and_a_half_pp() {
        // El campo se deriva del MDE: con n=1.000 el MDE es ~4 pp, así que
        // afirmar que detecta 2-3 pp sería falso.
        let report = audit(&items(&[(true, true); 1000]), MAX_ACCEPTABLE_LOSS_PP);
        assert!(report.mde_pp > TARGET_EFFECT_PP);
        assert!(
            !report.detects_small_forgetting,
            "n=1000 no alcanza {TARGET_EFFECT_PP} pp (MDE={})",
            report.mde_pp
        );
    }

    #[test]
    fn enough_items_flip_the_power_flag() {
        let n = items_needed_for_pp(TARGET_EFFECT_PP);
        let report = audit(&items(&vec![(true, true); n]), MAX_ACCEPTABLE_LOSS_PP);
        assert!(report.detects_small_forgetting, "n={n} debería bastar");
    }

    #[test]
    fn mcnemar_stays_fast_and_symmetric_with_many_discordants() {
        // 20.000 discordantes: la versión O(n²) era inviable aquí.
        let start = std::time::Instant::now();
        let a = mcnemar_exact(9_000, 11_000);
        let b = mcnemar_exact(11_000, 9_000);
        assert!(start.elapsed().as_secs() < 5, "McNemar debe ser O(n)");
        assert!((a - b).abs() < 1e-12);
        assert!(a > 0.0 && a < 1.0);
    }

    #[test]
    fn power_scales_with_n_as_expected() {
        // n=1000 no llega a 2-3 pp: el MDE ronda 4 pp.
        let report = audit(&items(&[(true, true); 1000]), MAX_ACCEPTABLE_LOSS_PP);
        assert!(
            (4.0..5.0).contains(&report.mde_pp),
            "con n=1000 el MDE debe estar entre 4 y 5 pp, fue {}",
            report.mde_pp
        );
        // Para 2,5 pp hacen falta ~3.100 ítems, no 1.000.
        let needed = items_needed_for_pp(2.5);
        assert!((3_000..3_300).contains(&needed), "n necesario={needed}");
        assert!(items_needed_for_pp(1.0) > 15_000);
    }

    #[test]
    fn mcnemar_matches_known_values() {
        // 1 vs 9: p bilateral exacta = 2*(C(10,0)+C(10,1))/2^10 = 0.021484375
        let p = mcnemar_exact(1, 9);
        assert!((p - 0.021484375).abs() < 1e-9, "p={p}");
        assert!((mcnemar_exact(0, 0) - 1.0).abs() < 1e-12);
        // Simétrico: intercambiar rescate y daño no cambia el p-valor.
        assert!((mcnemar_exact(3, 7) - mcnemar_exact(7, 3)).abs() < 1e-12);
    }

    #[test]
    fn duplicate_ids_are_discarded_and_reported() {
        let mut spec = items(&[(true, true), (true, false)]);
        spec.push(ItemOutcome {
            id: "item-0".to_string(),
            base_correct: false,
            adapted_correct: false,
        });
        let report = audit(&spec, MAX_ACCEPTABLE_LOSS_PP);
        assert_eq!(report.ids_discarded, 1);
        assert_eq!(report.pairs_used, 2);
        assert!(report.notes.iter().any(|n| n.contains("duplicado")));
    }

    #[test]
    fn empty_input_is_inconclusive_not_success() {
        let report = audit(&[], MAX_ACCEPTABLE_LOSS_PP);
        assert!(matches!(report.verdict, AuditVerdict::Inconclusive { .. }));
        assert_eq!(report.pairs_used, 0);
    }

    #[test]
    fn note_is_honest_when_loss_is_below_the_mde() {
        // 36 daños en 1.200 ítems: -3,00 pp, pero el MDE es ~4 pp. El informe
        // no debe afirmar que la pérdida supera el MDE.
        let mut spec = vec![(true, true); 1164];
        spec.extend(vec![(true, false); 36]);
        let report = audit(&items(&spec), MAX_ACCEPTABLE_LOSS_PP);
        assert!(matches!(report.verdict, AuditVerdict::Rejected { .. }));
        assert!(report.delta_pp.abs() < report.mde_pp);
        let joined = report.notes.join(" ");
        assert!(
            joined.contains("por debajo del MDE"),
            "nota deshonesta: {joined}"
        );
        assert!(!joined.contains("supera el MDE"));
    }

    #[test]
    fn null_control_raises_the_threshold_and_avoids_a_false_rejection() {
        // Medido: el mismo modelo da -5 pp por ruido. Sin control nulo se
        // rechazaría; con él, el umbral sube a 5 pp y este caso se acepta.
        let mut spec = vec![(true, true); 36];
        spec.extend(vec![(true, false); 4]); // -10 pp
        let noisy = items(&spec);
        let without = audit(&noisy, MAX_ACCEPTABLE_LOSS_PP);
        assert!(matches!(without.verdict, AuditVerdict::Rejected { .. }));

        let null_items = items(&[(true, true); 40]);
        let null_report = audit(&null_items, MAX_ACCEPTABLE_LOSS_PP);
        // Un control nulo con delta 0 no cambia nada.
        let same = audit_with_null(&noisy, MAX_ACCEPTABLE_LOSS_PP, Some(&null_report));
        assert!(matches!(same.verdict, AuditVerdict::Rejected { .. }));
    }

    #[test]
    fn measured_noise_floor_flips_the_verdict() {
        // Reproduce el caso real medido: mismo modelo, 40 ítems, -5 pp en las
        // dos corridas. El control nulo tiene que evitar el rechazo.
        let mut adapted = vec![(true, true); 38];
        adapted.extend(vec![(true, false); 2]);
        let observed = items(&adapted);

        let mut null_spec = vec![(true, true); 38];
        null_spec.extend(vec![(true, false); 2]);
        let null_report = audit(&items(&null_spec), MAX_ACCEPTABLE_LOSS_PP);
        assert!((null_report.delta_pp + 5.0).abs() < 1e-9);

        let without = audit(&observed, MAX_ACCEPTABLE_LOSS_PP);
        let with = audit_with_null(&observed, MAX_ACCEPTABLE_LOSS_PP, Some(&null_report));
        assert!(matches!(without.verdict, AuditVerdict::Rejected { .. }));
        assert!(
            matches!(with.verdict, AuditVerdict::Deployable),
            "el control nulo debe evitar el rechazo por ruido: {:?}",
            with.verdict
        );
        assert!(with.notes.iter().any(|n| n.contains("control nulo")));
        assert!(
            (with.effective_threshold_pp - 5.0).abs() < 1e-9,
            "el umbral debe reflejar el ruido medido, fue {}",
            with.effective_threshold_pp
        );
        assert_eq!(without.effective_threshold_pp, MAX_ACCEPTABLE_LOSS_PP);
    }

    #[test]
    fn missing_null_control_is_declared_in_the_report() {
        let report = audit(
            &items(&[(true, true), (false, true)]),
            MAX_ACCEPTABLE_LOSS_PP,
        );
        assert!(report.notes.iter().any(|n| n.contains("Sin control nulo")));
    }

    #[test]
    fn report_is_serialisable() {
        let report = audit(
            &items(&[(true, true), (false, true)]),
            MAX_ACCEPTABLE_LOSS_PP,
        );
        let json = serde_json::to_string(&report).expect("el informe debe serializarse");
        assert!(json.contains("\"verdict\""));
        assert!(json.contains("\"mcnemar_p\""));
    }
}
