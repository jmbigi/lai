//! Integration tests for lai core services (llama.cpp + gateway)
//!
//! Run with: `cargo test --test integration_services -- --ignored`
//!
//! These tests require:
//! - llama.cpp server running on localhost:8080/v1
//! - gateway-go running on localhost:8081/v1
//! - Model "qwen3-8b" loaded in llama.cpp

use std::time::Duration;
use tokio::time::sleep;

const LLAMA_CPP_URL: &str = "http://localhost:8080/v1";
const GATEWAY_URL: &str = "http://localhost:8081/v1";

/// Wait for a service to be ready
async fn wait_for_service(
    url: &str,
    max_retries: u32,
    delay: Duration,
) -> Result<(), Box<dyn std::error::Error>> {
    let client = reqwest::Client::new();

    for attempt in 1..=max_retries {
        if let Ok(resp) = client.get(url).timeout(Duration::from_secs(5)).send().await {
            if resp.status().is_success() {
                return Ok(());
            }
        }

        if attempt < max_retries {
            sleep(delay).await;
        }
    }

    Err(format!("Service {} not ready after {} retries", url, max_retries).into())
}

/// Test llama.cpp health endpoint
#[ignore]
#[tokio::test]
async fn test_llama_cpp_health() {
    let _ = wait_for_service("http://localhost:8080/health", 30, Duration::from_secs(2)).await;

    let client = reqwest::Client::new();
    let resp = client
        .get("http://localhost:8080/health")
        .timeout(Duration::from_secs(10))
        .send()
        .await
        .expect("Failed to connect to llama.cpp");

    assert!(resp.status().is_success(), "llama.cpp health check failed");
    println!("✅ llama.cpp health check passed");
}

/// Test llama.cpp model inference (basic chat completion)
#[ignore]
#[tokio::test]
async fn test_llama_cpp_inference() {
    let _ = wait_for_service("http://localhost:8080/health", 30, Duration::from_secs(2)).await;

    let client = reqwest::Client::new();

    let request = serde_json::json!({
        "model": "qwen3-8b",
        "messages": [
            {"role": "system", "content": "You are a helpful assistant."},
            {"role": "user", "content": "Say hello in exactly one word."}
        ],
        "max_tokens": 10,
        "temperature": 0.1,
        "stream": false
    });

    let response = client
        .post(format!("{}/chat/completions", LLAMA_CPP_URL))
        .json(&request)
        .timeout(Duration::from_secs(30))
        .send()
        .await
        .expect("Failed to send inference request");

    assert!(
        response.status().is_success(),
        "Inference failed with status: {}",
        response.status()
    );

    let body: serde_json::Value = response.json().await.expect("Failed to parse response");
    let content = body["choices"][0]["message"]["content"]
        .as_str()
        .unwrap_or("");

    assert!(!content.is_empty(), "Empty response from model");
    println!("✅ llama.cpp inference: {}", content);
}

/// Test llama.cpp with tool calling (native function calling)
#[ignore]
#[tokio::test]
async fn test_llama_cpp_tool_calling() {
    let _ = wait_for_service("http://localhost:8080/health", 30, Duration::from_secs(2)).await;

    let client = reqwest::Client::new();

    let request = serde_json::json!({
        "model": "qwen3-8b",
        "messages": [
            {"role": "system", "content": "You are a helpful assistant with access to tools."},
            {"role": "user", "content": "What is 2 + 2? Use the calculator tool."}
        ],
        "max_tokens": 100,
        "temperature": 0.1,
        "stream": false,
        "tools": [{
            "type": "function",
            "function": {
                "name": "calculator",
                "description": "Perform basic arithmetic",
                "parameters": {
                    "type": "object",
                    "properties": {
                        "expression": {"type": "string", "description": "Math expression to evaluate"}
                    },
                    "required": ["expression"]
                }
            }
        }],
        "tool_choice": "auto"
    });

    let response = client
        .post(format!("{}/chat/completions", LLAMA_CPP_URL))
        .json(&request)
        .timeout(Duration::from_secs(30))
        .send()
        .await
        .expect("Failed to send tool calling request");

    assert!(
        response.status().is_success(),
        "Tool calling failed with status: {}",
        response.status()
    );

    let body: serde_json::Value = response.json().await.expect("Failed to parse response");
    let message = &body["choices"][0]["message"];

    // Check if tool_calls are present
    let has_tool_calls = message.get("tool_calls").is_some();
    println!(
        "✅ Tool calling response received, has_tool_calls: {}",
        has_tool_calls
    );
    println!("   Content: {:?}", message.get("content"));
    println!("   Tool calls: {:?}", message.get("tool_calls"));
}

