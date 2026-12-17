//! Batería e2e de estancamiento con un modelo guionizado (pre-registro
//! `DOCS/PREREGISTRO_ESTANCAMIENTO_2026-12-16.md`).
//!
//! Ejecuta `lai auto` real contra un servidor HTTP OpenAI-compatible que
//! responde un guion fijo sobre un proyecto pytest mínimo. No usa GPU ni
//! llama.cpp: mide las decisiones del arnés (progreso verificado, parada por
//! parche idéntico y ausencia de paradas prematuras).
//!
//! n = 30 corridas (10 por escenario). Además, una corrida con
//! `LAI_LOG_DIR` verifica que la traza correlaciona `task_id` y lleva
//! atributos `gen_ai.*`.

use std::io::{Read, Write};
use std::net::{SocketAddr, TcpListener, TcpStream};
use std::path::Path;
use std::process::{Command, Output};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::Arc;
use std::thread;
use std::time::{Duration, Instant};

use serde_json::json;

const REPS: usize = 10;

const TESTS: &str = "from app import value\n\n\ndef test_one():\n    assert value(1) == 100\n\n\ndef test_two():\n    assert value(2) == 100\n\n\ndef test_three():\n    assert value(3) == 100\n";

/// `app.py` que pasa los tests de `correct` y devuelve `fallback` en el resto.
fn app_version(correct: &[u32], fallback: i32) -> String {
    format!("def value(n):\n    return 100 if n in {correct:?} else {fallback}\n")
}

