//! Batería pre-registrada del bucle autónomo (WP5, n=20).
//!
//! Referencia: `DOCS/PREREGISTRO_BUCLE_AUTONOMO_2026-12-17.md`.
//! Ejecuta `lai auto` real contra un servidor HTTP OpenAI-compatible guionizado:
//! 16 tareas resolubles con 1–5 ediciones y 4 no resolubles con presupuesto
//! acotado. Mide aceptación, parada limpia y el número real de turnos.

use std::io::{Read, Write};
use std::net::{SocketAddr, TcpListener, TcpStream};
use std::path::Path;
use std::process::{Command, Output};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::Arc;
use std::thread;
use std::time::{Duration, Instant};

use serde_json::json;

fn app_version(correct: &[u32], fallback: i32) -> String {
    format!("def value(n):\n    return 100 if n in {correct:?} else {fallback}\n")
}

fn tool_call(content: &str, id: &str) -> serde_json::Value {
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
                        "arguments": json!({"path": "app.py", "content": content}).to_string(),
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
            let deadline = Instant::now() + Duration::from_secs(120);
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
    script: &[serde_json::Value],
    counter: &AtomicUsize,
) -> std::io::Result<()> {
    // En Windows el socket aceptado puede heredar el modo no bloqueante del
    // listener; leer sin normalizar produce WouldBlock y cierra la conexión.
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
        let index = counter.fetch_add(1, Ordering::SeqCst);
        script
            .get(index)
            .cloned()
            .unwrap_or_else(stop_response)
            .to_string()
    } else if is_post {
        // /tokenize u otra sonda: no consume el guion de chat.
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

/// Guion de una tarea resoluble con `d` ediciones (cada edición corrige un
/// input más). El mock debe consumir ≈2*d turnos (tool_call + stop).
fn solvable_script(d: usize) -> Vec<serde_json::Value> {
    let mut script = Vec::new();
    for step in 1..=d {
        let correct: Vec<u32> = (1..=step as u32).collect();
        script.push(tool_call(&app_version(&correct, -999), &format!("s{step}")));
        script.push(stop_response());
    }
    script
}

/// Guion no resoluble: edita con valores distintos que nunca pasan los tests.
fn unsolvable_script() -> Vec<serde_json::Value> {
    let mut script = Vec::new();
    for (index, fallback) in [-111, -222, -333].iter().enumerate() {
        script.push(tool_call(
            &app_version(&[], *fallback),
            &format!("u{index}"),
        ));
        script.push(stop_response());
    }
    script
}

fn prepare_project(root: &Path, tests: usize) {
    let mut test = String::from("from app import value\n\n");
    for n in 1..=tests {
        test.push_str(&format!(
            "\n\ndef test_{n}():\n    assert value({n}) == 100\n"
        ));
    }
    std::fs::write(root.join("test_app.py"), test).expect("write tests");
    std::fs::write(root.join("app.py"), app_version(&[], -999)).expect("write app");
}

fn run_auto(url: &str, root: &Path, max_iterations: u32) -> Output {
    Command::new(env!("CARGO_BIN_EXE_lai"))
        .args([
            "--base-url",
            url,
            "--model",
            "mock",
            "auto",
            "Corrige los tests de app.py",
            "--max-iterations",
            &max_iterations.to_string(),
        ])
        .current_dir(root)
        .env("LAI_CONTEXT_WINDOW", "8192")
        .env("LAI_AUTO_TEST_TIMEOUT", "60")
        .env("LAI_TOOL_CLASSIFIER", "0")
        .env_remove("LAI_TEST_CMD")
        .env_remove("LAI_LOG_DIR")
        .env_remove("LAI_AUTO_TEST_MAX_RUNS")
        .output()
        .expect("run lai auto")
}

#[test]
#[ignore = "campaña WP5 n=20 e2e (~2-3 min): cargo test --test autonomy_loop_battery -- --ignored --nocapture"]
fn autonomy_loop_battery_n20() {
    let started = Instant::now();
    let mut solvable_ok = 0usize;
    let mut unsolvable_clean = 0usize;
    let mut max_requests = 0usize;

    // 16 tareas resolubles: 4 por cada duración 1..=5? 4*(1+2+3+4)? Usamos
    // duraciones distribuidas: 4 de 1, 4 de 2, 3 de 3, 3 de 4, 2 de 5 = 16.
    let durations = [1, 1, 1, 1, 2, 2, 2, 2, 3, 3, 3, 4, 4, 4, 5, 5];
    for (index, d) in durations.iter().enumerate() {
        println!("→ resoluble {index} d={d}");
        let server = MockServer::spawn(solvable_script(*d));
        let temp = tempfile::tempdir().expect("tempdir");
        prepare_project(temp.path(), *d);
        let max_iterations = (2 * d + 4) as u32;
        let output = run_auto(&server.url(), temp.path(), max_iterations);
        let stdout = String::from_utf8_lossy(&output.stdout);
        let stderr = String::from_utf8_lossy(&output.stderr);
        let requests = server.requests();
        max_requests = max_requests.max(requests);
        let passed = output.status.success()
            && stdout.contains("Tests passed after edits")
            && stdout.contains("Aceptación de `auto`");
        assert!(
            passed,
            "resoluble índice={index} d={d} no terminó en verde (requests={requests}):\nstdout={stdout}\nstderr={stderr}"
        );
        assert!(
            requests >= *d,
            "resoluble índice={index} d={d}: el mock debió consumir >= d turnos, consumió {requests}"
        );
        assert!(
            requests <= 2 * d + 2,
            "resoluble índice={index} d={d}: demasiados turnos ({requests} > {})",
            2 * d + 2
        );
        solvable_ok += 1;
    }

    // 4 tareas no resolubles: deben parar limpias dentro de max_iterations.
    let max_iterations = 4u32;
    for index in 0..4 {
        println!("→ no resoluble {index}");
        let server = MockServer::spawn(unsolvable_script());
        let temp = tempfile::tempdir().expect("tempdir");
        prepare_project(temp.path(), 2);
        let output = run_auto(&server.url(), temp.path(), max_iterations);
        let stdout = String::from_utf8_lossy(&output.stdout);
        let stderr = String::from_utf8_lossy(&output.stderr);
        let requests = server.requests();
        max_requests = max_requests.max(requests);
        let clean_stop = !output.status.success()
            && !stdout.contains("Aceptación de `auto`")
            && (stderr.contains("NO puede declararse exitoso")
                || stderr.contains("estancamiento")
                || stderr.contains("presupuesto"))
            && requests <= max_iterations as usize + 1;
        assert!(
            clean_stop,
            "no resoluble índice={index} no paró limpio (requests={requests}):\nstdout={stdout}\nstderr={stderr}"
        );
        unsolvable_clean += 1;
    }

    let elapsed = started.elapsed();
    println!(
        "bucle autónomo n=20: resolubles {solvable_ok}/16, no resolubles limpias {unsolvable_clean}/4, \
         max_requests={max_requests}, tiempo={:.1}s",
        elapsed.as_secs_f64()
    );
    assert_eq!(solvable_ok, 16);
    assert_eq!(unsolvable_clean, 4);
    assert!(
        elapsed < Duration::from_secs(300),
        "batería excedió 300 s: {elapsed:?}"
    );
}