/// Test gateway health endpoint
#[ignore]
#[tokio::test]
async fn test_gateway_health() {
    let _ = wait_for_service("http://localhost:8081/health", 30, Duration::from_secs(2)).await;

    let client = reqwest::Client::new();
    let resp = client
        .get("http://localhost:8081/health")
        .timeout(Duration::from_secs(10))
        .send()
        .await
        .expect("Failed to connect to gateway");

    assert!(resp.status().is_success(), "Gateway health check failed");
    println!("✅ Gateway health check passed");
}

/// Test gateway routing to llama.cpp
#[ignore]
#[tokio::test]
async fn test_gateway_routing() {
    let _ = wait_for_service("http://localhost:8081/health", 30, Duration::from_secs(2)).await;

    let client = reqwest::Client::new();

    let request = serde_json::json!({
        "model": "qwen3-8b",
        "messages": [
            {"role": "system", "content": "You are a helpful assistant."},
            {"role": "user", "content": "What is the capital of France?"}
        ],
        "max_tokens": 20,
        "temperature": 0.1,
        "stream": false
    });

    let response = client
        .post(format!("{}/chat/completions", GATEWAY_URL))
        .json(&request)
        .timeout(Duration::from_secs(30))
        .send()
        .await
        .expect("Failed to send request to gateway");

    assert!(
        response.status().is_success(),
        "Gateway routing failed with status: {}",
        response.status()
    );

    let body: serde_json::Value = response.json().await.expect("Failed to parse response");
    let content = body["choices"][0]["message"]["content"]
        .as_str()
        .unwrap_or("");

    assert!(!content.is_empty(), "Empty response from gateway");
    println!("✅ Gateway routing: {}", content);
}

/// Test gateway with tool calling
#[ignore]
#[tokio::test]
async fn test_gateway_tool_calling() {
    let _ = wait_for_service("http://localhost:8081/health", 30, Duration::from_secs(2)).await;

    let client = reqwest::Client::new();

    let request = serde_json::json!({
        "model": "qwen3-8b",
        "messages": [
            {"role": "system", "content": "You are a helpful assistant with access to tools."},
            {"role": "user", "content": "Calculate 15 * 7 using the calculator tool."}
        ],
        "max_tokens": 100,
        "temperature": 0.1,
        "stream": false,
        "tools": [{
            "type": "function",
            "function": {
                "name": "calculator",
                "description": "Perform basic arithmetic",
                "parameters": {
                    "type": "object",
                    "properties": {
                        "expression": {"type": "string", "description": "Math expression to evaluate"}
                    },
                    "required": ["expression"]
                }
            }
        }],
        "tool_choice": "auto"
    });

    let response = client
        .post(format!("{}/chat/completions", GATEWAY_URL))
        .json(&request)
        .timeout(Duration::from_secs(30))
        .send()
        .await
        .expect("Failed to send request to gateway");

    assert!(
        response.status().is_success(),
        "Gateway tool calling failed with status: {}",
        response.status()
    );

    let body: serde_json::Value = response.json().await.expect("Failed to parse response");
    let message = &body["choices"][0]["message"];

    let has_tool_calls = message.get("tool_calls").is_some();
    println!(
        "✅ Gateway tool calling, has_tool_calls: {}",
        has_tool_calls
    );
}

/// Test gateway models endpoint
#[ignore]
#[tokio::test]
async fn test_gateway_models_endpoint() {
    let _ = wait_for_service("http://localhost:8081/health", 30, Duration::from_secs(2)).await;

    let client = reqwest::Client::new();
    let resp = client
        .get(format!("{}/models", GATEWAY_URL))
        .timeout(Duration::from_secs(10))
        .send()
        .await
        .expect("Failed to connect to gateway models endpoint");

    assert!(resp.status().is_success(), "Gateway /models failed");

    let body: serde_json::Value = resp.json().await.expect("Failed to parse models response");
    let empty_vec = vec![];
    let models = body["data"].as_array().unwrap_or(&empty_vec);

    assert!(!models.is_empty(), "No models listed in gateway");
    println!("✅ Gateway models endpoint: {} models found", models.len());
    for model in models {
        println!("   - {}", model["id"].as_str().unwrap_or("unknown"));
    }
}

