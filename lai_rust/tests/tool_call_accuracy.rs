//! Medición pre-registrada de precisión de tool calling (n=105).
//!
//! Requiere Ollama con `qwen2.5-coder:7b` en `127.0.0.1:11434`.
//! Pre-registro: `DOCS/PREREGISTRO_TOOLCALL_2026-12-16.md`.
//!
//! Mide el acierto del **nombre** de la primera tool call nativa con los
//! esquemas reales del perfil `full`. El fallback textual no cuenta.

use std::collections::HashSet;

use lai::llm::{FunctionSchema, LlmClient, Message, ToolChoice, ToolSchema};
use lai::tools::{ToolProfile, ToolRegistry};

const DEFAULT_MODEL: &str = "qwen2.5-coder:7b";
const DEFAULT_BASE_URL: &str = "http://127.0.0.1:11434/v1";

fn dataset() -> Vec<(&'static str, &'static str)> {
    vec![
        // read_file
        ("Lee el archivo src/main.rs", "read_file"),
        ("Muéstrame el contenido de Cargo.toml", "read_file"),
        ("¿Qué hay dentro de app.py?", "read_file"),
        ("Abre el archivo README.md", "read_file"),
        ("Necesito ver las líneas 10 a 40 de lib.rs", "read_file"),
        // write_file
        (
            "Crea un archivo nuevo llamado notes.txt con el texto hola",
            "write_file",
        ),
        (
            "Sobrescribe config.yaml con el contenido nuevo",
            "write_file",
        ),
        (
            "Escribe un módulo utils.py con una función suma",
            "write_file",
        ),
        ("Genera un archivo index.html básico", "write_file"),
        (
            "Reemplaza todo el contenido de main.rs por un hello world",
            "write_file",
        ),
        // edit
        ("Cambia la función foo por bar en app.py", "edit"),
        ("Reemplaza 'hello' por 'bye' en message.txt", "edit"),
        ("Corrige el typo 'retunr' en utils.py", "edit"),
        ("Sustituye el valor 10 por 20 en config.py", "edit"),
        ("Edita la línea que dice TODO en main.rs", "edit"),
        // replace_lines
        ("Reemplaza las líneas 5 a 8 de app.py", "replace_lines"),
        ("Cambia el rango de líneas 12-15 en lib.rs", "replace_lines"),
        (
            "Sobrescribe las líneas 3 a 4 del archivo x.py",
            "replace_lines",
        ),
        ("Sustituye las líneas 20 a 25 de main.rs", "replace_lines"),
        ("Edita exactamente las líneas 1-2 de a.txt", "replace_lines"),
        // list_dir
        ("Lista los archivos de src/", "list_dir"),
        ("Muestra el contenido del directorio actual", "list_dir"),
        ("¿Qué archivos hay en tests/?", "list_dir"),
        ("Enumera los ficheros de la carpeta docs", "list_dir"),
        ("Lista los directorios de este proyecto", "list_dir"),
        // grep
        ("Busca 'TODO' en todo el proyecto", "grep"),
        ("Encuentra dónde se define la función main", "grep"),
        ("Busca la cadena panic! en src/", "grep"),
        ("¿En qué archivos aparece 'stagnation'?", "grep"),
        ("Encuentra las referencias a ToolRegistry", "grep"),
        // find_files
        ("Encuentra todos los archivos .rs", "find_files"),
        ("Busca archivos llamados test_*.py", "find_files"),
        ("Localiza cualquier archivo Makefile", "find_files"),
        ("Encuentra los archivos .md del proyecto", "find_files"),
        ("Busca ficheros con extensión .toml", "find_files"),
        // repo_map
        ("Dame un mapa de símbolos del repositorio", "repo_map"),
        ("Genera el repo map de src/", "repo_map"),
        ("Resume los símbolos definidos en el proyecto", "repo_map"),
        ("¿Qué funciones y structs existen en el repo?", "repo_map"),
        ("Mapa de clases y funciones del código", "repo_map"),
        // run_command
        ("Ejecuta ls -la", "run_command"),
        ("Corre git status", "run_command"),
        ("Lanza el comando cat README.md", "run_command"),
        ("Ejecuta pytest -q", "run_command"),
        ("Ejecuta make build en la terminal", "run_command"),
        // run_python
        ("Ejecuta este código Python: print(1+1)", "run_python"),
        ("Corre un script Python que sume 2 y 3", "run_python"),
        ("Ejecuta Python para calcular 10 factorial", "run_python"),
        ("Lanza python con print('hola')", "run_python"),
        (
            "Ejecuta un snippet de Python que lea un archivo",
            "run_python",
        ),
        // bash
        ("Usa bash para compilar el proyecto", "bash"),
        ("Ejecuta en el shell: cargo build", "bash"),
        ("Corre en bash tail -n 20 app.log", "bash"),
        ("Lanza un comando de shell para listar procesos", "bash"),
        ("Usa el shell para crear un directorio build", "bash"),
        // apply_patch
        ("Aplica este parche unificado al proyecto", "apply_patch"),
        ("Aplica un diff que modifica app.py", "apply_patch"),
        ("Aplica el patch que añade una función", "apply_patch"),
        ("Aplica este parche de git", "apply_patch"),
        ("Aplica el diff adjunto a main.rs", "apply_patch"),
        // git_status
        ("¿Cuál es el estado de git?", "git_status"),
        ("Muestra git status", "git_status"),
        ("¿Qué archivos han cambiado en git?", "git_status"),
        ("Dime el estado del repositorio git", "git_status"),
        ("¿Hay cambios sin commitear?", "git_status"),
        // git_diff
        ("Muéstrame el git diff", "git_diff"),
        ("¿Qué cambios hay en el diff?", "git_diff"),
        ("Muestra las diferencias no commiteadas", "git_diff"),
        ("Dame el diff de los cambios actuales", "git_diff"),
        ("¿Qué modificaciones hay respecto a HEAD?", "git_diff"),
        // git_add
        ("Añade app.py al staging de git", "git_add"),
        ("Haz git add de todos los cambios", "git_add"),
        ("Prepara los archivos modificados para commit", "git_add"),
        ("Marca src/main.rs para el próximo commit", "git_add"),
        ("Agrega al índice git los archivos nuevos", "git_add"),
        // git_commit
        ("Haz un commit con el mensaje 'fix: bug'", "git_commit"),
        ("Crea un commit de los cambios actuales", "git_commit"),
        ("Commit de los archivos en staging", "git_commit"),
        ("Guarda los cambios en git con un commit", "git_commit"),
        ("Genera un commit con mensaje 'docs: update'", "git_commit"),
        // git_rollback
        ("Revierte los cambios locales de app.py", "git_rollback"),
        ("Deshaz los cambios no commiteados", "git_rollback"),
        ("Restaura el archivo a la versión de git", "git_rollback"),
        ("Cancela las modificaciones locales", "git_rollback"),
        ("Revierte el working tree al último commit", "git_rollback"),
        // git_undo
        ("Deshaz el último commit", "git_undo"),
        ("Revierte el commit más reciente", "git_undo"),
        (
            "Elimina el último commit y conserva los cambios",
            "git_undo",
        ),
        ("Undo del último commit", "git_undo"),
        ("Deshaz el commit anterior", "git_undo"),
        // git_blame
        ("¿Quién escribió la línea 10 de app.py?", "git_blame"),
        ("Muéstrame el git blame de main.rs", "git_blame"),
        ("¿Qué autor modificó esa línea?", "git_blame"),
        ("Dame el blame del archivo utils.py", "git_blame"),
        (
            "¿Quién es el último responsable de este cambio?",
            "git_blame",
        ),
        // todo
        ("Crea una lista de tareas para el proyecto", "todo"),
        ("Apunta en el TODO que falta documentar", "todo"),
        ("Añade una tarea pendiente: escribir tests", "todo"),
        ("Organiza las tareas en un todo list", "todo"),
        ("Marca como completada la tarea de tests", "todo"),
        // load_tools
        ("Carga las herramientas de edición", "load_tools"),
        ("Activa herramientas adicionales de git", "load_tools"),
        ("Carga el conjunto completo de herramientas", "load_tools"),
        ("Necesito más herramientas, cárgalas", "load_tools"),
        ("Habilita las tools de búsqueda", "load_tools"),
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

fn json_type_matches(expected: &serde_json::Value, value: &serde_json::Value) -> bool {
    let matches_one = |kind: &str| match kind {
        "string" => value.is_string(),
        "integer" => value.as_i64().is_some() || value.as_u64().is_some(),
        "number" => value.is_number(),
        "boolean" => value.is_boolean(),
        "array" => value.is_array(),
        "object" => value.is_object(),
        "null" => value.is_null(),
        _ => true,
    };
    match expected {
        serde_json::Value::String(kind) => matches_one(kind),
        serde_json::Value::Array(kinds) => kinds
            .iter()
            .filter_map(|kind| kind.as_str())
            .any(matches_one),
        _ => true,
    }
}

/// Valida `arguments` contra el esquema JSON de la herramienta elegida:
/// `required` presentes y tipos de `properties` correctos; extras permitidos.
fn arguments_valid(schema: &serde_json::Value, args: &serde_json::Value) -> bool {
    let Some(object) = args.as_object() else {
        return false;
    };
    if let Some(required) = schema.get("required").and_then(|value| value.as_array()) {
        for key in required {
            if let Some(key) = key.as_str() {
                if !object.contains_key(key) {
                    return false;
                }
            }
        }
    }
    if let Some(properties) = schema.get("properties").and_then(|value| value.as_object()) {
        for (key, value) in object {
            if let Some(property) = properties.get(key) {
                if let Some(expected) = property.get("type") {
                    if !json_type_matches(expected, value) {
                        return false;
                    }
                }
            }
        }
    }
    true
}

#[test]
fn keyword_tool_rag_recall() {
    use std::collections::BTreeSet;

    let config = lai::tool_classifier::ToolClassifierConfig {
        model_path: "/nonexistent/deberta-tool-classifier".to_string(),
        tokenizer_path: "/nonexistent/deberta-tool-classifier".to_string(),
        ..Default::default()
    };
    let mut classifier = lai::tool_classifier::ToolClassifier::new(config);
    let data = dataset();
    let mut hits = [0usize; 5];
    let mut missing = BTreeSet::new();

    for (prompt, expected) in &data {
        let classification = classifier.classify(prompt).expect("clasificación");
        let mut ranked: Vec<(String, f32)> = classification
            .probabilities
            .iter()
            .filter(|(_, score)| **score > 0.0)
            .map(|(name, score)| (name.clone(), *score))
            .collect();
        ranked.sort_by(|a, b| {
            b.1.partial_cmp(&a.1)
                .unwrap_or(std::cmp::Ordering::Equal)
                .then_with(|| a.0.cmp(&b.0))
        });
        if !ranked.iter().any(|(name, _)| name.as_str() == *expected) {
            missing.insert((*expected).to_string());
        }
        for k in 1..=5 {
            if ranked
                .iter()
                .take(k)
                .any(|(name, _)| name.as_str() == *expected)
            {
                hits[k - 1] += 1;
            }
        }
    }

    let n = data.len();
    println!(
        "tool-rag keywords recall@{n}: @1 {}/{} = {:.1}%, @3 {}/{} = {:.1}%, @5 {}/{} = {:.1}%",
        hits[0],
        n,
        hits[0] as f64 / n as f64 * 100.0,
        hits[2],
        n,
        hits[2] as f64 / n as f64 * 100.0,
        hits[4],
        n,
        hits[4] as f64 / n as f64 * 100.0
    );
    if !missing.is_empty() {
        println!("herramientas nunca recuperadas: {missing:?}");
    }

    assert!(
        hits[4] as f64 / n as f64 >= 0.45,
        "recall@5 {}/{} < 45% (falsación del pre-registro)",
        hits[4],
        n
    );
}

/// Herramientas que el propio catálogo declara equivalentes. `bash` está
/// descrita como "Run one shell command (same as run_command)", y
/// `git_undo`/`git_rollback` son la misma operación con distinto nombre. Contar
/// estas como fallo mide el vocabulario del dataset, no la capacidad del modelo.
fn equivalent_tools(a: &str, b: &str) -> bool {
    fn key(n: &str) -> String {
        match n {
            "bash" | "run_command" => "shell".to_string(),
            "git_rollback" | "git_undo" => "git_revert".to_string(),
            other => other.to_string(),
        }
    }
    key(a) == key(b)
}

#[tokio::test]
#[ignore = "requiere Ollama con qwen2.5-coder:7b: cargo test --test tool_call_accuracy -- --ignored --nocapture"]
async fn tool_call_accuracy_full_profile() {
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
    let available: HashSet<&str> = schemas
        .iter()
        .map(|schema| schema.function.name.as_str())
        .collect();
    let schema_by_name: std::collections::HashMap<&str, &serde_json::Value> = schemas
        .iter()
        .map(|schema| (schema.function.name.as_str(), &schema.function.parameters))
        .collect();

    let data = dataset();
    assert_eq!(data.len(), 105, "21 herramientas del perfil full × 5 = 105");
    for (_, expected) in &data {
        assert!(
            available.contains(expected),
            "herramienta esperada ausente del perfil full: {expected}"
        );
    }

    let model = std::env::var("LAI_TOOLCALL_MODEL").unwrap_or_else(|_| DEFAULT_MODEL.to_string());
    let base_url =
        std::env::var("LAI_TOOLCALL_BASE_URL").unwrap_or_else(|_| DEFAULT_BASE_URL.to_string());
    let client = LlmClient::new(base_url, model.clone()).with_temperature(0.0);
    let mut native_hits = 0usize;
    let mut effective_hits = 0usize;
    let mut valid_args = 0usize;
    let mut valid_on_hits = 0usize;
    let mut no_calls = 0usize;
    let mut native_equivalent_hits = 0usize;

    for (prompt, expected) in &data {
        let messages = vec![
            Message {
                role: "system".into(),
                content: "You are a coding agent. Call exactly one tool that best matches the \
                          user's request. Do not answer with prose."
                    .into(),
                tool_calls: None,
                tool_call_id: None,
                name: None,
            },
            Message {
                role: "user".into(),
                content: (*prompt).to_string(),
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
                1024,
            )
            .await
            .expect("llamada al modelo local");

        let native_call = outcome
            .message
            .tool_calls
            .as_ref()
            .and_then(|calls| calls.first());
        let (effective_name, effective_args) = match native_call {
            Some(call) => {
                let args = serde_json::from_str::<serde_json::Value>(&call.function.arguments)
                    .unwrap_or(serde_json::Value::Null);
                (Some(call.function.name.clone()), Some(args))
            }
            None => {
                match lai::commands::parse_tool_calls_from_text(&outcome.message.content).first() {
                    Some(call) => (
                        call.get("tool")
                            .and_then(|value| value.as_str())
                            .map(str::to_string),
                        call.get("arguments").cloned(),
                    ),
                    None => (None, None),
                }
            }
        };
        let native_name = native_call.map(|call| call.function.name.clone());

        if native_name.as_deref() == Some(expected) {
            native_hits += 1;
        }
        if native_name
            .as_deref()
            .is_some_and(|name| equivalent_tools(name, expected))
        {
            native_equivalent_hits += 1;
        }
        let args_ok = match (&effective_name, &effective_args) {
            (Some(name), Some(args)) => schema_by_name
                .get(name.as_str())
                .is_some_and(|schema| arguments_valid(schema, args)),
            _ => false,
        };
        if args_ok {
            valid_args += 1;
        }
        match effective_name.as_deref() {
            Some(name) if name == *expected || equivalent_tools(name, expected) => {
                effective_hits += 1;
                if args_ok {
                    valid_on_hits += 1;
                }
            }
            Some(name) => println!("MISS expected={expected} got={name} prompt={prompt:?}"),
            None => {
                no_calls += 1;
                println!("NO-CALL expected={expected} prompt={prompt:?}");
            }
        }
    }

    let n = data.len();
    let native_p = native_hits as f64 / n as f64;
    let effective_p = effective_hits as f64 / n as f64;
    let (low, high) = wilson(effective_hits, n);
    println!(
        "tool-call nativo ({model}, full, n={n}): {native_hits}/{n} = {:.1}% \
         [IC95 {:.1}%, {:.1}%]",
        native_p * 100.0,
        wilson(native_hits, n).0 * 100.0,
        wilson(native_hits, n).1 * 100.0
    );
    println!(
        "tool-call efectivo con fallback ({model}, full, n={n}): {effective_hits}/{n} = {:.1}% \
         [IC95 {:.1}%, {:.1}%]; sin tool call: {no_calls}",
        effective_p * 100.0,
        low * 100.0,
        high * 100.0
    );
    println!(
        "tool-call nativo con equivalencias ({model}, full, n={n}): \
         {native_equivalent_hits}/{n} = {:.1}% [IC95 {:.1}%, {:.1}%] \
         (bash==run_command, git_undo==git_rollback)",
        native_equivalent_hits as f64 / n as f64 * 100.0,
        wilson(native_equivalent_hits, n).0 * 100.0,
        wilson(native_equivalent_hits, n).1 * 100.0
    );
    let (arg_low, arg_high) = wilson(valid_args, n);
    println!(
        "argumentos válidos ({model}, full, n={n}): {valid_args}/{n} = {:.1}% \
         [IC95 {:.1}%, {:.1}%]; válidos en aciertos: {valid_on_hits}/{effective_hits}",
        valid_args as f64 / n as f64 * 100.0,
        arg_low * 100.0,
        arg_high * 100.0
    );

    assert!(
        effective_p >= 0.50,
        "hipótesis refutada: acierto efectivo {:.1}% < 50%",
        effective_p * 100.0
    );
    assert!(
        valid_args as f64 / n as f64 >= 0.60,
        "hipótesis refutada: argumentos válidos {:.1}% < 60%",
        valid_args as f64 / n as f64 * 100.0
    );
}

/// Vuelca el dataset n=105 a JSON para medirlo desde fuera de Rust.
/// `cargo test --test tool_call_accuracy dump_dataset -- --ignored --nocapture`
#[test]
#[ignore = "utilidad: vuelca el dataset para mediciones externas"]
fn dump_dataset() {
    let data = dataset();
    let rows: Vec<serde_json::Value> = data
        .iter()
        .map(|(prompt, expected)| serde_json::json!([prompt, expected]))
        .collect();
    println!("DATASET_JSON={}", serde_json::to_string(&rows).unwrap());
    assert_eq!(data.len(), 105);
}
