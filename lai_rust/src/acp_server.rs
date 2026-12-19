//! ACP (Agent Client Protocol) Server for lai
//!
//! Implements the ACP protocol so lai can be used from editors like Zed,
//! VS Code, and other ACP-compatible clients.
//!
//! Protocol spec: https://github.com/agent-client-protocol/acp
//! Based on opencode's ACP implementation.

use crate::llm::{LlmClient, Message};
use anyhow::{anyhow, Result};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::Arc;
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};
use tokio::process::Command;
use tokio::sync::{mpsc, RwLock};
use tracing::{debug, error, info};
use uuid::Uuid;

/// ACP Protocol version
#[allow(dead_code)]
const ACP_VERSION: &str = "1";

/// Initialize request from client
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
#[allow(dead_code)]
struct InitializeRequest {
    #[allow(dead_code)]
    protocol_version: u32,
    #[allow(dead_code)]
    client_capabilities: ClientCapabilities,
    #[allow(dead_code)]
    #[serde(default)]
    workspace_folders: Vec<WorkspaceFolder>,
}

/// Client capabilities
#[derive(Debug, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
#[allow(dead_code)]
struct ClientCapabilities {
    #[allow(dead_code)]
    #[serde(default)]
    auth: Option<AuthCapability>,
    #[allow(dead_code)]
    #[serde(default)]
    elicitation: Option<ElicitationCapability>,
    #[allow(dead_code)]
    #[serde(default)]
    session: Option<SessionCapability>,
}

/// Auth capability
#[derive(Debug, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
#[allow(dead_code)]
struct AuthCapability {
    #[allow(dead_code)]
    #[serde(default)]
    terminal: bool,
}

/// Elicitation capability
#[derive(Debug, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
#[allow(dead_code)]
struct ElicitationCapability {
    #[allow(dead_code)]
    #[serde(default)]
    form: bool,
}

/// Session capability
#[derive(Debug, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
#[allow(dead_code)]
struct SessionCapability {
    #[allow(dead_code)]
    #[serde(default)]
    compaction: bool,
}

/// Workspace folder
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
#[allow(dead_code)]
struct WorkspaceFolder {
    #[allow(dead_code)]
    uri: String,
    #[allow(dead_code)]
    name: Option<String>,
}

/// Initialize response to client
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
#[allow(dead_code)]
struct InitializeResponse {
    #[allow(dead_code)]
    protocol_version: u32,
    #[allow(dead_code)]
    server_capabilities: ServerCapabilities,
    #[allow(dead_code)]
    server_info: ServerInfo,
}

/// Server capabilities
#[derive(Debug, Serialize, Default)]
#[serde(rename_all = "camelCase")]
#[allow(dead_code)]
struct ServerCapabilities {
    #[allow(dead_code)]
    #[serde(default)]
    load_session: bool,
    #[allow(dead_code)]
    #[serde(default)]
    mcp_capabilities: McpCapabilities,
    #[allow(dead_code)]
    #[serde(default)]
    prompt_capabilities: PromptCapabilities,
    #[allow(dead_code)]
    #[serde(default)]
    session_capabilities: SessionCapabilities,
}

/// MCP capabilities
#[derive(Debug, Serialize, Default)]
#[serde(rename_all = "camelCase")]
#[allow(dead_code)]
struct McpCapabilities {
    #[allow(dead_code)]
    #[serde(default)]
    http: bool,
    #[allow(dead_code)]
    #[serde(default)]
    sse: bool,
}

/// Prompt capabilities
#[derive(Debug, Serialize, Default)]
#[serde(rename_all = "camelCase")]
#[allow(dead_code)]
struct PromptCapabilities {
    #[allow(dead_code)]
    #[serde(default)]
    embedded_context: bool,
    #[allow(dead_code)]
    #[serde(default)]
    image: bool,
}

/// Session capabilities
#[derive(Debug, Serialize, Default)]
#[serde(rename_all = "camelCase")]
#[allow(dead_code)]
struct SessionCapabilities {
    #[allow(dead_code)]
    #[serde(default)]
    additional_directories: bool,
    #[allow(dead_code)]
    #[serde(default)]
    close: bool,
    #[allow(dead_code)]
    #[serde(default)]
    delete: bool,
    #[allow(dead_code)]
    #[serde(default)]
    fork: bool,
    #[allow(dead_code)]
    #[serde(default)]
    list: bool,
    #[allow(dead_code)]
    #[serde(default)]
    resume: bool,
}

/// Server info
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
#[allow(dead_code)]
struct ServerInfo {
    #[allow(dead_code)]
    name: String,
    #[allow(dead_code)]
    version: String,
}

/// Session new request
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
#[allow(dead_code)]
struct SessionNewRequest {
    #[allow(dead_code)]
    cwd: String,
    #[allow(dead_code)]
    #[serde(default)]
    additional_directories: Vec<String>,
    #[allow(dead_code)]
    #[serde(default)]
    mcp_servers: Vec<McpServerConfig>,
    #[allow(dead_code)]
    #[serde(default)]
    config: SessionConfig,
}

/// MCP server config
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
#[allow(dead_code)]
struct McpServerConfig {
    #[allow(dead_code)]
    #[serde(rename = "type")]
    server_type: String,
    #[allow(dead_code)]
    name: String,
    #[allow(dead_code)]
    url: Option<String>,
    #[allow(dead_code)]
    headers: Option<HashMap<String, String>>,
}

