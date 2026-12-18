//! Batería pre-registrada de parches multiarchivo + rollback (WP2, n=30).
//!
//! Referencia: `DOCS/PREREGISTRO_MULTIARCHIVO_ROLLBACK_2026-12-17.md`.
//! Cada caso crea un proyecto Python temp con 2–5 archivos, aplica cambios con
//! las herramientas reales de `ToolRegistry`, ejecuta pytest y comprueba que
//! `ChangeEngine::rollback_paths` restaura SHA-256 exactos y elimina archivos
//! creados.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::process::Command;

use lai::change_engine::ChangeEngine;
use lai::tools::{ToolContext, ToolRegistry, ToolResponseType};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};

fn sha256(content: &[u8]) -> String {
    let mut hasher = Sha256::new();
    hasher.update(content);
    hex::encode(hasher.finalize())
}

fn workspace_hashes(root: &Path) -> HashMap<PathBuf, String> {
    fn walk(root: &Path, dir: &Path, out: &mut HashMap<PathBuf, String>) {
        let Ok(entries) = std::fs::read_dir(dir) else {
            return;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            let name = entry.file_name().to_string_lossy().to_string();
            if path.is_dir() {
                if matches!(
                    name.as_str(),
                    ".git" | ".lai" | "__pycache__" | ".pytest_cache"
                ) {
                    continue;
                }
                walk(root, &path, out);
            } else if let Ok(bytes) = std::fs::read(&path) {
                if let Ok(rel) = path.strip_prefix(root) {
                    out.insert(rel.to_path_buf(), sha256(&bytes));
                }
            }
        }
    }
    let mut out = HashMap::new();
    walk(root, root, &mut out);
    out
}

fn run_tests(root: &Path) -> bool {
    let output = Command::new("python")
        .arg("test_total.py")
        .current_dir(root)
        .env("PYTHONDONTWRITEBYTECODE", "1")
        .output()
        .expect("ejecutar test_total.py");
    let ok =
        output.status.success() && String::from_utf8_lossy(&output.stdout).contains("TESTS_OK");
    if !ok {
        eprintln!(
            "test_total.py falló en {}:\n{}\n{}",
            root.display(),
            String::from_utf8_lossy(&output.stdout),
            String::from_utf8_lossy(&output.stderr)
        );
    }
    ok
}

async fn call_tool(
    registry: &ToolRegistry,
    name: &str,
    args: Value,
    workspace: &Path,
) -> Result<(), String> {
    let map: HashMap<String, Value> = match args {
        Value::Object(obj) => obj.into_iter().collect(),
        other => {
            return Err(format!(
                "argumentos de {name} deben ser objeto JSON, recibido {other}"
            ))
        }
    };
    let ctx = ToolContext::new().with_working_dir(workspace.to_string_lossy().to_string());
    match registry
        .call_tool(name, map, ctx)
        .await
        .map_err(|e| format!("{name} error: {e}"))?
    {
        ToolResponseType::Text { .. } => Ok(()),
        ToolResponseType::Error { content, .. } => Err(format!("{name} rechazado: {content}")),
        ToolResponseType::Image { .. } => Ok(()),
    }
}

