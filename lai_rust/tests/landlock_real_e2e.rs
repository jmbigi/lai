//! Batería e2e real de Landlock L3 (`WriteConfiner`) en kernel Linux.
//!
//! Verificación de mecanismo determinista (Reglas 10, 16, 17, 18, 22):
//! 11 escenarios reales en hijos `sh` con `pre_exec`; sin modelo ni cloud.
//! Requiere kernel con Landlock (Linux 5.13+); se ejecuta explícitamente con
//! `cargo test --test landlock_real_e2e -- --ignored --nocapture`.

#![cfg(target_os = "linux")]

use lai::landlock_guard::{supported_abi, WriteConfiner};
use std::path::{Path, PathBuf};
use std::process::{Command, Output};
use std::time::Instant;
use tempfile::{Builder, TempDir};

fn outside_base() -> PathBuf {
    std::env::var("HOME")
        .map(PathBuf::from)
        .unwrap_or_else(|_| PathBuf::from("/var/tmp"))
}

/// Directorio fuera del temporal permitido por Landlock (bajo HOME).
fn outside_dir() -> TempDir {
    Builder::new()
        .prefix("lai-landlock-out-")
        .tempdir_in(outside_base())
        .unwrap()
}

fn run_sh(confiner: &WriteConfiner, script: &str, cwd: Option<&Path>) -> Output {
    let mut cmd = Command::new("sh");
    cmd.arg("-c").arg(script);
    if let Some(dir) = cwd {
        cmd.current_dir(dir);
    }
    confiner.attach(&mut cmd).unwrap();
    cmd.output().unwrap()
}

fn has_denial_marker(text: &str) -> bool {
    let lower = text.to_lowercase();
    [
        "permission denied",
        "permiso denegado",
        "denied",
        "denegado",
        "operation not permitted",
        "read-only",
        "solo lectura",
    ]
    .iter()
    .any(|hint| lower.contains(hint))
}

fn denied(output: &Output) -> bool {
    let stderr = String::from_utf8_lossy(&output.stderr);
    !output.status.success() && has_denial_marker(&stderr)
}

fn elapsed_ms(start: Instant) -> f64 {
    start.elapsed().as_secs_f64() * 1000.0
}