/// Session config
#[derive(Debug, Deserialize, Serialize, Default, Clone)]
#[serde(rename_all = "camelCase")]
#[allow(dead_code)]
struct SessionConfig {
    #[allow(dead_code)]
    model: Option<String>,
    mode: Option<String>,
    agent: Option<String>,
}

/// Session new response
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
struct SessionNewResponse {
    session_id: String,
    config: SessionConfig,
    available_commands: Vec<AvailableCommand>,
    available_skills: Vec<AvailableSkill>,
    available_agents: Vec<AvailableAgent>,
}

/// Available command
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
struct AvailableCommand {
    name: String,
    description: String,
}

/// Available skill
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
struct AvailableSkill {
    id: String,
    name: String,
    description: String,
}

/// Available agent
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
struct AvailableAgent {
    id: String,
    name: String,
    description: String,
    mode: String,
}

/// Prompt request
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
#[allow(dead_code)]
struct PromptRequest {
    #[allow(dead_code)]
    session_id: String,
    #[allow(dead_code)]
    prompt: PromptContent,
    #[allow(dead_code)]
    #[serde(default)]
    config: Option<PromptConfig>,
}

/// Prompt content
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
#[allow(dead_code)]
struct PromptContent {
    #[allow(dead_code)]
    parts: Vec<PromptPart>,
}

/// Prompt part
#[derive(Debug, Deserialize)]
#[serde(tag = "type", rename_all = "lowercase")]
#[allow(dead_code)]
enum PromptPart {
    Text {
        #[allow(dead_code)]
        text: String,
    },
    Image {
        #[allow(dead_code)]
        data: String,
        #[allow(dead_code)]
        mime_type: String,
    },
    Resource {
        #[allow(dead_code)]
        uri: String,
    },
}

/// Prompt config
#[derive(Debug, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
#[allow(dead_code)]
struct PromptConfig {
    #[allow(dead_code)]
    model: Option<String>,
    #[allow(dead_code)]
    agent: Option<String>,
}

/// Prompt response
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
#[allow(dead_code)]
struct PromptResponse {
    #[allow(dead_code)]
    stop_reason: String,
    #[allow(dead_code)]
    #[serde(default)]
    usage: Option<Usage>,
    #[allow(dead_code)]
    #[serde(rename = "_meta")]
    _meta: Value,
}

/// Usage info
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
#[allow(dead_code)]
struct Usage {
    #[allow(dead_code)]
    input_tokens: u64,
    #[allow(dead_code)]
    output_tokens: u64,
    #[allow(dead_code)]
    total_tokens: u64,
}

/// Session update notification
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
#[allow(dead_code)]
struct SessionUpdate {
    #[allow(dead_code)]
    session_update: String,
    #[allow(dead_code)]
    #[serde(flatten)]
    data: Value,
}

/// Session load request
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
#[allow(dead_code)]
struct SessionLoadRequest {
    #[allow(dead_code)]
    session_id: String,
    #[allow(dead_code)]
    cwd: String,
    #[allow(dead_code)]
    #[serde(default)]
    additional_directories: Vec<String>,
}

/// Session list request
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
#[allow(dead_code)]
struct SessionListRequest {
    #[allow(dead_code)]
    cwd: Option<String>,
    #[allow(dead_code)]
    cursor: Option<String>,
    #[allow(dead_code)]
    limit: Option<usize>,
}

/// Session list response
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
struct SessionListResponse {
    sessions: Vec<SessionInfo>,
    cursor: Option<String>,
}

/// Session info
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
struct SessionInfo {
    id: String,
    title: String,
    cwd: String,
    model: String,
    agent: String,
    created_at: String,
    updated_at: String,
}

/// Session close request
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct SessionCloseRequest {
    session_id: String,
}

/// Session cancel request
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
#[allow(dead_code)]
struct SessionCancelRequest {
    #[allow(dead_code)]
    session_id: String,
    #[allow(dead_code)]
    prompt_id: String,
}

/// Session delete request
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct SessionDeleteRequest {
    session_id: String,
}

/// Session fork request
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct SessionForkRequest {
    session_id: String,
    cwd: String,
}

/// Session set config request
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct SessionSetConfigRequest {
    session_id: String,
    config_id: String,
    value: String,
}

/// Session set mode request
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct SessionSetModeRequest {
    session_id: String,
    mode: String,
}

/// Auth login request
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
#[allow(dead_code)]
struct AuthLoginRequest {
    #[allow(dead_code)]
    method_id: String,
}

/// Worktree create request
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
#[allow(dead_code)]
struct WorktreeCreateRequest {
    #[allow(dead_code)]
    session_id: String,
    name: String,
}

/// Worktree list request
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct WorktreeListRequest {
    #[allow(dead_code)]
    session_id: String,
}

/// Worktree remove request
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct WorktreeRemoveRequest {
    #[allow(dead_code)]
    session_id: String,
    worktree_id: String,
    force: Option<bool>,
}

/// ACP Server
pub struct AcpServer {
    sessions: Arc<RwLock<HashMap<String, AcpSession>>>,
    cwd: PathBuf,
}

struct AcpSession {
    id: String,
    cwd: PathBuf,
    model: String,
    agent: String,
    mode: String,
    config: SessionConfig,
    created_at: chrono::DateTime<chrono::Utc>,
    updated_at: chrono::DateTime<chrono::Utc>,
    title: String,
    messages: Vec<Value>,
    #[allow(dead_code)]
    parent_session_id: Option<String>,
    child_sessions: Vec<String>,
    depth: usize,
}

