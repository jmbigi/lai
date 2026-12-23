//! Medición pre-registrada del lint de requisitos sobre las especificaciones
//! reales `.docs/requirements/REQ-*.md` (censo n=47).
//!
//! Referencias: `DOCS/PREREGISTRO_REQUISITOS_REALES_2026-12-19.md` (n=42),
//! `..._N46_2026-12-23.md` (n=46) y `..._N47_2026-12-23.md` (n=47).
//! Mide el análisis documental nuevo (`analyze_requirement_document`) y
//! registra los umbrales pre-registrados H1–H11. El resultado negativo previsto
//! para H9/H10 (umbral ≤4/42) se reporta explícitamente y no se ajusta de forma
//! post-hoc.

use lai::planner::{analyze_requirement_document, analyze_requirement_text};
use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

fn repo_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("crate dentro del repo")
        .to_path_buf()
}

fn req_files(dir: &Path) -> Vec<PathBuf> {
    let mut files: Vec<PathBuf> = fs::read_dir(dir)
        .unwrap_or_else(|e| panic!("no se pudo leer {}: {e}", dir.display()))
        .filter_map(|entry| entry.ok().map(|e| e.path()))
        .filter(|p| {
            let name = p.file_name().and_then(|n| n.to_str()).unwrap_or("");
            name.starts_with("REQ-") && name.ends_with(".md")
        })
        .collect();
    files.sort();
    files
}

fn warning_codes(warnings: &[lai::planner::RequirementWarning]) -> Vec<String> {
    warnings.iter().map(|w| w.code.clone()).collect()
}

#[test]
fn real_requirements_corpus_document_analysis_n47() {
    let dir = repo_root().join(".docs").join("requirements");
    let files = req_files(&dir);
    assert_eq!(files.len(), 47, "censo real REQ-*.md");

    let mut codes: BTreeMap<String, usize> = BTreeMap::new();
    let mut any = 0usize;
    let mut empty_stmt = 0usize;
    let mut with_criteria = 0usize;
    let mut with_trace = 0usize;
    let mut vague_docs: Vec<String> = Vec::new();

    for path in &files {
        let md = fs::read_to_string(path).unwrap();
        let analysis = analyze_requirement_document(&md);
        if analysis.statement.is_empty() {
            empty_stmt += 1;
        }
        if analysis.has_acceptance_criteria {
            with_criteria += 1;
        }
        if analysis.has_traceability {
            with_trace += 1;
        }
        if !analysis.warnings.is_empty() {
            any += 1;
            let names = warning_codes(&analysis.warnings);
            println!(
                "AFTER {}: [{}] stmt={:?}",
                path.file_name().unwrap().to_string_lossy(),
                names.join(","),
                analysis.statement.chars().take(90).collect::<String>()
            );
            for w in &analysis.warnings {
                *codes.entry(w.code.clone()).or_default() += 1;
            }
            if names.iter().any(|c| c == "vago") {
                vague_docs.push(path.file_name().unwrap().to_string_lossy().to_string());
            }
        }
    }

    println!(
        "AFTER resumen n={} empty_stmt={} criteria={} trace={} any_warning={} codes={:?} vague_docs={:?}",
        files.len(),
        empty_stmt,
        with_criteria,
        with_trace,
        any,
        codes,
        vague_docs
    );

    let placeholder = *codes.get("placeholder").unwrap_or(&0);
    let short = *codes.get("vacio-corto").unwrap_or(&0);
    let structural =
        *codes.get("sin-objetivo").unwrap_or(&0) + *codes.get("sin-criterio").unwrap_or(&0);
    let vague = *codes.get("vago").unwrap_or(&0);

    // H1–H3: extracción y detección documental.
    assert_eq!(empty_stmt, 0, "H1: enunciados vacíos={empty_stmt}");
    assert!(
        with_criteria >= 45,
        "H2: criterios detectados={with_criteria}/47"
    );
    assert!(
        with_trace >= 45,
        "H3: trazabilidad/referencias detectadas={with_trace}/47"
    );
    // H5–H6: falsos positivos estructurales corregidos.
    assert_eq!(placeholder, 0, "H5: placeholders FP={placeholder}");
    assert_eq!(short, 0, "H6: vacio-corto={short}");
    // H8: supresión documental de sin-objetivo/sin-criterio.
    assert_eq!(structural, 0, "H8: sin-objetivo+sin-criterio={structural}");
    // H9/H10: el umbral absoluto se mantiene en 5 para no relajar el 10 % del
    // pre-registro original. 5/47 (10,6 %) es negativo documentado; este test
    // solo evita regresiones respecto a 5.
    println!(
        "H9/H10 pre-registrado (<=5/47): observado {vague}/47 → {}; H10 any_warning={any}/47",
        if vague <= 4 {
            "CUMPLE"
        } else {
            "NO CUMPLE — negativo documentado"
        }
    );
    assert!(vague <= 5, "regresión de vago: {vague}/47 > 5/47 observado");
    assert_eq!(any, vague, "solo deben quedar avisos vago; codes={codes:?}");

    // H11: controles de mecanismo (el analizador no puede ser siempre vacío).
    let ambiguous = analyze_requirement_text("Mejorar el rendimiento del proyecto.");
    assert!(ambiguous.iter().any(|w| w.code == "vago"), "{ambiguous:?}");
    let clear = analyze_requirement_text(
        "Fix `parse_token` in `src/parser.rs` so it returns None for empty input and raises ValueError for invalid input.",
    );
    assert!(clear.is_empty(), "{clear:?}");
    let todo_doc = analyze_requirement_document(
        "# X\n\n## Requisito\n\nAñadir TODO en `x.py` que devuelva 200 y pase el test.\n",
    );
    assert!(warning_codes(&todo_doc.warnings)
        .iter()
        .any(|c| c == "placeholder"));
    let no_context = analyze_requirement_document(
        "# X\n\n## Requisito\n\nAñadir registro en la API para usuarios.\n",
    );
    let no_context_codes = warning_codes(&no_context.warnings);
    assert!(
        no_context_codes.iter().any(|c| c == "sin-objetivo"),
        "{no_context_codes:?}"
    );
    assert!(
        no_context_codes.iter().any(|c| c == "sin-criterio"),
        "{no_context_codes:?}"
    );
}
