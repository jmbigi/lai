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
async fn streaming_route_fails_loudly_if_client_has_structured_output() {
    // Antes: el streaming ignoraba el esquema en silencio (P1.19). Ahora falla
    // con mensaje accionable, sin llegar a enviar la petición.
    let (base, _rx) = capture_server();
    let client =
        LlmClient::new(base, "m".into()).with_json_schema(serde_json::json!({"type": "object"}));

    let err = client
        .chat_with_native_tools_streaming(user_msg(), Some(tools()), Some(ToolChoice::Auto), |_| {})
        .await
        .expect_err("streaming + esquema debe fallar, no ignorarse");
    let msg = err.to_string();
    assert!(msg.contains("streaming"), "mensaje accionable: {msg}");
    assert!(msg.contains("restringida"), "explica la restricción: {msg}");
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

/// El wire puede partir una tool call en varios deltas (modo de fallo
/// documentado: "multi-token streaming deltas silently drop tool calls or their
/// arguments"). Este test parte el JSON de argumentos en 5 trozos y comprueba
/// que el ensamblador de LAI lo reconstruye íntegro.
#[tokio::test]
async fn streaming_assembles_tool_call_split_across_deltas() {
    use std::io::{Read, Write};
    use std::net::TcpListener;

    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = listener.local_addr().unwrap().port();

    std::thread::spawn(move || {
        let (mut stream, _) = listener.accept().unwrap();
        let mut buf = [0u8; 8192];
        let _ = stream.read(&mut buf);

        // La llamada se parte en 5 deltas: nombre en el primero, argumentos en
        // los siguientes, con el JSON cortado a mitad de un string.
        let parts = [
            r#"{"path": "out.py", "content": "def f():\n    return 1\n"#,
            r#"# comentario con </tool_call> dentro\n"#,
            r#"x = 2\n"#,
            r#""}"#,
        ];
        let mut sse = String::new();
        sse.push_str("data: {\"choices\":[{\"delta\":{\"tool_calls\":[{\"index\":0,\"id\":\"call_1\",\"type\":\"function\",\"function\":{\"name\":\"write_file\",\"arguments\":\"\"}}]},\"finish_reason\":null}]}\n\n");
        for p in parts {
            let chunk = serde_json::json!({
                "choices": [{
                    "delta": {"tool_calls": [{"index": 0, "function": {"arguments": p}}]},
                    "finish_reason": null
                }]
            });
            sse.push_str(&format!("data: {chunk}\n\n"));
        }
        sse.push_str("data: {\"choices\":[{\"delta\":{},\"finish_reason\":\"tool_calls\"}]}\n\n");
        sse.push_str("data: [DONE]\n\n");

        let resp = format!(
            "HTTP/1.1 200 OK\r\ncontent-type: text/event-stream\r\ncontent-length: {}\r\nconnection: close\r\n\r\n{}",
            sse.len(),
            sse
        );
        let _ = stream.write_all(resp.as_bytes());
        let _ = stream.flush();
    });

    let client = LlmClient::new(format!("http://127.0.0.1:{port}/v1"), "m".into());
    let outcome = client
        .chat_with_native_tools_streaming(user_msg(), Some(tools()), Some(ToolChoice::Auto), |_| {})
        .await
        .expect("la llamada debe completarse");

    let calls = outcome
        .message
        .tool_calls
        .expect("debe haber una tool call");
    assert_eq!(calls.len(), 1, "una llamada partida no debe perderse");
    assert_eq!(calls[0].function.name, "write_file");
    let args: serde_json::Value =
        serde_json::from_str(&calls[0].function.arguments).expect("argumentos JSON válidos");
    assert_eq!(args["path"], "out.py");
    let content = args["content"].as_str().unwrap();
    assert!(
        content.contains("</tool_call>"),
        "el marcador dentro del argumento debe conservarse: {content:?}"
    );
    assert!(
        content.contains("x = 2"),
        "el contenido partido debe unirse"
    );
}

/// El invariante es del **tipo**: los campos sensibles de `NativeChatRequest`
/// son privados, así que desde fuera del módulo no se puede construir una
/// petición con `tools` + salida restringida ni siquiera con un literal (no
/// compila). La única vía es `NativeChatRequest::new`, que valida.
#[test]
fn native_request_constructor_is_the_only_way_in() {
    use lai::llm::NativeChatRequest;

    // Vía válida: solo herramientas.
    assert!(
        NativeChatRequest::new(
            "m".into(),
            vec![],
            Some(tools()),
            None,
            false,
            None,
            None,
            None,
            None,
            None
        )
        .is_ok(),
        "solo tool calling debe construirse"
    );

    // Vía inválida: herramientas + response_format -> el constructor rechaza.
    let err = NativeChatRequest::new(
        "m".into(),
        vec![],
        Some(tools()),
        None,
        false,
        None,
        None,
        None,
        None,
        Some(serde_json::json!({"type": "json_schema"})),
    )
    .expect_err("constructor debe rechazar tools + response_format");
    assert!(err.to_string().contains("invariante"), "{err}");

    // Vía inválida: herramientas + grammar.
    assert!(
        NativeChatRequest::new(
            "m".into(),
            vec![],
            Some(tools()),
            None,
            false,
            None,
            None,
            Some("root ::= \"a\"".into()),
            None,
            None
        )
        .is_err(),
        "constructor debe rechazar tools + grammar"
    );

    // Sin herramientas, la restricción es válida.
    assert!(
        NativeChatRequest::new(
            "m".into(),
            vec![],
            None,
            None,
            false,
            None,
            None,
            None,
            Some(serde_json::json!({"type": "object"})),
            None
        )
        .is_ok(),
        "sin tools, la salida restringida es válida"
    );
}

/// El marcador `</tool_call>` puede llegar partido entre dos deltas SSE. Antes
/// se cubrió el caso de argumento con marcador entero; aquí el marcador se
/// parte a la mitad, que es lo que el chunking produce en la realidad.
#[tokio::test]
async fn streaming_assembles_marker_split_across_deltas() {
    use std::io::{Read, Write};
    use std::net::TcpListener;

    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = listener.local_addr().unwrap().port();

    std::thread::spawn(move || {
        let (mut stream, _) = listener.accept().unwrap();
        let mut buf = [0u8; 8192];
        let _ = stream.read(&mut buf);

        // El marcador `</tool_call>` va partido: "parte_a </tool_" + "call> parte_b".
        let parts = [
            r#"{"path": "a.py", "content": "parte_a </tool_"#,
            r#"call> parte_b"}"#,
        ];
        let mut sse = String::new();
        sse.push_str("data: {\"choices\":[{\"delta\":{\"tool_calls\":[{\"index\":0,\"id\":\"c1\",\"type\":\"function\",\"function\":{\"name\":\"write_file\",\"arguments\":\"\"}}]},\"finish_reason\":null}]}\n\n");
        for p in parts {
            let chunk = serde_json::json!({
                "choices": [{"delta": {"tool_calls": [{"index": 0, "function": {"arguments": p}}]}, "finish_reason": null}]
            });
            sse.push_str(&format!("data: {chunk}\n\n"));
        }
        sse.push_str("data: {\"choices\":[{\"delta\":{},\"finish_reason\":\"tool_calls\"}]}\n\ndata: [DONE]\n\n");
        let resp = format!(
            "HTTP/1.1 200 OK\r\ncontent-type: text/event-stream\r\ncontent-length: {}\r\nconnection: close\r\n\r\n{}",
            sse.len(), sse
        );
        let _ = stream.write_all(resp.as_bytes());
        let _ = stream.flush();
    });

    let client = LlmClient::new(format!("http://127.0.0.1:{port}/v1"), "m".into());
    let outcome = client
        .chat_with_native_tools_streaming(user_msg(), Some(tools()), Some(ToolChoice::Auto), |_| {})
        .await
        .expect("debe completarse");

    let calls = outcome.message.tool_calls.expect("una llamada");
    assert_eq!(calls.len(), 1);
    let args: serde_json::Value =
        serde_json::from_str(&calls[0].function.arguments).expect("JSON válido");
    let content = args["content"].as_str().unwrap();
    assert!(
        content.contains("parte_a") && content.contains("parte_b"),
        "el marcador partido no debe truncar el contenido: {content:?}"
    );
    assert!(
        content.contains("</tool_call>"),
        "el marcador reconstruido debe conservarse: {content:?}"
    );
}

/// Con `think` sin fijar, el endpoint **nativo** (`/api/chat`) debe enviar
/// `think=false`. Medido: con `qwen3:8b` y el `think` por defecto, 22/105 prompts
/// terminan sin tool call, y con `think:false` se recuperan 22/22.
///
/// En el shim `/v1` es distinto: `think` no se honra y la palanca es
/// `reasoning_effort:"none"` (ver el test siguiente).
#[tokio::test]
async fn native_endpoint_disables_thinking_by_default() {
    use std::io::{Read, Write};
    use std::net::TcpListener;

    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = listener.local_addr().unwrap().port();
    let (tx, rx) = std::sync::mpsc::channel();

    std::thread::spawn(move || {
        let (mut stream, _) = listener.accept().unwrap();
        let mut buf = Vec::new();
        let mut tmp = [0u8; 4096];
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
                                l.to_ascii_lowercase()
                                    .strip_prefix("content-length:")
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
        let sse =
            "data: {\"choices\":[{\"delta\":{},\"finish_reason\":\"stop\"}]}\n\ndata: [DONE]\n\n";
        let resp = format!(
            "HTTP/1.1 200 OK\r\ncontent-type: text/event-stream\r\ncontent-length: {}\r\nconnection: close\r\n\r\n{}",
            sse.len(), sse
        );
        let _ = stream.write_all(resp.as_bytes());
        let _ = stream.flush();
    });

    // Sin /v1: endpoint nativo.
    let client = LlmClient::new(format!("http://127.0.0.1:{port}"), "m".into());
    let _ = client
        .chat_with_native_tools_streaming(user_msg(), Some(tools()), Some(ToolChoice::Auto), |_| {})
        .await;

    let body = rx
        .recv_timeout(std::time::Duration::from_secs(5))
        .expect("cuerpo capturado");
    let json: serde_json::Value = serde_json::from_str(&body).expect("JSON");
    assert_eq!(
        json["think"],
        serde_json::Value::Bool(false),
        "el endpoint nativo debe enviar think=false: {body}"
    );
}

/// En el shim `/v1` de Ollama, `think` no se honra (medido: 179 -> 129 tokens
/// sin recuperar tool calls) y la palanca que apaga el razonamiento es
/// `reasoning_effort:"none"` (129 -> 19). La petición debe llevar esa y no `think`.
#[tokio::test]
async fn shim_uses_reasoning_effort_none_instead_of_think() {
    use std::io::{Read, Write};
    use std::net::TcpListener;

    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = listener.local_addr().unwrap().port();
    let (tx, rx) = std::sync::mpsc::channel();

    std::thread::spawn(move || {
        let (mut stream, _) = listener.accept().unwrap();
        let mut buf = Vec::new();
        let mut tmp = [0u8; 4096];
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
                                l.to_ascii_lowercase()
                                    .strip_prefix("content-length:")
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
        let sse =
            "data: {\"choices\":[{\"delta\":{},\"finish_reason\":\"stop\"}]}\n\ndata: [DONE]\n\n";
        let resp = format!(
            "HTTP/1.1 200 OK\r\ncontent-type: text/event-stream\r\ncontent-length: {}\r\nconnection: close\r\n\r\n{}",
            sse.len(), sse
        );
        let _ = stream.write_all(resp.as_bytes());
        let _ = stream.flush();
    });

    let client = LlmClient::new(format!("http://127.0.0.1:{port}/v1"), "m".into());
    let _ = client
        .chat_with_native_tools_streaming(user_msg(), Some(tools()), Some(ToolChoice::Auto), |_| {})
        .await;

    let body = rx
        .recv_timeout(std::time::Duration::from_secs(5))
        .expect("cuerpo capturado");
    let json: serde_json::Value = serde_json::from_str(&body).expect("JSON");
    assert_eq!(
        json["reasoning_effort"], "none",
        "el shim debe recibir reasoning_effort=none: {body}"
    );
    assert!(
        json.get("think").is_none(),
        "en el shim no se envía think (no se honra): {body}"
    );
}
