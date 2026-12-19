//! Batería real de TLA+/TLC con `TlaPlusVerifier` (categoría 18; Reglas 15, 17, 18).
//!
//! 5 especificaciones TLA+ válidas y 5 con invariante violada (cada `.tla` con
//! su `.cfg`), más un artefacto malformado que nunca puede ser `Safe`.
//! Requiere Java 17 + `~/.lai/tools/tla2tools.jar` (o `LAI_TLC_JAR`):
//! `cargo test --test tlc_real_battery -- --ignored --nocapture`.

use lai::contracts::ExternalVerdict;
use lai::external_verifiers::{ExternalVerifier, TlaPlusVerifier};
use std::time::Instant;

#[derive(Clone, Copy)]
struct TlcCase {
    name: &'static str,
    tla: &'static str,
    cfg: &'static str,
    valid: bool,
}

fn tlc_cases() -> Vec<TlcCase> {
    vec![
        TlcCase {
            name: "counter_safe",
            tla: r#"---- MODULE tlc_counter_safe ----
EXTENDS Integers
VARIABLE x
Init == x = 0
Next == x' = IF x < 3 THEN x + 1 ELSE x
Spec == Init /\ [][Next]_x
Inv == x >= 0 /\ x <= 3
====
"#,
            cfg: "SPECIFICATION Spec\nINVARIANT Inv\n",
            valid: true,
        },
        TlcCase {
            name: "bool_safe",
            tla: r#"---- MODULE tlc_bool_safe ----
EXTENDS Integers
VARIABLE b
Init == b = FALSE
Next == b' = ~b
Spec == Init /\ [][Next]_b
Inv == b \in BOOLEAN
====
"#,
            cfg: "SPECIFICATION Spec\nINVARIANT Inv\n",
            valid: true,
        },
        TlcCase {
            name: "pair_safe",
            tla: r#"---- MODULE tlc_pair_safe ----
EXTENDS Integers
VARIABLES a, b
Init == a = 0 /\ b = 0
Next == (a' = IF a < 2 THEN a + 1 ELSE a) /\ (b' = IF b < 2 THEN b + 1 ELSE b)
vars == <<a, b>>
Spec == Init /\ [][Next]_vars
Inv == a >= 0 /\ a <= 2 /\ b >= 0 /\ b <= 2
====
"#,
            cfg: "SPECIFICATION Spec\nINVARIANT Inv\n",
            valid: true,
        },
        TlcCase {
            name: "cycle_safe",
            tla: r#"---- MODULE tlc_cycle_safe ----
EXTENDS Integers
VARIABLE s
Init == s = 0
Next == s' = IF s < 2 THEN s + 1 ELSE 0
Spec == Init /\ [][Next]_s
Inv == s >= 0 /\ s <= 2
====
"#,
            cfg: "SPECIFICATION Spec\nINVARIANT Inv\n",
            valid: true,
        },
        TlcCase {
            name: "flag_safe",
            tla: r#"---- MODULE tlc_flag_safe ----
EXTENDS Integers
VARIABLE flag
Init == flag = 0
Next == flag' = IF flag = 0 THEN 1 ELSE 0
Spec == Init /\ [][Next]_flag
Inv == flag = 0 \/ flag = 1
====
"#,
            cfg: "SPECIFICATION Spec\nINVARIANT Inv\n",
            valid: true,
        },
        TlcCase {
            name: "counter_bad",
            tla: r#"---- MODULE tlc_counter_bad ----
EXTENDS Integers
VARIABLE x
Init == x = 0
Next == x' = IF x < 3 THEN x + 1 ELSE x
Spec == Init /\ [][Next]_x
Inv == x < 3
====
"#,
            cfg: "SPECIFICATION Spec\nINVARIANT Inv\n",
            valid: false,
        },
        TlcCase {
            name: "bool_bad",
            tla: r#"---- MODULE tlc_bool_bad ----
EXTENDS Integers
VARIABLE b
Init == b = FALSE
Next == b' = ~b
Spec == Init /\ [][Next]_b
Inv == b = FALSE
====
"#,
            cfg: "SPECIFICATION Spec\nINVARIANT Inv\n",
            valid: false,
        },
        TlcCase {
            name: "pair_bound_bad",
            tla: r#"---- MODULE tlc_pair_bound_bad ----
EXTENDS Integers
VARIABLES a, b
Init == a = 0 /\ b = 0
Next == (a' = IF a < 2 THEN a + 1 ELSE a) /\ (b' = IF b < 2 THEN b + 1 ELSE b)
vars == <<a, b>>
Spec == Init /\ [][Next]_vars
Inv == a + b <= 2
====
"#,
            cfg: "SPECIFICATION Spec\nINVARIANT Inv\n",
            valid: false,
        },
        TlcCase {
            name: "cycle_bad",
            tla: r#"---- MODULE tlc_cycle_bad ----
EXTENDS Integers
VARIABLE s
Init == s = 0
Next == s' = IF s < 2 THEN s + 1 ELSE 0
Spec == Init /\ [][Next]_s
Inv == s < 2
====
"#,
            cfg: "SPECIFICATION Spec\nINVARIANT Inv\n",
            valid: false,
        },
        TlcCase {
            name: "flag_bad",
            tla: r#"---- MODULE tlc_flag_bad ----
EXTENDS Integers
VARIABLE flag
Init == flag = 0
Next == flag' = IF flag = 0 THEN 1 ELSE 0
Spec == Init /\ [][Next]_flag
Inv == flag = 0
====
"#,
            cfg: "SPECIFICATION Spec\nINVARIANT Inv\n",
            valid: false,
        },
    ]
}

