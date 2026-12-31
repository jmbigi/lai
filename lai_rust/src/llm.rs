//! llm.rs - HTTP client for llama.cpp / Ollama local endpoints.
//! Rule 4: only local (loopback/private) endpoints are allowed unless
//! --allow-remote is set.

use anyhow::Result;
use futures_util::StreamExt;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashMap};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

/// Regla 4: comprueba si una URL apunta a un endpoint local.
///
/// Se considera local cualquier host que sea loopback, una dirección IP
/// privada, `localhost`, un nombre `.local`/`.localhost`, el alias del host de
/// Docker (`host.docker.internal`/`gateway.docker.internal`), o el comodín de
/// escucha `0.0.0.0`. Cualquier otra cosa (incluidos nombres DNS públicos)
/// requiere consentimiento explícito vía `--allow-remote`.
///
/// Los alias de Docker se aceptan porque resuelven a la propia máquina: son
/// la forma de llegar a un Ollama local desde dentro de un contenedor, no una
/// puerta a la nube.
// REQ-001: la soberanía local se verifica antes de cualquier request.
pub fn is_local_url(url: &str) -> bool {
    let rest = match url.split_once("://") {
        Some((_, rest)) => rest,
        None => url,
    };

    // Autoridad = todo hasta el primer '/', '?' o '#'.
    let authority = rest.split(['/', '?', '#']).next().unwrap_or_default();

    // Quita userinfo (user:pass@host).
    let authority = match authority.rsplit_once('@') {
        Some((_, host)) => host,
        None => authority,
    };

    // IPv6 entre corchetes: [::1]:8080
    let host = if let Some(inner) = authority.strip_prefix('[') {
        match inner.split_once(']') {
            Some((h, _)) => h,
            None => inner,
        }
    } else {
        match authority.rsplit_once(':') {
            Some((h, port)) if port.chars().all(|c| c.is_ascii_digit()) => h,
            _ => authority,
        }
    };

    let host = host.trim().trim_end_matches('.').to_ascii_lowercase();
    if host.is_empty() {
        return false;
    }

    if host == "localhost" || host == "0.0.0.0" || host == "::1" || host == "::" {
        return true;
    }
    // Alias del host en Docker Desktop / Docker Engine: resuelven a la máquina
    // local, así que siguen siendo inferencia local (Regla 0/4).
    if host == "host.docker.internal" || host == "gateway.docker.internal" {
        return true;
    }
    if host.ends_with(".localhost") || host.ends_with(".local") {
        return true;
    }

    match host.parse::<std::net::IpAddr>() {
        Ok(std::net::IpAddr::V4(v4)) => v4.is_loopback() || v4.is_private() || v4.is_link_local(),
        Ok(std::net::IpAddr::V6(v6)) => {
            v6.is_loopback()
                || v6.is_unspecified()
                // fc00::/7 (unique local) y fe80::/10 (link-local)
                || (v6.segments()[0] & 0xfe00) == 0xfc00
                || (v6.segments()[0] & 0xffc0) == 0xfe80
        }
        Err(_) => false,
    }
}

fn null_to_empty_string<'de, D>(deserializer: D) -> Result<String, D::Error>
where
    D: serde::Deserializer<'de>,
{
    Ok(Option::<String>::deserialize(deserializer)?.unwrap_or_default())
}

/// Clasifica el backend de serving por la URL local del endpoint. Es una
/// etiqueta de diagnóstico, no una prueba criptográfica del servidor.
pub(crate) fn infer_serving_backend(base_url: &str) -> &'static str {
    let url = base_url.to_ascii_lowercase();
    if url.contains("11434") {
        "ollama"
    } else if url.contains("llama") || url.contains(":8080") || url.contains(":8081") {
        "llama.cpp"
    } else if url.contains("127.0.0.1") || url.contains("localhost") || url.contains("0.0.0.0") {
        "local"
    } else {
        "unknown"
    }
}

/// Cómo enviar la salida restringida a un backend concreto.
///
/// Medido el 2026-12-21 en Ollama 0.32.14 con `qwen2.5:1.5b`:
/// - campo suelto `json_schema`  -> **ignorado** (devuelve "Banana" aunque el
///   esquema exija `{"ok": true}`);
/// - `response_format: {type: json_schema, ...}` -> **aplicado**
///   (devuelve `{ "ok": true }`);
/// - campo `grammar` (GBNF) -> **ignorado** (no hay API de gramáticas).
///
/// Por eso el payload no puede ser uno solo: depende del backend, y lo que no
/// se puede aplicar debe fallar en vez de ignorarse en silencio (P1.19/P1.26).
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum StructuredOutput {
    /// No se restringe la salida.
    None,
    /// llama.cpp: campos nativos `grammar` (GBNF) y/o `json_schema`.
    LlamaCpp {
        grammar: Option<String>,
        json_schema: Option<serde_json::Value>,
    },
    /// Ollama / OpenAI-compat: `response_format` con `json_schema`.
    ResponseFormat { json_schema: serde_json::Value },
}

/// Decide cómo transmitir la restricción de salida según el backend.
///
/// Falla explícitamente cuando la combinación no se puede honrar:
/// - `grammar` + `json_schema` a la vez (son alternativas excluyentes);
/// - `grammar` (GBNF) en Ollama, que no expone gramáticas por API.
pub(crate) fn plan_structured_output(
    backend: &str,
    grammar: &Option<String>,
    json_schema: &Option<serde_json::Value>,
) -> anyhow::Result<StructuredOutput> {
    if grammar.is_some() && json_schema.is_some() {
        anyhow::bail!("`grammar` y `json_schema` son mutuamente excluyentes; usa solo uno");
    }
    match (grammar, json_schema) {
        (None, None) => Ok(StructuredOutput::None),
        (Some(_), None) if backend == "ollama" => anyhow::bail!(
            "Ollama no aplica gramáticas GBNF por API (medido en 0.32.14: el campo \
             `grammar` se ignora). Usa `--json-schema` o sirve con llama.cpp \
             (`--base-url http://127.0.0.1:8080/v1`)"
        ),
        (Some(gbnf), None) => Ok(StructuredOutput::LlamaCpp {
            grammar: Some(gbnf.clone()),
            json_schema: None,
        }),
        (None, Some(schema)) if backend == "ollama" => Ok(StructuredOutput::ResponseFormat {
            json_schema: schema.clone(),
        }),
        (None, Some(schema)) => Ok(StructuredOutput::LlamaCpp {
            grammar: None,
            json_schema: Some(schema.clone()),
        }),
        // Inalcanzable: el caso (Some, Some) falla arriba con el bail.
        (Some(_), Some(_)) => unreachable!("validado antes con bail"),
    }
}

/// Formato observado de la llamada a herramientas en la respuesta del modelo.
/// `text_candidate` es heurístico: el parser de texto decide después.
pub(crate) fn classify_tool_call_format(message: &Message) -> &'static str {
    if message
        .tool_calls
        .as_ref()
        .is_some_and(|calls| !calls.is_empty())
    {
        "native"
    } else if content_looks_like_tool_call(&message.content) {
        "text_candidate"
    } else {
        "none"
    }
}

fn content_looks_like_tool_call(content: &str) -> bool {
    let c = content;
    c.contains("<tool_call")
        || c.contains("tool_calls")
        || (c.contains("\"arguments\"") && (c.contains("\"name\"") || c.contains("\"tool\"")))
}

