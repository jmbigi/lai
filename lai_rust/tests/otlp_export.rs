//! Test de integración del exportador OTLP/HTTP JSON (REQ-042 / Regla 15).
//!
//! Requiere `--features otel`. Levanta un colector HTTP mock local, inicializa
//! el exportador OTLP hacia `<mock>/v1/traces`, registra una llamada LLM real
//! en `telemetry::record_llm_call` y verifica que el colector recibe un span
//! `chat <modelo>` con los atributos `gen_ai.*` esperados.

use std::io::{Read, Write};
use std::net::TcpListener;
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::Duration;

fn start_collector() -> (String, Arc<Mutex<Vec<String>>>, thread::JoinHandle<()>) {
    let listener = TcpListener::bind("127.0.0.1:0").expect("bind collector");
    let address = listener.local_addr().expect("collector address");
    let captured = Arc::new(Mutex::new(Vec::new()));
    let captured_thread = Arc::clone(&captured);
    let handle = thread::spawn(move || {
        let (mut stream, _) = listener.accept().expect("accept OTLP request");
        let _ = stream.set_read_timeout(Some(Duration::from_secs(5)));
        let mut buffer = Vec::new();
        let mut chunk = [0_u8; 8192];
        let mut expected: Option<usize> = None;
        loop {
            let read = match stream.read(&mut chunk) {
                Ok(0) | Err(_) => break,
                Ok(n) => n,
            };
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
        captured_thread
            .lock()
            .expect("captured lock")
            .push(String::from_utf8_lossy(&buffer).to_string());
        let response_body = "{}";
        let response = format!(
            "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
            response_body.len(),
            response_body
        );
        let _ = stream.write_all(response.as_bytes());
        let _ = stream.flush();
    });
    (format!("http://{address}/v1/traces"), captured, handle)
}

fn attribute_value(span: &serde_json::Value, key: &str) -> Option<String> {
    let attributes = span.get("attributes")?.as_array()?;
    let attribute = attributes
        .iter()
        .find(|a| a.get("key") == Some(&serde_json::json!(key)))?;
    let value = attribute.get("value")?.as_object()?;
    if let Some(text) = value.get("stringValue").and_then(|v| v.as_str()) {
        return Some(text.to_string());
    }
    if let Some(number) = value.get("intValue") {
        return Some(match number {
            serde_json::Value::String(s) => s.clone(),
            other => other.to_string(),
        });
    }
    None
}

#[test]
fn otlp_http_json_exports_gen_ai_span_attributes() {
    let (endpoint, captured, handle) = start_collector();
    let guard = lai::otel::init_otlp_exporter(&endpoint).expect("init OTLP exporter");
    lai::telemetry::Telemetry::init(lai::telemetry::TelemetryConfig {
        log_dir: None,
        ..Default::default()
    })
    .expect("init telemetry");

    lai::telemetry::record_llm_call(
        "task-otlp-42",
        "qwen3:8b",
        Some(12),
        Some(3),
        None,
        None,
        Duration::from_millis(25),
        true,
        None,
    );
    drop(guard);
    handle.join().expect("collector thread");

    let requests = captured.lock().expect("captured lock");
    assert_eq!(requests.len(), 1, "se esperaba una petición OTLP");
    let raw = &requests[0];
    assert!(
        raw.starts_with("POST /v1/traces HTTP/1.1\r\n"),
        "ruta OTLP incorrecta: {}",
        raw.lines().next().unwrap_or("")
    );
    assert!(
        raw.to_ascii_lowercase()
            .contains("content-type: application/json"),
        "la petición OTLP debe ser HTTP JSON"
    );
    let body = raw.split("\r\n\r\n").nth(1).expect("cuerpo HTTP del span");
    let json: serde_json::Value = serde_json::from_str(body).expect("cuerpo OTLP JSON válido");
    let span = &json["resourceSpans"][0]["scopeSpans"][0]["spans"][0];
    assert_eq!(span["name"], "chat qwen3:8b");
    assert_eq!(
        attribute_value(span, "gen_ai.operation.name").as_deref(),
        Some("chat")
    );
    assert_eq!(
        attribute_value(span, "gen_ai.request.model").as_deref(),
        Some("qwen3:8b")
    );
    assert_eq!(
        attribute_value(span, "gen_ai.response.model").as_deref(),
        Some("qwen3:8b")
    );
    assert_eq!(
        attribute_value(span, "gen_ai.usage.input_tokens").as_deref(),
        Some("12")
    );
    assert_eq!(
        attribute_value(span, "gen_ai.usage.output_tokens").as_deref(),
        Some("3")
    );
    assert_eq!(
        attribute_value(span, "lai.task_id").as_deref(),
        Some("task-otlp-42")
    );
}
