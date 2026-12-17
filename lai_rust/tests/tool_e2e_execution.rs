//! Medición pre-registrada de ejecución end-to-end (n=32).
//!
//! Marco: BFCL *executable evaluation* (`exec(A) = exec(GT)`) y ToolBench/SEAL
//! *pass rate*: no basta con que la llamada exista; debe ejecutarse y resolver
//! la tarea. Solo se ejecutan herramientas de solo lectura.
//!
//! Requiere Ollama con `qwen2.5-coder:7b`. Pre-registro:
//! `DOCS/PREREGISTRO_TOOLCALL_E2E_2026-12-16.md`.

use std::collections::HashMap;

use lai::llm::{FunctionSchema, LlmClient, Message, ToolChoice, ToolSchema};
use lai::tools::{ToolContext, ToolProfile, ToolRegistry, ToolResponseType};

const MODEL: &str = "qwen2.5-coder:7b";
const BASE_URL: &str = "http://127.0.0.1:11434/v1";
const SAFE_TOOLS: [&str; 4] = ["read_file", "list_dir", "grep", "find_files"];

struct Task {
    prompt: &'static str,
    tool: &'static str,
    marker: &'static str,
}

fn dataset() -> Vec<Task> {
    vec![
        // read_file
        Task {
            prompt: "Lee el archivo src/alpha.py",
            tool: "read_file",
            marker: "alpha_function",
        },
        Task {
            prompt: "Muéstrame el contenido de README.md",
            tool: "read_file",
            marker: "lai-e2e-fixture",
        },
        Task {
            prompt: "Abre src/beta.py",
            tool: "read_file",
            marker: "beta_function",
        },
        Task {
            prompt: "Lee docs/guide.md",
            tool: "read_file",
            marker: "LAI_GUIDE_MARKER",
        },
        Task {
            prompt: "Muestra data/items.txt",
            tool: "read_file",
            marker: "green",
        },
        Task {
            prompt: "¿Qué contiene README.md?",
            tool: "read_file",
            marker: "lai-e2e-fixture",
        },
        Task {
            prompt: "Abre el archivo data/items.txt",
            tool: "read_file",
            marker: "red",
        },
        Task {
            prompt: "Lee el contenido de src/alpha.py",
            tool: "read_file",
            marker: "return 42",
        },
        // list_dir
        Task {
            prompt: "Lista los archivos de src/",
            tool: "list_dir",
            marker: "alpha.py",
        },
        Task {
            prompt: "Lista el contenido de docs/",
            tool: "list_dir",
            marker: "guide.md",
        },
        Task {
            prompt: "¿Qué archivos hay en data?",
            tool: "list_dir",
            marker: "items.txt",
        },
        Task {
            prompt: "Enumera los archivos de la raíz del proyecto",
            tool: "list_dir",
            marker: "README.md",
        },
        Task {
            prompt: "Muestra el contenido de la carpeta src",
            tool: "list_dir",
            marker: "beta.py",
        },
        Task {
            prompt: "Lista el directorio docs",
            tool: "list_dir",
            marker: "guide.md",
        },
        Task {
            prompt: "¿Qué hay en la carpeta data?",
            tool: "list_dir",
            marker: "items.txt",
        },
        Task {
            prompt: "Enumera los ficheros de src",
            tool: "list_dir",
            marker: "alpha.py",
        },
        // grep
        Task {
            prompt: "Busca alpha_function en todo el proyecto",
            tool: "grep",
            marker: "alpha_function",
        },
        Task {
            prompt: "Busca LAI_GUIDE_MARKER",
            tool: "grep",
            marker: "guide.md",
        },
        Task {
            prompt: "Encuentra beta_function en los archivos",
            tool: "grep",
            marker: "beta.py",
        },
        Task {
            prompt: "Busca la palabra green en data/",
            tool: "grep",
            marker: "green",
        },
        Task {
            prompt: "¿Dónde aparece 'red' en data?",
            tool: "grep",
            marker: "red",
        },
        Task {
            prompt: "Busca la cadena lai-e2e-fixture",
            tool: "grep",
            marker: "README.md",
        },
        Task {
            prompt: "Encuentra 'return 42' en src/",
            tool: "grep",
            marker: "alpha.py",
        },
        Task {
            prompt: "Busca 'items' en el proyecto",
            tool: "grep",
            marker: "items",
        },
        // find_files
        Task {
            prompt: "Encuentra todos los archivos .py",
            tool: "find_files",
            marker: "alpha.py",
        },
        Task {
            prompt: "Busca archivos con extensión .md",
            tool: "find_files",
            marker: "guide.md",
        },
        Task {
            prompt: "Localiza el archivo items.txt",
            tool: "find_files",
            marker: "items.txt",
        },
        Task {
            prompt: "Encuentra archivos llamados beta*",
            tool: "find_files",
            marker: "beta.py",
        },
        Task {
            prompt: "Busca todos los .txt",
            tool: "find_files",
            marker: "items.txt",
        },
        Task {
            prompt: "Encuentra los archivos .py en src",
            tool: "find_files",
            marker: "alpha.py",
        },
        Task {
            prompt: "Localiza README.md",
            tool: "find_files",
            marker: "README.md",
        },
        Task {
            prompt: "Encuentra cualquier archivo .md",
            tool: "find_files",
            marker: "README.md",
        },
    ]
}