impl AcpServer {
    pub fn new(cwd: PathBuf) -> Self {
        Self {
            sessions: Arc::new(RwLock::new(HashMap::new())),
            cwd,
        }
    }

    /// Run the ACP server over stdin/stdout
    pub async fn run(&self) -> Result<()> {
        info!("Starting ACP server on stdin/stdout");
        let stdin = tokio::io::stdin();
        let stdout = tokio::io::stdout();
        let mut reader = BufReader::new(stdin);
        let mut writer = stdout;
        let mut line = String::new();

        // Send initialize response immediately
        let init_response = self.build_initialize_response();
        self.write_message(&mut writer, &init_response).await?;

        loop {
            line.clear();
            let bytes_read = reader.read_line(&mut line).await?;
            if bytes_read == 0 {
                // EOF
                break;
            }

            let line = line.trim();
            if line.is_empty() {
                continue;
            }

            let parsed: Option<Value> = serde_json::from_str(line).ok();
            let prompt_request = parsed.filter(|request| {
                request.get("method").and_then(|v| v.as_str()) == Some("session/prompt")
            });

            if let Some(request) = prompt_request {
                let id = request.get("id").cloned().unwrap_or(Value::Null);
                let params = request.get("params").cloned().unwrap_or(json!({}));
                let (base_url, allow_remote) = prompt_endpoint();
                let (tx, mut rx) = mpsc::unbounded_channel::<Value>();
                let mut sink = |notification: Value| {
                    let _ = tx.send(notification);
                };
                let sink_ref: &mut dyn FnMut(Value) = &mut sink;
                let pending = self.handle_session_prompt_with_base_url_and_sink(
                    params,
                    &base_url,
                    allow_remote,
                    Some(sink_ref),
                );
                tokio::pin!(pending);
                let mut updates_open = true;
                loop {
                    tokio::select! {
                        result = &mut pending => {
                            while let Ok(notification) = rx.try_recv() {
                                self.write_message(&mut writer, &notification).await?;
                            }
                            match result {
                                Ok(result) => {
                                    let response = json!({
                                        "jsonrpc": "2.0",
                                        "id": id,
                                        "result": result
                                    });
                                    self.write_message(&mut writer, &response).await?;
                                }
                                Err(e) => {
                                    error!("Error handling request: {}", e);
                                    let error_resp = self.build_error_response(e.to_string());
                                    self.write_message(&mut writer, &error_resp).await?;
                                }
                            }
                            break;
                        }
                        notification = rx.recv(), if updates_open => {
                            match notification {
                                Some(notification) => {
                                    self.write_message(&mut writer, &notification).await?;
                                }
                                None => {
                                    updates_open = false;
                                }
                            }
                        }
                    }
                }
                continue;
            }

            match self.handle_request(line).await {
                Ok(response) => {
                    if let Some(resp) = response {
                        self.write_message(&mut writer, &resp).await?;
                    }
                }
                Err(e) => {
                    error!("Error handling request: {}", e);
                    let error_resp = self.build_error_response(e.to_string());
                    self.write_message(&mut writer, &error_resp).await?;
                }
            }
        }

        Ok(())
    }

    fn build_initialize_response(&self) -> Value {
        let response = InitializeResponse {
            protocol_version: 1,
            server_capabilities: ServerCapabilities {
                load_session: true,
                mcp_capabilities: McpCapabilities {
                    http: true,
                    sse: false,
                },
                prompt_capabilities: PromptCapabilities {
                    embedded_context: true,
                    image: true,
                },
                session_capabilities: SessionCapabilities {
                    additional_directories: true,
                    close: true,
                    delete: true,
                    fork: true,
                    list: true,
                    resume: true,
                },
            },
            server_info: ServerInfo {
                name: "lai".to_string(),
                version: env!("CARGO_PKG_VERSION").to_string(),
            },
        };
        json!({
            "jsonrpc": "2.0",
            "id": 0,
            "result": response
        })
    }

    async fn handle_request(&self, line: &str) -> Result<Option<Value>> {
        let request: Value = serde_json::from_str(line)?;
        let method = request.get("method").and_then(|v| v.as_str()).unwrap_or("");
        let id = request.get("id").cloned();
        let params = request.get("params").cloned().unwrap_or(json!({}));

        debug!("ACP request: method={}, id={:?}", method, id);

        let result = match method {
            "initialize" => self.handle_initialize(params).await,
            "session/new" => self.handle_session_new(params).await,
            "session/load" => self.handle_session_load(params).await,
            "session/list" => self.handle_session_list(params).await,
            "session/close" => self.handle_session_close(params).await,
            "session/delete" => self.handle_session_delete(params).await,
            "session/fork" => self.handle_session_fork(params).await,
            "session/set_config" => self.handle_session_set_config(params).await,
            "session/set_mode" => self.handle_session_set_mode(params).await,
            "session/prompt" => self.handle_session_prompt(params).await,
            "session/cancel" => self.handle_session_cancel(params).await,
            "auth/login" => self.handle_auth_login(params).await,
            "worktree/create" => self.handle_worktree_create(params).await,
            "worktree/list" => self.handle_worktree_list(params).await,
            "worktree/remove" => self.handle_worktree_remove(params).await,
            _ => Err(anyhow!("Unknown method: {}", method)),
        }?;

        Ok(Some(json!({
            "jsonrpc": "2.0",
            "id": id,
            "result": result
        })))
    }

