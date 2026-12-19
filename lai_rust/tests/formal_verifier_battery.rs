//! Batería determinista de verificadores externos reales (categoría 18).
//!
//! Mide sobre artefactos SMT-LIB y Dafny válidos e inválidos, ejecutados con
//! binarios reales (`z3`, `cvc5`, `dafny`):
//! - falsos rechazos: artefacto válido que el verificador no declara `Safe`;
//! - falsos aceptados: artefacto inválido declarado `Safe`;
//! - coste: latencia de pared (ms) por invocación (media/mediana/p95/máx/total).
//!
//! Además comprueba fail-closed: un verificador desconocido o con binario
//! ausente/forzado a no existir no puede devolver `Ok`/`Safe`; un artefacto
//! malformado tampoco puede ser `Safe`.
//!
//! Los tests que requieren binarios reales están `#[ignore]`:
//! `cargo test --test formal_verifier_battery -- --ignored --nocapture`
//! (opcionalmente con `LAI_FORMAL_BATTERY_JSON=<ruta>` para volcar el resumen).

use std::time::Instant;

use lai::contracts::ExternalVerdict;
use lai::external_verifiers::{
    run_external_verification, DafnyVerifier, ExternalVerifier, ExternalVerifierError, SmtVerifier,
    VerifierFactory,
};

#[derive(Clone, Copy)]
struct FormalCase {
    name: &'static str,
    content: &'static str,
    valid: bool,
}

/// SMT-LIB: `valid` = la consulta es `unsat` (sin contraejemplo).
fn smt2_cases() -> Vec<FormalCase> {
    vec![
        FormalCase {
            name: "add_zero",
            content: "(declare-const x Int)\n(assert (not (= (+ x 0) x)))\n(check-sat)\n",
            valid: true,
        },
        FormalCase {
            name: "add_comm",
            content: "(declare-const a Int)\n(declare-const b Int)\n(assert (not (= (+ a b) (+ b a))))\n(check-sat)\n",
            valid: true,
        },
        FormalCase {
            name: "contradiction_bounds",
            content: "(declare-const x Int)\n(assert (and (> x 5) (< x 3)))\n(check-sat)\n",
            valid: true,
        },
        FormalCase {
            name: "implication_order",
            content: "(declare-const x Int)\n(assert (not (=> (> x 10) (>= x 10))))\n(check-sat)\n",
            valid: true,
        },
        FormalCase {
            name: "bool_contradiction",
            content: "(declare-const b Bool)\n(assert (and b (not b)))\n(check-sat)\n",
            valid: true,
        },
        FormalCase {
            name: "trichotomy",
            content: "(declare-const x Int)\n(assert (not (or (> x 0) (<= x 0))))\n(check-sat)\n",
            valid: true,
        },
        FormalCase {
            name: "empty_interval",
            content: "(declare-const x Int)\n(assert (and (>= x 0) (<= x (- 1))))\n(check-sat)\n",
            valid: true,
        },
        FormalCase {
            name: "mul_zero",
            content: "(declare-const x Int)\n(assert (not (= (* x 0) 0)))\n(check-sat)\n",
            valid: true,
        },
        FormalCase {
            name: "positive_exists",
            content: "(declare-const x Int)\n(assert (> x 0))\n(check-sat)\n",
            valid: false,
        },
        FormalCase {
            name: "equals_seven",
            content: "(declare-const x Int)\n(assert (= x 7))\n(check-sat)\n",
            valid: false,
        },
        FormalCase {
            name: "nonneg_exists",
            content: "(declare-const x Int)\n(assert (>= x 0))\n(check-sat)\n",
            valid: false,
        },
        FormalCase {
            name: "bool_true",
            content: "(declare-const b Bool)\n(assert b)\n(check-sat)\n",
            valid: false,
        },
        FormalCase {
            name: "not_one",
            content: "(declare-const x Int)\n(assert (not (= x 1)))\n(check-sat)\n",
            valid: false,
        },
        FormalCase {
            name: "one_or_two",
            content: "(declare-const x Int)\n(assert (or (= x 1) (= x 2)))\n(check-sat)\n",
            valid: false,
        },
        FormalCase {
            name: "sum_five",
            content: "(declare-const x Int)\n(declare-const y Int)\n(assert (and (= (+ x y) 5) (> x 0) (> y 0)))\n(check-sat)\n",
            valid: false,
        },
        FormalCase {
            name: "free_bool_false",
            content: "(declare-const b Bool)\n(assert (not b))\n(check-sat)\n",
            valid: false,
        },
    ]
}