fn verdict_name(verdict: &ExternalVerdict) -> &'static str {
    match verdict {
        ExternalVerdict::Safe => "safe",
        ExternalVerdict::Unsafe => "unsafe",
        ExternalVerdict::Timeout => "timeout",
        ExternalVerdict::Unknown => "unknown",
    }
}

#[test]
fn tlc_cases_are_balanced_and_well_formed() {
    let cases = tlc_cases();
    assert_eq!(cases.len(), 10);
    assert_eq!(cases.iter().filter(|c| c.valid).count(), 5);
    assert_eq!(cases.iter().filter(|c| !c.valid).count(), 5);
    for case in &cases {
        assert!(
            case.tla.contains(&format!("MODULE tlc_{} ----", case.name)),
            "{}: nombre de módulo no coincide con el archivo",
            case.name
        );
        assert!(
            case.tla.trim_end().ends_with("===="),
            "{}: falta ====",
            case.name
        );
        assert!(case.cfg.contains("SPECIFICATION Spec"), "{}", case.name);
        assert!(case.cfg.contains("INVARIANT Inv"), "{}", case.name);
    }
}

#[test]
#[ignore = "requiere TLC real (Java + ~/.lai/tools/tla2tools.jar): cargo test --test tlc_real_battery -- --ignored --nocapture"]
fn real_tlc_battery_measures_false_reject_and_cost() {
    let verifier = TlaPlusVerifier;
    assert!(
        verifier.is_available(),
        "TLC debe estar disponible (java + ~/.lai/tools/tla2tools.jar o LAI_TLC_JAR)"
    );
    let cases = tlc_cases();
    let dir = tempfile::tempdir().expect("tempdir");
    let mut durations: Vec<u64> = Vec::new();
    let mut false_rejects = 0usize;
    let mut false_accepts = 0usize;
    let mut errors = 0usize;

    for case in &cases {
        let stem = format!("tlc_{}", case.name);
        let path = dir.path().join(format!("{stem}.tla"));
        let cfg = dir.path().join(format!("{stem}.cfg"));
        std::fs::write(&path, case.tla).expect("escribir .tla");
        std::fs::write(&cfg, case.cfg).expect("escribir .cfg");
        let start = Instant::now();
        let outcome = verifier.verify(&path, 60);
        let wall_ms = start.elapsed().as_millis() as u64;
        durations.push(wall_ms);
        match outcome {
            Ok(result) => {
                let is_safe = matches!(&result.verdict, ExternalVerdict::Safe);
                if case.valid && !is_safe {
                    false_rejects += 1;
                }
                if !case.valid && is_safe {
                    false_accepts += 1;
                }
                println!(
                    "TLC case {} valid={} verdict={} wall_ms={} exit={:?}",
                    case.name,
                    case.valid,
                    verdict_name(&result.verdict),
                    wall_ms,
                    result.exit_code
                );
            }
            Err(error) => {
                errors += 1;
                if case.valid {
                    false_rejects += 1;
                }
                println!(
                    "TLC case {} valid={} ERROR wall_ms={} error={error}",
                    case.name, case.valid, wall_ms
                );
            }
        }
    }

    // Malformado: nunca puede ser Safe.
    let malformed_path = dir.path().join("tlc_malformed.tla");
    std::fs::write(
        &malformed_path,
        "---- MODULE tlc_malformed ----\nVARIABLE x\nInit == x =\n====\n",
    )
    .expect("escribir malformado");
    let start = Instant::now();
    let malformed_verdict = match verifier.verify(&malformed_path, 30) {
        Ok(result) => result.verdict,
        Err(_) => ExternalVerdict::Unknown,
    };
    let malformed_ms = start.elapsed().as_millis() as u64;
    assert!(
        !matches!(&malformed_verdict, ExternalVerdict::Safe),
        "TLC malformado no puede ser Safe"
    );

    durations.sort_unstable();
    let total_ms: u64 = durations.iter().sum();
    let n = durations.len().max(1) as f64;
    let mean_ms = total_ms as f64 / n;
    let median_ms = if durations.len().is_multiple_of(2) {
        let mid = durations.len() / 2;
        (durations[mid - 1] + durations[mid]) as f64 / 2.0
    } else {
        durations[durations.len() / 2] as f64
    };
    let p95_idx = ((durations.len() as f64 * 0.95).ceil() as usize).saturating_sub(1);
    let p95_ms = durations.get(p95_idx).copied().unwrap_or(0) as f64;
    let max_ms = durations.last().copied().unwrap_or(0);

    println!(
        "TLC_BATTERY n={} valid={} invalid={} false_rejects={} false_accepts={} errors={} total_ms={} mean_ms={mean_ms:.1} median_ms={median_ms:.1} p95_ms={p95_ms:.1} max_ms={max_ms} malformed={} malformed_ms={malformed_ms}",
        cases.len(),
        cases.iter().filter(|c| c.valid).count(),
        cases.iter().filter(|c| !c.valid).count(),
        false_rejects,
        false_accepts,
        errors,
        total_ms,
        verdict_name(&malformed_verdict),
    );
    assert_eq!(errors, 0, "errores ejecutando TLC");
    assert_eq!(false_rejects, 0, "falsos rechazos TLC");
    assert_eq!(false_accepts, 0, "falsos aceptados TLC");

    if let Ok(path) = std::env::var("LAI_TLC_BATTERY_JSON") {
        let summary = serde_json::json!({
            "battery": "tlc_real_battery",
            "n": cases.len(),
            "valid": cases.iter().filter(|c| c.valid).count(),
            "invalid": cases.iter().filter(|c| !c.valid).count(),
            "false_rejects": false_rejects,
            "false_accepts": false_accepts,
            "errors": errors,
            "total_ms": total_ms,
            "mean_ms": mean_ms,
            "median_ms": median_ms,
            "p95_ms": p95_ms,
            "max_ms": max_ms,
            "malformed": verdict_name(&malformed_verdict),
            "malformed_ms": malformed_ms,
        });
        std::fs::write(&path, serde_json::to_string_pretty(&summary).expect("json"))
            .expect("write json");
        println!("JSON: {path}");
    }
}
