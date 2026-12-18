//! Batería pre-registrada DAG plano vs jerárquico (WP7b, n=30).
//!
//! Referencia: `DOCS/PREREGISTRO_PLANIFICACION_AB_2026-12-17.md`.
//! Mide éxito, peticiones LLM y tiempo con presupuesto fijo en ambos brazos.

use std::io::{Read, Write};
use std::net::{SocketAddr, TcpListener, TcpStream};
use std::path::Path;
use std::process::{Command, Output};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::Arc;
use std::thread;
use std::time::{Duration, Instant};

use serde_json::{json, Value};

fn chat_response(message: Value, finish_reason: &str) -> Value {
    json!({
        "choices": [{
            "message": message,
            "finish_reason": finish_reason
        }]
    })
}

fn prose_response() -> Value {
    chat_response(json!({"role": "assistant", "content": "Listo."}), "stop")
}

fn tool_call_response(content: &str) -> Value {
    chat_response(
        json!({
            "role": "assistant",
            "content": null,
            "tool_calls": [{
                "id": "call-fix",
                "type": "function",
                "function": {
                    "name": "write_file",
                    "arguments": json!({"path": "app.py", "content": content}).to_string(),
                }
            }]
        }),
        "tool_calls",
    )
}

struct MockServer {
    address: SocketAddr,
    counter: Arc<AtomicUsize>,
    shutdown: Arc<AtomicBool>,
    handle: Option<thread::JoinHandle<()>>,
}