    async fn handle_initialize(&self, params: Value) -> Result<Value> {
        let _req: InitializeRequest = serde_json::from_value(params)?;
        Ok(self
            .build_initialize_response()
            .get("result")
            .unwrap()
            .clone())
    }

    async fn handle_session_new(&self, params: Value) -> Result<Value> {
        let req: SessionNewRequest = serde_json::from_value(params)?;
        let session_id = Uuid::new_v4().to_string();
        let now = chrono::Utc::now();

        let config = req.config.clone();
        let model = config
            .model
            .clone()
            .unwrap_or_else(|| "qwen3-8b".to_string());
        let agent = config.agent.clone().unwrap_or_else(|| "build".to_string());
        let mode = config.mode.clone().unwrap_or_else(|| "primary".to_string());
        let session = AcpSession {
            id: session_id.clone(),
            cwd: PathBuf::from(&req.cwd),
            model,
            agent,
            mode,
            config: config.clone(),
            created_at: now,
            updated_at: now,
            title: "New Session".to_string(),
            messages: Vec::new(),
            parent_session_id: None,
            child_sessions: Vec::new(),
            depth: 0,
        };

        self.sessions
            .write()
            .await
            .insert(session_id.clone(), session);

        let response = SessionNewResponse {
            session_id: session_id.clone(),
            config,
            available_commands: self.get_available_commands(),
            available_skills: self.get_available_skills(),
            available_agents: self.get_available_agents(),
        };

        Ok(json!(response))
    }

    async fn handle_session_load(&self, params: Value) -> Result<Value> {
        let req: SessionLoadRequest = serde_json::from_value(params)?;
        // For now, treat load same as new but with existing session ID
        let session_id = req.session_id;
        let sessions = self.sessions.read().await;

        if let Some(session) = sessions.get(&session_id) {
            let response = SessionNewResponse {
                session_id: session.id.clone(),
                config: session.config.clone(),
                available_commands: self.get_available_commands(),
                available_skills: self.get_available_skills(),
                available_agents: self.get_available_agents(),
            };
            Ok(json!(response))
        } else {
            Err(anyhow!("Session not found: {}", session_id))
        }
    }

    async fn handle_session_list(&self, params: Value) -> Result<Value> {
        let _req: SessionListRequest = serde_json::from_value(params)?;
        let sessions = self.sessions.read().await;

        let sessions_info: Vec<SessionInfo> = sessions
            .values()
            .map(|s| SessionInfo {
                id: s.id.clone(),
                title: s.title.clone(),
                cwd: s.cwd.display().to_string(),
                model: s.model.clone(),
                agent: s.agent.clone(),
                created_at: s.created_at.to_rfc3339(),
                updated_at: s.updated_at.to_rfc3339(),
            })
            .collect();

        let response = SessionListResponse {
            sessions: sessions_info,
            cursor: None,
        };

        Ok(json!(response))
    }

    async fn handle_session_close(&self, params: Value) -> Result<Value> {
        let req: SessionCloseRequest = serde_json::from_value(params)?;
        self.sessions.write().await.remove(&req.session_id);
        Ok(json!({}))
    }

    async fn handle_session_delete(&self, params: Value) -> Result<Value> {
        let req: SessionDeleteRequest = serde_json::from_value(params)?;
        self.sessions.write().await.remove(&req.session_id);
        Ok(json!({}))
    }

    async fn handle_session_fork(&self, params: Value) -> Result<Value> {
        let req: SessionForkRequest = serde_json::from_value(params)?;

        // First, get the parent session data
        let (
            parent_config,
            parent_model,
            parent_agent,
            parent_mode,
            parent_title,
            parent_messages,
            parent_depth,
        ) = {
            let sessions = self.sessions.read().await;
            if let Some(parent) = sessions.get(&req.session_id) {
                (
                    parent.config.clone(),
                    parent.model.clone(),
                    parent.agent.clone(),
                    parent.mode.clone(),
                    parent.title.clone(),
                    parent.messages.clone(),
                    parent.depth,
                )
            } else {
                return Err(anyhow!("Parent session not found: {}", req.session_id));
            }
        };

        let new_id = Uuid::new_v4().to_string();
        let now = chrono::Utc::now();

        let forked = AcpSession {
            id: new_id.clone(),
            cwd: PathBuf::from(&req.cwd),
            model: parent_model,
            agent: parent_agent,
            mode: parent_mode,
            config: parent_config.clone(),
            created_at: chrono::Utc::now(),
            updated_at: now,
            title: format!("Fork of {}", parent_title),
            messages: parent_messages,
            parent_session_id: Some(req.session_id.clone()),
            child_sessions: Vec::new(),
            depth: parent_depth + 1,
        };

        // Add to parent's child sessions
        self.sessions
            .write()
            .await
            .get_mut(&req.session_id)
            .unwrap()
            .child_sessions
            .push(new_id.clone());
        self.sessions.write().await.insert(new_id.clone(), forked);

        let response = SessionNewResponse {
            session_id: new_id,
            config: parent_config,
            available_commands: self.get_available_commands(),
            available_skills: self.get_available_skills(),
            available_agents: self.get_available_agents(),
        };

        Ok(json!(response))
    }

