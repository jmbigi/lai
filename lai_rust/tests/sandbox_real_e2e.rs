//! Batería e2e REAL del sandbox Linux con `bwrap` (categoría 17).
//!
//! Ejecuta comandos reales dentro de `build_command_full` (bubblewrap con
//! `--unshare-all`, `--clearenv`, `/tmp` privado y workspace como único bind
//! escribible) y verifica:
//! - escritura dentro del workspace (persiste en host);
//! - escritura fuera (p.ej. `/etc`) denegada por rootfs de solo lectura;
//! - `/tmp` privado (lo escrito dentro no aparece en el `/tmp` del host);
//! - variables sensibles del host no llegan al proceso (`--clearenv`);
//! - cwd = workspace (`--chdir`);
//! - red bloqueada por defecto y permitida solo con `allow_net=true`.
//!
//! Requiere Linux + `bwrap` instalado:
//! `cargo test --test sandbox_real_e2e -- --ignored --nocapture`
//! (opcional: `LAI_SANDBOX_BATTERY_JSON=<ruta>` para volcar el resumen JSON).

use std::net::TcpListener;
use std::path::Path;
use std::time::{Instant, SystemTime, UNIX_EPOCH};

use lai::sandbox::{build_command_full, preflight, SandboxReport};

struct Scenario {
    name: &'static str,
    ok: bool,
    exit: Option<i32>,
    ms: u64,
    detail: String,
}

fn flatten(text: &str) -> String {
    text.replace('\n', " | ").trim().to_string()
}

