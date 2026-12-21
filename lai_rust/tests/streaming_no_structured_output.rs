//! Verifica empíricamente que las rutas de streaming **no** envían salida
//! restringida aunque el `LlmClient` tenga un esquema configurado.
//!
//! Motivación: se afirmó que «`response_format` es inalcanzable en streaming»
//! basándose en que las funciones escriben `None` en el payload. Eso es lectura
//! de código. Este test lo comprueba sobre el **cuerpo HTTP real** que sale del
//! cliente, con un servidor local que lo captura.
//!
//! Si alguien hace que `chat_request` (o el constructor) lea `self.json_schema`,
//! este test falla: el cuerpo capturado contendría `response_format`.

use std::io::{Read, Write};
use std::net::TcpListener;
use std::sync::mpsc;

use lai::llm::{FunctionSchema, LlmClient, Message, ToolChoice, ToolSchema};

/// Arranca un servidor de un solo uso que captura el cuerpo y responde un SSE
/// mínimo válido. Devuelve (base_url, receptor del cuerpo).
fn capture_server() -> (String, mpsc::Receiver<String>) {
    let listener = TcpListener::bind("127.0.0.1:0").expect("bind");
    let port = listener.local_addr().unwrap().port();
    let (tx, rx) = mpsc::channel();

    std::thread::spawn(move || {
        if let Ok((mut stream, _)) = listener.accept() {
            let mut buf = Vec::new();
            let mut tmp = [0u8; 4096];
            // Leer cabeceras + cuerpo hasta tener content-length completo.
            loop {
                match stream.read(&mut tmp) {
                    Ok(0) => break,
                    Ok(n) => {
                        buf.extend_from_slice(&tmp[..n]);
                        let text = String::from_utf8_lossy(&buf).to_string();
                        if let Some(pos) = text.find("\r\n\r\n") {
                            let head = &text[..pos];
                            let len = head
                                .lines()
                                .find_map(|l| {
                                    let l = l.to_ascii_lowercase();
                                    l.strip_prefix("content-length:")
                                        .map(|v| v.trim().parse::<usize>().unwrap_or(0))
                                })
                                .unwrap_or(0);
                            if buf.len() >= pos + 4 + len {
                                break;
                            }
                        }
                    }
                    Err(_) => break,
                }
            }
            let text = String::from_utf8_lossy(&buf).to_string();
            let body = text
                .split_once("\r\n\r\n")
                .map(|(_, b)| b.to_string())
                .unwrap_or_default();
            let _ = tx.send(body);

            let sse = "data: {\"choices\":[{\"delta\":{\"content\":\"ok\"},\"finish_reason\":\"stop\"}]}\n\ndata: [DONE]\n\n";
            let resp = format!(
                "HTTP/1.1 200 OK\r\ncontent-type: text/event-stream\r\ncontent-length: {}\r\nconnection: close\r\n\r\n{}",
                sse.len(),
                sse
            );
            let _ = stream.write_all(resp.as_bytes());
            let _ = stream.flush();
        }
    });

    (format!("http://127.0.0.1:{port}/v1"), rx)
}

fn tools() -> Vec<ToolSchema> {
    vec![ToolSchema {
        schema_type: "function".into(),
        function: FunctionSchema {
            name: "read_file".into(),
            description: "Read a file".into(),
            parameters: serde_json::json!({
                "type": "object",
                "properties": {"path": {"type": "string"}},
                "required": ["path"]
            }),
        },
    }]
}

fn user_msg() -> Vec<Message> {
    vec![Message {
        role: "user".into(),
        content: "Lee config.py".into(),
        tool_calls: None,
        tool_call_id: None,
        name: None,
    }]
}

#[tokio::test]
async fn streaming_route_does_not_send_structured_output_even_if_client_has_schema() {
    let (base, rx) = capture_server();
    let client =
        LlmClient::new(base, "m".into()).with_json_schema(serde_json::json!({"type": "object"}));

    // La ruta de streaming, con herramientas y con el cliente "cargado" de esquema.
    let _ = client
        .chat_with_native_tools_streaming(user_msg(), Some(tools()), Some(ToolChoice::Auto), |_| {})
        .await;

    let body = rx
        .recv_timeout(std::time::Duration::from_secs(5))
        .expect("el servidor debe haber capturado el cuerpo");
    let json: serde_json::Value = serde_json::from_str(&body).expect("cuerpo JSON");

    assert!(
        json.get("response_format").is_none(),
        "streaming NO debe enviar response_format; cuerpo real: {body}"
    );
    assert!(
        json.get("json_schema").is_none(),
        "streaming NO debe enviar json_schema; cuerpo real: {body}"
    );
    assert!(
        json.get("grammar").is_none(),
        "streaming NO debe enviar grammar; cuerpo real: {body}"
    );
    assert!(
        json.get("tools").is_some(),
        "las herramientas sí deben ir; cuerpo real: {body}"
    );
}

#[tokio::test]
async fn non_streaming_route_rejects_tools_plus_schema() {
    let (base, _rx) = capture_server();
    let client =
        LlmClient::new(base, "m".into()).with_json_schema(serde_json::json!({"type": "object"}));

    let err = client
        .chat_with_native_tools_max_tokens(user_msg(), Some(tools()), Some(ToolChoice::Auto), 64)
        .await
        .expect_err("tools + esquema debe fallar antes de enviar");
    assert!(err.to_string().contains("tool calling"), "{err}");
}

/// El invariante vive en el cliente (`check_tools_vs_structured`), que es
/// donde reside el esquema, y se comprueba antes de cada envío con
/// herramientas. Validar solo el payload no bastaría: las rutas de
/// herramientas fijan `json_schema: None`.
#[test]
fn client_guard_rejects_tools_plus_structured_output() {
    let with_schema = LlmClient::new("http://127.0.0.1:11434/v1".into(), "m".into())
        .with_json_schema(serde_json::json!({"type": "object"}));

    assert!(
        with_schema
            .check_tools_vs_structured(Some(&tools()))
            .is_err(),
        "tools + json_schema en el cliente debe fallar"
    );
    assert!(
        with_schema.check_tools_vs_structured(None).is_ok(),
        "sin tools, la restricción es válida"
    );
    assert!(
        with_schema.check_tools_vs_structured(Some(&[])).is_ok(),
        "tools vacío no debe disparar el guard"
    );

    let with_grammar = LlmClient::new("http://127.0.0.1:11434/v1".into(), "m".into())
        .with_grammar("root ::= \"a\"".into());
    assert!(
        with_grammar
            .check_tools_vs_structured(Some(&tools()))
            .is_err(),
        "tools + grammar en el cliente debe fallar"
    );

    let clean = LlmClient::new("http://127.0.0.1:11434/v1".into(), "m".into());
    assert!(
        clean.check_tools_vs_structured(Some(&tools())).is_ok(),
        "sin restricción, tools es válido"
    );
}
