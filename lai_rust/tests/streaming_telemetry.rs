//! Test de integración del streaming SSE real en LlmClient (REQ-042 / P6).
//!
//! Un servidor HTTP mock local devuelve tres eventos `data:` (contenido,
//! tool_call incremental y usage) partidos en dos escrituras de red, más
//! `[DONE]`. Se comprueba que el cliente ensambla el mensaje, emite los deltas
//! y registra un evento `LlmCall` con uso real en `telemetry.jsonl`.

use std::io::{Read, Write};
use std::net::TcpListener;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::thread;
use std::time::Duration;

use lai::llm::{LlmClient, Message};

fn spawn_sse_server() -> (String, Arc<AtomicBool>, thread::JoinHandle<()>) {
    let listener = TcpListener::bind("127.0.0.1:0").expect("bind sse mock");
    let address = listener.local_addr().expect("sse mock address");
    let saw_tools = Arc::new(AtomicBool::new(false));
    let saw_tools_thread = Arc::clone(&saw_tools);
    let handle = thread::spawn(move || {
        let (mut stream, _) = listener.accept().expect("accept request");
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
        let request_text = String::from_utf8_lossy(&buffer).to_string();
        saw_tools_thread.store(
            request_text.contains("\"stream\":true") && request_text.contains("\"tools\""),
            Ordering::SeqCst,
        );
        let headers =
            "HTTP/1.1 200 OK\r\nContent-Type: text/event-stream\r\nConnection: close\r\n\r\n";
        let _ = stream.write_all(headers.as_bytes());
        let first = concat!(
            "data: {\"choices\":[{\"delta\":{\"content\":\"Hola \"},\"finish_reason\":null}]}\n\n",
            "data: {\"choices\":[{\"delta\":{\"content\":\"mundo\",\"tool_calls\":[",
            "{\"index\":0,\"id\":\"call_1\",\"type\":\"function\",",
            "\"function\":{\"name\":\"read_file\",\"arguments\":\"{\\\"path\\\":\"}}",
            "]},\"finish_reason\":null}]}\n\n"
        );
        let _ = stream.write_all(first.as_bytes());
        let _ = stream.flush();
        thread::sleep(Duration::from_millis(10));
        let second = concat!(
            "data: {\"choices\":[{\"delta\":{\"tool_calls\":[{\"index\":0,",
            "\"function\":{\"arguments\":\"\\\"a.py\\\"}\"}}]},\"finish_reason\":\"tool_calls\"}]}\n\n",
            "data: {\"choices\":[],\"usage\":{\"prompt_tokens\":20,",
            "\"completion_tokens\":5,\"total_tokens\":25}}\n\n",
            "data: [DONE]\n\n"
        );
        let _ = stream.write_all(second.as_bytes());
        let _ = stream.flush();
    });
    (format!("http://{address}/v1"), saw_tools, handle)
}

#[test]
fn streaming_sse_emits_deltas_assembles_tool_call_and_records_llm_call() {
    let (base_url, saw_tools, handle) = spawn_sse_server();
    let log_dir = tempfile::tempdir().expect("temp log dir");
    lai::telemetry::Telemetry::init(lai::telemetry::TelemetryConfig {
        log_dir: Some(log_dir.path().to_path_buf()),
        ..Default::default()
    })
    .expect("init telemetry");

    let client = LlmClient::new(base_url, "mock-model".to_string())
        .with_task_id("task-stream-1")
        .with_supports_native_tools(true);
    let mut deltas: Vec<String> = Vec::new();
    let outcome = tokio_test_block_on(async {
        client
            .chat_with_native_tools_streaming(
                vec![Message {
                    role: "user".to_string(),
                    content: "lee a.py".to_string(),
                    tool_calls: None,
                    tool_call_id: None,
                    name: None,
                }],
                Some(vec![]),
                None,
                |delta| deltas.push(delta.to_string()),
            )
            .await
    })
    .expect("streaming call ok");
    handle.join().expect("sse mock thread");

    assert!(
        saw_tools.load(Ordering::SeqCst),
        "debe pedir stream:true con tools"
    );
    assert_eq!(deltas, vec!["Hola ".to_string(), "mundo".to_string()]);
    assert_eq!(outcome.message.content, "Hola mundo");
    assert_eq!(outcome.finish_reason.as_deref(), Some("tool_calls"));
    let calls = outcome.message.tool_calls.as_ref().expect("tool_calls");
    assert_eq!(calls.len(), 1);
    assert_eq!(calls[0].id, "call_1");
    assert_eq!(calls[0].function.name, "read_file");
    assert_eq!(calls[0].function.arguments, "{\"path\":\"a.py\"}");
    assert_eq!(outcome.usage["prompt_tokens"], 20);
    assert_eq!(outcome.usage["completion_tokens"], 5);

    let log = std::fs::read_to_string(log_dir.path().join("telemetry.jsonl"))
        .expect("telemetry.jsonl escrito");
    let event: serde_json::Value = log
        .lines()
        .filter_map(|line| serde_json::from_str::<serde_json::Value>(line).ok())
        .find(|event| event["type"] == "LlmCall")
        .expect("evento LlmCall");
    assert_eq!(event["task_id"], "task-stream-1");
    assert_eq!(event["model"], "mock-model");
    assert_eq!(event["prompt_tokens"], 20);
    assert_eq!(event["completion_tokens"], 5);
    assert_eq!(event["success"], true);
    assert!(event["duration_ms"].as_u64().is_some());
}

fn tokio_test_block_on<F: std::future::Future>(future: F) -> F::Output {
    tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .expect("tokio runtime")
        .block_on(future)
}
