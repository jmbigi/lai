//! Test e2e de `lai auto --streaming` con SSE real (REQ-042 / P6).
//!
//! Un servidor mock OpenAI-compatible devuelve dos respuestas SSE: la primera
//! con `write_file` incremental y la segunda con texto de cierre. Verifica que
//! `auto --streaming` usa `stream:true`, edita el archivo, acepta y registra
//! eventos `LlmCall` en la telemetría.

use std::io::{Read, Write};
use std::net::{SocketAddr, TcpListener, TcpStream};
use std::path::Path;
use std::process::{Command, Output};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::Arc;
use std::thread;
use std::time::{Duration, Instant};

use serde_json::json;

struct MockSseServer {
    address: SocketAddr,
    counter: Arc<AtomicUsize>,
    saw_stream_true: Arc<AtomicBool>,
    shutdown: Arc<AtomicBool>,
    handle: Option<thread::JoinHandle<()>>,
}

impl MockSseServer {
    fn spawn() -> Self {
        let listener = TcpListener::bind("127.0.0.1:0").expect("bind mock sse");
        listener.set_nonblocking(true).expect("nonblocking");
        let address = listener.local_addr().expect("mock address");
        let counter = Arc::new(AtomicUsize::new(0));
        let saw_stream_true = Arc::new(AtomicBool::new(false));
        let shutdown = Arc::new(AtomicBool::new(false));
        let counter_thread = Arc::clone(&counter);
        let saw_thread = Arc::clone(&saw_stream_true);
        let shutdown_thread = Arc::clone(&shutdown);
        let handle = thread::spawn(move || {
            let deadline = Instant::now() + Duration::from_secs(60);
            while !shutdown_thread.load(Ordering::Relaxed) && Instant::now() < deadline {
                match listener.accept() {
                    Ok((stream, _)) => {
                        let _ = handle_connection(stream, &counter_thread, &saw_thread);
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
            saw_stream_true,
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

impl Drop for MockSseServer {
    fn drop(&mut self) {
        self.shutdown.store(true, Ordering::Relaxed);
        if let Some(handle) = self.handle.take() {
            let _ = handle.join();
        }
    }
}

fn sse_response(events: &[serde_json::Value]) -> String {
    let mut body = String::new();
    for event in events {
        body.push_str("data: ");
        body.push_str(&event.to_string());
        body.push_str("\n\n");
    }
    body.push_str("data: [DONE]\n\n");
    body
}

fn write_file_events() -> String {
    sse_response(&[
        json!({"choices":[{"delta":{"role":"assistant","content":null,"tool_calls":[
            {"index":0,"id":"call-sse-1","type":"function",
             "function":{"name":"write_file","arguments":"{\"path\":\"app.py\","}}
        ]},"finish_reason":null}]}),
        json!({"choices":[{"delta":{"tool_calls":[
            {"index":0,"function":{"arguments":"\"content\":\"def value(n):\\n    return 100\\n\"}"}}
        ]},"finish_reason":"tool_calls"}],"usage":{"prompt_tokens":15,"completion_tokens":8,"total_tokens":23}}),
    ])
}

fn stop_events() -> String {
    sse_response(&[
        json!({"choices":[{"delta":{"role":"assistant","content":"Listo."},"finish_reason":null}]}),
        json!({"choices":[{"delta":{},"finish_reason":"stop"}],"usage":{"prompt_tokens":10,"completion_tokens":2,"total_tokens":12}}),
    ])
}

fn handle_connection(
    mut stream: TcpStream,
    counter: &AtomicUsize,
    saw_stream_true: &AtomicBool,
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
    let is_chat = first_line.starts_with("POST ") && first_line.contains("/chat/completions");
    if is_chat {
        let text = String::from_utf8_lossy(&buffer);
        if text.contains("\"stream\":true") {
            saw_stream_true.store(true, Ordering::SeqCst);
        }
        let index = counter.fetch_add(1, Ordering::SeqCst);
        let body = if index == 0 {
            write_file_events()
        } else {
            stop_events()
        };
        let headers =
            "HTTP/1.1 200 OK\r\nContent-Type: text/event-stream\r\nConnection: close\r\n\r\n";
        stream.write_all(headers.as_bytes())?;
        // Dividir el cuerpo en dos escrituras para ejercitar el buffer SSE.
        let split = body.len() / 2;
        let (first, second) = body.split_at(split);
        stream.write_all(first.as_bytes())?;
        stream.flush()?;
        thread::sleep(Duration::from_millis(5));
        stream.write_all(second.as_bytes())?;
        stream.flush()?;
    } else if first_line.starts_with("POST ") {
        let body = json!({"n_tokens": 0, "tokens": []}).to_string();
        let response = format!(
            "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
            body.len(),
            body
        );
        stream.write_all(response.as_bytes())?;
        stream.flush()?;
    } else {
        let body = json!({"default_generation_settings": {"n_ctx": 8192}}).to_string();
        let response = format!(
            "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
            body.len(),
            body
        );
        stream.write_all(response.as_bytes())?;
        stream.flush()?;
    }
    Ok(())
}

fn prepare_project(root: &Path) {
    std::fs::write(root.join("app.py"), "def value(n):\n    return 0\n").expect("write app");
    std::fs::write(
        root.join("test_app.py"),
        "from app import value\n\n\ndef test_value():\n    assert value(1) == 100\n\n\nif __name__ == '__main__':\n    test_value()\n    print('TESTS_OK')\n",
    )
    .expect("write test");
}

fn run_auto_streaming(url: &str, root: &Path, log_dir: &Path) -> Output {
    Command::new(env!("CARGO_BIN_EXE_lai"))
        .args([
            "--base-url",
            url,
            "--model",
            "mock",
            "auto",
            "Corrige app.py para que value(1) devuelva 100",
            "--streaming",
            "--max-iterations",
            "4",
            "--profile",
            "atomic",
        ])
        .current_dir(root)
        .env("LAI_CONTEXT_WINDOW", "8192")
        .env("LAI_AUTO_TEST_TIMEOUT", "60")
        .env("LAI_TOOL_CLASSIFIER", "0")
        .env("LAI_LOG_DIR", log_dir)
        .env_remove("LAI_TEST_CMD")
        .env_remove("LAI_HIERARCHICAL_AUTO")
        .env_remove("LAI_AUTO_TEST_MAX_RUNS")
        .output()
        .expect("run lai auto --streaming")
}

#[test]
fn auto_streaming_edits_accepts_and_records_llm_calls() {
    let server = MockSseServer::spawn();
    let workspace = tempfile::tempdir().expect("temp workspace");
    let log_dir = tempfile::tempdir().expect("temp logs");
    prepare_project(workspace.path());

    let output = run_auto_streaming(&server.url(), workspace.path(), log_dir.path());
    let stdout = String::from_utf8_lossy(&output.stdout);
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(
        output.status.success(),
        "auto --streaming falló:\nstdout={stdout}\nstderr={stderr}"
    );
    assert!(
        stdout.contains("Aceptación de `auto`"),
        "falta aceptación de auto:\n{stdout}"
    );
    assert!(server.requests() >= 2, "el mock debe recibir >=2 llamadas");
    assert!(
        server.saw_stream_true.load(Ordering::SeqCst),
        "auto --streaming debe enviar stream:true"
    );
    let app = std::fs::read_to_string(workspace.path().join("app.py")).expect("app.py");
    assert!(app.contains("return 100"), "app.py no fue editado: {app}");

    let telemetry = log_dir.path().join("telemetry.jsonl");
    let raw = std::fs::read_to_string(&telemetry).expect("telemetry.jsonl");
    let llm_events: Vec<serde_json::Value> = raw
        .lines()
        .filter_map(|line| serde_json::from_str::<serde_json::Value>(line).ok())
        .filter(|event| event["type"] == "LlmCall")
        .collect();
    assert!(
        llm_events.len() >= 2,
        "se esperaban >=2 LlmCall en streaming, hubo {}: {raw}",
        llm_events.len()
    );
    assert!(
        llm_events.iter().all(|event| event["success"] == true),
        "todos los LlmCall de la corrida deben ser exitosos: {llm_events:?}"
    );
    assert!(
        llm_events
            .iter()
            .any(|event| event["prompt_tokens"] == 15 && event["completion_tokens"] == 8),
        "faltan tokens de usage del stream: {llm_events:?}"
    );
}