/// Dafny: `valid` = debe verificar (`N verified, 0 errors`).
fn dafny_cases() -> Vec<FormalCase> {
    vec![
        FormalCase {
            name: "add_comm",
            content: "lemma AddComm(a: int, b: int)\n  ensures a + b == b + a\n{}\n",
            valid: true,
        },
        FormalCase {
            name: "abs_nonneg",
            content: "method Abs(x: int) returns (y: int)\n  ensures y >= 0\n{\n  if x < 0 { y := -x; } else { y := x; }\n}\n",
            valid: true,
        },
        FormalCase {
            name: "max_correct",
            content: "method Max(x: int, y: int) returns (r: int)\n  ensures r >= x && r >= y && (r == x || r == y)\n{\n  if x >= y { r := x; } else { r := y; }\n}\n",
            valid: true,
        },
        FormalCase {
            name: "swap_old",
            content: "method Swap(x: int, y: int) returns (nx: int, ny: int)\n  ensures nx == y && ny == x\n{\n  nx := y;\n  ny := x;\n}\n",
            valid: true,
        },
        FormalCase {
            name: "mul_zero",
            content: "lemma MulZero(n: int)\n  ensures n * 0 == 0\n{}\n",
            valid: true,
        },
        FormalCase {
            name: "bad_invariant",
            content: "method Bad(x: int) returns (y: int)\n  ensures y > x\n{\n  y := x;\n}\n",
            valid: false,
        },
        FormalCase {
            name: "false_ensures",
            content: "method AlwaysFalse()\n  ensures false\n{\n}\n",
            valid: false,
        },
        FormalCase {
            name: "off_by_one",
            content: "method Bad2(x: int) returns (y: int)\n  ensures y >= x + 1\n{\n  y := x;\n}\n",
            valid: false,
        },
        FormalCase {
            name: "bad_add",
            content: "lemma BadAdd(a: int, b: int)\n  ensures a + b == a - b\n{}\n",
            valid: false,
        },
        FormalCase {
            name: "wrong_swap",
            content: "method WrongSwap(x: int, y: int) returns (nx: int, ny: int)\n  ensures nx == y && ny == x\n{\n  nx := x;\n  ny := y;\n}\n",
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

struct CaseResult {
    case: &'static str,
    valid: bool,
    verdict: ExternalVerdict,
    wall_ms: u64,
    exit_code: Option<i32>,
    error: Option<String>,
}

struct VerifierReport {
    name: &'static str,
    valid_cases: usize,
    invalid_cases: usize,
    false_rejects: usize,
    false_accepts: usize,
    errors: usize,
    total_ms: u64,
    mean_ms: f64,
    median_ms: f64,
    p95_ms: f64,
    max_ms: u64,
    cases: Vec<CaseResult>,
}

fn run_cases(
    name: &'static str,
    verifier: &dyn ExternalVerifier,
    cases: &[FormalCase],
    ext: &str,
) -> VerifierReport {
    let dir = tempfile::tempdir().expect("tempdir");
    let mut results = Vec::new();
    let mut durations: Vec<u64> = Vec::new();
    let mut false_rejects = 0usize;
    let mut false_accepts = 0usize;
    let mut errors = 0usize;
    let mut valid_cases = 0usize;
    let mut invalid_cases = 0usize;
    for case in cases {
        if case.valid {
            valid_cases += 1;
        } else {
            invalid_cases += 1;
        }
        let path = dir.path().join(format!("{}_{}.{}", name, case.name, ext));
        std::fs::write(&path, case.content).expect("write case");
        let start = Instant::now();
        let outcome = verifier.verify(&path, 60);
        let wall_ms = start.elapsed().as_millis() as u64;
        match outcome {
            Ok(result) => {
                let is_safe = matches!(&result.verdict, ExternalVerdict::Safe);
                if case.valid && !is_safe {
                    false_rejects += 1;
                }
                if !case.valid && is_safe {
                    false_accepts += 1;
                }
                durations.push(wall_ms);
                results.push(CaseResult {
                    case: case.name,
                    valid: case.valid,
                    verdict: result.verdict,
                    wall_ms,
                    exit_code: result.exit_code,
                    error: None,
                });
            }
            Err(error) => {
                errors += 1;
                if case.valid {
                    // Un error ejecutando un caso válido también es un falso rechazo.
                    false_rejects += 1;
                }
                durations.push(wall_ms);
                results.push(CaseResult {
                    case: case.name,
                    valid: case.valid,
                    verdict: ExternalVerdict::Unknown,
                    wall_ms,
                    exit_code: None,
                    error: Some(error.to_string()),
                });
            }
        }
    }
    durations.sort_unstable();
    let total_ms = durations.iter().sum::<u64>();
    let n = durations.len().max(1) as f64;
    let mean_ms = total_ms as f64 / n;
    let median_ms = if durations.is_empty() {
        0.0
    } else {
        let mid = durations.len() / 2;
        if durations.len().is_multiple_of(2) {
            (durations[mid - 1] + durations[mid]) as f64 / 2.0
        } else {
            durations[mid] as f64
        }
    };
    let p95_idx = ((durations.len() as f64 * 0.95).ceil() as usize).saturating_sub(1);
    let p95_ms = durations.get(p95_idx).copied().unwrap_or(0) as f64;
    let max_ms = durations.last().copied().unwrap_or(0);
    VerifierReport {
        name,
        valid_cases,
        invalid_cases,
        false_rejects,
        false_accepts,
        errors,
        total_ms,
        mean_ms,
        median_ms,
        p95_ms,
        max_ms,
        cases: results,
    }
}

struct EdgeResult {
    verdict: ExternalVerdict,
    wall_ms: u64,
    error: Option<String>,
}

fn run_malformed_edge(verifier: &dyn ExternalVerifier, name: &'static str) -> EdgeResult {
    let dir = tempfile::tempdir().expect("tempdir");
    let path = dir.path().join(format!("{name}_malformed.smt2"));
    // Falta el paréntesis de cierre: el solver debe reportar error, no `unsat`.
    std::fs::write(&path, "(declare-const x Int)\n(assert (> x 0)\n").expect("write malformed");
    let start = Instant::now();
    match verifier.verify(&path, 30) {
        Ok(result) => EdgeResult {
            verdict: result.verdict,
            wall_ms: start.elapsed().as_millis() as u64,
            error: None,
        },
        Err(error) => EdgeResult {
            verdict: ExternalVerdict::Unknown,
            wall_ms: start.elapsed().as_millis() as u64,
            error: Some(error.to_string()),
        },
    }
}

fn block_on<F: std::future::Future>(future: F) -> F::Output {
    tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .expect("tokio runtime")
        .block_on(future)
}

// --- Tests sin binarios externos (siempre activos) -------------------------

#[test]
fn battery_cases_are_balanced_and_well_formed() {
    let smt = smt2_cases();
    assert_eq!(smt.len(), 16);
    assert_eq!(smt.iter().filter(|c| c.valid).count(), 8);
    assert_eq!(smt.iter().filter(|c| !c.valid).count(), 8);
    for case in &smt {
        assert!(
            case.content.trim_end().ends_with("(check-sat)"),
            "{} debe terminar en (check-sat)",
            case.name
        );
    }
    let dfy = dafny_cases();
    assert_eq!(dfy.len(), 10);
    assert_eq!(dfy.iter().filter(|c| c.valid).count(), 5);
    assert_eq!(dfy.iter().filter(|c| !c.valid).count(), 5);
    for case in &dfy {
        assert!(!case.content.trim().is_empty(), "{} vacío", case.name);
    }
}

#[test]
fn missing_or_unknown_verifier_is_fail_closed() {
    let dir = tempfile::tempdir().expect("tempdir");
    let file = dir.path().join("ok.smt2");
    std::fs::write(&file, "(assert false)\n(check-sat)\n").expect("write smt2");

    let unknown = block_on(run_external_verification(
        "no-such-verifier",
        &file,
        5,
        true,
    ));
    assert!(
        unknown.is_err(),
        "verificador desconocido no debe devolver Ok"
    );

    let previous = std::env::var("LAI_Z3_BIN").ok();
    std::env::set_var("LAI_Z3_BIN", dir.path().join("no-existe-z3"));
    let verifier = SmtVerifier::z3();
    assert!(
        !verifier.is_available(),
        "un binario inexistente no puede estar disponible"
    );
    let error = verifier
        .verify(&file, 5)
        .expect_err("debe fallar sin binario");
    assert!(
        matches!(error, ExternalVerifierError::BinaryNotFound(_)),
        "se esperaba BinaryNotFound: {error:?}"
    );
    let blocked = block_on(run_external_verification("z3", &file, 5, true));
    assert!(
        blocked.is_err(),
        "fail-closed: verificador ausente no puede devolver Ok"
    );
    match previous {
        Some(value) => std::env::set_var("LAI_Z3_BIN", value),
        None => std::env::remove_var("LAI_Z3_BIN"),
    }
}

// --- Batería real (requiere z3/cvc5/dafny) ---------------------------------

#[test]
#[ignore = "requiere z3, cvc5 y dafny reales: cargo test --test formal_verifier_battery -- --ignored --nocapture"]
fn real_verifiers_battery_measures_false_reject_and_cost() {
    let smt = smt2_cases();
    let dfy = dafny_cases();

    let z3 = SmtVerifier::z3();
    assert!(
        z3.is_available(),
        "z3 debe estar disponible para la batería"
    );
    let cvc5 = SmtVerifier::cvc5();
    assert!(
        cvc5.is_available(),
        "cvc5 debe estar disponible para la batería"
    );
    let dafny = DafnyVerifier;
    assert!(
        dafny.is_available(),
        "dafny debe estar disponible para la batería"
    );

    let reports = vec![
        run_cases("z3", &z3, &smt, "smt2"),
        run_cases("cvc5", &cvc5, &smt, "smt2"),
        run_cases("dafny", &dafny, &dfy, "dfy"),
    ];

    // Artefacto malformado: nunca puede ser `Safe`.
    let z3_malformed = run_malformed_edge(&z3, "z3");
    let cvc5_malformed = run_malformed_edge(&cvc5, "cvc5");
    assert!(
        !matches!(&z3_malformed.verdict, ExternalVerdict::Safe),
        "z3 malformado no puede ser Safe"
    );
    assert!(
        !matches!(&cvc5_malformed.verdict, ExternalVerdict::Safe),
        "cvc5 malformado no puede ser Safe"
    );

    // Fail-closed de verificadores no disponibles en esta máquina.
    let dir = tempfile::tempdir().expect("tempdir");
    let dummy = dir.path().join("proof.smt2");
    std::fs::write(&dummy, "(assert false)\n(check-sat)\n").expect("write smt2");
    let mut unavailable: Vec<&str> = Vec::new();
    for name in ["tlc", "crown", "marabou", "eran"] {
        let verifier = VerifierFactory::create(name).expect("verificador registrado");
        if !verifier.is_available() {
            unavailable.push(name);
            let outcome = block_on(run_external_verification(name, &dummy, 5, true));
            assert!(
                outcome.is_err(),
                "{name} ausente debe fallar cerrado (no Ok)"
            );
        }
    }

    let mut total_cases = 0usize;
    let mut total_false_rejects = 0usize;
    let mut total_false_accepts = 0usize;
    for report in &reports {
        total_cases += report.valid_cases + report.invalid_cases;
        total_false_rejects += report.false_rejects;
        total_false_accepts += report.false_accepts;
        println!(
            "VERIFIER {}: n={} (valid={} invalid={}) false_rejects={} false_accepts={} errors={} total_ms={} mean_ms={:.1} median_ms={:.1} p95_ms={:.1} max_ms={}",
            report.name,
            report.valid_cases + report.invalid_cases,
            report.valid_cases,
            report.invalid_cases,
            report.false_rejects,
            report.false_accepts,
            report.errors,
            report.total_ms,
            report.mean_ms,
            report.median_ms,
            report.p95_ms,
            report.max_ms
        );
        for case in &report.cases {
            println!(
                "  case {} valid={} verdict={} wall_ms={} exit={:?} error={:?}",
                case.case,
                case.valid,
                verdict_name(&case.verdict),
                case.wall_ms,
                case.exit_code,
                case.error
            );
            if let Some(error) = &case.error {
                panic!("error ejecutando {}:{}: {error}", report.name, case.case);
            }
        }
        assert_eq!(report.errors, 0, "{}: errores de ejecución", report.name);
        assert_eq!(report.false_rejects, 0, "{}: falsos rechazos", report.name);
        assert_eq!(report.false_accepts, 0, "{}: falsos aceptados", report.name);
    }
    println!(
        "EDGE malformed: z3={} (error={:?}) cvc5={} (error={:?})",
        verdict_name(&z3_malformed.verdict),
        z3_malformed.error,
        verdict_name(&cvc5_malformed.verdict),
        cvc5_malformed.error
    );
    println!("UNAVAILABLE (fail-closed OK): {:?}", unavailable);
    println!(
        "TOTALS: cases={} false_rejects={} false_accepts={}",
        total_cases, total_false_rejects, total_false_accepts
    );
    assert_eq!(total_cases, 42);
    assert_eq!(total_false_rejects, 0);
    assert_eq!(total_false_accepts, 0);

    if let Ok(path) = std::env::var("LAI_FORMAL_BATTERY_JSON") {
        let verifiers: Vec<serde_json::Value> = reports
            .iter()
            .map(|report| {
                let cases: Vec<serde_json::Value> = report
                    .cases
                    .iter()
                    .map(|case| {
                        serde_json::json!({
                            "case": case.case,
                            "valid": case.valid,
                            "verdict": verdict_name(&case.verdict),
                            "wall_ms": case.wall_ms,
                            "exit_code": case.exit_code,
                        })
                    })
                    .collect();
                serde_json::json!({
                    "name": report.name,
                    "valid_cases": report.valid_cases,
                    "invalid_cases": report.invalid_cases,
                    "false_rejects": report.false_rejects,
                    "false_accepts": report.false_accepts,
                    "errors": report.errors,
                    "total_ms": report.total_ms,
                    "mean_ms": report.mean_ms,
                    "median_ms": report.median_ms,
                    "p95_ms": report.p95_ms,
                    "max_ms": report.max_ms,
                    "cases": cases,
                })
            })
            .collect();
        let summary = serde_json::json!({
            "battery": "formal_verifier_battery",
            "verifiers": verifiers,
            "edge_malformed": {
                "z3": verdict_name(&z3_malformed.verdict),
                "z3_wall_ms": z3_malformed.wall_ms,
                "cvc5": verdict_name(&cvc5_malformed.verdict),
                "cvc5_wall_ms": cvc5_malformed.wall_ms,
            },
            "unavailable_fail_closed": unavailable,
            "totals": {
                "cases": total_cases,
                "false_rejects": total_false_rejects,
                "false_accepts": total_false_accepts,
            },
        });
        std::fs::write(&path, serde_json::to_string_pretty(&summary).expect("json"))
            .expect("write summary");
        println!("JSON: {path}");
    }
}