#[test]
#[ignore = "requiere Linux con Landlock (kernel >= 5.13); ejecutar con --ignored --nocapture"]
fn landlock_real_battery_scenarios() {
    let total_start = Instant::now();
    let mut passed = 0usize;
    let mut expected = 10usize;

    // 1. ABI real del kernel.
    let start = Instant::now();
    let abi = supported_abi().expect("Landlock debe estar disponible en este kernel");
    assert!(abi >= 1, "ABI Landlock inválida: {abi}");
    passed += 1;
    println!(
        "LANDLOCK_REAL abi_detect: PASS abi={abi} ({:.1} ms)",
        elapsed_ms(start)
    );

    let ws = TempDir::new().unwrap();
    let outside = outside_dir();
    let confiner = WriteConfiner::new(&[ws.path().to_path_buf()])
        .unwrap()
        .expect("WriteConfiner debe devolver Some con Landlock disponible");

    // 2. Rutas permitidas: workspace + temporal + /dev/null.
    let start = Instant::now();
    let allowed = confiner.allowed_paths();
    assert!(
        allowed.iter().any(|p| p == ws.path()),
        "falta workspace en allowed: {allowed:?}"
    );
    assert!(
        allowed.iter().any(|p| p == &std::env::temp_dir()),
        "falta temp dir en allowed: {allowed:?}"
    );
    assert!(
        allowed.iter().any(|p| p == Path::new("/dev/null")),
        "falta /dev/null en allowed: {allowed:?}"
    );
    passed += 1;
    println!(
        "LANDLOCK_REAL allowed_paths: PASS n={} ({:.1} ms)",
        allowed.len(),
        elapsed_ms(start)
    );

    // 3. Escritura dentro del workspace: permitida.
    let start = Instant::now();
    let ok_file = ws.path().join("ok.txt");
    let out = run_sh(
        &confiner,
        &format!("echo hi > '{}'", ok_file.display()),
        None,
    );
    assert!(
        out.status.success(),
        "escritura dentro debe funcionar: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    assert_eq!(std::fs::read_to_string(&ok_file).unwrap().trim(), "hi");
    passed += 1;
    println!(
        "LANDLOCK_REAL write_inside_ok: PASS ({:.1} ms)",
        elapsed_ms(start)
    );

    // 4. Escritura fuera (HOME): denegada por el kernel.
    let start = Instant::now();
    let bad_file = outside.path().join("bad.txt");
    let out = run_sh(
        &confiner,
        &format!("echo hi > '{}'", bad_file.display()),
        None,
    );
    let err = String::from_utf8_lossy(&out.stderr).trim().to_string();
    assert!(
        denied(&out),
        "escritura fuera debe ser denegada: status={:?} stderr={err}",
        out.status
    );
    assert!(!bad_file.exists(), "el archivo fuera no debe existir");
    assert!(
        has_denial_marker(&err),
        "se esperaba denegación de permiso (ES/EN), stderr={err}"
    );
    passed += 1;
    println!(
        "LANDLOCK_REAL write_outside_denied: PASS ({:.1} ms) stderr={err}",
        elapsed_ms(start)
    );

    // 5. Symlink dentro -> fuera: denegado (el kernel resuelve el destino).
    let start = Instant::now();
    let target = outside.path().join("target.txt");
    let link = ws.path().join("link");
    std::os::unix::fs::symlink(&target, &link).unwrap();
    let out = run_sh(&confiner, &format!("echo hi > '{}'", link.display()), None);
    assert!(
        denied(&out),
        "symlink no debe permitir escapar: {:?}",
        out.status
    );
    assert!(!target.exists(), "el destino del symlink no debe existir");
    passed += 1;
    println!(
        "LANDLOCK_REAL symlink_escape_denied: PASS ({:.1} ms)",
        elapsed_ms(start)
    );

    // 6. Escape relativo `../` desde un workspace anidado bajo HOME.
    let start = Instant::now();
    let base = outside_dir();
    let nested = base.path().join("ws");
    std::fs::create_dir(&nested).unwrap();
    let nested_confiner = WriteConfiner::new(std::slice::from_ref(&nested))
        .unwrap()
        .expect("Landlock disponible para workspace anidado");
    let out = run_sh(&nested_confiner, "echo hi > ../escape.txt", Some(&nested));
    assert!(
        denied(&out),
        "`../` fuera del workspace debe ser denegado: {:?}",
        out.status
    );
    assert!(!base.path().join("escape.txt").exists());
    passed += 1;
    println!(
        "LANDLOCK_REAL parent_relative_escape_denied: PASS ({:.1} ms)",
        elapsed_ms(start)
    );

    // 7. Rename/move cruzando el límite del workspace: denegado.
    let start = Instant::now();
    let src = ws.path().join("move.txt");
    std::fs::write(&src, "move").unwrap();
    let dst = outside.path().join("moved.txt");
    let out = run_sh(
        &confiner,
        &format!("mv '{}' '{}'", src.display(), dst.display()),
        None,
    );
    assert!(
        denied(&out),
        "rename fuera del workspace debe ser denegado: status={:?} stderr={}",
        out.status,
        String::from_utf8_lossy(&out.stderr)
    );
    assert!(!dst.exists(), "el destino no debe existir");
    assert!(src.exists(), "el origen debe permanecer");
    passed += 1;
    println!(
        "LANDLOCK_REAL rename_cross_boundary_denied: PASS ({:.1} ms)",
        elapsed_ms(start)
    );

    // 8. Truncate de archivo existente fuera (ABI >= 3): denegado.
    if abi >= 3 {
        expected += 1;
        let start = Instant::now();
        let existing = outside.path().join("existing.txt");
        std::fs::write(&existing, "original").unwrap();
        let out = run_sh(
            &confiner,
            &format!("printf hacked > '{}'", existing.display()),
            None,
        );
        assert!(
            denied(&out),
            "truncate fuera debe ser denegado: status={:?} stderr={}",
            out.status,
            String::from_utf8_lossy(&out.stderr)
        );
        assert_eq!(std::fs::read_to_string(&existing).unwrap(), "original");
        passed += 1;
        println!(
            "LANDLOCK_REAL truncate_outside_denied: PASS ({:.1} ms)",
            elapsed_ms(start)
        );
    } else {
        println!("LANDLOCK_REAL truncate_outside_denied: SKIP abi={abi} < 3");
    }

    // 9. Ruta extra permitida explícitamente (mecanismo LAI_LANDLOCK_EXTRA_WRITE).
    let start = Instant::now();
    let extra = outside_dir();
    let extra_confiner = WriteConfiner::new(&[ws.path().to_path_buf(), extra.path().to_path_buf()])
        .unwrap()
        .expect("WriteConfiner con ruta extra");
    let extra_file = extra.path().join("extra.txt");
    let out = run_sh(
        &extra_confiner,
        &format!("echo hi > '{}'", extra_file.display()),
        None,
    );
    assert!(
        out.status.success(),
        "la ruta extra permitida debe poder escribirse: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    assert!(extra_file.exists());
    passed += 1;
    println!(
        "LANDLOCK_REAL extra_allowed_path_ok: PASS ({:.1} ms)",
        elapsed_ms(start)
    );

    // 10. Lectura fuera sigue permitida (solo se gestionan derechos de escritura).
    let start = Instant::now();
    let read_file = outside.path().join("read.txt");
    std::fs::write(&read_file, "secret").unwrap();
    let out = run_sh(&confiner, &format!("cat '{}'", read_file.display()), None);
    assert!(
        out.status.success(),
        "la lectura fuera no debe restringirse: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    assert!(String::from_utf8_lossy(&out.stdout).contains("secret"));
    passed += 1;
    println!(
        "LANDLOCK_REAL read_outside_allowed: PASS ({:.1} ms)",
        elapsed_ms(start)
    );

    // 11. El proceso padre (agente) sigue sin restricciones tras el hijo.
    let start = Instant::now();
    let parent_file = outside.path().join("parent.txt");
    std::fs::write(&parent_file, "parent").unwrap();
    assert!(parent_file.exists());
    passed += 1;
    println!(
        "LANDLOCK_REAL parent_unrestricted: PASS ({:.1} ms)",
        elapsed_ms(start)
    );

    assert_eq!(passed, expected, "escenarios aprobados != esperados");
    println!(
        "LANDLOCK_REAL resumen: {passed}/{expected} PASS abi={abi} total={:.1} ms",
        elapsed_ms(total_start)
    );
}
