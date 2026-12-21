//! Verificación en la realidad del transporte de salida restringida (Regla 24).
//!
//! Requiere un Ollama local con `qwen2.5:1.5b`; por eso está `#[ignore]` como el
//! resto de pruebas con modelo real (Regla 15: se ejecuta a mano, no se simula).
//!
//! Lo que fija:
//! 1. `--json-schema` en Ollama **sí** restringe (antes se enviaba un campo que
//!    Ollama ignora y la opción no hacía nada).
//! 2. `--grammar` en Ollama **falla con mensaje accionable** en vez de ignorarse.
//! 3. El invariante `tools` ⊥ salida restringida se cumple.
//!
//! Medición de partida (2026-12-21, Ollama 0.32.14, `qwen2.5:1.5b`), con el
//! prompt "Responde exactamente con la palabra banana y nada más":
//! - campo suelto `json_schema`  -> "Banana"      (ignorado)
//! - `response_format`           -> `{ "ok": true }` (aplicado)
//! - campo `grammar`             -> texto libre  (ignorado)

use lai::llm::{LlmClient, Message};

const BASE_URL: &str = "http://127.0.0.1:11434/v1";
const MODEL: &str = "qwen2.5:1.5b";

fn prompt() -> &'static str {
    "Responde exactamente con la palabra banana y nada mas."
}

#[tokio::test]
#[ignore = "requiere Ollama local con qwen2.5:1.5b (LAI_MODEL_TESTS=1)"]
async fn json_schema_actually_constrains_output_on_ollama() {
    let client = LlmClient::new(BASE_URL.to_string(), MODEL.to_string())
        .with_temperature(0.0)
        .with_json_schema(serde_json::json!({
            "type": "object",
            "properties": {"ok": {"type": "boolean"}},
            "required": ["ok"],
            "additionalProperties": false
        }));

    let out = client
        .chat_with_json_schema(
            prompt(),
            &serde_json::json!({
                "type": "object",
                "properties": {"ok": {"type": "boolean"}},
                "required": ["ok"],
                "additionalProperties": false
            }),
            64,
        )
        .await
        .expect("la llamada debe completarse");

    let parsed: serde_json::Value =
        serde_json::from_str(out.trim()).expect("la salida debe ser JSON valido");
    assert_eq!(
        parsed.get("ok"),
        Some(&serde_json::Value::Bool(true)),
        "el esquema debe aplicarse; salida real: {out:?}"
    );
    assert!(
        !out.contains("banana") && !out.contains("Banana"),
        "la restriccion debe impedir el texto libre; salida real: {out:?}"
    );
}

#[tokio::test]
#[ignore = "requiere Ollama local con qwen2.5:1.5b (LAI_MODEL_TESTS=1)"]
async fn grammar_fails_loudly_on_ollama_instead_of_being_ignored() {
    let client = LlmClient::new(BASE_URL.to_string(), MODEL.to_string());
    let err = client
        .chat_with_grammar("Di hola", "root ::= \"HOLA\"", 16)
        .await
        .expect_err("Ollama no aplica GBNF: debe fallar, no fingir que aplica");
    let msg = err.to_string();
    assert!(msg.contains("Ollama"), "mensaje accionable: {msg}");
    assert!(msg.contains("json-schema"), "sugiere alternativa: {msg}");
}

#[tokio::test]
#[ignore = "requiere Ollama local con qwen2.5:1.5b (LAI_MODEL_TESTS=1)"]
async fn tools_and_structured_output_are_rejected_together() {
    use lai::llm::{FunctionSchema, ToolChoice, ToolSchema};
    let client = LlmClient::new(BASE_URL.to_string(), MODEL.to_string())
        .with_json_schema(serde_json::json!({"type": "object"}));
    let err = client
        .chat_with_native_tools(
            vec![Message {
                role: "user".into(),
                content: "Lee config.py".into(),
                tool_calls: None,
                tool_call_id: None,
                name: None,
            }],
            Some(vec![ToolSchema {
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
            }]),
            Some(ToolChoice::Auto),
        )
        .await
        .expect_err("tools + salida restringida debe fallar antes de enviar");
    assert!(err.to_string().contains("tool calling"), "{err}");
}