    async fn handle_session_set_config(&self, params: Value) -> Result<Value> {
        let req: SessionSetConfigRequest = serde_json::from_value(params)?;
        let mut sessions = self.sessions.write().await;

        if let Some(session) = sessions.get_mut(&req.session_id) {
            match req.config_id.as_str() {
                "model" => session.model = req.value,
                "mode" => session.mode = req.value,
                "agent" => session.agent = req.value,
                _ => return Err(anyhow!("Unknown config: {}", req.config_id)),
            }
            session.updated_at = chrono::Utc::now();
            Ok(json!({}))
        } else {
            Err(anyhow!("Session not found: {}", req.session_id))
        }
    }

    async fn handle_session_set_mode(&self, params: Value) -> Result<Value> {
        let req: SessionSetModeRequest = serde_json::from_value(params)?;
        let mut sessions = self.sessions.write().await;

        if let Some(session) = sessions.get_mut(&req.session_id) {
            session.mode = req.mode;
            session.updated_at = chrono::Utc::now();
            Ok(json!({}))
        } else {
            Err(anyhow!("Session not found: {}", req.session_id))
        }
    }

    async fn handle_session_prompt(&self, params: Value) -> Result<Value> {
        let (base_url, allow_remote) = prompt_endpoint();
        self.handle_session_prompt_with_base_url(params, &base_url, allow_remote)
            .await
    }

    /// Ejecuta `session/prompt` contra un modelo local (OpenAI-compatible).
    ///
    /// Variante sin streaming (usada por pruebas y clientes que no consumen
    /// actualizaciones incrementales).
    async fn handle_session_prompt_with_base_url(
        &self,
        params: Value,
        base_url: &str,
        allow_remote: bool,
    ) -> Result<Value> {
        self.handle_session_prompt_with_base_url_and_sink(params, base_url, allow_remote, None)
            .await
    }

    /// Ejecuta `session/prompt` contra un modelo local (OpenAI-compatible).
    ///
    /// El texto del asistente se devuelve en `_meta.assistantText` (el cliente
    /// ACP puede además leer el historial actualizado de la sesión) y `usage`
    /// refleja los tokens reales informados por el servidor, o `null` si no
    /// los informa (nunca cifras inventadas). Cuando se entrega `sink`, el
    /// prompt se procesa con streaming SSE y se emiten notificaciones
    /// `session/update` (`agent_message_chunk`) por cada delta real.
    async fn handle_session_prompt_with_base_url_and_sink(
        &self,
        params: Value,
        base_url: &str,
        allow_remote: bool,
        sink: Option<&mut dyn FnMut(Value)>,
    ) -> Result<Value> {
        let req: PromptRequest = serde_json::from_value(params)?;
        let mut prompt_text = String::new();
        for part in &req.prompt.parts {
            match part {
                PromptPart::Text { text } => {
                    if !prompt_text.is_empty() {
                        prompt_text.push('\n');
                    }
                    prompt_text.push_str(text);
                }
                PromptPart::Resource { uri } => {
                    prompt_text.push_str(&format!("\n[resource: {uri}]"));
                }
                PromptPart::Image { .. } => {
                    // Modelo local de texto: la imagen no se envía. Se indica
                    // solo su presencia para no simular que fue comprendida.
                    prompt_text.push_str("\n[image omitted: text-only local model]");
                }
            }
        }
        let prompt_text = prompt_text.trim().to_string();
        if prompt_text.is_empty() {
            return Err(anyhow!("Prompt must contain non-empty text"));
        }

        let (session_cwd, session_model, history) = {
            let sessions = self.sessions.read().await;
            let session = sessions
                .get(&req.session_id)
                .ok_or_else(|| anyhow!("Session not found: {}", req.session_id))?;
            (
                session.cwd.clone(),
                session.model.clone(),
                session.messages.clone(),
            )
        };
        let model = req
            .config
            .as_ref()
            .and_then(|c| c.model.clone())
            .unwrap_or(session_model);

        let mut messages = vec![Message {
            role: "system".to_string(),
            content: format!(
                "You are lai, a local coding assistant. Working directory: {}",
                session_cwd.display()
            ),
            tool_calls: None,
            tool_call_id: None,
            name: None,
        }];
        let start = history.len().saturating_sub(20);
        for entry in &history[start..] {
            let role = entry.get("role").and_then(|v| v.as_str());
            let content = entry.get("content").and_then(|v| v.as_str());
            if let (Some(role), Some(content)) = (role, content) {
                if matches!(role, "user" | "assistant") {
                    messages.push(Message {
                        role: role.to_string(),
                        content: content.to_string(),
                        tool_calls: None,
                        tool_call_id: None,
                        name: None,
                    });
                }
            }
        }
        messages.push(Message {
            role: "user".to_string(),
            content: prompt_text.clone(),
            tool_calls: None,
            tool_call_id: None,
            name: None,
        });

        let llm = LlmClient::new(base_url.to_string(), model.clone())
            .with_allow_remote(allow_remote)
            .with_temperature(0.2)
            .with_task_id(req.session_id.clone());
        let session_id_for_updates = req.session_id.clone();
        let outcome = match sink {
            Some(callback) => {
                llm.chat_with_native_tools_streaming(messages, None, None, |delta| {
                    callback(session_update_notification(&session_id_for_updates, delta));
                })
                .await?
            }
            None => {
                llm.chat_with_native_tools_max_tokens(messages, None, None, 2048)
                    .await?
            }
        };
        let assistant_text = outcome.message.content.trim().to_string();
        if assistant_text.is_empty() {
            return Err(anyhow!("Model returned an empty response"));
        }
        let usage = prompt_response_usage(&outcome.usage);
        let stop_reason = if outcome.finish_reason.as_deref() == Some("length") {
            "max_tokens"
        } else {
            "end_turn"
        };

        {
            let mut sessions = self.sessions.write().await;
            if let Some(session) = sessions.get_mut(&req.session_id) {
                let now = chrono::Utc::now();
                session.messages.push(json!({
                    "role": "user",
                    "content": prompt_text,
                }));
                session.messages.push(json!({
                    "role": "assistant",
                    "content": assistant_text,
                }));
                if session.title == "New Session" {
                    let title: String = prompt_text
                        .lines()
                        .next()
                        .unwrap_or("Session")
                        .chars()
                        .take(60)
                        .collect();
                    session.title = title;
                }
                session.updated_at = now;
            }
        }

        let response = PromptResponse {
            stop_reason: stop_reason.to_string(),
            usage,
            _meta: json!({
                "assistantText": assistant_text,
                "model": model,
                "sessionId": req.session_id,
            }),
        };
        Ok(json!(response))
    }