fn tool_call(path: &str, content: &str, id: &str) -> serde_json::Value {
    json!({
        "choices": [{
            "message": {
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
            },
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

fn script(scenario: &str) -> Vec<serde_json::Value> {
    match scenario {
        // 3 → 2 → 1 → 0 tests fallidos: debe terminar en verde.
        "converge" => vec![
            tool_call("app.py", &app_version(&[1], -999), "c1"),
            stop_response(),
            tool_call("app.py", &app_version(&[1, 2], -999), "c2"),
            stop_response(),
            tool_call("app.py", &app_version(&[1, 2, 3], -999), "c3"),
            stop_response(),
        ],
        // El mismo parche dos veces con el mismo fallo: debe detenerse.
        "identical" => {
            let same = app_version(&[], -888);
            vec![
                tool_call("app.py", &same, "s1"),
                stop_response(),
                tool_call("app.py", &same, "s2"),
                stop_response(),
                stop_response(),
            ]
        }
        // Cuatro parches irrelevantes con el mismo fallo: no debe parar antes
        // de agotar el presupuesto (no hay parche idéntico ni progreso).
        "different" => vec![
            tool_call("a.py", "x = 1\n", "f1"),
            stop_response(),
            tool_call("b.py", "y = 2\n", "f2"),
            stop_response(),
            tool_call("c.py", "z = 3\n", "f3"),
            stop_response(),
            tool_call("d.py", "w = 4\n", "f4"),
            stop_response(),
        ],
        other => panic!("escenario desconocido: {other}"),
    }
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
        listener
            .set_nonblocking(true)
            .expect("mock server nonblocking");
        let address = listener.local_addr().expect("mock address");
        let counter = Arc::new(AtomicUsize::new(0));
        let shutdown = Arc::new(AtomicBool::new(false));
        let counter_thread = Arc::clone(&counter);
        let shutdown_thread = Arc::clone(&shutdown);

        let handle = thread::spawn(move || {
            let deadline = Instant::now() + Duration::from_secs(300);
            while !shutdown_thread.load(Ordering::Relaxed) && Instant::now() < deadline {
                match listener.accept() {
                    Ok((stream, _)) => {
                        let _ = handle_connection(stream, &script, &counter_thread);
                    }
                    Err(error) if error.kind() == std::io::ErrorKind::WouldBlock => {
                        thread::sleep(Duration::from_millis(5));
                    }
                    Err(_) => {
                        // Un error transitorio de accept no debe tumbar el mock.
                        thread::sleep(Duration::from_millis(5));
                    }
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

fn handle_connection(
    mut stream: TcpStream,
    script: &[serde_json::Value],
    counter: &AtomicUsize,
) -> std::io::Result<()> {
    // En Windows el socket aceptado puede heredar modo no bloqueante del
    // listener; sin normalizar, el primer read puede fallar por WouldBlock.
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
            if let Some(end) = find_header_end(&buffer) {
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

    let method = buffer
        .split(|b| *b == b' ')
        .next()
        .map(|m| m.to_vec())
        .unwrap_or_default();
    let is_post = method == b"POST";
    let body = if is_post {
        let index = counter.fetch_add(1, Ordering::SeqCst);
        let payload = script.get(index).cloned().unwrap_or_else(stop_response);
        payload.to_string()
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

fn find_header_end(buffer: &[u8]) -> Option<usize> {
    buffer.windows(4).position(|window| window == b"\r\n\r\n")
}

fn prepare_project(root: &Path) {
    std::fs::write(root.join("test_app.py"), TESTS).expect("write tests");
    std::fs::write(root.join("app.py"), app_version(&[], -999)).expect("write app");
}

fn run_auto(url: &str, root: &Path, log_dir: Option<&Path>, max_test_runs: Option<u32>) -> Output {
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
            "10",
        ])
        .current_dir(root)
        .env("LAI_CONTEXT_WINDOW", "8192")
        .env("LAI_AUTO_TEST_TIMEOUT", "60")
        .env_remove("LAI_TEST_CMD")
        .env_remove("LAI_LOG_DIR")
        .env_remove("LAI_AUTO_TEST_MAX_RUNS");
    if let Some(dir) = log_dir {
        command.env("LAI_LOG_DIR", dir);
    }
    if let Some(runs) = max_test_runs {
        command.env("LAI_AUTO_TEST_MAX_RUNS", runs.to_string());
    }
    command.output().expect("run lai auto")
}

#[derive(Debug)]
struct Outcome {
    exit_ok: bool,
    stagnation: bool,
    passed: bool,
    duplicate_guard: bool,
}

fn classify(output: &Output) -> Outcome {
    let stdout = String::from_utf8_lossy(&output.stdout);
    let stderr = String::from_utf8_lossy(&output.stderr);
    Outcome {
        exit_ok: output.status.success(),
        stagnation: stderr.contains("estancamiento"),
        passed: stdout.contains("Tests passed after edits"),
        duplicate_guard: stdout.contains("La misma edición ya se aplicó"),
    }
}

#[test]
#[ignore = "campaña n=30 e2e (~5 min): cargo test --test stagnation_battery -- --ignored"]
fn stagnation_battery_n30() {
    let mut converge_ok = 0;
    let mut identical_stopped = 0;
    let mut different_premature = 0;

    for rep in 0..REPS {
        // converge: nunca debe detenerse una rama que reduce fallos.
        let server = MockServer::spawn(script("converge"));
        let temp = tempfile::tempdir().expect("tempdir");
        prepare_project(temp.path());
        let output = run_auto(&server.url(), temp.path(), None, None);
        let outcome = classify(&output);
        assert!(
            outcome.exit_ok && outcome.passed && !outcome.stagnation,
            "converge rep={rep} no debe fallar ni estancarse: {outcome:?}\nstdout={}\nstderr={}",
            String::from_utf8_lossy(&output.stdout),
            String::from_utf8_lossy(&output.stderr)
        );
        converge_ok += 1;

        // identical: el mismo parche no se repite indefinidamente.
        let server = MockServer::spawn(script("identical"));
        let temp = tempfile::tempdir().expect("tempdir");
        prepare_project(temp.path());
        let output = run_auto(&server.url(), temp.path(), None, None);
        let outcome = classify(&output);
        assert!(
            !outcome.exit_ok && (outcome.stagnation || outcome.duplicate_guard),
            "identical rep={rep} debía detenerse: {outcome:?}\nstdout={}\nstderr={}",
            String::from_utf8_lossy(&output.stdout),
            String::from_utf8_lossy(&output.stderr)
        );
        identical_stopped += 1;

        // different: cuatro parches distintos con el mismo fallo deben
        // acumularse y detenerse en el cuarto intento. Detenerse antes sería un
        // falso positivo (huella idéntica entre parches distintos).
        let server = MockServer::spawn(script("different"));
        let temp = tempfile::tempdir().expect("tempdir");
        prepare_project(temp.path());
        let output = run_auto(&server.url(), temp.path(), None, None);
        let outcome = classify(&output);
        let stderr = String::from_utf8_lossy(&output.stderr);
        let stopped_at_four =
            outcome.stagnation && stderr.contains("4 intentos con el mismo fallo");
        if outcome.stagnation && !stopped_at_four {
            different_premature += 1;
        }
        assert!(
            !outcome.exit_ok,
            "different rep={rep} debía terminar sin éxito (tests en rojo): {outcome:?}"
        );
        assert!(
            stopped_at_four,
            "different rep={rep} debía detenerse en el cuarto intento: {stderr}"
        );
    }

    println!(
        "batería estancamiento: converge {converge_ok}/{REPS} verde, \
         identical {identical_stopped}/{REPS} detenido, \
         different {different_premature}/{REPS} paradas prematuras"
    );
    assert_eq!(converge_ok, REPS);
    assert_eq!(identical_stopped, REPS);
    assert_eq!(different_premature, 0);
}

#[test]
fn trace_correlates_task_id_and_gen_ai_attributes() {
    let server = MockServer::spawn(script("converge"));
    let temp = tempfile::tempdir().expect("tempdir");
    let logs = temp.path().join("logs");
    prepare_project(temp.path());
    let output = run_auto(&server.url(), temp.path(), Some(&logs), None);
    assert!(
        output.status.success(),
        "la corrida de traza debía terminar en verde: {}",
        String::from_utf8_lossy(&output.stderr)
    );

    let content = std::fs::read_to_string(logs.join("telemetry.jsonl")).expect("telemetry.jsonl");
    let events: Vec<serde_json::Value> = content
        .lines()
        .map(|line| serde_json::from_str(line).expect("evento JSON"))
        .collect();

    let llm_calls: Vec<&serde_json::Value> = events
        .iter()
        .filter(|event| event["type"] == "LlmCall")
        .collect();
    assert!(!llm_calls.is_empty(), "debe haber llamadas al modelo");

    let task_ids: std::collections::BTreeSet<String> = llm_calls
        .iter()
        .filter_map(|event| event["task_id"].as_str().map(str::to_string))
        .collect();
    assert_eq!(
        task_ids.len(),
        1,
        "todas las llamadas de una corrida deben compartir task_id: {task_ids:?}"
    );
    let task_id = task_ids.into_iter().next().unwrap();
    assert_ne!(task_id, "unknown_task", "el task_id debe propagarse");

    for event in &llm_calls {
        assert_eq!(event["data"]["gen_ai.operation.name"], "chat");
        assert_eq!(event["data"]["gen_ai.request.model"], "mock");
        assert!(
            event["data"].get("gen_ai.usage.input_tokens").is_some(),
            "el evento debe declarar el uso de tokens (aunque sea null)"
        );
    }

    let task_start = events
        .iter()
        .find(|event| event["type"] == "TaskStart")
        .expect("TaskStart");
    let task_end = events
        .iter()
        .find(|event| event["type"] == "TaskEnd")
        .expect("TaskEnd");
    assert_eq!(task_start["task_id"], task_id);
    assert_eq!(task_end["task_id"], task_id);

    assert!(
        events
            .iter()
            .any(|event| event["type"] == "ToolCall" && event["task_id"] == task_id),
        "la tool call debe compartir el task_id"
    );
}

/// Con presupuesto suficiente de verificaciones (8), cuatro parches distintos
/// con el mismo fallo deben acumularse y detenerse en el cuarto intento.
/// El escenario `different` de `stagnation_battery_n30` usa el límite por
/// defecto (4), que solo permite dos intentos; por eso se mide aparte.
#[test]
#[ignore = "campaña n=10 e2e (~2 min): cargo test --test stagnation_battery -- --ignored"]
fn stagnation_branch_after_four_distinct_patches() {
    let mut stopped = 0;
    for rep in 0..REPS {
        let server = MockServer::spawn(script("different"));
        let temp = tempfile::tempdir().expect("tempdir");
        prepare_project(temp.path());
        let output = run_auto(&server.url(), temp.path(), None, Some(8));
        let stderr = String::from_utf8_lossy(&output.stderr);
        assert!(
            !output.status.success(),
            "different rep={rep} debía fallar (tests en rojo)"
        );
        assert!(
            stderr.contains("sin progreso; se detiene la rama"),
            "different rep={rep} debía acumular cuatro parches y parar la rama: {stderr}"
        );
        stopped += 1;
    }
    println!("StopBranch con 4 parches distintos: {stopped}/{REPS}");
    assert_eq!(stopped, REPS);
}