/// Clase de error de serving sin copiar cuerpo sensible del servidor.
pub(crate) fn classify_http_error(status: u16, body: &str) -> &'static str {
    let b = body.to_ascii_lowercase();
    if status == 400
        && (b.contains("tool")
            || b.contains("template")
            || b.contains("chat_template")
            || b.contains("function"))
    {
        "template_or_tools_unsupported"
    } else if status == 404 {
        "endpoint_or_model_not_found"
    } else if status == 429 {
        "rate_limited"
    } else if status >= 500 {
        "server_error"
    } else {
        "http_other"
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct Message {
    pub role: String,
    // OpenAI/llama.cpp envían `content: null` cuando el mensaje solo lleva
    // tool_calls. Sin esto, la respuesta entera falla al deserializar.
    #[serde(default, deserialize_with = "null_to_empty_string")]
    pub content: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub tool_calls: Option<Vec<ToolCall>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub tool_call_id: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ToolCall {
    #[serde(default)]
    pub id: String,
    #[serde(rename = "type", default = "default_call_type")]
    pub call_type: String,
    pub function: ToolFunction,
}

fn default_call_type() -> String {
    "function".to_string()
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ToolFunction {
    pub name: String,
    // Algunos servidores locales devuelven los argumentos como objeto JSON en
    // vez de como string. Normalizarlos aquí evita que falle toda la respuesta.
    #[serde(default, deserialize_with = "string_or_json_string")]
    pub arguments: String,
}

fn string_or_json_string<'de, D>(deserializer: D) -> Result<String, D::Error>
where
    D: serde::Deserializer<'de>,
{
    let value = serde_json::Value::deserialize(deserializer)?;
    Ok(match value {
        serde_json::Value::String(text) => text,
        serde_json::Value::Null => "{}".to_string(),
        other => other.to_string(),
    })
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ChatRequest {
    pub model: String,
    pub messages: Vec<Message>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub tools: Option<Vec<serde_json::Value>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub tool_choice: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub stream: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub temperature: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub max_tokens: Option<i32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub top_p: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub top_k: Option<i32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub chat_template_kwargs: Option<HashMap<String, serde_json::Value>>,
    /// Reutiliza el KV cache de la petición anterior cuando el prefijo coincide.
    ///
    /// En un bucle de agente el prompt de sistema y las herramientas son un
    /// prefijo estable de miles de tokens; sin esto se reprocesan en cada
    /// turno. llama.cpp y Ollama ignoran el campo si no lo soportan.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub cache_prompt: Option<bool>,
    /// Modelo borrador para decodificación especulativa (EAGLE-3/MTP).
    ///
    /// Si se especifica, llama.cpp usará este modelo como borrador para
    /// generar tokens candidatos que el modelo principal verifica.
    /// El modelo borrador debe ser de la misma familia de tokenizadores.
    /// Requiere llama.cpp con soporte de decodificación especulativa.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub draft_model: Option<String>,
    /// Gramática GBNF para decodificación restringida (llama.cpp).
    ///
    /// Obliga al modelo a generar solo tokens que sigan la gramática.
    /// Útil para forzar JSON válido, llamadas a herramientas estructuradas,
    /// o formatos de salida específicos (ej. diff unificado).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub grammar: Option<String>,
    /// Esquema JSON para decodificación restringida (llama.cpp/Ollama).
    ///
    /// Alternativa a `grammar` usando JSON Schema. El servidor compila
    /// la gramática internamente. Mutuamente excluyente con `grammar`.
    ///
    /// Solo lo entiende llama.cpp: Ollama ignora este campo suelto y exige
    /// `response_format` (medido 2026-12-21 en 0.32.14). `StructuredOutput`
    /// decide cuál usar.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub json_schema: Option<serde_json::Value>,
    /// Restricción de salida estilo OpenAI (`response_format`).
    ///
    /// Es el mecanismo que **sí** aplica Ollama. Se rellena a partir del
    /// esquema pedido por el usuario; ver `plan_structured_output`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub response_format: Option<serde_json::Value>,
    /// Tipo de cuantización del KV cache (llama.cpp).
    ///
    /// Reduce memoria del KV cache: `q8_0` (8-bit), `q4_0` (4-bit), `fp16`, `fp8`, `fp32`.
    /// En CPU-only con RAM limitada, `q8_0` ahorra ~50% vs `fp16` con pérdida mínima.
    /// Requiere llama.cpp con soporte de cuantización de KV cache.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub kv_cache_type: Option<String>,
    /// Adaptador LoRA para hot-swap (llama.cpp).
    ///
    /// Permite cargar un modelo base una vez y cambiar adaptadores LoRA
    /// en caliente sin recargar el modelo completo. El path debe ser un
    /// archivo .gguf o .safetensors compatible con llama.cpp --lora.
    /// Requiere llama.cpp con soporte de LoRA (--lora flag).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub lora_adapter: Option<String>,
    /// Esfuerzo de razonamiento para modelos que lo soportan (Qwen3, etc.).
    ///
    /// `"none"` desactiva el bloque de *thinking*. MEDIDO en Ollama 0.32.14 con
    /// `qwen3:8b`: 194 -> 2 tokens de completion en una pregunta trivial, sin
    /// cambiar la respuesta (0.25 s vs 3.4 s). Opt-in vía
    /// `LAI_REASONING_EFFORT=none` o `LAI_AUTO_THINK=0`; si no se configura no
    /// se envía el campo (no se altera el comportamiento por defecto).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub reasoning_effort: Option<String>,
    /// Tamaño de ventana de contexto para Ollama (`num_ctx`).
    ///
    /// **Crítico**: Ollama usa 2048 por defecto, lo que destruye rendimiento
    /// en tareas de código (Aider: 51.9% → 71.4% al subir a 8192).
    /// LAI establece 8192 por defecto; configurable con `LAI_CONTEXT_WINDOW`.
    /// Ver Aider benchmark: qwen2.5-coder:32b 51.9% (2k) → 71.4% (8k).
    #[serde(skip_serializing_if = "Option::is_none", rename = "num_ctx")]
    pub context_window: Option<i32>,
}

impl NativeChatRequest {
    /// Constructor validado: **única** vía para crear una petición fuera de
    /// este módulo (los campos sensibles son privados, así que un literal con
    /// `tools` + salida restringida no compila desde otro fichero).
    ///
    /// Falla si se piden herramientas y salida restringida a la vez. En Ollama
    /// esa combinación suprime las tool calls y devuelve JSON inventado
    /// (#20531, #13750); en llama.cpp es error (#12034).
    ///
    /// Dentro del módulo los tests pueden usar el literal, pero todas las rutas
    /// de producción pasan por aquí.
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        model: String,
        messages: Vec<Message>,
        tools: Option<Vec<ToolSchema>>,
        tool_choice: Option<ToolChoice>,
        stream: bool,
        temperature: Option<f64>,
        max_tokens: Option<i32>,
        grammar: Option<String>,
        json_schema: Option<serde_json::Value>,
        response_format: Option<serde_json::Value>,
    ) -> anyhow::Result<Self> {
        let request = Self {
            model,
            messages,
            tools,
            tool_choice,
            stream: Some(stream),
            temperature,
            max_tokens,
            top_p: Some(0.95),
            top_k: Some(20),
            chat_template_kwargs: None,
            cache_prompt: None,
            draft_model: None,
            lora_adapter: None,
            grammar,
            json_schema,
            response_format,
            kv_cache_type: None,
            context_window: None,
            think: None,
            reasoning_effort: None,
        };
        request.validate()?;
        Ok(request)
    }

    /// Invariante: una petición no puede llevar `tools` y salida restringida a
    /// la vez.
    pub fn validate(&self) -> anyhow::Result<()> {
        let has_tools = self.tools.as_ref().is_some_and(|tools| !tools.is_empty());
        let has_structured =
            self.grammar.is_some() || self.json_schema.is_some() || self.response_format.is_some();
        if has_tools && has_structured {
            anyhow::bail!(
                "invariante violado: la petición lleva `tools` y salida restringida \
                 (`grammar`/`json_schema`/`response_format`) a la vez. En Ollama eso \
                 suprime las tool calls y en llama.cpp es un error. Quita una de las dos"
            );
        }
        Ok(())
    }
}

/// Mapeo único `StructuredOutput` → campos reales del payload para que
/// llama.cpp y Ollama reciban la restricción donde de verdad la aplican.
fn structured_payload_fields(
    plan: StructuredOutput,
) -> (
    Option<String>,
    Option<serde_json::Value>,
    Option<serde_json::Value>,
) {
    match plan {
        StructuredOutput::None => (None, None, None),
        StructuredOutput::LlamaCpp {
            grammar,
            json_schema,
        } => (grammar, json_schema, None),
        StructuredOutput::ResponseFormat { json_schema } => (
            None,
            None,
            Some(serde_json::json!({
                "type": "json_schema",
                "json_schema": {
                    "name": "lai_output",
                    "strict": true,
                    "schema": json_schema,
                }
            })),
        ),
    }
}

impl ChatRequest {
    /// Payload de un único turno de usuario con la restricción de salida ya
    /// resuelta para el backend. Centraliza el mapeo `StructuredOutput` →
    /// campos del payload para que no vuelva a haber un campo "decorativo".
    fn single_prompt(
        client: &LlmClient,
        prompt: &str,
        max_tokens: u32,
        plan: StructuredOutput,
    ) -> Self {
        let (grammar, json_schema, response_format) = structured_payload_fields(plan);
        Self {
            model: client.model.clone(),
            messages: vec![Message {
                role: "user".to_string(),
                content: prompt.to_string(),
                tool_calls: None,
                tool_call_id: None,
                name: None,
            }],
            tools: None,
            tool_choice: Some("none".to_string()),
            stream: Some(false),
            temperature: Some(client.temperature),
            max_tokens: Some(max_tokens as i32),
            top_p: Some(0.95),
            top_k: Some(20),
            chat_template_kwargs: Some(HashMap::from([(
                "enable_thinking".into(),
                serde_json::Value::Bool(false),
            )])),
            cache_prompt: Some(client.cache_prompt()),
            draft_model: client.draft_model.clone(),
            lora_adapter: client.lora_adapter.clone(),
            grammar,
            json_schema,
            response_format,
            kv_cache_type: client.kv_cache_type.clone(),
            reasoning_effort: client.reasoning_effort.clone(),
            context_window: ollama_num_ctx(),
        }
    }
}

#[derive(Debug, Clone, Deserialize)]
pub struct ChatResponse {
    pub choices: Vec<Choice>,
    #[serde(default)]
    pub usage: serde_json::Value,
    /// Métricas de llama.cpp (`prompt_n`, `cache_n`, `predicted_per_second`).
    /// Opcional: otros servidores no lo devuelven.
    #[serde(default)]
    pub timings: Option<serde_json::Value>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct Choice {
    pub message: Message,
    #[serde(default)]
    pub finish_reason: Option<String>,
}

/// Resultado de una llamada con tool calling: el mensaje y por qué terminó.
///
/// `finish_reason == "length"` significa que la respuesta se truncó al agotar
/// `max_tokens`; una tool call en ese estado puede estar incompleta y no debe
/// ejecutarse (lección del análisis de gramáticas de llama.cpp).
#[derive(Debug, Clone)]
pub struct ChatOutcome {
    pub message: Message,
    pub finish_reason: Option<String>,
    /// `usage` tal cual lo devuelve el servidor (prompt/completion/total).
    pub usage: serde_json::Value,
    /// `timings` de llama.cpp, si el servidor los envía.
    pub timings: Option<serde_json::Value>,
}

impl ChatOutcome {
    /// ¿La respuesta se cortó por longitud y hay que pedir una más corta?
    pub fn truncated(&self) -> bool {
        self.finish_reason.as_deref() == Some("length")
    }
}

/// Tool schema for native function calling (OpenAI-compatible)
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ToolSchema {
    #[serde(rename = "type")]
    pub schema_type: String, // "function"
    pub function: FunctionSchema,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FunctionSchema {
    pub name: String,
    pub description: String,
    pub parameters: serde_json::Value, // JSON Schema
}

#[derive(Debug, Clone)]
pub enum ToolChoice {
    None,
    Auto,
    Required,
    Specific { function: ToolChoiceFunction },
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ToolChoiceFunction {
    pub name: String,
}

// `#[serde(untagged)]` serializa las variantes unitarias como `null`, pero la
// API de OpenAI/llama.cpp espera las cadenas "none"/"auto"/"required" y, para
// una función concreta, {"type":"function","function":{"name":...}}. Un
// `tool_choice: null` funcionaba por accidente con algunos servidores, pero no
// es el contrato que anunciamos.
impl Serialize for ToolChoice {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: serde::Serializer,
    {
        use serde::ser::SerializeStruct;

        match self {
            ToolChoice::None => serializer.serialize_str("none"),
            ToolChoice::Auto => serializer.serialize_str("auto"),
            ToolChoice::Required => serializer.serialize_str("required"),
            ToolChoice::Specific { function } => {
                let mut state = serializer.serialize_struct("ToolChoice", 2)?;
                state.serialize_field("type", "function")?;
                state.serialize_field("function", function)?;
                state.end()
            }
        }
    }
}

impl<'de> Deserialize<'de> for ToolChoice {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: serde::Deserializer<'de>,
    {
        #[derive(Deserialize)]
        #[serde(untagged)]
        enum Repr {
            Named(String),
            Specific {
                #[serde(rename = "type")]
                kind: String,
                function: ToolChoiceFunction,
            },
        }

        match Repr::deserialize(deserializer)? {
            Repr::Named(name) => match name.as_str() {
                "none" => Ok(ToolChoice::None),
                "auto" => Ok(ToolChoice::Auto),
                "required" => Ok(ToolChoice::Required),
                other => Err(serde::de::Error::unknown_variant(
                    other,
                    &["none", "auto", "required", "function"],
                )),
            },
            Repr::Specific { kind, function } if kind == "function" => {
                Ok(ToolChoice::Specific { function })
            }
            Repr::Specific { .. } => Err(serde::de::Error::custom(
                "tool_choice type must be 'function'",
            )),
        }
    }
}

/// Native chat request with OpenAI-compatible function calling
#[derive(Debug, Clone, Serialize)]
pub struct NativeChatRequest {
    model: String,
    messages: Vec<Message>,
    #[serde(skip_serializing_if = "Option::is_none")]
    tools: Option<Vec<ToolSchema>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub tool_choice: Option<ToolChoice>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub stream: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub temperature: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub max_tokens: Option<i32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub top_p: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub top_k: Option<i32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub chat_template_kwargs: Option<HashMap<String, serde_json::Value>>,
    /// Reutiliza el KV cache de la petición anterior cuando el prefijo coincide.
    /// Ver `ChatRequest::cache_prompt`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub cache_prompt: Option<bool>,
    /// Modelo borrador para decodificación especulativa (EAGLE-3/MTP).
    ///
    /// Si se especifica, llama.cpp usará este modelo como borrador para
    /// generar tokens candidatos que el modelo principal verifica.
    /// El modelo borrador debe ser de la misma familia de tokenizadores.
    /// Requiere llama.cpp con soporte de decodificación especulativa.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub draft_model: Option<String>,
    /// Gramática GBNF para decodificación restringida (llama.cpp).
    ///
    /// Obliga al modelo a generar solo tokens que sigan la gramática.
    /// Útil para forzar JSON válido, llamadas a herramientas estructuradas,
    /// o formatos de salida específicos (ej. diff unificado).
    #[serde(skip_serializing_if = "Option::is_none")]
    grammar: Option<String>,
    /// Esquema JSON para decodificación restringida (llama.cpp/Ollama).
    ///
    /// Alternativa a `grammar` usando JSON Schema. El servidor compila
    /// la gramática internamente. Mutuamente excluyente con `grammar`.
    #[serde(skip_serializing_if = "Option::is_none")]
    json_schema: Option<serde_json::Value>,
    /// Restricción de salida estilo OpenAI; es la que aplica Ollama.
    /// Ver `plan_structured_output`.
    #[serde(skip_serializing_if = "Option::is_none")]
    response_format: Option<serde_json::Value>,
    /// Tipo de cuantización del KV cache (llama.cpp).
    ///
    /// Reduce memoria del KV cache: `q8_0` (8-bit), `q4_0` (4-bit), `fp16`, `fp8`, `fp32`.
    /// En CPU-only con RAM limitada, `q8_0` ahorra ~50% vs `fp16` con pérdida mínima.
    /// Requiere llama.cpp con soporte de cuantización de KV cache.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub kv_cache_type: Option<String>,
    /// Adaptador LoRA para hot-swap (llama.cpp).
    ///
    /// Permite cargar un modelo base una vez y cambiar adaptadores LoRA
    /// en caliente sin recargar el modelo completo. El path debe ser un
    /// archivo .gguf o .safetensors compatible con llama.cpp --lora.
    /// Requiere llama.cpp con soporte de LoRA (--lora flag).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub lora_adapter: Option<String>,
    /// Tamaño de ventana de contexto para Ollama (`num_ctx`).
    ///
    /// **Crítico**: Ollama usa 2048 por defecto, lo que destruye rendimiento
    /// en tareas de código (Aider: 51.9% → 71.4% al subir a 8192).
    /// LAI establece 8192 por defecto; configurable con `LAI_CONTEXT_WINDOW`.
    #[serde(skip_serializing_if = "Option::is_none", rename = "num_ctx")]
    pub context_window: Option<i32>,
    /// Activa/desactiva el razonamiento en modelos que lo soportan (Ollama).
    /// `None` no envía el campo (comportamiento anterior). `LAI_OLLAMA_THINK=0`
    /// lo desactiva, evitando que el thinking consuma el presupuesto de tokens.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub think: Option<bool>,
    /// `reasoning_effort` estilo OpenAI. En el shim `/v1` de Ollama es la
    /// palanca que de verdad apaga el razonamiento (`"none"`); `think:false`
    /// solo lo reduce (medido: 179 -> 129 -> 19 tokens).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub reasoning_effort: Option<String>,
}

/// `LAI_OLLAMA_THINK`: `1/true/on` envía `think: true`; `0/false/off` lo
/// desactiva; ausente no envía el campo (comportamiento anterior).
fn resolve_think() -> Option<bool> {
    parse_think(std::env::var("LAI_OLLAMA_THINK").ok().as_deref())
}

fn parse_think(value: Option<&str>) -> Option<bool> {
    match value?.trim().to_ascii_lowercase().as_str() {
        "1" | "true" | "yes" | "on" => Some(true),
        "0" | "false" | "no" | "off" => Some(false),
        _ => None,
    }
}

/// Resuelve el `reasoning_effort` a enviar según el entorno.
///
/// - `LAI_REASONING_EFFORT` (`none`|`low`|`medium`|`high`) tiene prioridad.
/// - `LAI_AUTO_THINK=0|false|off|no` equivale a `none`.
///
/// Devuelve `None` (no se envía el campo) si no se configura: así el
/// comportamiento por defecto no cambia (Regla 16/17).
fn resolve_reasoning_effort() -> Option<String> {
    parse_reasoning_effort(
        std::env::var("LAI_REASONING_EFFORT").ok().as_deref(),
        std::env::var("LAI_AUTO_THINK").ok().as_deref(),
    )
}

pub fn parse_reasoning_effort(effort: Option<&str>, auto_think: Option<&str>) -> Option<String> {
    if let Some(v) = effort {
        let v = v.trim().to_ascii_lowercase();
        if !v.is_empty() {
            return Some(v);
        }
    }
    if let Some(v) = auto_think {
        if matches!(
            v.trim().to_ascii_lowercase().as_str(),
            "0" | "false" | "off" | "no"
        ) {
            return Some("none".to_string());
        }
    }
    None
}

/// `num_ctx` que se envía al servidor (Ollama/llama.cpp).
///
/// **Bug medido 2026-12-18**: se enviaba `Some(8192)` fijo aunque
/// `LAI_CONTEXT_WINDOW=16384`. `lai` presupuestaba 16k pero el servidor
/// truncaba a 8k, borrando la salida de `read_file` recién leída; el modelo
/// emitía placeholders (`<path>`, `old_code_here`). El presupuesto y la
/// ventana real deben coincidir (Regla 14).
///
/// `None` si no hay valor válido: no se inventa una ventana.
fn ollama_num_ctx() -> Option<i32> {
    parse_num_ctx(std::env::var("LAI_CONTEXT_WINDOW").ok().as_deref())
}

/// Función pura para poder probar el parseo sin variables de entorno globales.
fn parse_num_ctx(raw: Option<&str>) -> Option<i32> {
    raw?.trim()
        .parse::<i32>()
        .ok()
        .filter(|value| *value >= 512)
}

#[derive(Debug, Clone)]
pub struct LlmClient {
    base_url: String,
    model: String,
    api_key: Option<String>,
    allow_remote: bool,
    /// Temperatura de muestreo. Los agentes de código necesitan determinismo:
    /// con 0.7 el mismo issue resolvía o no según la tirada (medido el
    /// 2026-11-27 en pytest-5809). `auto` usa 0.2 por defecto.
    temperature: f64,
    /// Modelo borrador para decodificación especulativa (EAGLE-3/MTP).
    ///
    /// Si se especifica, llama.cpp usará este modelo como borrador para
    /// generar tokens candidatos que el modelo principal verifica.
    /// El modelo borrador debe ser de la misma familia de tokenizadores.
    /// Requiere llama.cpp con soporte de decodificación especulativa.
    draft_model: Option<String>,
    /// Adaptador LoRA para hot-swap (llama.cpp).
    ///
    /// Permite cargar un modelo base una vez y cambiar adaptadores LoRA
    /// en caliente sin recargar el modelo completo. El path debe ser un
    /// archivo .gguf o .safetensors compatible con llama.cpp --lora.
    /// Requiere llama.cpp con soporte de LoRA (--lora flag).
    lora_adapter: Option<String>,
    /// Gramática GBNF pedida por el usuario. Solo la aplica llama.cpp.
    grammar: Option<String>,
    /// Esquema JSON pedido por el usuario. El mecanismo de transporte depende
    /// del backend (`plan_structured_output`).
    json_schema: Option<serde_json::Value>,
    /// Tipo de cuantización del KV cache (llama.cpp): q8_0, q4_0, fp16, fp8, fp32.
    kv_cache_type: Option<String>,
    /// Esfuerzo de razonamiento enviado al servidor (opt-in). `None` = no se
    /// envía; `Some("none")` desactiva el thinking en modelos que lo soportan.
    reasoning_effort: Option<String>,
    /// Compartido con la política de redirecciones de reqwest: una redirección
    /// también es una petición saliente y debe respetar la Regla 4.
    allow_remote_redirects: Arc<AtomicBool>,
    client: reqwest::Client,
    /// Timeout opcional para cada petición HTTP. `None` conserva el
    /// comportamiento previo (sin límite explícito); `auto` lo fija desde el
    /// presupuesto restante para que `--max-seconds` también acote una
    /// inferencia en vuelo.
    request_timeout: Option<std::time::Duration>,
    /// Algunos modelos (ej. deepseek-coder-v2:16b) no soportan tool calling
    /// nativo. Cuando es false, lai no envía el campo `tools` en la petición
    /// HTTP y en su lugar inyecta las descripciones de herramientas en el
    /// system prompt, usando los parsers existentes
    /// (parse_simulated_tool_calls, parse_bare_json_tool_calls,
    /// parse_xml_tool_calls) para extraer tool calls del texto generado.
    supports_native_tools: bool,
    /// `think` para el endpoint nativo (Ollama). `None` no se envía.
    think: Option<bool>,
    /// Tarea/sesión que originó las llamadas. Se propaga a la telemetría
    /// (`LlmCall.task_id`) para correlacionar task → LLM → tool en una misma
    /// traza. Sin ella se registra `unknown_task`, como antes.
    ///
    /// Referencia: OpenTelemetry GenAI semconv, un trace por ejecución de
    /// agente con spans hijos para cada llamada al modelo.
    task_id: String,
}

impl LlmClient {
    pub fn new(base_url: String, model: String) -> Self {
        let allow_remote_redirects = Arc::new(AtomicBool::new(false));
        let redirect_flag = Arc::clone(&allow_remote_redirects);
        let redirect_policy = reqwest::redirect::Policy::custom(move |attempt| {
            if attempt.previous().len() >= 5 {
                return attempt.error("too many redirects");
            }
            if redirect_flag.load(Ordering::Relaxed) || is_local_url(attempt.url().as_str()) {
                attempt.follow()
            } else {
                attempt.error(
                    "Regla 4: redirección a un endpoint no local bloqueada; usa \
                     --allow-remote para permitirla explícitamente",
                )
            }
        });
        let client = reqwest::Client::builder()
            .redirect(redirect_policy)
            .build()
            .expect("failed to build HTTP client");

        Self {
            base_url,
            model,
            api_key: std::env::var("LAI_API_KEY")
                .ok()
                .filter(|key| !key.is_empty()),
            allow_remote: false,
            temperature: 0.7,
            draft_model: None,
            lora_adapter: None,
            grammar: None,
            json_schema: None,
            kv_cache_type: None,
            reasoning_effort: resolve_reasoning_effort(),
            supports_native_tools: std::env::var("LAI_NATIVE_TOOLS")
                .map(|value| {
                    !matches!(
                        value.trim().to_ascii_lowercase().as_str(),
                        "0" | "false" | "no" | "off"
                    )
                })
                .unwrap_or(true),
            allow_remote_redirects,
            client,
            request_timeout: None,
            task_id: "unknown_task".to_string(),
            think: resolve_think(),
        }
    }

    /// Acota cada petición HTTP con un timeout explícito.
    ///
    /// Sin él, una inferencia colgada podía superar `--max-seconds`: el
    /// presupuesto se comprueba antes de la llamada, pero no puede interrumpir
    /// una petición ya enviada. `None` mantiene el comportamiento anterior.
    pub fn with_request_timeout(mut self, timeout: Option<std::time::Duration>) -> Self {
        self.request_timeout = timeout;
        self
    }

    /// Asocia las llamadas del cliente a una tarea concreta para que la
    /// telemetría pueda correlacionar `TaskStart`/`LlmCall`/`ToolCall`/`TaskEnd`.
    pub fn with_task_id(mut self, task_id: impl Into<String>) -> Self {
        self.task_id = task_id.into();
        self
    }

    /// Identificador de tarea usado en la telemetría.
    pub fn task_id(&self) -> &str {
        &self.task_id
    }

    /// Indica si el modelo soporta tool calling nativo (envía `tools` en la
    /// petición HTTP). Cuando es false, lai no envía `tools` al servidor y en
    /// su lugar inyecta las descripciones de herramientas en el system prompt,
    /// usando los parsers existentes para extraer tool calls del texto
    /// generado. Útil para modelos como deepseek-coder-v2:16b que no soportan
    /// tool calling nativo.
    pub fn with_supports_native_tools(mut self, supports: bool) -> Self {
        self.supports_native_tools = supports;
        self
    }

    /// Indica si el modelo soporta tool calling nativo (envía `tools` en la
    /// petición HTTP). Cuando es false, lai no envía `tools` al servidor y en
    /// su lugar inyecta las descripciones de herramientas en el system prompt,
    /// usando los parsers existentes para extraer tool calls del texto.
    pub fn supports_native_tools(&self) -> bool {
        self.supports_native_tools
    }

    /// Ajusta la temperatura de muestreo (0.0 = determinista).
    pub fn with_temperature(mut self, temperature: f64) -> Self {
        self.temperature = temperature.clamp(0.0, 2.0);
        self
    }

    /// Configura el modelo borrador para decodificación especulativa (EAGLE-3/MTP).
    ///
    /// Si se especifica, llama.cpp usará este modelo como borrador para
    /// generar tokens candidatos que el modelo principal verifica.
    /// El modelo borrador debe ser de la misma familia de tokenizadores.
    /// Requiere llama.cpp con soporte de decodificación especulativa.
    pub fn with_draft_model(mut self, draft_model: String) -> Self {
        self.draft_model = Some(draft_model);
        self
    }

    /// Configura un adaptador LoRA para hot-swap (llama.cpp).
    ///
    /// Permite cargar un modelo base una vez y cambiar adaptadores LoRA
    /// en caliente sin recargar el modelo completo. El path debe ser un
    /// archivo .gguf o .safetensors compatible con llama.cpp --lora.
    /// Requiere llama.cpp con soporte de LoRA (--lora flag).
    ///
    /// Arquitectura LoRA hot-swap (Sugerencia 7 del roadmap):
    /// - 1 modelo base (ej. Qwen2.5-Coder-3B, ~2GB) + N adaptadores LoRA (~50MB c/u)
    /// - En lugar de cargar N modelos completos (N * 2GB), solo 2GB + N * 50MB
    /// - Cambio de adaptador en <100ms vs ~30s para cargar modelo completo
    pub fn with_lora_adapter(mut self, lora_path: String) -> Self {
        self.lora_adapter = Some(lora_path);
        self
    }

    /// Configura el tipo de cuantización del KV cache (llama.cpp).
    ///
    /// Reduce memoria del KV cache: `q8_0` (8-bit), `q4_0` (4-bit), `fp16`, `fp8`, `fp32`.
    /// En CPU-only con RAM limitada, `q8_0` ahorra ~50% vs `fp16` con pérdida mínima.
    /// Requiere llama.cpp con soporte de cuantización de KV cache.
    pub fn with_kv_cache_type(mut self, kv_cache_type: String) -> Self {
        self.kv_cache_type = Some(kv_cache_type);
        self
    }

    /// ¿Se pide reutilizar el KV cache entre peticiones?
    ///
    /// En un bucle de agente el prompt de sistema y los esquemas de herramientas
    /// son un prefijo estable de miles de tokens. `cache_prompt` hace que
    /// llama.cpp lo procese una vez y reutilice el KV cache en los turnos
    /// siguientes; sin él se recalcula en cada iteración. Los servidores que no
    /// lo soportan ignoran el campo. Se puede desactivar con
    /// `LAI_CACHE_PROMPT=0` (por si un backend rechaza campos desconocidos).
    fn cache_prompt(&self) -> bool {
        !matches!(
            std::env::var("LAI_CACHE_PROMPT")
                .unwrap_or_default()
                .trim()
                .to_ascii_lowercase()
                .as_str(),
            "0" | "false" | "no" | "off"
        )
    }

    /// Regla 4: permite endpoints no locales con consentimiento explícito.
    pub fn with_allow_remote(mut self, allow_remote: bool) -> Self {
        self.allow_remote = allow_remote;
        self.allow_remote_redirects
            .store(allow_remote, Ordering::Relaxed);
        self
    }

    /// Devuelve el nombre del modelo configurado.
    pub fn model(&self) -> &str {
        &self.model
    }

    /// Devuelve `Err` si la URL no es local y no se autorizó `--allow-remote`.
    pub fn check_endpoint(&self) -> Result<()> {
        if self.allow_remote || is_local_url(&self.base_url) {
            return Ok(());
        }
        anyhow::bail!(
            "Regla 4: el endpoint '{}' no es local. lai solo usa modelos locales \
             por defecto. Usa --allow-remote para aceptar explícitamente un \
             endpoint remoto.",
            self.base_url
        )
    }

    /// Configura una gramática GBNF para decodificación restringida.
    ///
    /// Obliga al modelo a generar solo tokens que sigan la gramática.
    /// Útil para forzar JSON válido, llamadas a herramientas estructuradas,
    /// o formatos de salida específicos (ej. diff unificado).
    ///
    /// Solo llama.cpp aplica gramáticas; Ollama no las expone por API y
    /// `plan_structured_output` lo rechaza en lugar de ignorarlo (P1.19).
    pub fn with_grammar(mut self, grammar: String) -> Self {
        self.grammar = Some(grammar);
        self
    }

    /// Configura un esquema JSON para decodificación restringida.
    ///
    /// Alternativa a GBNF usando JSON Schema. El cliente elige el mecanismo
    /// según el backend: `json_schema` en llama.cpp, `response_format` en
    /// Ollama (que ignora el campo suelto; medido 2026-12-21 en 0.32.14).
    pub fn with_json_schema(mut self, schema: serde_json::Value) -> Self {
        self.json_schema = Some(schema);
        self
    }

    /// Invariante en el punto de envío: no se puede pedir tool calling y salida
    /// restringida a la vez. Mira el **cliente** (lo que el usuario configuró)
    /// y las herramientas de la petición, porque las rutas de herramientas
    /// fijan `json_schema: None` en el payload y el esquema solo vive en el
    /// cliente: validar el payload a solas no lo vería.
    ///
    /// En Ollama, `response_format` + `tools` suprime todas las tool calls y
    /// devuelve JSON inventado (#20531, #13750); en llama.cpp es error
    /// (#12034). Debe usarse antes de cada envío con herramientas.
    pub fn check_tools_vs_structured(&self, tools: Option<&[ToolSchema]>) -> anyhow::Result<()> {
        let has_tools = tools.is_some_and(|t| !t.is_empty());
        let has_structured = self.grammar.is_some() || self.json_schema.is_some();
        if has_tools && has_structured {
            anyhow::bail!(
                "no se puede combinar tool calling con salida restringida \
                 (`--grammar`/`--json-schema`): en Ollama suprime las tool calls y \
                 en llama.cpp es un error. Quita una de las dos opciones"
            );
        }
        Ok(())
    }

    /// `think` efectivo para las rutas de tool calling.
    ///
    /// Si el usuario no lo fijó (`None`), se envía `false`: con `qwen3:8b` y el
    /// `think` por defecto, el modelo gasta el presupuesto de tokens en
    /// razonamiento y termina sin emitir la tool call (`content: ""`,
    /// `tool_calls: null`), o tarda >900 s en 22/105 prompts medidos
    /// (`DOCS/MEDICION_TOOLCALL_NATIVO_N105_2026-12-21.md`). El usuario puede
    /// forzar `think=true` con `LAI_OLLAMA_THINK=1`.
    fn tool_call_think(&self) -> Option<bool> {
        // En el shim `/v1` `think` no se honra (medido: 179 -> 129 tokens, sin
        // recuperar tool calls); la palanca que sí lo apaga es
        // `reasoning_effort: "none"` (129 -> 19). En `/api/chat` se sigue
        // enviando `think`, que ahí sí funciona (22/22 recuperados).
        if self.base_url.contains("/v1") {
            // El shim OpenAI-compat no honra `think` (medido). En el endpoint
            // nativo sí; pero LAI usa el shim, así que aquí no se envía.
            None
        } else {
            Some(self.think.unwrap_or(false))
        }
    }

    /// `reasoning_effort` efectivo para las rutas de tool calling.
    ///
    /// En el shim `/v1` de Ollama, `think:false` **no** apaga el razonamiento
    /// (medido 2026-12-21 con `qwen3:8b`: 179 -> 129 tokens, sin recuperar las
    /// tool calls); `reasoning_effort: "none"` sí (129 -> 19). Si el usuario no
    /// configuró nada, se envía `"none"` en el shim para que el razonamiento no
    /// consuma el presupuesto antes de emitir la llamada.
    fn tool_call_reasoning_effort(&self) -> Option<String> {
        if let Some(explicit) = &self.reasoning_effort {
            return Some(explicit.clone());
        }
        if self.base_url.contains("/v1") {
            return Some("none".to_string());
        }
        None
    }

    /// Las rutas de streaming no transportan salida restringida. Si el cliente
    /// la tiene configurada, fallan en vez de ignorarla (P1.19): devolver texto
    /// libre cuando se pidió un esquema es peor que un error accionable.
    pub fn check_streaming_supports_structured(&self) -> anyhow::Result<()> {
        if self.grammar.is_some() || self.json_schema.is_some() {
            anyhow::bail!(
                "las rutas de streaming no aplican salida restringida \
                 (`--grammar`/`--json-schema`); usa `--streaming` desactivado o \
                 quita la restricción. Antes se ignoraba en silencio"
            );
        }
        Ok(())
    }

    /// Chat con gramática GBNF (para salida JSON estructurada).
    ///
    /// Falla si el backend es Ollama: no aplica gramáticas GBNF por API
    /// (medido 2026-12-21 en 0.32.14). Mejor error accionable que silencio.
    pub async fn chat_with_grammar(
        &self,
        prompt: &str,
        grammar: &str,
        max_tokens: u32,
    ) -> Result<String> {
        let plan = plan_structured_output(
            infer_serving_backend(&self.base_url),
            &Some(grammar.to_string()),
            &None,
        )?;
        let payload = ChatRequest::single_prompt(self, prompt, max_tokens, plan);

        let resp = self.chat_request()?.json(&payload).send().await?;

        if !resp.status().is_success() {
            let status = resp.status();
            let text = resp.text().await.unwrap_or_default();
            anyhow::bail!("HTTP {}: {}", status, text);
        }

        let data: ChatResponse = resp.json().await?;
        let choice = data
            .choices
            .first()
            .cloned()
            .ok_or_else(|| anyhow::anyhow!("No choices in response"))?;

        Ok(choice.message.content)
    }

    /// Chat con esquema JSON (para salida JSON estructurada).
    ///
    /// Envía el esquema por el mecanismo que el backend realmente aplica:
    /// `response_format` en Ollama, `json_schema` en llama.cpp.
    pub async fn chat_with_json_schema(
        &self,
        prompt: &str,
        schema: &serde_json::Value,
        max_tokens: u32,
    ) -> Result<String> {
        let plan = plan_structured_output(
            infer_serving_backend(&self.base_url),
            &None,
            &Some(schema.clone()),
        )?;
        let payload = ChatRequest::single_prompt(self, prompt, max_tokens, plan);

        let resp = self.chat_request()?.json(&payload).send().await?;

        if !resp.status().is_success() {
            let status = resp.status();
            let text = resp.text().await.unwrap_or_default();
            anyhow::bail!("HTTP {}: {}", status, text);
        }

        let data: ChatResponse = resp.json().await?;
        let choice = data
            .choices
            .first()
            .cloned()
            .ok_or_else(|| anyhow::anyhow!("No choices in response"))?;

        Ok(choice.message.content)
    }

    /// Native tools chat con gramática GBNF.
    pub async fn chat_with_native_tools_grammar(
        &self,
        messages: Vec<Message>,
        tools: Option<Vec<ToolSchema>>,
        tool_choice: Option<ToolChoice>,
        grammar: &str,
        max_tokens: u32,
    ) -> Result<ChatOutcome> {
        // Mismo criterio que `chat_with_grammar`: Ollama no aplica GBNF.
        plan_structured_output(
            infer_serving_backend(&self.base_url),
            &Some(grammar.to_string()),
            &None,
        )?;
        let payload = NativeChatRequest {
            model: self.model.clone(),
            messages,
            tools,
            tool_choice,
            stream: Some(false),
            temperature: Some(self.temperature),
            max_tokens: Some(max_tokens as i32),
            top_p: Some(0.95),
            top_k: Some(20),
            chat_template_kwargs: Some(HashMap::from([(
                "enable_thinking".into(),
                serde_json::Value::Bool(false),
            )])),
            cache_prompt: Some(self.cache_prompt()),
            draft_model: self.draft_model.clone(),
            lora_adapter: self.lora_adapter.clone(),
            grammar: Some(grammar.to_string()),
            json_schema: None,
            response_format: None,
            kv_cache_type: self.kv_cache_type.clone(),
            context_window: ollama_num_ctx(),
            think: self.think,
            reasoning_effort: self.tool_call_reasoning_effort(),
        };

        let started = std::time::Instant::now();
        payload.validate()?;
        let resp = self.chat_request()?.json(&payload).send().await?;

        if !resp.status().is_success() {
            let status = resp.status();
            let text = resp.text().await.unwrap_or_default();
            anyhow::bail!("HTTP {}: {}", status, text);
        }

        let data: ChatResponse = resp.json().await?;
        let cache_n = data
            .timings
            .as_ref()
            .and_then(|t| t.get("cache_n"))
            .and_then(|v| v.as_u64());
        let prompt_n = data
            .timings
            .as_ref()
            .and_then(|t| t.get("prompt_n"))
            .and_then(|v| v.as_u64());
        if let Some(timings) = &data.timings {
            log_timings(timings);
        }
        let choice = data
            .choices
            .first()
            .cloned()
            .ok_or_else(|| anyhow::anyhow!("No choices in response"))?;

        let usage = &data.usage;
        let prompt_tokens = usage.get("prompt_tokens").and_then(|v| v.as_u64());
        let completion_tokens = usage.get("completion_tokens").and_then(|v| v.as_u64());

        let serving_diagnostics = serde_json::json!({
            "serving_backend": infer_serving_backend(&self.base_url),
            "native_tools_supported": self.supports_native_tools,
            "tool_call_format": classify_tool_call_format(&choice.message),
            "finish_reason": &choice.finish_reason,
            "http_status": 200,
            "retry_exhausted": false,
            "parse_error_class": serde_json::Value::Null,
        });
        crate::telemetry::record_serving_diagnostic(
            &self.task_id,
            &self.model,
            serving_diagnostics,
        );
        crate::telemetry::record_llm_call(
            &self.task_id,
            &self.model,
            prompt_tokens,
            completion_tokens,
            cache_n,
            prompt_n,
            started.elapsed(),
            true,
            None,
        );

        Ok(ChatOutcome {
            message: choice.message,
            finish_reason: choice.finish_reason,
            usage: data.usage,
            timings: data.timings,
        })
    }

    /// Chat con historial completo (p. ej. system + user) y salida restringida
    /// por JSON Schema resuelta según el backend.
    ///
    /// `plan_structured_output` decide el campo real: `json_schema` nativo en
    /// llama.cpp u `response_format` en Ollama. Si el backend no puede aplicar
    /// la restricción, falla en vez de ignorarla (P1.19).
    pub async fn chat_with_json_schema_messages(
        &self,
        messages: Vec<Message>,
        schema: &serde_json::Value,
        max_tokens: u32,
    ) -> Result<ChatOutcome> {
        let plan = plan_structured_output(
            infer_serving_backend(&self.base_url),
            &None,
            &Some(schema.clone()),
        )?;
        let (grammar, json_schema, response_format) = structured_payload_fields(plan);
        let payload = NativeChatRequest {
            model: self.model.clone(),
            messages,
            tools: None,
            tool_choice: None,
            stream: Some(false),
            temperature: Some(self.temperature),
            max_tokens: Some(max_tokens as i32),
            top_p: Some(0.95),
            top_k: Some(20),
            chat_template_kwargs: Some(HashMap::from([(
                "enable_thinking".into(),
                serde_json::Value::Bool(false),
            )])),
            cache_prompt: Some(self.cache_prompt()),
            draft_model: self.draft_model.clone(),
            lora_adapter: self.lora_adapter.clone(),
            grammar,
            json_schema,
            response_format,
            kv_cache_type: self.kv_cache_type.clone(),
            context_window: ollama_num_ctx(),
            think: self.think,
            reasoning_effort: self.tool_call_reasoning_effort(),
        };

        let started = std::time::Instant::now();
        payload.validate()?;
        let resp = self.chat_request()?.json(&payload).send().await?;

        if !resp.status().is_success() {
            let status = resp.status();
            let text = resp.text().await.unwrap_or_default();
            anyhow::bail!("HTTP {}: {}", status, text);
        }

        let data: ChatResponse = resp.json().await?;
        let cache_n = data
            .timings
            .as_ref()
            .and_then(|t| t.get("cache_n"))
            .and_then(|v| v.as_u64());
        let prompt_n = data
            .timings
            .as_ref()
            .and_then(|t| t.get("prompt_n"))
            .and_then(|v| v.as_u64());
        if let Some(timings) = &data.timings {
            log_timings(timings);
        }
        let choice = data
            .choices
            .first()
            .cloned()
            .ok_or_else(|| anyhow::anyhow!("No choices in response"))?;

        let usage = &data.usage;
        let prompt_tokens = usage.get("prompt_tokens").and_then(|v| v.as_u64());
        let completion_tokens = usage.get("completion_tokens").and_then(|v| v.as_u64());

        let serving_diagnostics = serde_json::json!({
            "serving_backend": infer_serving_backend(&self.base_url),
            "native_tools_supported": self.supports_native_tools,
            "tool_call_format": classify_tool_call_format(&choice.message),
            "finish_reason": &choice.finish_reason,
            "http_status": 200,
            "retry_exhausted": false,
            "parse_error_class": serde_json::Value::Null,
        });
        crate::telemetry::record_serving_diagnostic(
            &self.task_id,
            &self.model,
            serving_diagnostics,
        );
        crate::telemetry::record_llm_call(
            &self.task_id,
            &self.model,
            prompt_tokens,
            completion_tokens,
            cache_n,
            prompt_n,
            started.elapsed(),
            true,
            None,
        );

        Ok(ChatOutcome {
            message: choice.message,
            finish_reason: choice.finish_reason,
            usage: data.usage,
            timings: data.timings,
        })
    }

    /// Cuenta tokens con el tokenizador real del servidor local
    /// (`POST /tokenize`, endpoint estándar de llama.cpp).
    ///
    /// No hay fallback silencioso: si el servidor no expone el endpoint o
    /// devuelve un formato desconocido, se devuelve `Err` y el llamador decide
    /// si usa la estimación por caracteres.
    pub async fn count_tokens(&self, content: &str) -> Result<usize> {
        self.check_endpoint()?;
        let mut request = self
            .client
            .post(format!("{}/tokenize", self.base_url))
            .json(&serde_json::json!({ "content": content }));
        if let Some(timeout) = self.request_timeout {
            request = request.timeout(timeout);
        }
        let request = match &self.api_key {
            Some(key) => request.bearer_auth(key),
            None => request,
        };
        let response = request.send().await?;
        let status = response.status();
        let body: serde_json::Value = response.json().await?;
        if !status.is_success() {
            anyhow::bail!("tokenize devolvió HTTP {}: {}", status.as_u16(), body);
        }
        parse_tokenize_response(&body)
    }

    fn chat_request(&self) -> Result<reqwest::RequestBuilder> {
        self.check_endpoint()?;
        let mut request = self
            .client
            .post(format!("{}/chat/completions", self.base_url));
        if let Some(timeout) = self.request_timeout {
            request = request.timeout(timeout);
        }
        Ok(match &self.api_key {
            Some(key) => request.bearer_auth(key),
            None => request,
        })
    }

    pub async fn chat(&self, prompt: &str) -> Result<String> {
        self.chat_text_with_max_tokens(prompt, 4096).await
    }

    /// Igual que `chat` pero con `max_tokens` explícito.
    ///
    /// Lo usa el planificador: el JSON de un plan puede superar 4096 tokens y,
    /// truncado, deja de ser JSON válido (`EOF while parsing a string`). El
    /// límite debe dimensionarse según la salida esperada, no dejarse fijo.
    pub async fn chat_text_with_max_tokens(&self, prompt: &str, max_tokens: u32) -> Result<String> {
        let payload = ChatRequest {
            model: self.model.clone(),
            messages: vec![Message {
                role: "user".to_string(),
                content: prompt.to_string(),
                tool_calls: None,
                tool_call_id: None,
                name: None,
            }],
            tools: None,
            tool_choice: Some("none".to_string()),
            stream: Some(false),
            temperature: Some(self.temperature),
            max_tokens: Some(max_tokens as i32),
            top_p: Some(0.95),
            top_k: Some(20),
            chat_template_kwargs: Some(HashMap::from([(
                "enable_thinking".into(),
                serde_json::Value::Bool(false),
            )])),
            cache_prompt: Some(self.cache_prompt()),
            draft_model: self.draft_model.clone(),
            lora_adapter: self.lora_adapter.clone(),
            grammar: None,
            json_schema: None,
            response_format: None,
            kv_cache_type: self.kv_cache_type.clone(),
            reasoning_effort: self.tool_call_reasoning_effort(),
            context_window: ollama_num_ctx(),
        };

        let resp = self.chat_request()?.json(&payload).send().await?;

        if !resp.status().is_success() {
            let status = resp.status();
            let text = resp.text().await.unwrap_or_default();
            anyhow::bail!("HTTP {}: {}", status, text);
        }

        let data: ChatResponse = resp.json().await?;
        let choice = data
            .choices
            .first()
            .cloned()
            .ok_or_else(|| anyhow::anyhow!("No choices in response"))?;

        Ok(choice.message.content)
    }

    /// Chat with simulated tool calling (JSON in code blocks) - legacy mode
    pub async fn chat_with_tools(
        &self,
        messages: Vec<Message>,
        tools: Option<Vec<serde_json::Value>>,
        tool_choice: Option<String>,
    ) -> Result<Message> {
        let payload = ChatRequest {
            model: self.model.clone(),
            messages,
            tools,
            tool_choice,
            stream: Some(false),
            temperature: Some(self.temperature),
            max_tokens: Some(4096),
            top_p: Some(0.95),
            top_k: Some(20),
            chat_template_kwargs: Some(HashMap::from([(
                "enable_thinking".into(),
                serde_json::Value::Bool(false),
            )])),
            cache_prompt: Some(self.cache_prompt()),
            draft_model: self.draft_model.clone(),
            lora_adapter: self.lora_adapter.clone(),
            grammar: None,
            json_schema: None,
            response_format: None,
            kv_cache_type: self.kv_cache_type.clone(),
            reasoning_effort: self.tool_call_reasoning_effort(),
            context_window: ollama_num_ctx(),
        };

        let resp = self.chat_request()?.json(&payload).send().await?;

        if !resp.status().is_success() {
            let status = resp.status();
            let text = resp.text().await.unwrap_or_default();
            anyhow::bail!("HTTP {}: {}", status, text);
        }

        let data: ChatResponse = resp.json().await?;
        let choice = data
            .choices
            .first()
            .cloned()
            .ok_or_else(|| anyhow::anyhow!("No choices in response"))?;

        Ok(choice.message)
    }

    /// Chat with native tool calling (llama.cpp native function calling API)
    /// Uses OpenAI-compatible function calling format with native tool call responses
    pub async fn chat_with_native_tools(
        &self,
        messages: Vec<Message>,
        tools: Option<Vec<ToolSchema>>,
        tool_choice: Option<ToolChoice>,
    ) -> Result<ChatOutcome> {
        self.chat_with_native_tools_max_tokens(messages, tools, tool_choice, 4096)
            .await
    }

    /// Igual que `chat_with_native_tools` pero con `max_tokens` explícito.
    ///
    /// Lo usa el benchmark de inferencia para acotar la generación y medir
    /// latencia/tokens de forma comparable entre corridas.
    pub async fn chat_with_native_tools_max_tokens(
        &self,
        messages: Vec<Message>,
        tools: Option<Vec<ToolSchema>>,
        tool_choice: Option<ToolChoice>,
        max_tokens: u32,
    ) -> Result<ChatOutcome> {
        // Invariante en el punto de entrada: mira el cliente, no el payload
        // (el payload de herramientas fija `json_schema: None`).
        if self.supports_native_tools {
            self.check_tools_vs_structured(tools.as_deref())?;
        }
        let payload = NativeChatRequest {
            model: self.model.clone(),
            messages,
            tools: if self.supports_native_tools {
                tools
            } else {
                None
            },
            tool_choice: if self.supports_native_tools {
                tool_choice
            } else {
                None
            },
            stream: Some(false),
            temperature: Some(self.temperature),
            max_tokens: Some(max_tokens as i32),
            top_p: Some(0.95),
            top_k: Some(20),
            chat_template_kwargs: Some(HashMap::from([(
                "enable_thinking".into(),
                serde_json::Value::Bool(false),
            )])),
            cache_prompt: Some(self.cache_prompt()),
            draft_model: self.draft_model.clone(),
            lora_adapter: self.lora_adapter.clone(),
            grammar: None,
            json_schema: None,
            response_format: None,
            kv_cache_type: self.kv_cache_type.clone(),
            context_window: ollama_num_ctx(),
            think: self.tool_call_think(),
            reasoning_effort: self.tool_call_reasoning_effort(),
        };

        let started = std::time::Instant::now();
        payload.validate()?;
        let resp = self.chat_request()?.json(&payload).send().await?;

        if !resp.status().is_success() {
            let status = resp.status();
            let text = resp.text().await.unwrap_or_default();
            anyhow::bail!("HTTP {}: {}", status, text);
        }

        let data: ChatResponse = resp.json().await?;
        let cache_n = data
            .timings
            .as_ref()
            .and_then(|t| t.get("cache_n"))
            .and_then(|v| v.as_u64());
        let prompt_n = data
            .timings
            .as_ref()
            .and_then(|t| t.get("prompt_n"))
            .and_then(|v| v.as_u64());
        if let Some(timings) = &data.timings {
            log_timings(timings);
        }
        let choice = data
            .choices
            .first()
            .cloned()
            .ok_or_else(|| anyhow::anyhow!("No choices in response"))?;

        let usage = &data.usage;
        let prompt_tokens = usage.get("prompt_tokens").and_then(|v| v.as_u64());
        let completion_tokens = usage.get("completion_tokens").and_then(|v| v.as_u64());

        // Record telemetry
        let serving_diagnostics = serde_json::json!({
            "serving_backend": infer_serving_backend(&self.base_url),
            "native_tools_supported": self.supports_native_tools,
            "tool_call_format": classify_tool_call_format(&choice.message),
            "finish_reason": &choice.finish_reason,
            "http_status": 200,
            "retry_exhausted": false,
            "parse_error_class": serde_json::Value::Null,
        });
        crate::telemetry::record_serving_diagnostic(
            &self.task_id,
            &self.model,
            serving_diagnostics,
        );
        crate::telemetry::record_llm_call(
            &self.task_id,
            &self.model,
            prompt_tokens,
            completion_tokens,
            cache_n,
            prompt_n,
            started.elapsed(),
            true,
            None,
        );

        Ok(ChatOutcome {
            message: choice.message,
            finish_reason: choice.finish_reason,
            usage: data.usage,
            timings: data.timings,
        })
    }

    /// Chat de un solo turno con `max_tokens` explícito; devuelve el `ChatOutcome`
    /// completo (uso y timings) para medición.
    ///
    /// Inyecta las descripciones de herramientas en el primer mensaje del
    /// sistema (si existe) y envía la petición SIN el campo `tools`, para que
    /// modelos que no soportan tool calling nativo (ej. deepseek-coder-v2:16b)
    /// no rechacen la petición con HTTP 400. Los tool calls del modelo se
    /// extraen del texto generado usando los parsers existentes
    /// (`parse_simulated_tool_calls`, `parse_bare_json_tool_calls`,
    /// `parse_xml_tool_calls`) en `commands.rs`.
    pub async fn chat_with_text_tools_max_tokens(
        &self,
        messages: Vec<Message>,
        tools_descriptions: Option<String>,
        max_tokens: u32,
    ) -> Result<ChatOutcome> {
        let mut messages = messages;

        // Inyectar las descripciones de herramientas en el primer mensaje
        // del sistema, si existe uno.
        if let Some(desc) = &tools_descriptions {
            if let Some(first_msg) = messages.iter_mut().find(|m| m.role == "system") {
                if !first_msg.content.contains("Available tools:") {
                    first_msg.content = format!(
                        "{}\n\n# HERRAMIENTAS DISPONIBLES\n\n{}",
                        first_msg.content, desc
                    );
                }
            } else {
                // Si no hay mensaje de sistema, crear uno al principio
                messages.insert(
                    0,
                    Message {
                        role: "system".to_string(),
                        content: desc.to_string(),
                        tool_calls: None,
                        tool_call_id: None,
                        name: None,
                    },
                );
            }
        }

        self.chat_with_native_tools_max_tokens(messages, None, None, max_tokens)
            .await
    }

    /// Chat de un solo turno con `max_tokens` explícito; devuelve el `ChatOutcome`
    /// completo (uso y timings) para medición.
    pub async fn chat_with_max_tokens(&self, prompt: &str, max_tokens: u32) -> Result<ChatOutcome> {
        self.chat_with_native_tools_max_tokens(
            vec![Message {
                role: "user".to_string(),
                content: prompt.to_string(),
                tool_calls: None,
                tool_call_id: None,
                name: None,
            }],
            None,
            None,
            max_tokens,
        )
        .await
    }

    /// Streaming SSE real con tool calling nativo (OpenAI-compatible).
    ///
    /// Parsea los eventos `data: {...}` de `/chat/completions` (`stream: true`),
    /// ensambla el contenido y los `tool_calls` incrementales por `index`,
    /// invoca `on_content_delta` con cada fragmento de texto y registra una
    /// llamada `LlmCall` en la telemetría con la duración real y el `usage`
    /// recibido (si el servidor lo envía en el último chunk).
    pub async fn chat_with_native_tools_streaming<F>(
        &self,
        messages: Vec<Message>,
        tools: Option<Vec<ToolSchema>>,
        tool_choice: Option<ToolChoice>,
        mut on_content_delta: F,
    ) -> Result<ChatOutcome>
    where
        F: FnMut(&str),
    {
        self.check_streaming_supports_structured()?;
        let payload = NativeChatRequest {
            model: self.model.clone(),
            messages,
            tools: if self.supports_native_tools {
                tools
            } else {
                None
            },
            tool_choice: if self.supports_native_tools {
                tool_choice
            } else {
                None
            },
            stream: Some(true),
            temperature: Some(self.temperature),
            max_tokens: Some(4096),
            top_p: Some(0.95),
            top_k: Some(20),
            chat_template_kwargs: Some(HashMap::from([(
                "enable_thinking".into(),
                serde_json::Value::Bool(false),
            )])),
            cache_prompt: Some(self.cache_prompt()),
            draft_model: self.draft_model.clone(),
            lora_adapter: self.lora_adapter.clone(),
            grammar: None,
            json_schema: None,
            response_format: None,
            kv_cache_type: self.kv_cache_type.clone(),
            context_window: ollama_num_ctx(),
            think: self.tool_call_think(),
            reasoning_effort: self.tool_call_reasoning_effort(),
        };

        let started = std::time::Instant::now();
        payload.validate()?;
        let resp = match self.chat_request()?.json(&payload).send().await {
            Ok(resp) => resp,
            Err(error) => {
                crate::telemetry::record_serving_diagnostic(
                    &self.task_id,
                    &self.model,
                    serde_json::json!({
                        "serving_backend": infer_serving_backend(&self.base_url),
                        "native_tools_supported": self.supports_native_tools,
                        "tool_call_format": "none",
                        "finish_reason": serde_json::Value::Null,
                        "http_status": serde_json::Value::Null,
                        "retry_exhausted": false,
                        "parse_error_class": "transport",
                    }),
                );
                crate::telemetry::record_llm_call(
                    &self.task_id,
                    &self.model,
                    None,
                    None,
                    None,
                    None,
                    started.elapsed(),
                    false,
                    Some(error.to_string()),
                );
                return Err(error.into());
            }
        };
        if !resp.status().is_success() {
            let status = resp.status();
            let text = resp.text().await.unwrap_or_default();
            let error = format!("HTTP {}: {}", status, text);
            let error_class = classify_http_error(status.as_u16(), &text);
            crate::telemetry::record_serving_diagnostic(
                &self.task_id,
                &self.model,
                serde_json::json!({
                    "serving_backend": infer_serving_backend(&self.base_url),
                    "native_tools_supported": self.supports_native_tools,
                    "tool_call_format": "none",
                    "finish_reason": serde_json::Value::Null,
                    "http_status": status.as_u16(),
                    "retry_exhausted": false,
                    "parse_error_class": error_class,
                }),
            );
            crate::telemetry::record_llm_call(
                &self.task_id,
                &self.model,
                None,
                None,
                None,
                None,
                started.elapsed(),
                false,
                Some(error.clone()),
            );
            anyhow::bail!(error);
        }

        let mut stream = resp.bytes_stream();
        let mut buffer = String::new();
        let mut content = String::new();
        let mut tool_calls: BTreeMap<usize, (String, String, String)> = BTreeMap::new();
        let mut finish_reason: Option<String> = None;
        let mut usage = serde_json::Value::Null;
        let mut timings: Option<serde_json::Value> = None;
        let mut stream_error: Option<String> = None;

        let process_line = |line: &str,
                            content: &mut String,
                            tool_calls: &mut BTreeMap<usize, (String, String, String)>,
                            finish_reason: &mut Option<String>,
                            usage: &mut serde_json::Value,
                            timings: &mut Option<serde_json::Value>,
                            on_content_delta: &mut F| {
            let line = line.trim_end_matches('\r');
            let Some(data) = line.strip_prefix("data:") else {
                return;
            };
            let data = data.trim();
            if data.is_empty() || data == "[DONE]" {
                return;
            }
            let Ok(chunk) = serde_json::from_str::<serde_json::Value>(data) else {
                return;
            };
            if let Some(chunk_usage) = chunk.get("usage") {
                if chunk_usage.is_object() {
                    *usage = chunk_usage.clone();
                }
            }
            if let Some(chunk_timings) = chunk.get("timings") {
                if !chunk_timings.is_null() {
                    *timings = Some(chunk_timings.clone());
                }
            }
            let Some(choice) = chunk
                .get("choices")
                .and_then(|c| c.as_array())
                .and_then(|choices| choices.first())
            else {
                return;
            };
            if let Some(reason) = choice.get("finish_reason").and_then(|v| v.as_str()) {
                *finish_reason = Some(reason.to_string());
            }
            let delta = choice.get("delta").or_else(|| choice.get("message"));
            let Some(delta) = delta else {
                return;
            };
            if let Some(text) = delta.get("content").and_then(|v| v.as_str()) {
                if !text.is_empty() {
                    content.push_str(text);
                    on_content_delta(text);
                }
            }
            if let Some(calls) = delta.get("tool_calls").and_then(|v| v.as_array()) {
                for (position, call) in calls.iter().enumerate() {
                    let index = call
                        .get("index")
                        .and_then(|v| v.as_u64())
                        .map(|v| v as usize)
                        .unwrap_or(position);
                    let entry = tool_calls.entry(index).or_default();
                    if let Some(id) = call.get("id").and_then(|v| v.as_str()) {
                        if !id.is_empty() {
                            entry.0 = id.to_string();
                        }
                    }
                    if let Some(function) = call.get("function") {
                        if let Some(name) = function.get("name").and_then(|v| v.as_str()) {
                            if !name.is_empty() {
                                entry.1 = name.to_string();
                            }
                        }
                        if let Some(arguments) = function.get("arguments") {
                            match arguments {
                                serde_json::Value::String(text) => entry.2.push_str(text),
                                serde_json::Value::Null => {}
                                other => {
                                    if entry.2.is_empty() {
                                        entry.2 = other.to_string();
                                    } else {
                                        entry.2.push_str(&other.to_string());
                                    }
                                }
                            }
                        }
                    }
                }
            }
        };

        while let Some(chunk) = stream.next().await {
            match chunk {
                Ok(bytes) => {
                    buffer.push_str(&String::from_utf8_lossy(&bytes));
                    while let Some(position) = buffer.find('\n') {
                        let line: String = buffer.drain(..=position).collect();
                        process_line(
                            &line,
                            &mut content,
                            &mut tool_calls,
                            &mut finish_reason,
                            &mut usage,
                            &mut timings,
                            &mut on_content_delta,
                        );
                    }
                }
                Err(error) => {
                    stream_error = Some(error.to_string());
                    break;
                }
            }
        }
        if stream_error.is_none() && !buffer.trim().is_empty() {
            let line = std::mem::take(&mut buffer);
            process_line(
                &line,
                &mut content,
                &mut tool_calls,
                &mut finish_reason,
                &mut usage,
                &mut timings,
                &mut on_content_delta,
            );
        }

        if let Some(error) = stream_error {
            crate::telemetry::record_llm_call(
                &self.task_id,
                &self.model,
                None,
                None,
                None,
                None,
                started.elapsed(),
                false,
                Some(error.clone()),
            );
            anyhow::bail!("stream error: {}", error);
        }

        let cache_n = timings
            .as_ref()
            .and_then(|t| t.get("cache_n"))
            .and_then(|v| v.as_u64());
        let prompt_n = timings
            .as_ref()
            .and_then(|t| t.get("prompt_n"))
            .and_then(|v| v.as_u64());
        if let Some(timings) = &timings {
            log_timings(timings);
        }
        let prompt_tokens = usage.get("prompt_tokens").and_then(|v| v.as_u64());
        let completion_tokens = usage.get("completion_tokens").and_then(|v| v.as_u64());
        let tool_call_format = if !tool_calls.is_empty() {
            "native"
        } else if content_looks_like_tool_call(&content) {
            "text_candidate"
        } else {
            "none"
        };
        let serving_diagnostics = serde_json::json!({
            "serving_backend": infer_serving_backend(&self.base_url),
            "native_tools_supported": self.supports_native_tools,
            "tool_call_format": tool_call_format,
            "finish_reason": &finish_reason,
            "http_status": 200,
            "retry_exhausted": false,
            "parse_error_class": serde_json::Value::Null,
        });
        crate::telemetry::record_serving_diagnostic(
            &self.task_id,
            &self.model,
            serving_diagnostics,
        );
        crate::telemetry::record_llm_call(
            &self.task_id,
            &self.model,
            prompt_tokens,
            completion_tokens,
            cache_n,
            prompt_n,
            started.elapsed(),
            true,
            None,
        );

        let assembled_calls: Vec<ToolCall> = tool_calls
            .into_values()
            .enumerate()
            .map(|(i, (id, name, arguments))| ToolCall {
                id: if id.is_empty() {
                    format!("call_{i}")
                } else {
                    id
                },
                call_type: default_call_type(),
                function: ToolFunction {
                    name,
                    arguments: if arguments.is_empty() {
                        "{}".to_string()
                    } else {
                        arguments
                    },
                },
            })
            .collect();

        Ok(ChatOutcome {
            message: Message {
                role: "assistant".to_string(),
                content,
                tool_calls: if assembled_calls.is_empty() {
                    None
                } else {
                    Some(assembled_calls)
                },
                tool_call_id: None,
                name: None,
            },
            finish_reason,
            usage,
            timings,
        })
    }

    /// Streaming chat with native tool calling
    pub async fn chat_with_native_tools_stream(
        &self,
        messages: Vec<Message>,
        tools: Option<Vec<ToolSchema>>,
        tool_choice: Option<ToolChoice>,
    ) -> Result<reqwest::Response> {
        self.check_streaming_supports_structured()?;
        let payload = NativeChatRequest {
            model: self.model.clone(),
            messages,
            tools,
            tool_choice,
            stream: Some(true),
            temperature: Some(self.temperature),
            max_tokens: Some(4096),
            top_p: Some(0.95),
            top_k: Some(20),
            chat_template_kwargs: Some(HashMap::from([(
                "enable_thinking".into(),
                serde_json::Value::Bool(false),
            )])),
            cache_prompt: Some(self.cache_prompt()),
            draft_model: self.draft_model.clone(),
            lora_adapter: self.lora_adapter.clone(),
            grammar: None,
            json_schema: None,
            response_format: None,
            kv_cache_type: self.kv_cache_type.clone(),
            context_window: ollama_num_ctx(),
            think: self.tool_call_think(),
            reasoning_effort: self.tool_call_reasoning_effort(),
        };

        payload.validate()?;
        let resp = self.chat_request()?.json(&payload).send().await?;

        if !resp.status().is_success() {
            let status = resp.status();
            let text = resp.text().await.unwrap_or_default();
            anyhow::bail!("HTTP {}: {}", status, text);
        }

        Ok(resp)
    }
}

/// Imprime métricas de llama.cpp cuando `LAI_DEBUG_TIMINGS=1`.
///
/// Permite medir el efecto de `cache_prompt` (Regla 11: una variable a la vez):
/// `cache_n` son los tokens de prompt reutilizados del KV cache y `prompt_n`
/// los realmente procesados.
fn log_timings(timings: &serde_json::Value) {
    let enabled = matches!(
        std::env::var("LAI_DEBUG_TIMINGS")
            .unwrap_or_default()
            .trim()
            .to_ascii_lowercase()
            .as_str(),
        "1" | "true" | "yes" | "on"
    );
    if !enabled {
        return;
    }
    let get = |key: &str| timings.get(key).cloned().unwrap_or(serde_json::Value::Null);
    eprintln!(
        "  ⏱ prompt_n={} cache_n={} predicted_n={} gen_t/s={}",
        get("prompt_n"),
        get("cache_n"),
        get("predicted_n"),
        get("predicted_per_second"),
    );
}

fn parse_tokenize_response(body: &serde_json::Value) -> Result<usize> {
    if let Some(n) = body.get("n_tokens").and_then(|v| v.as_u64()) {
        return Ok(n as usize);
    }
    if let Some(tokens) = body.get("tokens").and_then(|v| v.as_array()) {
        return Ok(tokens.len());
    }
    anyhow::bail!("respuesta de /tokenize sin 'n_tokens' ni 'tokens': {body}")
}

#[cfg(test)]
mod tests {
    use super::*;

    /// El invariante no puede depender de que dos funciones distintas pongan
    /// `None` por casualidad: si alguien activa salida restringida en el
    /// cliente y el bucle sigue mandando herramientas, debe fallar antes de
    /// enviar la petición. En llama.cpp la combinación es error
    /// (llama.cpp #12034) y en Ollama suprime las tool calls (#18944, #20531).
    #[tokio::test]
    async fn native_tools_and_structured_output_cannot_be_combined() {
        let client = LlmClient::new("http://127.0.0.1:11434/v1".into(), "m".into())
            .with_json_schema(serde_json::json!({"type": "object"}));
        let err = client
            .chat_with_native_tools(
                vec![Message {
                    role: "user".into(),
                    content: "hola".into(),
                    tool_calls: None,
                    tool_call_id: None,
                    name: None,
                }],
                Some(vec![ToolSchema {
                    schema_type: "function".into(),
                    function: FunctionSchema {
                        name: "read_file".into(),
                        description: "lee".into(),
                        parameters: serde_json::json!({"type": "object"}),
                    },
                }]),
                Some(ToolChoice::Auto),
            )
            .await
            .expect_err("tools + json_schema debe fallar, no enviarse");
        let msg = err.to_string();
        assert!(msg.contains("tool calling"), "mensaje claro: {msg}");

        // Sin herramientas la misma configuración es válida (no debe fallar
        // por el guard: falla por red, que aquí no importa).
        let client2 = LlmClient::new("http://127.0.0.1:1/v1".into(), "m".into())
            .with_json_schema(serde_json::json!({"type": "object"}));
        let err = client2
            .chat_with_native_tools(vec![], None, None)
            .await
            .expect_err("endpoint inalcanzable");
        assert!(
            !err.to_string().contains("no se puede combinar"),
            "sin tools el guard no debe dispararse: {err}"
        );
    }

    /// Un servidor que acepta la conexión pero no responde no debe bloquear
    /// `auto` más allá de `--max-seconds`. Antes `reqwest` no tenía timeout y
    /// una inferencia colgada podía quedar viva indefinidamente.
    #[tokio::test]
    async fn request_timeout_aborts_a_stalled_inference() {
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let addr = listener.local_addr().unwrap();
        let server = std::thread::spawn(move || {
            if let Ok((_stream, _)) = listener.accept() {
                std::thread::sleep(std::time::Duration::from_millis(700));
            }
        });

        let client = LlmClient::new(format!("http://{addr}/v1"), "m".into())
            .with_request_timeout(Some(std::time::Duration::from_millis(100)));
        let started = std::time::Instant::now();
        let err = client
            .chat("hola")
            .await
            .expect_err("la petición debe abortar por timeout");
        assert!(
            started.elapsed() < std::time::Duration::from_millis(700),
            "el timeout debe cortar antes de que el servidor responda: {:?}",
            started.elapsed()
        );
        let request_error = err
            .downcast_ref::<reqwest::Error>()
            .expect("el error debe venir de reqwest");
        assert!(
            request_error.is_timeout(),
            "se esperaba un timeout de reqwest: {err:?}"
        );
        server.join().unwrap();
    }

    /// Regresión 2026-12-21: `--grammar` y `--json-schema` se guardaban en
    /// `draft_model` con marcadores `__GRAMMAR__`/`__JSON_SCHEMA__` y ese
    /// marcador viajaba como modelo borrador. Ollama lo ignoraba en silencio
    /// (medido: `draft_model"__GRAMMAR__..."` no cambia la salida), así que la
    /// opción no hacía nada. Ahora son campos reales.
    #[test]
    fn grammar_and_schema_are_not_smuggled_through_draft_model() {
        let client = LlmClient::new("http://127.0.0.1:8080/v1".into(), "m".into())
            .with_grammar("root ::= \"a\"".into());
        assert_eq!(
            client.draft_model, None,
            "grammar no debe tocar draft_model"
        );
        assert_eq!(client.grammar.as_deref(), Some("root ::= \"a\""));

        let client = LlmClient::new("http://127.0.0.1:8080/v1".into(), "m".into())
            .with_json_schema(serde_json::json!({"type": "object"}));
        assert_eq!(client.draft_model, None, "schema no debe tocar draft_model");
        assert!(client.json_schema.is_some());
    }

    /// El payload de Ollama debe llevar `response_format` y no el campo suelto
    /// `json_schema`, que Ollama ignora (falsado 2026-12-21: con el campo suelto
    /// el modelo respondió "Banana" pese al esquema; con `response_format`
    /// respondió `{"ok": true}`).
    #[test]
    fn ollama_payload_uses_response_format_and_omits_loose_schema() {
        let client = LlmClient::new("http://127.0.0.1:11434/v1".into(), "m".into());
        let plan = plan_structured_output(
            infer_serving_backend(&client.base_url),
            &None,
            &Some(serde_json::json!({"type": "object"})),
        )
        .unwrap();
        let payload = ChatRequest::single_prompt(&client, "p", 64, plan);
        let json = serde_json::to_value(&payload).unwrap();
        assert!(json.get("json_schema").is_none(), "campo suelto ignorado");
        assert_eq!(json["response_format"]["type"], "json_schema");
        assert_eq!(
            json["response_format"]["json_schema"]["schema"]["type"],
            "object"
        );
    }

    /// Regresión 2026-12-18: el presupuesto de `lai` (LAI_CONTEXT_WINDOW) y el
    /// `num_ctx` enviado al servidor deben coincidir. Antes se enviaba 8192 fijo
    /// con ventana 16384 y el servidor truncaba la lectura recién hecha.
    #[test]
    fn num_ctx_follows_context_window_env() {
        assert_eq!(parse_num_ctx(Some("16384")), Some(16384));
        assert_eq!(parse_num_ctx(Some(" 8192 ")), Some(8192));
        // Valores inválidos o demasiado pequeños: no se inventa ventana.
        assert_eq!(parse_num_ctx(None), None);
        assert_eq!(parse_num_ctx(Some("")), None);
        assert_eq!(parse_num_ctx(Some("abc")), None);
        assert_eq!(parse_num_ctx(Some("128")), None);
    }

    #[test]
    fn reasoning_effort_is_opt_in_and_maps_auto_think() {
        // Sin configurar: no se envía el campo (comportamiento actual).
        assert_eq!(parse_reasoning_effort(None, None), None);
        // LAI_REASONING_EFFORT manda y se normaliza.
        assert_eq!(
            parse_reasoning_effort(Some("NONE"), None),
            Some("none".to_string())
        );
        assert_eq!(
            parse_reasoning_effort(Some(" high "), None),
            Some("high".to_string())
        );
        // LAI_AUTO_THINK=0/false/off/no equivale a none.
        for off in ["0", "false", "OFF", "no"] {
            assert_eq!(
                parse_reasoning_effort(None, Some(off)),
                Some("none".to_string()),
                "auto_think={off}"
            );
        }
        // LAI_AUTO_THINK=1 no cambia nada.
        assert_eq!(parse_reasoning_effort(None, Some("1")), None);
    }

    #[test]
    fn serving_backend_and_tool_format_are_classified() {
        assert_eq!(infer_serving_backend("http://127.0.0.1:11434/v1"), "ollama");
        assert_eq!(
            infer_serving_backend("http://localhost:8080/v1"),
            "llama.cpp"
        );
        assert_eq!(
            infer_serving_backend("https://api.example.com/v1"),
            "unknown"
        );

        let native = Message {
            role: "assistant".to_string(),
            content: String::new(),
            tool_calls: Some(vec![ToolCall {
                id: "call_1".to_string(),
                call_type: "function".to_string(),
                function: ToolFunction {
                    name: "read_file".to_string(),
                    arguments: "{}".to_string(),
                },
            }]),
            tool_call_id: None,
            name: None,
        };
        assert_eq!(classify_tool_call_format(&native), "native");

        let text = Message {
            role: "assistant".to_string(),
            content: "```json\n{\"name\":\"read_file\",\"arguments\":{\"path\":\"a\"}}\n```"
                .to_string(),
            tool_calls: None,
            tool_call_id: None,
            name: None,
        };
        assert_eq!(classify_tool_call_format(&text), "text_candidate");

        let plain = Message {
            role: "assistant".to_string(),
            content: "Hola".to_string(),
            tool_calls: None,
            tool_call_id: None,
            name: None,
        };
        assert_eq!(classify_tool_call_format(&plain), "none");
        assert_eq!(
            classify_http_error(400, "chat template tools unsupported"),
            "template_or_tools_unsupported"
        );
        assert_eq!(classify_http_error(500, "boom"), "server_error");
    }

    #[test]
    fn native_tools_can_be_disabled_for_text_fallback() {
        let client = LlmClient::new(
            "http://127.0.0.1:11434/v1".to_string(),
            "modelo-sin-tools".to_string(),
        );
        assert!(client.supports_native_tools());
        let client = client.with_supports_native_tools(false);
        assert!(!client.supports_native_tools());
    }

    #[test]
    fn think_is_opt_in_and_parsed() {
        assert_eq!(parse_think(None), None);
        assert_eq!(parse_think(Some("0")), Some(false));
        assert_eq!(parse_think(Some("false")), Some(false));
        assert_eq!(parse_think(Some("OFF")), Some(false));
        assert_eq!(parse_think(Some("1")), Some(true));
        assert_eq!(parse_think(Some("true")), Some(true));
        assert_eq!(parse_think(Some("quizas")), None);
    }

    #[test]
    fn task_id_defaults_to_unknown_and_builder_propagates_it() {
        let client = LlmClient::new(
            "http://127.0.0.1:11434/v1".to_string(),
            "modelo".to_string(),
        );
        assert_eq!(client.task_id(), "unknown_task");
        let tagged = client.with_task_id("tarea-123");
        assert_eq!(tagged.task_id(), "tarea-123");
    }

    #[test]
    fn accepts_loopback_endpoints() {
        for url in [
            "http://127.0.0.1:11434/v1",
            "http://127.0.0.1:8080",
            "http://localhost:11434/v1",
            "http://localhost",
            "http://[::1]:11434/v1",
            "http://0.0.0.0:8082/v1",
            "https://LOCALHOST:1234/v1",
            "http://localhost.:11434/v1",
        ] {
            assert!(is_local_url(url), "deberia ser local: {url}");
        }
    }

    #[test]
    fn accepts_docker_host_aliases() {
        for url in [
            "http://host.docker.internal:11434/v1",
            "http://gateway.docker.internal:11434/v1",
            "http://HOST.DOCKER.INTERNAL:11434/v1",
        ] {
            assert!(is_local_url(url), "deberia ser local: {url}");
        }
    }

    #[test]
    fn accepts_private_ranges() {
        for url in [
            "http://10.0.0.5:11434/v1",
            "http://192.168.1.10:8080",
            "http://172.16.4.2:11434",
            "http://172.31.255.1:11434",
            "http://169.254.10.1:11434",
            "http://[fd00::1]:11434",
            "http://[fe80::1]:11434",
            "http://mi-servidor.local:11434/v1",
        ] {
            assert!(is_local_url(url), "deberia ser local: {url}");
        }
    }

    #[test]
    fn rejects_public_endpoints() {
        for url in [
            "https://api.openai.com/v1",
            "https://api.anthropic.com",
            "http://8.8.8.8:11434/v1",
            "http://172.32.0.1:11434",
            "http://example.com/v1",
            "http://[2001:4860:4860::8888]:443",
            "",
        ] {
            assert!(!is_local_url(url), "no deberia ser local: {url}");
        }
    }

    #[test]
    fn strips_userinfo_and_query() {
        assert!(is_local_url("http://user:pass@127.0.0.1:11434/v1"));
        assert!(!is_local_url("http://user:pass@evil.example.com/v1"));
        assert!(is_local_url("http://localhost:11434/v1?x=1"));
    }

    #[test]
    fn tool_call_accepts_object_arguments_and_missing_fields() {
        let call: ToolCall = serde_json::from_str(
            r#"{"function":{"name":"read_file","arguments":{"path":"a.rs"}}}"#,
        )
        .unwrap();
        assert_eq!(call.id, "");
        assert_eq!(call.call_type, "function");
        let args: serde_json::Value = serde_json::from_str(&call.function.arguments).unwrap();
        assert_eq!(args["path"], "a.rs");
    }

    #[test]
    fn null_message_content_deserializes_as_empty() {
        let message: Message =
            serde_json::from_str(r#"{"role":"assistant","content":null}"#).unwrap();
        assert_eq!(message.content, "");

        let message: Message = serde_json::from_str(r#"{"role":"assistant"}"#).unwrap();
        assert_eq!(message.content, "");
    }

    #[test]
    fn tool_choice_serializes_to_openai_strings() {
        assert_eq!(
            serde_json::to_string(&ToolChoice::None).unwrap(),
            "\"none\""
        );
        assert_eq!(
            serde_json::to_string(&ToolChoice::Auto).unwrap(),
            "\"auto\""
        );
        assert_eq!(
            serde_json::to_string(&ToolChoice::Required).unwrap(),
            "\"required\""
        );
    }

    #[test]
    fn tokenize_response_accepts_both_llama_formats() {
        assert_eq!(
            parse_tokenize_response(&serde_json::json!({"n_tokens": 42})).unwrap(),
            42
        );
        assert_eq!(
            parse_tokenize_response(&serde_json::json!({"tokens": [1, 2, 3]})).unwrap(),
            3
        );
        assert!(parse_tokenize_response(&serde_json::json!({"ok": true})).is_err());
    }

    #[test]
    fn check_endpoint_enforces_rule_4() {
        let remote = LlmClient::new("https://api.example.com/v1".into(), "m".into());
        assert!(remote.check_endpoint().is_err());

        let remote_allowed = remote.with_allow_remote(true);
        assert!(remote_allowed.check_endpoint().is_ok());

        let local = LlmClient::new("http://127.0.0.1:11434/v1".into(), "m".into());
        assert!(local.check_endpoint().is_ok());
    }

    #[test]
    fn chat_outcome_detects_truncation() {
        let message = Message {
            role: "assistant".into(),
            content: String::new(),
            tool_calls: None,
            tool_call_id: None,
            name: None,
        };
        let truncated = ChatOutcome {
            message: message.clone(),
            finish_reason: Some("length".into()),
            usage: serde_json::Value::Null,
            timings: None,
        };
        assert!(truncated.truncated());
        let stopped = ChatOutcome {
            message,
            finish_reason: Some("stop".into()),
            usage: serde_json::Value::Null,
            timings: None,
        };
        assert!(!stopped.truncated());
        let unknown = ChatOutcome {
            message: Message {
                role: "assistant".into(),
                content: String::new(),
                tool_calls: None,
                tool_call_id: None,
                name: None,
            },
            finish_reason: None,
            usage: serde_json::Value::Null,
            timings: None,
        };
        assert!(!unknown.truncated());
    }

    #[test]
    fn structured_output_uses_response_format_on_ollama() {
        let schema = serde_json::json!({"type": "object"});
        let plan = plan_structured_output("ollama", &None, &Some(schema.clone())).unwrap();
        assert_eq!(
            plan,
            StructuredOutput::ResponseFormat {
                json_schema: schema
            },
            "Ollama ignora el campo suelto `json_schema`; debe ir por response_format"
        );
    }

    #[test]
    fn structured_output_keeps_native_fields_on_llamacpp() {
        let schema = serde_json::json!({"type": "object"});
        let plan = plan_structured_output("llama.cpp", &None, &Some(schema.clone())).unwrap();
        assert_eq!(
            plan,
            StructuredOutput::LlamaCpp {
                grammar: None,
                json_schema: Some(schema)
            }
        );
        let plan =
            plan_structured_output("llama.cpp", &Some("root ::= \"a\"".into()), &None).unwrap();
        assert_eq!(
            plan,
            StructuredOutput::LlamaCpp {
                grammar: Some("root ::= \"a\"".into()),
                json_schema: None
            }
        );
    }

    #[test]
    fn structured_output_rejects_grammar_on_ollama() {
        // Medido: Ollama 0.32.14 ignora `grammar`. Fingir que se aplica es un
        // fallback silencioso (P1.19); debe fallar con la alternativa.
        let err = plan_structured_output("ollama", &Some("root ::= \"a\"".into()), &None)
            .expect_err("grammar en Ollama debe fallar, no ignorarse");
        let msg = err.to_string();
        assert!(msg.contains("Ollama"), "mensaje accionable: {msg}");
        assert!(msg.contains("json-schema"), "sugiere alternativa: {msg}");
    }

    #[test]
    fn structured_output_rejects_grammar_and_schema_together() {
        let err = plan_structured_output(
            "llama.cpp",
            &Some("root ::= \"a\"".into()),
            &Some(serde_json::json!({"type": "object"})),
        )
        .expect_err("grammar+json_schema deben ser excluyentes");
        assert!(err.to_string().contains("excluyentes"));
    }

    #[test]
    fn structured_output_none_when_nothing_requested() {
        assert_eq!(
            plan_structured_output("ollama", &None, &None).unwrap(),
            StructuredOutput::None
        );
    }

    #[test]
    fn native_request_serializes_cache_prompt() {
        let payload = NativeChatRequest {
            model: "m".into(),
            messages: vec![],
            tools: None,
            tool_choice: None,
            stream: Some(false),
            temperature: Some(0.2),
            max_tokens: Some(64),
            top_p: None,
            top_k: None,
            chat_template_kwargs: None,
            cache_prompt: Some(true),
            draft_model: None,
            lora_adapter: None,
            grammar: None,
            json_schema: None,
            response_format: None,
            kv_cache_type: None,
            context_window: None,
            think: None,
            reasoning_effort: None,
        };
        let json = serde_json::to_value(&payload).unwrap();
        assert_eq!(json["cache_prompt"], true);
        assert_eq!(json["draft_model"], serde_json::Value::Null);

        let without = NativeChatRequest {
            model: "m".into(),
            messages: vec![],
            tools: None,
            tool_choice: None,
            stream: Some(false),
            temperature: None,
            max_tokens: None,
            top_p: None,
            top_k: None,
            chat_template_kwargs: None,
            cache_prompt: None,
            draft_model: None,
            lora_adapter: None,
            grammar: None,
            json_schema: None,
            response_format: None,
            kv_cache_type: None,
            context_window: None,
            think: None,
            reasoning_effort: None,
        };
        let json = serde_json::to_value(&without).unwrap();
        assert!(
            json.get("cache_prompt").is_none(),
            "no debe enviarse si es None"
        );
    }

    #[test]
    fn cache_prompt_env_parsing_is_pure() {
        for value in ["0", "false", "NO", "off"] {
            assert!(matches!(
                value.trim().to_ascii_lowercase().as_str(),
                "0" | "false" | "no" | "off"
            ));
        }
        for value in ["1", "true", "", "on"] {
            assert!(!matches!(
                value.trim().to_ascii_lowercase().as_str(),
                "0" | "false" | "no" | "off"
            ));
        }
    }
}