    async fn handle_session_cancel(&self, _params: Value) -> Result<Value> {
        Ok(json!({}))
    }

    async fn handle_auth_login(&self, _params: Value) -> Result<Value> {
        // lai doesn't need auth for local models
        Ok(json!({}))
    }

    async fn handle_worktree_create(&self, params: Value) -> Result<Value> {
        let req: WorktreeCreateRequest = serde_json::from_value(params)?;
        let output = Command::new("git")
            .args(["worktree", "add", &req.name])
            .current_dir(&self.cwd)
            .output()
            .await?;

        if output.status.success() {
            Ok(json!({ "worktree_id": req.name }))
        } else {
            Err(anyhow!(
                "Failed to create worktree: {}",
                String::from_utf8_lossy(&output.stderr)
            ))
        }
    }

    async fn handle_worktree_list(&self, params: Value) -> Result<Value> {
        let _req: WorktreeListRequest = serde_json::from_value(params)?;
        let output = Command::new("git")
            .args(["worktree", "list", "--porcelain"])
            .current_dir(&self.cwd)
            .output()
            .await?;

        let worktrees = parse_worktree_list(&output.stdout);
        Ok(json!({ "worktrees": worktrees }))
    }

    async fn handle_worktree_remove(&self, params: Value) -> Result<Value> {
        let req: WorktreeRemoveRequest = serde_json::from_value(params)?;
        let mut args = vec!["worktree", "remove"];
        if req.force.unwrap_or(false) {
            args.push("--force");
        }
        args.push(&req.worktree_id);

        let output = Command::new("git")
            .args(&args)
            .current_dir(&self.cwd)
            .output()
            .await?;

        if output.status.success() {
            Ok(json!({}))
        } else {
            Err(anyhow!(
                "Failed to remove worktree: {}",
                String::from_utf8_lossy(&output.stderr)
            ))
        }
    }

    fn get_available_commands(&self) -> Vec<AvailableCommand> {
        vec![
            AvailableCommand {
                name: "compact".to_string(),
                description: "Compact the session".to_string(),
            },
            AvailableCommand {
                name: "review".to_string(),
                description: "Review code for correctness".to_string(),
            },
            AvailableCommand {
                name: "plan".to_string(),
                description: "Plan a task".to_string(),
            },
        ]
    }

    fn get_available_skills(&self) -> Vec<AvailableSkill> {
        vec![AvailableSkill {
            id: "reviewer".to_string(),
            name: "Code Reviewer".to_string(),
            description: "Reviews code for correctness and regressions".to_string(),
        }]
    }

    fn get_available_agents(&self) -> Vec<AvailableAgent> {
        vec![
            AvailableAgent {
                id: "build".to_string(),
                name: "Build".to_string(),
                description: "Default coding agent".to_string(),
                mode: "primary".to_string(),
            },
            AvailableAgent {
                id: "plan".to_string(),
                name: "Plan".to_string(),
                description: "Read-only planning agent".to_string(),
                mode: "primary".to_string(),
            },
        ]
    }

    async fn write_message(&self, writer: &mut tokio::io::Stdout, msg: &Value) -> Result<()> {
        let line = serde_json::to_string(msg)?;
        writer.write_all(line.as_bytes()).await?;
        writer.write_all(b"\n").await?;
        writer.flush().await?;
        Ok(())
    }

    fn build_error_response(&self, message: String) -> Value {
        json!({
            "jsonrpc": "2.0",
            "id": null,
            "error": {
                "code": -32603,
                "message": message
            }
        })
    }
}

/// Extrae el usage real de la respuesta del servidor (OpenAI/llama.cpp/Ollama).
/// Devuelve `None` si faltan prompt_tokens o completion_tokens.
fn prompt_response_usage(usage: &Value) -> Option<Usage> {
    let input = usage
        .get("prompt_tokens")
        .or_else(|| usage.get("input_tokens"))
        .and_then(Value::as_u64)?;
    let output = usage
        .get("completion_tokens")
        .or_else(|| usage.get("output_tokens"))
        .and_then(Value::as_u64)?;
    let total = usage
        .get("total_tokens")
        .and_then(Value::as_u64)
        .unwrap_or(input + output);
    Some(Usage {
        input_tokens: input,
        output_tokens: output,
        total_tokens: total,
    })
}

