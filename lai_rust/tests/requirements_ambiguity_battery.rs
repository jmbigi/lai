//! Batería pre-registrada del lint determinista de requisitos (WP1, n=32).
//!
//! Referencia: `DOCS/PREREGISTRO_REQUISITOS_AMBIGUEDAD_2026-12-17.md`.
//! ISO/IEC/IEEE 29148:2018 exige requisitos no ambiguos y verificables.

use lai::planner::{analyze_requirement_text, Spec};

const AMBIGUOUS: [&str; 16] = [
    "Mejorar el rendimiento del proyecto.",
    "Optimizar el código para que sea más limpio y adecuado.",
    "Fix some issues in the app.",
    "Add a function to process data properly.",
    "Refactorizar el módulo para que sea más mantenible y escalable.",
    "Añadir una función en utils.py para procesar datos.",
    "Corregir el bug de autenticación.",
    "Create a better UI for settings.",
    "Update the docs maybe with examples etc.",
    "Implement something in main.py to make it faster.",
    "Improve error handling in api.py as needed.",
    "Ajustar el parser de forma adecuada.",
    "Implement a scalable solution for sessions TBD.",
    "Refactor the database layer to be clean and nice.",
    "Fix the login bug in auth.py.",
    "Add logging in server.py.",
];

const CLEAR: [&str; 16] = [
    "Add a function `slugify(text)` in `utils.py` that returns lowercase hyphen-separated words and raises ValueError on empty input.",
    "Fix `parse_token` in `src/parser.rs` so it returns None for empty input and an error for invalid UTF-8.",
    "Create `tests/test_suma.py` with a pytest test that asserts suma(2, 3) == 5 imported from `mod.py`.",
    "Refactor `load_config` in `config.py` to accept a Path and return a dict; existing tests must pass.",
    "Update `README.md` example command to `lai locate --query \"parser\" --json` and verify the output is valid JSON.",
    "Implement endpoint `/health` in `src/server.py` that returns HTTP 200 with `{\"status\":\"ok\"}`.",
    "Añadir `validar_email(cadena)` en `utils.py` que devuelva True si contiene '@' y False en caso contrario.",
    "Corregir `calcular_total` en `src/ventas.py` para que lance ValueError si hay números negativos y devuelva la suma en el resto de casos.",
    "Eliminar la función `legacy()` de `src/old.py` y actualizar `src/main.py` para no importarla; pytest debe pasar.",
    "Cambiar `MAX_RETRIES` en `config.py` de 3 a 5 y añadir un test en `tests/test_config.py` que compruebe el valor.",
    "Move `merge_intervals` from `a.py` to `b.py`, update importers in `c.py`, and keep `tests/test_merge.py` passing.",
    "Implement `reverse_words(s)` in `text_utils.py` so `reverse_words('hola mundo') == 'mundo hola'`.",
    "Add error handling to `fetch_user` in `api.py`: return None for HTTP 404 and raise TimeoutError after 5 seconds.",
    "Create `docs/guide.md` section 'Install' with the exact command `pip install .` and expected output line 'Successfully installed'.",
    "Update `src/lib.rs` to expose `pub fn greet(name: &str) -> String` returning `Hello, {name}!` and add a unit test asserting the output.",
    "Remove unused import `os` from `src/cli.py` and run `pytest` to confirm all tests pass.",
];

fn wilson(hits: usize, n: usize) -> (f64, f64) {
    let p = hits as f64 / n as f64;
    let z = 1.96_f64;
    let denom = 1.0 + z * z / n as f64;
    let center = (p + z * z / (2.0 * n as f64)) / denom;
    let margin = z * (p * (1.0 - p) / n as f64 + z * z / (4.0 * (n * n) as f64)).sqrt() / denom;
    (center - margin, center + margin)
}

#[test]
fn requirement_lint_meets_preregistered_thresholds_n32() {
    let true_positives = AMBIGUOUS
        .iter()
        .filter(|task| !analyze_requirement_text(task).is_empty())
        .count();
    let false_positives = CLEAR
        .iter()
        .filter(|task| !analyze_requirement_text(task).is_empty())
        .count();
    let true_negatives = CLEAR.len() - false_positives;
    let recall = true_positives as f64 / AMBIGUOUS.len() as f64;
    let fpr = false_positives as f64 / CLEAR.len() as f64;
    let accuracy =
        (true_positives + true_negatives) as f64 / (AMBIGUOUS.len() + CLEAR.len()) as f64;
    let (low, high) = wilson(true_positives, AMBIGUOUS.len());

    println!(
        "requisitos n=32: recall={recall:.3} ({true_positives}/16) IC95=[{low:.3},{high:.3}] \
         fpr={fpr:.3} ({false_positives}/16) accuracy={accuracy:.3}"
    );

    let missed: Vec<&str> = AMBIGUOUS
        .iter()
        .copied()
        .filter(|task| analyze_requirement_text(task).is_empty())
        .collect();
    let false_flagged: Vec<(&str, Vec<String>)> = CLEAR
        .iter()
        .filter_map(|task| {
            let warnings = analyze_requirement_text(task);
            if warnings.is_empty() {
                None
            } else {
                Some((*task, warnings.into_iter().map(|w| w.code).collect()))
            }
        })
        .collect();

    assert!(
        recall >= 0.85,
        "recall {recall:.3} < 0.85; no detectadas: {missed:?}"
    );
    assert!(
        fpr <= 0.10,
        "falsos positivos {fpr:.3} > 0.10: {false_flagged:?}"
    );
    assert!(accuracy >= 0.85, "exactitud {accuracy:.3} < 0.85");
    // El mecanismo debe poder fallar: si el analizador devolviera siempre vacío,
    // el recall sería 0 y el test anterior fallaría; comprobación explícita.
    assert!(!analyze_requirement_text(AMBIGUOUS[0]).is_empty());
}

#[test]
fn spec_markdown_shows_requirement_warnings_only_when_needed() {
    let ambiguous = Spec::new("Mejorar el código del proyecto.");
    let md = ambiguous.to_markdown();
    assert!(md.contains("## Requirements Warnings"), "{md}");
    assert!(md.contains("vago"), "{md}");

    let clear = Spec::new(
        "Fix `parse_token` in `src/parser.rs` so it returns None for empty input and raises ValueError for invalid input.",
    );
    let md_clear = clear.to_markdown();
    assert!(!md_clear.contains("## Requirements Warnings"), "{md_clear}");
}
