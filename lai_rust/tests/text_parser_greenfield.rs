//! `parse_failure` vs `no_tool_call` del parser de texto de LAI sobre salidas
//! **reales** de greenfield. Regla 12/15/24.
//!
//! Fixture: `tests/fixtures/greenfield_2026-12-21.jsonl`, capturada el
//! 2026-12-21 con Ollama 0.32.14. 3 modelos × 10 tareas greenfield (crear
//! proyecto, refactor multi-fichero, endpoint, dockerfile, migración, tests).
//! `tools` incluidas (write_file/read_file/bash), `stream:false`.
//!
//! La distinción que importa (y que una versión anterior de este test
//! confundía):
//! - `no_tool_call`: el modelo respondió en prosa o vacío; no hay llamada que
//!   parsear. No es un fallo del parser.
//! - `parse_failure`: el texto **parece** una llamada (objeto JSON con
//!   `name`/`tool`/`arguments`) y el parser lo rechaza. Eso sí es del parser.
//!
//! `n` es pequeño: se reporta como cota de la regla de tres, no como tasa.

use lai::commands::parse_tool_calls_from_text;

const FIXTURE: &str = include_str!("fixtures/greenfield_2026-12-21.jsonl");

/// Heurística de "parece una llamada": hay un objeto JSON con una clave de
/// nombre de herramienta y una clave de argumentos. Deliberadamente laxa: si
/// el parser la rechaza, es un `parse_failure` atribuible al parser.
fn looks_like_call(content: &str) -> bool {
    let has_name = content.contains("\"name\"")
        || content.contains("\"tool\"")
        || content.contains("\"tool_name\"")
        || content.contains("\"function\"")
        || content.contains("<tool_call");
    let has_args = content.contains("\"arguments\"") || content.contains("\"args\"");
    has_name && has_args
}

#[test]
fn text_parser_on_real_greenfield_outputs() {
    let mut parsed = 0usize;
    let mut parse_failures: Vec<String> = Vec::new();
    let mut no_tool_call = 0usize;
    let mut native_cases = 0usize;
    let mut native_also_text = 0usize;

    for line in FIXTURE.lines().filter(|l| !l.trim().is_empty()) {
        let row: serde_json::Value = serde_json::from_str(line).expect("jsonl válido");
        let model = row["model"].as_str().unwrap_or("?").to_string();
        let content = row["content"].as_str().unwrap_or("");
        let has_native = row
            .get("tool_calls")
            .is_some_and(|v| v.as_array().is_some_and(|a| !a.is_empty()));

        let calls = parse_tool_calls_from_text(content);
        let looks = looks_like_call(content);

        if has_native {
            native_cases += 1;
            if !calls.is_empty() {
                native_also_text += 1;
            }
            continue;
        }

        if !calls.is_empty() {
            parsed += 1;
        } else if looks {
            let preview: String = content.chars().take(160).collect();
            parse_failures.push(format!("[{model}] {preview:?}"));
        } else {
            no_tool_call += 1;
        }
    }

    println!("texto parseado como llamada : {parsed}");
    println!(
        "texto que parece llamada pero el parser rechaza (parse_failure): {}",
        parse_failures.len()
    );
    println!("texto sin llamada (no_tool_call): {no_tool_call}");
    println!("tool_calls nativas: {native_cases} (de esas, {native_also_text} también parsean como texto)");
    for f in &parse_failures {
        println!("  PARSE_FAILURE: {f}");
    }

    let attempts = parsed + parse_failures.len();
    if attempts > 0 {
        let failures_n = parse_failures.len();
        let observed = failures_n as f64 / attempts as f64 * 100.0;
        let bound = if failures_n == 0 {
            3.0 / attempts as f64 * 100.0
        } else {
            observed
        };
        println!(
            "parse_failure: {failures_n}/{attempts} = {observed:.1} % \
             | cota superior (regla de tres, 95 %): {bound:.1} %"
        );
    }

    assert!(attempts > 0, "el fixture debe contener llamadas para medir");
    assert!(
        parse_failures.is_empty(),
        "el parser rechaza llamadas reales: {parse_failures:?}"
    );
}