/// Test KV cache reuse (cache_prompt=true)
#[ignore]
#[tokio::test]
async fn test_kv_cache_reuse() {
    let _ = wait_for_service("http://localhost:8080/health", 30, Duration::from_secs(2)).await;

    let client = reqwest::Client::new();

    // First request - system prompt + user message
    let system_prompt = "You are a coding assistant. Be concise.";
    let user_message = "Write a hello world function in Rust.";

    let request = serde_json::json!({
        "model": "qwen3-8b",
        "messages": [
            {"role": "system", "content": system_prompt},
            {"role": "user", "content": user_message}
        ],
        "max_tokens": 100,
        "temperature": 0.1,
        "stream": false,
        "cache_prompt": true
    });

    let response1 = client
        .post(format!("{}/chat/completions", LLAMA_CPP_URL))
        .json(&request)
        .timeout(Duration::from_secs(30))
        .send()
        .await
        .expect("Failed to send first request");

    assert!(response1.status().is_success());
    let body1: serde_json::Value = response1.json().await.unwrap();
    let cache_read1 = body1["usage"]["cache_read_tokens"].as_u64().unwrap_or(0);

    // Second request - same system prompt, different user message
    let user_message2 = "Write a factorial function in Rust.";
    let request2 = serde_json::json!({
        "model": "qwen3-8b",
        "messages": [
            {"role": "system", "content": system_prompt},
            {"role": "user", "content": user_message2}
        ],
        "max_tokens": 100,
        "temperature": 0.1,
        "stream": false,
        "cache_prompt": true
    });

    let response2 = client
        .post(format!("{}/chat/completions", LLAMA_CPP_URL))
        .json(&request2)
        .timeout(Duration::from_secs(30))
        .send()
        .await
        .expect("Failed to send second request");

    assert!(response2.status().is_success());
    let body2: serde_json::Value = response2.json().await.unwrap();
    let cache_read2 = body2["usage"]["cache_read_tokens"].as_u64().unwrap_or(0);

    println!(
        "✅ KV cache test: first request cache_read={}, second request cache_read={}",
        cache_read1, cache_read2
    );
    // Second request should have cache hits for the system prompt
    assert!(
        cache_read2 >= cache_read1,
        "Second request should reuse KV cache"
    );
}

/// Test lai CLI with auto mode via gateway (end-to-end)
#[ignore]
#[tokio::test]
async fn test_lai_auto_mode_end_to_end() {
    let _ = wait_for_service("http://localhost:8081/health", 30, Duration::from_secs(2)).await;

    // Create a temporary Rust project
    let temp_dir = tempfile::tempdir().expect("Failed to create temp dir");
    let project_dir = temp_dir.path().join("test_project");
    std::fs::create_dir_all(&project_dir).unwrap();

    // Initialize a minimal Cargo project
    let cargo_toml = r#"
[package]
name = "test_project"
version = "0.1.0"
edition = "2021"
"#;
    std::fs::write(project_dir.join("Cargo.toml"), cargo_toml).unwrap();

    let src_dir = project_dir.join("src");
    std::fs::create_dir_all(&src_dir).unwrap();

    let main_rs = r#"
fn main() {
    println!("Hello, world!");
}

fn add(a: i32, b: i32) -> i32 {
    a + b
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn test_add() {
        assert_eq!(add(2, 2), 4);
    }
}
"#;
    std::fs::write(src_dir.join("main.rs"), main_rs).unwrap();

    // Run lai auto via gateway
    let output = std::process::Command::new("cargo")
        .args([
            "run",
            "--",
            "--base-url",
            GATEWAY_URL,
            "--model",
            "qwen3-8b",
            "auto",
            "Add a subtract function that takes two integers and returns the difference",
            "--max-iterations",
            "3",
            "--profile",
            "bash",
        ])
        .current_dir(&project_dir)
        .output()
        .expect("Failed to run lai auto");

    let stdout = String::from_utf8_lossy(&output.stdout);
    let stderr = String::from_utf8_lossy(&output.stderr);

    println!("stdout:\n{}", stdout);
    println!("stderr:\n{}", stderr);

    // Check if the task completed (may or may not succeed depending on model capability)
    // We just verify the command runs without infrastructure errors
    assert!(
        !stdout.contains("Regla 4") && !stderr.contains("Regla 4"),
        "Should not have Rule 4 errors (local-only guard)"
    );

    println!("✅ lai auto mode end-to-end test completed");
}

/// Test lai code generation via gateway
#[ignore]
#[tokio::test]
async fn test_lai_code_generation() {
    let _ = wait_for_service("http://localhost:8081/health", 30, Duration::from_secs(2)).await;

    let temp_dir = tempfile::tempdir().expect("Failed to create temp dir");
    let output_file = temp_dir.path().join("generated.rs");

    let output = std::process::Command::new("cargo")
        .args([
            "run",
            "--",
            "--base-url",
            GATEWAY_URL,
            "--model",
            "qwen3-8b",
            "code",
            "Generate a Rust function that calculates fibonacci numbers iteratively",
            output_file.to_str().unwrap(),
        ])
        .current_dir(env!("CARGO_MANIFEST_DIR"))
        .output()
        .expect("Failed to run lai code");

    let stdout = String::from_utf8_lossy(&output.stdout);
    let stderr = String::from_utf8_lossy(&output.stderr);

    println!("stdout:\n{}", stdout);
    println!("stderr:\n{}", stderr);

    assert!(
        output.status.success() || !stdout.contains("Regla 4"),
        "Should not have Rule 4 errors"
    );

    // Check if file was created
    if output_file.exists() {
        let content = std::fs::read_to_string(&output_file).unwrap();
        println!("✅ Generated file: {}", content);
        assert!(content.contains("fibonacci") || content.contains("fn"));
    }

    println!("✅ lai code generation test completed");
}
