//! E2E de la cascada formal en `auto`: si la sesión toca un artefacto SMT-LIB,
//! z3 debe aceptarlo antes de declarar éxito. Requiere `z3` en PATH.
//!
//! Escenario positivo: `(assert false)` → `unsat` (propiedad demostrada) → exit 0.
//! Escenario negativo: `(assert true)` → `sat` (contraejemplo) → exit 1.

use std::io::{Read, Write};
use std::net::{SocketAddr, TcpListener, TcpStream};
use std::path::Path;
use std::process::Output;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::Arc;
use std::thread;
use std::time::{Duration, Instant};

use serde_json::json;

const TESTS: &str = "from app import value\n\n\ndef test_value():\n    assert value(1) == 100\n";
const APP: &str = "def value(n):\n    return 100\n";

fn tool_calls(calls: &[(&str, &str)]) -> serde_json::Value {
    let list: Vec<serde_json::Value> = calls
        .iter()
        .enumerate()
        .map(|(index, (path, content))| {
            json!({
                "id": format!("call-{index}"),
                "type": "function",
                "function": {
                    "name": "write_file",
                    "arguments": json!({"path": path, "content": content}).to_string(),
                }
            })
        })
        .collect();
    json!({
        "choices": [{
            "message": {"role": "assistant", "content": null, "tool_calls": list},
            "finish_reason": "tool_calls"
        }]
    })
}

fn stop_response() -> serde_json::Value {
    json!({
        "choices": [{
            "message": {"role": "assistant", "content": "Listo."},
            "finish_reason": "stop"
        }]
    })
}

struct MockServer {
    address: SocketAddr,
    counter: Arc<AtomicUsize>,
    shutdown: Arc<AtomicBool>,
    handle: Option<thread::JoinHandle<()>>,
}

impl MockServer {
    fn spawn(script: Vec<serde_json::Value>) -> Self {
        let listener = TcpListener::bind("127.0.0.1:0").expect("bind mock server");
        listener.set_nonblocking(true).expect("nonblocking");
        let address = listener.local_addr().expect("address");
        let counter = Arc::new(AtomicUsize::new(0));
        let shutdown = Arc::new(AtomicBool::new(false));
        let counter_thread = Arc::clone(&counter);
        let shutdown_thread = Arc::clone(&shutdown);
        let handle = thread::spawn(move || {
            let deadline = Instant::now() + Duration::from_secs(120);
            while !shutdown_thread.load(Ordering::Relaxed) && Instant::now() < deadline {
                match listener.accept() {
                    Ok((stream, _)) => {
                        let _ = respond(stream, &script, &counter_thread);
                    }
                    Err(error) if error.kind() == std::io::ErrorKind::WouldBlock => {
                        thread::sleep(Duration::from_millis(5));
                    }
                    Err(_) => break,
                }
            }
        });
        Self {
            address,
            counter,
            shutdown,
            handle: Some(handle),
        }
    }

    fn url(&self) -> String {
        format!("http://{}/v1", self.address)
    }
}

impl Drop for MockServer {
    fn drop(&mut self) {
        self.shutdown.store(true, Ordering::Relaxed);
        if let Some(handle) = self.handle.take() {
            let _ = handle.join();
        }
        let _ = self.counter.load(Ordering::Relaxed);
    }
}

fn respond(
    mut stream: TcpStream,
    script: &[serde_json::Value],
    counter: &AtomicUsize,
) -> std::io::Result<()> {
    stream.set_read_timeout(Some(Duration::from_secs(5)))?;
    let mut buffer = Vec::new();
    let mut chunk = [0_u8; 8192];
    let mut expected: Option<usize> = None;
    loop {
        let read = stream.read(&mut chunk)?;
        if read == 0 {
            break;
        }
        buffer.extend_from_slice(&chunk[..read]);
        if expected.is_none() {
            if let Some(end) = buffer.windows(4).position(|w| w == b"\r\n\r\n") {
                let headers = String::from_utf8_lossy(&buffer[..end]);
                let length = headers
                    .lines()
                    .find_map(|line| {
                        let (key, value) = line.split_once(':')?;
                        key.eq_ignore_ascii_case("content-length")
                            .then(|| value.trim().parse::<usize>().ok())
                            .flatten()
                    })
                    .unwrap_or(0);
                expected = Some(end + 4 + length);
            }
        }
        if expected.is_some_and(|total| buffer.len() >= total) {
            break;
        }
    }
    let is_post = buffer.starts_with(b"POST");
    let body = if is_post {
        let index = counter.fetch_add(1, Ordering::SeqCst);
        script
            .get(index)
            .cloned()
            .unwrap_or_else(stop_response)
            .to_string()
    } else {
        json!({"default_generation_settings": {"n_ctx": 8192}}).to_string()
    };
    let response = format!(
        "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
        body.len(),
        body
    );
    stream.write_all(response.as_bytes())?;
    stream.flush()
}

fn run_auto(url: &str, root: &Path) -> Output {
    std::process::Command::new(env!("CARGO_BIN_EXE_lai"))
        .args([
            "--base-url",
            url,
            "--model",
            "mock",
            "auto",
            "Corrige los tests de app.py",
            "--max-iterations",
            "6",
        ])
        .current_dir(root)
        .env("LAI_CONTEXT_WINDOW", "8192")
        .env("LAI_AUTO_TEST_TIMEOUT", "60")
        .env_remove("LAI_TEST_CMD")
        .output()
        .expect("run lai auto")
}

fn prepare(root: &Path) {
    std::fs::write(root.join("test_app.py"), TESTS).expect("tests");
    std::fs::write(root.join("app.py"), APP).expect("app");
}

fn scenario(proof: &str) -> Vec<serde_json::Value> {
    vec![
        tool_calls(&[("app.py", APP), ("proof.smt2", proof)]),
        stop_response(),
        stop_response(),
    ]
}

#[test]
#[ignore = "requiere z3 en PATH: cargo test --test formal_gate_e2e -- --ignored"]
fn auto_accepts_valid_smt2() {
    let server = MockServer::spawn(scenario("(assert false)\n(check-sat)\n"));
    let temp = tempfile::tempdir().expect("tempdir");
    prepare(temp.path());
    let output = run_auto(&server.url(), temp.path());
    assert!(
        output.status.success(),
        "z3 debía demostrar (assert false):\nstdout={}\nstderr={}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
    assert!(
        String::from_utf8_lossy(&output.stdout).contains("Verificación formal"),
        "debe registrar la verificación formal"
    );
}

#[test]
#[ignore = "requiere z3 en PATH: cargo test --test formal_gate_e2e -- --ignored"]
fn auto_rejects_smt2_with_counterexample() {
    let server = MockServer::spawn(scenario("(assert true)\n(check-sat)\n"));
    let temp = tempfile::tempdir().expect("tempdir");
    prepare(temp.path());
    let output = run_auto(&server.url(), temp.path());
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(
        !output.status.success(),
        "z3 devuelve sat: auto no puede aceptar\nstdout={}\nstderr={}",
        String::from_utf8_lossy(&output.stdout),
        stderr
    );
    assert!(
        stderr.contains("Verificación formal") && stderr.contains("NO puede declararse exitoso"),
        "el rechazo debe explicar la verificación formal: {stderr}"
    );
}