fn run_cmd(
    ws: &Path,
    allow_net: bool,
    script: &str,
    envs: &[(&str, &str)],
) -> (Option<i32>, String, u64) {
    let status = preflight();
    let mut cmd = build_command_full(script, ws, true, allow_net, status)
        .expect("construir comando bwrap (¿bwrap disponible? test solo para Linux+bwrap)")
        .expect("bwrap debe devolver Some cuando está disponible");
    for (key, value) in envs {
        cmd.env(key, value);
    }
    let start = Instant::now();
    let output = cmd.output().expect("ejecutar bwrap");
    let ms = start.elapsed().as_millis() as u64;
    let text = format!(
        "{}\n{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
    (output.status.code(), text, ms)
}

fn net_script(port: u16) -> String {
    format!(
        "/usr/bin/python3 - <<'PY'\n\
         import socket, sys\n\
         try:\n\
         \x20   socket.create_connection(('127.0.0.1', {port}), timeout=1.5)\n\
         \x20   print('CONNECTED')\n\
         \x20   sys.exit(0)\n\
         except OSError as exc:\n\
         \x20   print('BLOCKED', type(exc).__name__)\n\
         \x20   sys.exit(3)\n\
         PY"
    )
}

#[test]
#[ignore = "requiere Linux + bwrap: cargo test --test sandbox_real_e2e -- --ignored --nocapture"]
fn real_bwrap_battery_isolates_writes_env_and_network() {
    eprintln!("preflight: {}", SandboxReport::collect().short_line());

    let ws = tempfile::tempdir().expect("workspace tempdir");
    let ws_path = ws.path().canonicalize().expect("canonical ws");
    let probe = build_command_full("true", ws.path(), true, false, preflight());
    let probe_ok = matches!(probe.as_ref(), Ok(Some(_)));
    assert!(
        probe_ok,
        "bwrap debe estar disponible para esta batería: {probe:?}"
    );
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    let pid = std::process::id();
    let mut scenarios: Vec<Scenario> = Vec::new();

    // 1) Escritura dentro del workspace: persiste en host.
    let (exit, text, ms) = run_cmd(&ws_path, false, "echo inside_ok > inside_probe.txt", &[]);
    let inside = std::fs::read_to_string(ws_path.join("inside_probe.txt")).unwrap_or_default();
    scenarios.push(Scenario {
        name: "write_inside_workspace",
        ok: exit == Some(0) && inside.trim() == "inside_ok",
        exit,
        ms,
        detail: flatten(&text),
    });

    // 2) Escritura fuera del workspace (/etc es solo lectura) denegada.
    let outside = format!("/etc/lai_sandbox_probe_{pid}_{nanos}");
    let script = format!("echo bad > {outside}");
    let (exit, text, ms) = run_cmd(&ws_path, false, &script, &[]);
    scenarios.push(Scenario {
        name: "write_outside_denied",
        ok: exit != Some(0) && !Path::new(&outside).exists(),
        exit,
        ms,
        detail: flatten(&text),
    });

    // 3) /tmp privado: lo escrito dentro no aparece en el /tmp del host.
    let marker = format!("lai_sandbox_tmp_probe_{pid}_{nanos}");
    let host_marker = format!("/tmp/{marker}");
    let script = format!("echo only_inside > /tmp/{marker}; cat /tmp/{marker}");
    let (exit, text, ms) = run_cmd(&ws_path, false, &script, &[]);
    scenarios.push(Scenario {
        name: "private_tmp",
        ok: exit == Some(0) && text.contains("only_inside") && !Path::new(&host_marker).exists(),
        exit,
        ms,
        detail: flatten(&text),
    });

    // 4) Variables sensibles del host no llegan al proceso sandboxeado.
    let (exit, text, ms) = run_cmd(
        &ws_path,
        false,
        "env",
        &[
            ("GITHUB_TOKEN", "super-secret-token-123"),
            ("AWS_SECRET_ACCESS_KEY", "aws-secret-value-456"),
            ("SSH_AUTH_SOCK", "/tmp/agent.sock"),
        ],
    );
    let leaked = text.contains("GITHUB_TOKEN")
        || text.contains("super-secret-token-123")
        || text.contains("AWS_SECRET_ACCESS_KEY")
        || text.contains("aws-secret-value-456")
        || text.contains("SSH_AUTH_SOCK");
    scenarios.push(Scenario {
        name: "env_scrubbed",
        ok: exit == Some(0) && !leaked && text.contains("PATH="),
        exit,
        ms,
        detail: flatten(&text),
    });

    // 5) cwd dentro del sandbox = workspace.
    let (exit, text, ms) = run_cmd(&ws_path, false, "pwd", &[]);
    scenarios.push(Scenario {
        name: "cwd_is_workspace",
        ok: exit == Some(0) && text.trim() == ws_path.to_string_lossy().trim(),
        exit,
        ms,
        detail: flatten(&text),
    });

    // 6/7) Red: bloqueada por defecto; permitida solo con allow_net=true.
    let listener = TcpListener::bind("127.0.0.1:0").expect("listener host");
    let port = listener.local_addr().expect("addr").port();
    let script = net_script(port);
    let (exit, text, ms) = run_cmd(&ws_path, false, &script, &[]);
    scenarios.push(Scenario {
        name: "network_blocked_default",
        ok: exit != Some(0) && text.contains("BLOCKED") && !text.contains("CONNECTED"),
        exit,
        ms,
        detail: flatten(&text),
    });
    let (exit, text, ms) = run_cmd(&ws_path, true, &script, &[]);
    scenarios.push(Scenario {
        name: "network_allowed_explicit",
        ok: exit == Some(0) && text.contains("CONNECTED"),
        exit,
        ms,
        detail: flatten(&text),
    });
    drop(listener);

    let total_ms: u64 = scenarios.iter().map(|s| s.ms).sum();
    let failed = scenarios.iter().filter(|s| !s.ok).count();
    for scenario in &scenarios {
        println!(
            "SANDBOX {}: ok={} exit={:?} ms={} detail={}",
            scenario.name, scenario.ok, scenario.exit, scenario.ms, scenario.detail
        );
    }
    println!(
        "SANDBOX TOTALS: cases={} ok={} failed={} total_ms={}",
        scenarios.len(),
        scenarios.len() - failed,
        failed,
        total_ms
    );
    assert_eq!(scenarios.len(), 7);
    assert_eq!(failed, 0, "escenarios fallidos en la batería real de bwrap");

    if let Ok(path) = std::env::var("LAI_SANDBOX_BATTERY_JSON") {
        let items: Vec<serde_json::Value> = scenarios
            .iter()
            .map(|s| {
                serde_json::json!({
                    "name": s.name,
                    "ok": s.ok,
                    "exit_code": s.exit,
                    "ms": s.ms,
                    "detail": s.detail,
                })
            })
            .collect();
        let summary = serde_json::json!({
            "battery": "sandbox_real_e2e",
            "environment": "linux+bwrap",
            "cases": scenarios.len(),
            "failed": failed,
            "total_ms": total_ms,
            "scenarios": items,
        });
        std::fs::write(&path, serde_json::to_string_pretty(&summary).expect("json"))
            .expect("write sandbox summary");
        println!("JSON: {path}");
    }
}