impl MockServer {
    fn spawn(target: i32) -> Self {
        let listener = TcpListener::bind("127.0.0.1:0").expect("bind mock server");
        listener
            .set_nonblocking(true)
            .expect("mock server nonblocking");
        let address = listener.local_addr().expect("mock address");
        let counter = Arc::new(AtomicUsize::new(0));
        let shutdown = Arc::new(AtomicBool::new(false));
        let counter_thread = Arc::clone(&counter);
        let shutdown_thread = Arc::clone(&shutdown);
        let handle = thread::spawn(move || {
            let deadline = Instant::now() + Duration::from_secs(120);
            while !shutdown_thread.load(Ordering::Relaxed) && Instant::now() < deadline {
                match listener.accept() {
                    Ok((stream, _)) => {
                        let _ = handle_connection(stream, target, &counter_thread);
                    }
                    Err(error) if error.kind() == std::io::ErrorKind::WouldBlock => {
                        thread::sleep(Duration::from_millis(5));
                    }
                    Err(_) => thread::sleep(Duration::from_millis(5)),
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

    fn requests(&self) -> usize {
        self.counter.load(Ordering::Relaxed)
    }
}

impl Drop for MockServer {
    fn drop(&mut self) {
        self.shutdown.store(true, Ordering::Relaxed);
        if let Some(handle) = self.handle.take() {
            let _ = handle.join();
        }
    }
}

fn handle_connection(
    mut stream: TcpStream,
    target: i32,
    counter: &AtomicUsize,
) -> std::io::Result<()> {
    stream.set_nonblocking(false)?;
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
                        if key.eq_ignore_ascii_case("content-length") {
                            value.trim().parse::<usize>().ok()
                        } else {
                            None
                        }
                    })
                    .unwrap_or(0);
                expected = Some(end + 4 + length);
            }
        }
        if expected.is_some_and(|total| buffer.len() >= total) {
            break;
        }
    }
    let first_line = buffer
        .split(|b| *b == b'\n')
        .next()
        .map(|line| String::from_utf8_lossy(line).trim().to_string())
        .unwrap_or_default();
    let is_post = first_line.starts_with("POST ");
    let is_chat = first_line.contains("/chat/completions");
    let body = if is_post && is_chat {
        counter.fetch_add(1, Ordering::SeqCst);
        let request_text = String::from_utf8_lossy(&buffer);
        let payload: Value = request_text
            .split("\r\n\r\n")
            .nth(1)
            .and_then(|body| serde_json::from_str(body).ok())
            .unwrap_or(Value::Null);
        let last_role = payload["messages"]
            .as_array()
            .and_then(|messages| messages.last())
            .and_then(|msg| msg["role"].as_str())
            .unwrap_or("");
        if last_role == "tool" {
            prose_response()
        } else {
            let prompt = payload["messages"]
                .as_array()
                .map(|messages| {
                    messages
                        .iter()
                        .filter_map(|m| m["content"].as_str())
                        .collect::<Vec<_>>()
                        .join("\n")
                })
                .unwrap_or_default();
            if prompt.contains("Analyze codebase structure")
                || prompt.contains("Find relevant code")
            {
                prose_response()
            } else {
                let content = format!("def value(n):\n    return {target}\n");
                tool_call_response(&content)
            }
        }
        .to_string()
    } else if is_post {
        json!({"n_tokens": 0, "tokens": []}).to_string()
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

fn prepare_project(root: &Path, target: i32) {
    std::fs::write(root.join("app.py"), "def value(n):\n    return 0\n").expect("write app");
    let test = format!(
        "from app import value\n\n\ndef test_value():\n    assert value(1) == {target}\n\n\nif __name__ == '__main__':\n    test_value()\n    print('TESTS_OK')\n"
    );
    std::fs::write(root.join("test_app.py"), test).expect("write test");
}

fn tests_pass(root: &Path) -> bool {
    Command::new("python")
        .arg("test_app.py")
        .current_dir(root)
        .output()
        .map(|out| {
            out.status.success() && String::from_utf8_lossy(&out.stdout).contains("TESTS_OK")
        })
        .unwrap_or(false)
}

fn run_auto(url: &str, root: &Path, hierarchical: bool, registry_path: &Path) -> Output {
    let mut command = Command::new(env!("CARGO_BIN_EXE_lai"));
    command
        .args([
            "--base-url",
            url,
            "--model",
            "mock",
            "auto",
            "Corrige los tests de app.py",
            "--max-iterations",
            "8",
        ])
        .current_dir(root)
        .env("LAI_MODEL_REGISTRY", registry_path)
        .env("LAI_CONTEXT_WINDOW", "8192")
        .env("LAI_AUTO_TEST_TIMEOUT", "60")
        .env("LAI_TOOL_CLASSIFIER", "0")
        .env_remove("LAI_TEST_CMD")
        .env_remove("LAI_LOG_DIR")
        .env_remove("LAI_HIERARCHICAL_AUTO");
    if hierarchical {
        command.args(["--structured-planning", "--planner", "deterministic"]);
    }
    command.output().expect("run lai auto")
}

#[test]
#[ignore = "campaña WP7b n=30x2: cargo test --test planning_ab_battery -- --ignored --nocapture"]
fn flat_vs_hierarchical_n30_fixed_budget() {
    let started = Instant::now();
    let mut flat_ok = 0usize;
    let mut hier_ok = 0usize;
    let mut flat_requests = 0usize;
    let mut hier_requests = 0usize;
    let mut flat_time = Duration::ZERO;
    let mut hier_time = Duration::ZERO;

    for i in 0..30 {
        let target = 100 + i;
        // Brazo plano.
        let flat_server = MockServer::spawn(target);
        let temp_flat = tempfile::tempdir().expect("tempdir flat");
        prepare_project(temp_flat.path(), target);
        let registry_dir = tempfile::tempdir().expect("registry tempdir");
        let registry_path = registry_dir.path().join("registry.json");
        let mock_registry = json!({"profiles": [{
            "id": "mock", "endpoint": flat_server.url(), "model": "mock",
            "context_window": 8192, "max_output_tokens": 4096,
            "task_classes": ["planning", "decomposition", "code_edit", "code_review",
                "verification", "summarization", "extraction", "classification",
                "tool_calling", "general"]
        }]});
        std::fs::write(&registry_path, mock_registry.to_string()).expect("write registry");
        let t0 = Instant::now();
        let out_flat = run_auto(&flat_server.url(), temp_flat.path(), false, &registry_path);
        flat_time += t0.elapsed();
        flat_requests += flat_server.requests();
        let stdout_flat = String::from_utf8_lossy(&out_flat.stdout);
        let stderr_flat = String::from_utf8_lossy(&out_flat.stderr);
        let ok_flat = out_flat.status.success()
            && tests_pass(temp_flat.path())
            && stdout_flat.contains("Aceptación de `auto`");
        assert!(
            ok_flat,
            "plano tarea {i} falló: status={:?}\nstdout={stdout_flat}\nstderr={stderr_flat}",
            out_flat.status.code()
        );
        flat_ok += 1;

        // Brazo jerárquico.
        let hier_server = MockServer::spawn(target);
        let temp_hier = tempfile::tempdir().expect("tempdir hier");
        prepare_project(temp_hier.path(), target);
        let hier_registry = registry_dir.path().join("hier_registry.json");
        let mock_registry = json!({"profiles": [{
            "id": "mock", "endpoint": hier_server.url(), "model": "mock",
            "context_window": 8192, "max_output_tokens": 4096,
            "task_classes": ["planning", "decomposition", "code_edit", "code_review",
                "verification", "summarization", "extraction", "classification",
                "tool_calling", "general"]
        }]});
        std::fs::write(&hier_registry, mock_registry.to_string()).expect("write hier registry");
        let t1 = Instant::now();
        let out_hier = run_auto(&hier_server.url(), temp_hier.path(), true, &hier_registry);
        hier_time += t1.elapsed();
        hier_requests += hier_server.requests();
        let stdout_hier = String::from_utf8_lossy(&out_hier.stdout);
        let stderr_hier = String::from_utf8_lossy(&out_hier.stderr);
        let hierarchical_path = stdout_hier.contains("Ejecutando el árbol jerárquico")
            && stdout_hier.contains("Plan estructurado completado");
        let no_fallback = !stderr_hier.contains("se reintenta con el ejecutor secuencial")
            && !stdout_hier.contains("se reintenta con el ejecutor secuencial");
        let ok_hier = out_hier.status.success()
            && tests_pass(temp_hier.path())
            && hierarchical_path
            && no_fallback;
        assert!(
            ok_hier,
            "jerárquico tarea {i} falló: status={:?} hierarchical={hierarchical_path} no_fallback={no_fallback}\nstdout={stdout_hier}\nstderr={stderr_hier}",
            out_hier.status.code()
        );
        hier_ok += 1;
    }

    println!(
        "planificación n=30: plano {flat_ok}/30 (requests={flat_requests}, {:.1}ms/tarea); \
         jerárquico {hier_ok}/30 (requests={hier_requests}, {:.1}ms/tarea); total {:.1}s",
        flat_time.as_millis() as f64 / 30.0,
        hier_time.as_millis() as f64 / 30.0,
        started.elapsed().as_secs_f64()
    );
    assert_eq!(flat_ok, 30);
    assert_eq!(hier_ok, 30);
    assert!(
        hier_requests >= flat_requests,
        "el jerárquico debe consumir al menos las mismas peticiones ({hier_requests} vs {flat_requests})"
    );
}