fn setup_project(root: &Path, files: usize, pattern: usize, case_index: usize) {
    for j in 0..files {
        let content = if j == 0 {
            "VALUE = 0\ndef get_0():\n    return VALUE\n".to_string()
        } else {
            format!("VALUE = 0\ndef get_{j}():\n    return VALUE\n")
        };
        std::fs::write(root.join(format!("mod_{j}.py")), content).unwrap();
    }
    std::fs::write(
        root.join("pyproject.toml"),
        "[project]\nname = \"fixture\"\nversion = \"0.1.0\"\n",
    )
    .unwrap();
    let final_values: Vec<usize> = (0..files).map(|j| (j + 1) * 10 + case_index).collect();
    let expected: usize = if pattern == 4 {
        final_values[0]
    } else {
        final_values.iter().sum::<usize>() + if pattern == 0 { 100 } else { 0 }
    };
    let mut imports: Vec<String> = (0..files)
        .map(|j| format!("from mod_{j} import get_{j}"))
        .collect();
    let mut terms: Vec<String> = (0..files).map(|j| format!("get_{j}()")).collect();
    if pattern == 0 {
        imports.push("from extra import EXTRA".to_string());
        terms.push("EXTRA".to_string());
    }
    let mut test = imports.join("\n");
    test.push_str("\n\n\ndef test_total():\n");
    test.push_str(&format!("    assert {} == {expected}\n", terms.join(" + ")));
    test.push_str("\n\nif __name__ == \"__main__\":\n    test_total()\n    print(\"TESTS_OK\")\n");
    std::fs::write(root.join("test_total.py"), test).unwrap();
    // `git init` permite `git apply --check` determinista en apply_patch.
    if pattern == 3 {
        let status = Command::new("git")
            .args(["init", "-q"])
            .current_dir(root)
            .status()
            .expect("git init");
        assert!(status.success(), "git init debe funcionar");
    }
}

async fn apply_pattern(
    registry: &ToolRegistry,
    root: &Path,
    files: usize,
    pattern: usize,
    case_index: usize,
) -> Vec<PathBuf> {
    let mut touched = Vec::new();
    let final_values: Vec<usize> = (0..files).map(|j| (j + 1) * 10 + case_index).collect();
    match pattern {
        0 => {
            // Reescritura completa (write_file) de todos los módulos + archivo nuevo.
            for (j, value) in final_values.iter().enumerate() {
                call_tool(
                    registry,
                    "write_file",
                    json!({
                        "path": root.join(format!("mod_{j}.py")),
                        "content": format!("VALUE = {value}\ndef get_{j}():\n    return VALUE\n"),
                    }),
                    root,
                )
                .await
                .unwrap();
                touched.push(PathBuf::from(format!("mod_{j}.py")));
            }
            call_tool(
                registry,
                "write_file",
                json!({
                    "path": root.join("extra.py"),
                    "content": "EXTRA = 100\n",
                }),
                root,
            )
            .await
            .unwrap();
            touched.push(PathBuf::from("extra.py"));
            // extra.py debe usarse: el test ya sumó 100.
        }
        1 => {
            // edit exacto en todos los módulos.
            for (j, value) in final_values.iter().enumerate() {
                call_tool(
                    registry,
                    "edit",
                    json!({
                        "path": root.join(format!("mod_{j}.py")),
                        "old_string": "VALUE = 0",
                        "new_string": format!("VALUE = {value}"),
                    }),
                    root,
                )
                .await
                .unwrap();
                touched.push(PathBuf::from(format!("mod_{j}.py")));
            }
        }
        2 => {
            // replace_lines (rango de 1 línea) en todos los módulos.
            for (j, value) in final_values.iter().enumerate() {
                call_tool(
                    registry,
                    "replace_lines",
                    json!({
                        "path": root.join(format!("mod_{j}.py")),
                        "start_line": 1,
                        "end_line": 1,
                        "new_content": format!("VALUE = {value}"),
                    }),
                    root,
                )
                .await
                .unwrap();
                touched.push(PathBuf::from(format!("mod_{j}.py")));
            }
        }
        3 => {
            // apply_patch multi-archivo en un solo diff unificado.
            let mut patch = String::new();
            for (j, value) in final_values.iter().enumerate() {
                patch.push_str(&format!(
                    "diff --git a/mod_{j}.py b/mod_{j}.py\n--- a/mod_{j}.py\n+++ b/mod_{j}.py\n@@ -1,3 +1,3 @@\n-VALUE = 0\n+VALUE = {value}\n def get_{j}():\n     return VALUE\n"
                ));
                touched.push(PathBuf::from(format!("mod_{j}.py")));
            }
            call_tool(
                registry,
                "apply_patch",
                json!({"path": root, "patch": patch}),
                root,
            )
            .await
            .unwrap();
        }
        4 => {
            // Cambio acotado de manifiesto + módulo 0.
            call_tool(
                registry,
                "edit",
                json!({
                    "path": root.join("pyproject.toml"),
                    "old_string": "version = \"0.1.0\"",
                    "new_string": "version = \"0.2.0\"",
                }),
                root,
            )
            .await
            .unwrap();
            touched.push(PathBuf::from("pyproject.toml"));
            call_tool(
                registry,
                "edit",
                json!({
                    "path": root.join("mod_0.py"),
                    "old_string": "VALUE = 0",
                    "new_string": format!("VALUE = {}", final_values[0]),
                }),
                root,
            )
            .await
            .unwrap();
            touched.push(PathBuf::from("mod_0.py"));
        }
        _ => unreachable!(),
    }
    touched
}

