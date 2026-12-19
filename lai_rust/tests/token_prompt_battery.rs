//! Batería multi-tarea de superficies de prompt (Regla 14): compacto nativo vs
//! extenso texto sobre las 32 tareas reales de `experiments/agentic_ab/tasks_v1.json`.
//!
//! Verifica paridad de catálogo/reglas y que el prompt nativo no duplica el
//! catálogo. La medición numérica de tokens reales con tokenizer Qwen local la
//! hace `scripts/evaluate_prompt_tokens.py`.

use lai::commands::prompt_surface_for_measurement;
use lai::tools::{ToolProfile, ToolRegistry};
use serde_json::Value;
use std::collections::BTreeMap;
use std::fs;
use std::path::PathBuf;

fn repo_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("crate dentro del repo")
        .to_path_buf()
}

fn load_tasks() -> Vec<(String, String, String)> {
    let path = repo_root()
        .join("experiments")
        .join("agentic_ab")
        .join("tasks_v1.json");
    let raw = fs::read_to_string(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
    let parsed: Value = serde_json::from_str(&raw).expect("tasks_v1.json válido");
    let tasks = parsed
        .get("tasks")
        .and_then(|v| v.as_array())
        .expect("array tasks");
    tasks
        .iter()
        .map(|task| {
            (
                task.get("id")
                    .and_then(|v| v.as_str())
                    .unwrap_or("")
                    .to_string(),
                task.get("kind")
                    .and_then(|v| v.as_str())
                    .unwrap_or("")
                    .to_string(),
                task.get("task")
                    .and_then(|v| v.as_str())
                    .unwrap_or("")
                    .to_string(),
            )
        })
        .filter(|(id, _, task)| !id.is_empty() && !task.is_empty())
        .collect()
}

fn schema_names(profile: ToolProfile) -> Vec<String> {
    ToolRegistry::new()
        .get_tools_schema_for(profile)
        .into_iter()
        .map(|t| t.name)
        .collect()
}

#[test]
fn prompt_surfaces_n32_preserve_catalog_and_compact_contract() {
    let tasks = load_tasks();
    assert_eq!(tasks.len(), 32, "n=32 tareas reales en tasks_v1.json");
    let profiles = [
        ("full", ToolProfile::Full),
        ("lazy", ToolProfile::Lazy),
        ("bash", ToolProfile::BashOnly),
    ];
    let mut totals: BTreeMap<&str, (usize, usize, usize)> = BTreeMap::new();

    for (label, profile) in profiles {
        let expected_names = schema_names(profile);
        assert!(!expected_names.is_empty(), "{label}: sin esquemas");
        for (task_id, _kind, task) in &tasks {
            let surface = prompt_surface_for_measurement(&profile, task);
            assert!(!surface.native_system.is_empty(), "{label}/{task_id}");
            assert!(
                !surface.extended_system_effective.is_empty(),
                "{label}/{task_id}"
            );

            // Compacto: sin catálogo ni guía duplicados; conserva rol y reglas.
            assert!(
                !surface.native_system.contains("Available tools:"),
                "{label}/{task_id}: el prompt nativo duplica el catálogo"
            );
            assert!(
                !surface.native_system.contains("TOOL USAGE GUIDE"),
                "{label}/{task_id}: el prompt nativo duplica la guía"
            );
            if profile == ToolProfile::BashOnly {
                assert!(surface
                    .native_system
                    .contains("Do not write tool-call JSON"));
                assert!(!surface.native_system.contains("Bug workflow"));
            } else {
                assert!(surface
                    .native_system
                    .contains("never print raw tool-call JSON"));
                assert!(surface.native_system.contains("read_file"));
                if surface.bug_task {
                    assert!(surface.native_system.contains("Bug workflow"));
                } else {
                    assert!(!surface.native_system.contains("Bug workflow"));
                }
            }

            // Extenso: catálogo presente (propio o inyectado) y todos los nombres.
            assert!(
                surface
                    .extended_system_effective
                    .contains("Available tools:"),
                "{label}/{task_id}: el prompt extenso no contiene catálogo"
            );
            for name in &expected_names {
                assert!(
                    surface
                        .extended_system_effective
                        .contains(&format!("- {name}:")),
                    "{label}/{task_id}: falta {name} en el catálogo extenso"
                );
            }

            // Esquemas nativos: mismos nombres que el perfil, JSON válido.
            let native: Vec<lai::llm::ToolSchema> =
                serde_json::from_str(&surface.native_tools_json).expect("JSON de esquemas");
            let names: Vec<String> = native.iter().map(|t| t.function.name.clone()).collect();
            assert_eq!(
                names, expected_names,
                "{label}/{task_id}: esquemas no coinciden"
            );

            let entry = totals.entry(label).or_insert((0, 0, 0));
            entry.0 += 1;
            entry.1 += usize::from(surface.bug_task);
            entry.2 += surface.native_system.chars().count();
            let _ = task_id;
        }
    }

    for (label, (n, bugs, native_chars)) in &totals {
        assert_eq!(*n, 32, "{label}: tareas medidas");
        println!(
            "SURFACES {label}: n={n} bug_tasks={bugs} native_system_media_chars={}",
            native_chars / n
        );
    }

    // Rama bug/non-bug forzada (independiente de la distribución del corpus).
    let bug = prompt_surface_for_measurement(
        &ToolProfile::Full,
        "Fix the failing parser bug in `src/parser.rs`.",
    );
    assert!(bug.bug_task);
    assert!(bug.native_system.contains("Bug workflow"));
    let non_bug = prompt_surface_for_measurement(
        &ToolProfile::Full,
        "Crea el archivo saludo.txt con el texto hola",
    );
    assert!(!non_bug.bug_task);
    assert!(!non_bug.native_system.contains("Bug workflow"));
}