/// Notificación ACP `session/update` con un delta de texto del asistente.
fn session_update_notification(session_id: &str, delta: &str) -> Value {
    let update = SessionUpdate {
        session_update: "agent_message_chunk".to_string(),
        data: json!({
            "content": {"type": "text", "text": delta}
        }),
    };
    json!({
        "jsonrpc": "2.0",
        "method": "session/update",
        "params": {
            "sessionId": session_id,
            "update": update
        }
    })
}

/// Endpoint local del prompt y permiso de escalada remota (Regla 4).
fn prompt_endpoint() -> (String, bool) {
    let base_url =
        std::env::var("LAI_BASE_URL").unwrap_or_else(|_| "http://localhost:8080/v1".to_string());
    let allow_remote = std::env::var("LAI_ALLOW_REMOTE")
        .map(|v| {
            matches!(
                v.trim().to_ascii_lowercase().as_str(),
                "1" | "true" | "yes" | "on"
            )
        })
        .unwrap_or(false);
    (base_url, allow_remote)
}

fn parse_worktree_list(output: &[u8]) -> Vec<Value> {
    let output = String::from_utf8_lossy(output);
    let mut worktrees = Vec::new();
    let mut current: HashMap<String, String> = HashMap::new();

    for line in output.lines() {
        if line.is_empty() {
            if !current.is_empty() {
                worktrees.push(json!(current));
                current = HashMap::new();
            }
        } else if let Some((key, value)) = line.split_once(' ') {
            current.insert(key.to_string(), value.to_string());
        }
    }
    if !current.is_empty() {
        worktrees.push(json!(current));
    }
    worktrees
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_parse_worktree_list() {
        let output = b"worktree /path/to/wt\nbranch refs/heads/main\n\nworktree /path/to/wt2\nbranch refs/heads/feature\n";
        let result = parse_worktree_list(output);
        assert_eq!(result.len(), 2);
    }

    #[test]
    fn usage_is_only_reported_when_server_provides_real_tokens() {
        assert!(prompt_response_usage(&json!({})).is_none());
        let usage = prompt_response_usage(&json!({
            "prompt_tokens": 12,
            "completion_tokens": 3,
            "total_tokens": 15
        }))
        .unwrap();
        assert_eq!(usage.input_tokens, 12);
        assert_eq!(usage.output_tokens, 3);
        assert_eq!(usage.total_tokens, 15);
    }

    #[tokio::test]
    async fn session_prompt_calls_local_llm_and_returns_real_usage() {
        use tokio::io::AsyncReadExt;
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        tokio::spawn(async move {
            let (mut socket, _) = listener.accept().await.unwrap();
            let mut buf = vec![0u8; 16384];
            let _ = socket.read(&mut buf).await;
            let body = r#"{"choices":[{"message":{"role":"assistant","content":"Hola desde el modelo local"},"finish_reason":"stop"}],"usage":{"prompt_tokens":42,"completion_tokens":7,"total_tokens":49}}"#;
            let response = format!(
                "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                body.len(),
                body
            );
            socket.write_all(response.as_bytes()).await.unwrap();
            let _ = socket.shutdown().await;
        });

        let server = AcpServer::new(PathBuf::from("."));
        let new_res = server
            .handle_request(
                &json!({
                    "jsonrpc": "2.0",
                    "id": 1,
                    "method": "session/new",
                    "params": {"cwd": ".", "config": {"model": "mock-model"}}
                })
                .to_string(),
            )
            .await
            .unwrap()
            .unwrap();
        let session_id = new_res["result"]["sessionId"].as_str().unwrap().to_string();
        let response = server
            .handle_session_prompt_with_base_url(
                json!({
                    "sessionId": session_id,
                    "prompt": {"parts": [{"type": "text", "text": "Hola"}]}
                }),
                &format!("http://{}/v1", addr),
                false,
            )
            .await
            .unwrap();
        assert_eq!(response["stopReason"], "end_turn");
        assert_eq!(
            response["_meta"]["assistantText"],
            "Hola desde el modelo local"
        );
        assert_eq!(response["usage"]["inputTokens"], 42);
        assert_eq!(response["usage"]["outputTokens"], 7);
        assert_eq!(response["usage"]["totalTokens"], 49);

        // La sesión guarda el turno real (usuario + asistente).
        let sessions = server.sessions.read().await;
        let session = sessions.get(&session_id).unwrap();
        assert_eq!(session.messages.len(), 2);
        assert_eq!(session.title, "Hola");
        assert_eq!(session.messages[1]["content"], "Hola desde el modelo local");
    }

    #[tokio::test]
    async fn session_prompt_rejects_unknown_session_and_empty_text() {
        let server = AcpServer::new(PathBuf::from("."));
        let err = server
            .handle_session_prompt_with_base_url(
                json!({
                    "sessionId": "missing",
                    "prompt": {"parts": [{"type": "text", "text": "Hola"}]}
                }),
                "http://127.0.0.1:9/v1",
                false,
            )
            .await
            .unwrap_err();
        assert!(err.to_string().contains("Session not found"));

        let new_res = server
            .handle_request(
                &json!({
                    "jsonrpc": "2.0",
                    "id": 1,
                    "method": "session/new",
                    "params": {"cwd": "."}
                })
                .to_string(),
            )
            .await
            .unwrap()
            .unwrap();
        let session_id = new_res["result"]["sessionId"].as_str().unwrap().to_string();
        let err = server
            .handle_session_prompt_with_base_url(
                json!({
                    "sessionId": session_id,
                    "prompt": {"parts": [{"type": "text", "text": "   "}]}
                }),
                "http://127.0.0.1:9/v1",
                false,
            )
            .await
            .unwrap_err();
        assert!(err.to_string().contains("non-empty text"));
    }

    #[test]
    fn session_update_notification_has_acp_shape() {
        let notification = session_update_notification("sess-1", "hola");
        assert_eq!(notification["jsonrpc"], "2.0");
        assert_eq!(notification["method"], "session/update");
        assert_eq!(notification["params"]["sessionId"], "sess-1");
        assert_eq!(
            notification["params"]["update"]["sessionUpdate"],
            "agent_message_chunk"
        );
        assert_eq!(notification["params"]["update"]["content"]["type"], "text");
        assert_eq!(notification["params"]["update"]["content"]["text"], "hola");
    }

    #[tokio::test]
    async fn session_prompt_streaming_emits_session_updates_and_returns_real_usage() {
        use std::sync::atomic::{AtomicBool, Ordering};
        use tokio::io::AsyncReadExt;

        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        let saw_stream = Arc::new(AtomicBool::new(false));
        let saw_stream_thread = Arc::clone(&saw_stream);
        tokio::spawn(async move {
            let (mut socket, _) = listener.accept().await.unwrap();
            let mut buf = vec![0u8; 32768];
            let mut total = 0usize;
            let mut expected: Option<usize> = None;
            loop {
                let read = socket.read(&mut buf[total..]).await.unwrap_or(0);
                if read == 0 {
                    break;
                }
                total += read;
                if expected.is_none() {
                    if let Some(end) = buf[..total].windows(4).position(|w| w == b"\r\n\r\n") {
                        let headers = String::from_utf8_lossy(&buf[..end]);
                        let len = headers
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
                        expected = Some(end + 4 + len);
                    }
                }
                if expected.is_some_and(|need| total >= need) {
                    break;
                }
            }
            let request = String::from_utf8_lossy(&buf[..total]).to_string();
            saw_stream_thread.store(request.contains("\"stream\":true"), Ordering::SeqCst);
            let head =
                "HTTP/1.1 200 OK\r\nContent-Type: text/event-stream\r\nConnection: close\r\n\r\n";
            socket.write_all(head.as_bytes()).await.unwrap();
            let first = "data: {\"choices\":[{\"delta\":{\"content\":\"Hola \"},\"finish_reason\":null}]}\n\n";
            socket.write_all(first.as_bytes()).await.unwrap();
            socket.flush().await.unwrap();
            let second = concat!(
                "data: {\"choices\":[{\"delta\":{\"content\":\"mundo\"},\"finish_reason\":\"stop\"}]}\n\n",
                "data: {\"choices\":[],\"usage\":{\"prompt_tokens\":42,\"completion_tokens\":7,\"total_tokens\":49}}\n\n",
                "data: [DONE]\n\n"
            );
            socket.write_all(second.as_bytes()).await.unwrap();
            let _ = socket.shutdown().await;
        });

        let server = AcpServer::new(PathBuf::from("."));
        let new_res = server
            .handle_request(
                &json!({
                    "jsonrpc": "2.0",
                    "id": 1,
                    "method": "session/new",
                    "params": {"cwd": ".", "config": {"model": "mock-model"}}
                })
                .to_string(),
            )
            .await
            .unwrap()
            .unwrap();
        let session_id = new_res["result"]["sessionId"].as_str().unwrap().to_string();
        let base_url = format!("http://{}/v1", addr);
        let mut updates: Vec<Value> = Vec::new();
        let response = {
            let mut sink = |notification: Value| updates.push(notification);
            let sink_ref: &mut dyn FnMut(Value) = &mut sink;
            server
                .handle_session_prompt_with_base_url_and_sink(
                    json!({
                        "sessionId": session_id,
                        "prompt": {"parts": [{"type": "text", "text": "Hola"}]}
                    }),
                    &base_url,
                    false,
                    Some(sink_ref),
                )
                .await
                .unwrap()
        };

        assert!(
            saw_stream.load(Ordering::SeqCst),
            "debe pedir stream:true al servidor"
        );
        assert!(!updates.is_empty(), "debe emitir session/update");
        let mut streamed = String::new();
        for notification in &updates {
            assert_eq!(notification["jsonrpc"], "2.0");
            assert_eq!(notification["method"], "session/update");
            assert_eq!(notification["params"]["sessionId"], session_id);
            assert_eq!(
                notification["params"]["update"]["sessionUpdate"],
                "agent_message_chunk"
            );
            let text = notification["params"]["update"]["content"]["text"]
                .as_str()
                .unwrap();
            streamed.push_str(text);
        }
        assert_eq!(streamed, "Hola mundo");
        assert_eq!(response["stopReason"], "end_turn");
        assert_eq!(response["_meta"]["assistantText"], "Hola mundo");
        assert_eq!(response["usage"]["inputTokens"], 42);
        assert_eq!(response["usage"]["outputTokens"], 7);
        assert_eq!(response["usage"]["totalTokens"], 49);
        let sessions = server.sessions.read().await;
        let session = sessions.get(&session_id).unwrap();
        assert_eq!(session.messages.len(), 2);
    }
}
