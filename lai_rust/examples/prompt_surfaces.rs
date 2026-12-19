use lai::commands::prompt_surface_for_measurement;
use lai::tools::ToolProfile;
use serde_json::{json, Value};
use std::fs;

fn main() {
    let tasks_path = std::env::args()
        .nth(1)
        .unwrap_or_else(|| "experiments/agentic_ab/tasks_v1.json".to_string());
    let raw = fs::read_to_string(&tasks_path).unwrap_or_else(|e| {
        eprintln!("no se pudo leer {tasks_path}: {e}");
        std::process::exit(2);
    });
    let parsed: Value = serde_json::from_str(&raw).unwrap_or_else(|e| {
        eprintln!("JSON inválido en {tasks_path}: {e}");
        std::process::exit(2);
    });
    let tasks = parsed
        .get("tasks")
        .and_then(|v| v.as_array())
        .unwrap_or_else(|| {
            eprintln!("falta el array 'tasks' en {tasks_path}");
            std::process::exit(2);
        });
    let profiles = [
        ("full", ToolProfile::Full),
        ("lazy", ToolProfile::Lazy),
        ("bash", ToolProfile::BashOnly),
    ];
    let mut out: Vec<Value> = Vec::new();
    for (label, profile) in profiles {
        for task in tasks {
            let id = task.get("id").and_then(|v| v.as_str()).unwrap_or("");
            let kind = task.get("kind").and_then(|v| v.as_str()).unwrap_or("");
            let text = task.get("task").and_then(|v| v.as_str()).unwrap_or("");
            if id.is_empty() || text.is_empty() {
                continue;
            }
            let surface = prompt_surface_for_measurement(&profile, text);
            out.push(json!({
                "task_id": id,
                "kind": kind,
                "task": text,
                "profile": label,
                "bug_task": surface.bug_task,
                "native_system": surface.native_system,
                "native_tools_json": surface.native_tools_json,
                "extended_system_effective": surface.extended_system_effective,
            }));
        }
    }
    print!("{}", serde_json::to_string(&out).unwrap_or_default());
}
