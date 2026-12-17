//! Batería pre-registrada de ejecución jerárquica e2e (WP7, n=10 + fallo).
//!
//! Referencia: `DOCS/PREREGISTRO_JERARQUICO_E2E_2026-12-17.md`.
//! Ejecuta `lai auto --structured-planning --planner deterministic` contra un
//! mock OpenAI-compatible dinámico. Verifica que la ruta jerárquica completa
//! (sin fallback al ejecutor plano) y que una hoja fallida no declara éxito ni
//! corrompe archivos.

use std::io::{Read, Write};
use std::net::{SocketAddr, TcpListener, TcpStream};
use std::path::Path;
use std::process::{Command, Output};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::Arc;
use std::thread;
use std::time::{Duration, Instant};

use serde_json::{json, Value};

const APP_FIXED: &str = "def value(n):\n    return 100\n";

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

fn tool_call_response(path: &str, content: &str, id: &str) -> Value {
    chat_response(
        json!({
            "role": "assistant",
            "content": null,
            "tool_calls": [{
                "id": id,
                "type": "function",
                "function": {
                    "name": "write_file",
                    "arguments": json!({"path": path, "content": content}).to_string(),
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
    fn spawn(mode: &'static str) -> Self {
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
            let deadline = Instant::now() + Duration::from_secs(180);
            while !shutdown_thread.load(Ordering::Relaxed) && Instant::now() < deadline {
                match listener.accept() {
                    Ok((stream, _)) => {
                        let _ = handle_connection(stream, mode, &counter_thread);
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
    mode: &str,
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
        if mode == "always_prose" || last_role == "tool" {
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
                tool_call_response("app.py", APP_FIXED, "call-fix")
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

fn prepare_project(root: &Path) {
    std::fs::write(root.join("app.py"), "def value(n):\n    return 0\n").expect("write app.py");
    std::fs::write(
        root.join("test_app.py"),
        "from app import value\n\n\ndef test_value():\n    assert value(1) == 100\n\n\nif __name__ == '__main__':\n    test_value()\n    print('TESTS_OK')\n",
    )
    .unwrap();
}

fn run_structured_auto(url: &str, registry_path: &Path, root: &Path) -> Output {
    Command::new(env!("CARGO_BIN_EXE_lai"))
        .args([
            "--base-url",
            url,
            "--model",
            "mock",
            "auto",
            "Corrige los tests de app.py",
            "--structured-planning",
            "--planner",
            "deterministic",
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
        .env_remove("LAI_HIERARCHICAL_AUTO")
        .output()
        .expect("run lai auto --structured-planning")
}

fn project_tests_pass(root: &Path) -> bool {
    Command::new("python")
        .arg("test_app.py")
        .current_dir(root)
        .output()
        .map(|out| {
            out.status.success() && String::from_utf8_lossy(&out.stdout).contains("TESTS_OK")
        })
        .unwrap_or(false)
}

#[test]
#[ignore = "campaña WP7 n=10 + fallo: cargo test --test hierarchy_e2e_battery -- --ignored --nocapture"]
fn hierarchy_e2e_battery_n10_and_failed_leaf() {
    let server = MockServer::spawn("ok");
    let registry_dir = tempfile::tempdir().expect("registry tempdir");
    let registry_path = registry_dir.path().join("registry.json");
    let mock_registry = json!({
        "profiles": [{
            "id": "mock",
            "endpoint": server.url(),
            "model": "mock",
            "context_window": 8192,
            "max_output_tokens": 4096,
            "task_classes": [
                "planning", "decomposition", "code_edit", "code_review",
                "verification", "summarization", "extraction", "classification",
                "tool_calling", "general"
            ]
        }]
    });
    std::fs::write(&registry_path, mock_registry.to_string()).expect("write mock registry");

    let started = Instant::now();
    let mut completed = 0usize;

    for index in 0..10 {
        let temp = tempfile::tempdir().expect("tempdir");
        prepare_project(temp.path());
        let output = run_structured_auto(&server.url(), &registry_path, temp.path());
        let stdout = String::from_utf8_lossy(&output.stdout);
        let stderr = String::from_utf8_lossy(&output.stderr);
        let hierarchical = stdout.contains("Ejecutando el árbol jerárquico")
            && stdout.contains("Plan estructurado completado");
        let no_fallback = !stderr.contains("se reintenta con el ejecutor secuencial")
            && !stdout.contains("se reintenta con el ejecutor secuencial");
        assert!(
            output.status.success() && hierarchical && no_fallback && project_tests_pass(temp.path()),
            "corrida jerárquica {index} falló: status={:?} hierarchical={hierarchical} no_fallback={no_fallback}\nstdout={stdout}\nstderr={stderr}",
            output.status.code()
        );
        completed += 1;
    }

    // Caso de hoja fallida (sin LLM real que colabore): una sola hoja que debe
    // editar recibe prosa siempre; tras los nudges falla sin declarar éxito y
    // sin tocar el archivo.
    let original = std::env::current_dir().expect("cwd");
    let temp_fail = tempfile::tempdir().expect("tempdir fail");
    std::fs::write(temp_fail.path().join("app.py"), "VALUE = 0\n").unwrap();
    std::env::set_current_dir(temp_fail.path()).expect("chdir fail fixture");
    let prose_server = MockServer::spawn("always_prose");
    let profile = lai::routing::ModelProfile::new("mock", &prose_server.url(), "mock")
        .with_context(8192, 4096)
        .with_task_classes(lai::routing::TaskClass::all());
    let registry = lai::routing::ModelRegistry::new(vec![profile]).expect("registry");
    let routing_policy = lai::routing::RoutingPolicy::default();
    let plan = lai::planner::Plan {
        id: "fail-plan".to_string(),
        task_description: "Intenta editar app.py".to_string(),
        created_at: chrono::Utc::now().to_rfc3339(),
        updated_at: chrono::Utc::now().to_rfc3339(),
        steps: vec![lai::planner::PlanStep {
            id: "step-1".to_string(),
            name: "Try edit".to_string(),
            description: "Intenta editar app.py".to_string(),
            tool: Some("write_file".to_string()),
            arguments: json!({"path": "app.py"}),
            depends_on: vec![],
            verification_scope: lai::planner::VerificationScope::default(),
            estimated_tokens: 100,
            risk_level: "low".to_string(),
            contract: vec![],
        }],
        verification_scope: lai::planner::VerificationScope::default(),
        total_estimated_tokens: 100,
        status: lai::planner::PlanStatus::Draft,
    };
    let mut hierarchy = lai::hierarchy::Hierarchy::from_plan(
        &plan,
        &registry,
        &routing_policy,
        lai::hierarchy::HierarchyPolicy::default(),
    )
    .expect("hierarchy");
    let runtime = tokio::runtime::Runtime::new().unwrap();
    let result = runtime
        .block_on(hierarchy.execute_tree(&registry, &routing_policy, 3, None, None))
        .expect("execute_tree no debe devolver Err de infraestructura");
    let file_content = std::fs::read_to_string(temp_fail.path().join("app.py")).unwrap();
    std::env::set_current_dir(&original).expect("restore cwd");

    assert!(
        !result.success,
        "una hoja fallida no puede declarar éxito: {result:?}"
    );
    assert!(result.failed_step.is_some(), "{result:?}");
    assert_eq!(
        file_content, "VALUE = 0\n",
        "el archivo no debe corromperse"
    );

    println!(
        "jerárquico n=10: {completed}/10 completados sin fallback; hoja fallida: success={} failed_step={:?}; requests={}; tiempo={:.1}s",
        result.success,
        result.failed_step,
        server.requests() + prose_server.requests(),
        started.elapsed().as_secs_f64()
    );
    assert_eq!(completed, 10);
}