fn wilson(hits: usize, n: usize) -> (f64, f64) {
    let p = hits as f64 / n as f64;
    let z = 1.96_f64;
    let denom = 1.0 + z * z / n as f64;
    let center = (p + z * z / (2.0 * n as f64)) / denom;
    let margin = z * (p * (1.0 - p) / n as f64 + z * z / (4.0 * (n * n) as f64)).sqrt() / denom;
    (center - margin, center + margin)
}

fn prepare(root: &std::path::Path) {
    std::fs::create_dir_all(root.join("src")).unwrap();
    std::fs::create_dir_all(root.join("docs")).unwrap();
    std::fs::create_dir_all(root.join("data")).unwrap();
    std::fs::write(
        root.join("src/alpha.py"),
        "def alpha_function():\n    return 42\n",
    )
    .unwrap();
    std::fs::write(
        root.join("src/beta.py"),
        "def beta_function():\n    return 7\n",
    )
    .unwrap();
    std::fs::write(root.join("docs/guide.md"), "LAI_GUIDE_MARKER\nguia\n").unwrap();
    std::fs::write(root.join("data/items.txt"), "red\ngreen\nblue\n").unwrap();
    std::fs::write(root.join("README.md"), "lai-e2e-fixture\n").unwrap();
}

#[tokio::test]
#[ignore = "requiere Ollama con qwen2.5-coder:7b: cargo test --test tool_e2e_execution -- --ignored --nocapture"]
async fn tool_execution_end_to_end_n32() {
    let registry = ToolRegistry::new();
    let schemas: Vec<ToolSchema> = registry
        .get_tools_schema_for(ToolProfile::Full)
        .iter()
        .map(|tool| ToolSchema {
            schema_type: "function".to_string(),
            function: FunctionSchema {
                name: tool.name.clone(),
                description: tool.description.clone(),
                parameters: tool.parameters.clone(),
            },
        })
        .collect();
    let client = LlmClient::new(BASE_URL.to_string(), MODEL.to_string()).with_temperature(0.0);

    let temp = tempfile::tempdir().expect("tempdir");
    prepare(temp.path());
    let ctx = ToolContext::new()
        .with_session("e2e-tool-execution".to_string())
        .with_task("e2e-tool-execution".to_string())
        .with_working_dir(temp.path().to_string_lossy().to_string());

    let tasks = dataset();
    assert_eq!(tasks.len(), 32, "el pre-registro fija n=32");
    let mut selection_hits = 0usize;
    let mut execution_hits = 0usize;
    let mut executed = 0usize;

    for (index, task) in tasks.iter().enumerate() {
        let messages = vec![
            Message {
                role: "system".into(),
                content: "You are a coding agent. Call exactly one tool that performs the \
                          user's request on the project. Do not answer with prose."
                    .into(),
                tool_calls: None,
                tool_call_id: None,
                name: None,
            },
            Message {
                role: "user".into(),
                content: task.prompt.to_string(),
                tool_calls: None,
                tool_call_id: None,
                name: None,
            },
        ];
        let outcome = client
            .chat_with_native_tools_max_tokens(
                messages,
                Some(schemas.clone()),
                Some(ToolChoice::Auto),
                2048,
            )
            .await
            .expect("llamada al modelo local");

        let native_call = outcome
            .message
            .tool_calls
            .as_ref()
            .and_then(|calls| calls.first());
        let (name, args) = match native_call {
            Some(call) => (
                Some(call.function.name.clone()),
                serde_json::from_str::<serde_json::Value>(&call.function.arguments)
                    .unwrap_or(serde_json::Value::Null),
            ),
            None => {
                match lai::commands::parse_tool_calls_from_text(&outcome.message.content).first() {
                    Some(call) => (
                        call.get("tool")
                            .and_then(|value| value.as_str())
                            .map(str::to_string),
                        call.get("arguments")
                            .cloned()
                            .unwrap_or(serde_json::Value::Null),
                    ),
                    None => (None, serde_json::Value::Null),
                }
            }
        };

        let selection_ok = name.as_deref() == Some(task.tool);
        if selection_ok {
            selection_hits += 1;
        }

        let execution_ok = if !selection_ok {
            false
        } else if SAFE_TOOLS.contains(&name.as_deref().unwrap_or("")) {
            match args.as_object() {
                None => false,
                Some(object) => {
                    let arguments: HashMap<String, serde_json::Value> = object
                        .iter()
                        .map(|(key, value)| (key.clone(), value.clone()))
                        .collect();
                    executed += 1;
                    match registry
                        .call_tool(name.as_deref().unwrap(), arguments, ctx.clone())
                        .await
                    {
                        Ok(ToolResponseType::Text { content, .. })
                        | Ok(ToolResponseType::Image { content, .. }) => content
                            .to_ascii_lowercase()
                            .contains(&task.marker.to_ascii_lowercase()),
                        Ok(ToolResponseType::Error { content, .. }) => {
                            println!("TOOL-ERROR task={index} tool={name:?} error={content}");
                            false
                        }
                        Err(error) => {
                            println!("EXEC-ERROR task={index} tool={name:?} error={error}");
                            false
                        }
                    }
                }
            }
        } else {
            println!("UNSAFE task={index} tool={name:?} (no se ejecuta)");
            false
        };

        if execution_ok {
            execution_hits += 1;
        }
        if !selection_ok {
            println!(
                "SELECTION-FAIL task={index} expected={} got={name:?} prompt={:?}",
                task.tool, task.prompt
            );
        } else if !execution_ok {
            println!(
                "EXECUTION-FAIL task={index} tool={} marker={:?} prompt={:?}",
                task.tool, task.marker, task.prompt
            );
        }
    }

    let n = tasks.len();
    let (sel_low, sel_high) = wilson(selection_hits, n);
    let (exe_low, exe_high) = wilson(execution_hits, n);
    println!(
        "selección ({MODEL}, full, n={n}): {selection_hits}/{n} = {:.1}% [IC95 {:.1}%, {:.1}%]",
        selection_hits as f64 / n as f64 * 100.0,
        sel_low * 100.0,
        sel_high * 100.0
    );
    println!(
        "ejecución end-to-end ({MODEL}, full, n={n}): {execution_hits}/{n} = {:.1}% \
         [IC95 {:.1}%, {:.1}%]; ejecutadas {executed}",
        execution_hits as f64 / n as f64 * 100.0,
        exe_low * 100.0,
        exe_high * 100.0
    );

    assert!(
        selection_hits >= 24,
        "selección {selection_hits}/{n} < 24/32 (falsación)"
    );
    assert!(
        execution_hits >= 20,
        "ejecución {execution_hits}/{n} < 20/32 (falsación)"
    );
}