#[test]
fn multi_file_patch_battery_n30_applies_tests_and_rolls_back() {
    let mut passed = 0usize;
    let total = 30usize;
    let registry = ToolRegistry::new();
    let runtime = tokio::runtime::Runtime::new().unwrap();

    for i in 0..total {
        let files = if i < 10 {
            2
        } else if i < 20 {
            3
        } else {
            5
        };
        let pattern = i % 5;
        let dir = tempfile::tempdir().unwrap_or_else(|e| panic!("tempdir: {e}"));
        let root = dir.path().to_path_buf();
        registry.set_workspace_root(root.clone());
        setup_project(&root, files, pattern, i);

        // Estado inicial: el test debe fallar (la tarea mide algo).
        assert!(
            !run_tests(&root),
            "caso {i}: el proyecto inicial debe fallar antes del parche"
        );

        let touched = runtime.block_on(apply_pattern(&registry, &root, files, pattern, i));
        assert!(
            run_tests(&root),
            "caso {i}: los tests deben pasar tras aplicar patrón {pattern} ({files} archivos)"
        );
        let good_hashes = workspace_hashes(&root);

        let engine = ChangeEngine::new(root.clone(), Default::default()).expect("ChangeEngine");
        let good_cp = engine
            .create_checkpoint_from_disk(&touched, "post-apply")
            .expect("checkpoint post-apply");

        // Rollback de archivo creado: checkpoint previo a que exista.
        let pre_created = engine
            .create_checkpoint_from_disk(&[PathBuf::from("generated_bad.py")], "pre-created")
            .expect("checkpoint pre-created");
        runtime
            .block_on(call_tool(
                &registry,
                "write_file",
                json!({
                    "path": root.join("generated_bad.py"),
                    "content": "BAD = 999\n",
                }),
                &root,
            ))
            .unwrap();
        assert!(root.join("generated_bad.py").exists());
        engine
            .rollback_paths(&pre_created)
            .expect("rollback archivo creado");
        assert!(
            !root.join("generated_bad.py").exists(),
            "caso {i}: el rollback debe eliminar archivos creados"
        );

        // Cambio roto posterior al checkpoint bueno: debe romper tests.
        runtime
            .block_on(call_tool(
                &registry,
                "edit",
                json!({
                    "path": root.join("mod_0.py"),
                    "old_string": format!("VALUE = {}", (i + 10)),
                    "new_string": "VALUE = 999999",
                }),
                &root,
            ))
            .unwrap();
        assert!(
            !run_tests(&root),
            "caso {i}: el cambio roto debe hacer fallar los tests"
        );
        assert_ne!(
            workspace_hashes(&root),
            good_hashes,
            "caso {i}: el cambio roto debe alterar los hashes"
        );

        engine
            .rollback_paths(&good_cp)
            .expect("rollback al checkpoint bueno");
        assert_eq!(
            workspace_hashes(&root),
            good_hashes,
            "caso {i}: rollback debe restaurar SHA-256 exactos"
        );
        assert!(
            run_tests(&root),
            "caso {i}: tests deben volver a verde tras rollback"
        );
        passed += 1;
    }

    println!("multiarchivo n={total}: {passed}/{total} casos aplican, pasan tests y hacen rollback exacto");
    assert_eq!(passed, total, "30/30 casos deben pasar");
}
