//! Tests del análisis documental determinista de requisitos (ISO/IEC/IEEE 29148;
//! Reglas 12, 15, 17, 18, 22). Complementa la batería n=32 y el corpus real n=42.

use lai::planner::{analyze_requirement_document, analyze_requirement_text};

fn codes(analysis: &lai::planner::RequirementDocumentAnalysis) -> Vec<String> {
    analysis.warnings.iter().map(|w| w.code.clone()).collect()
}

#[test]
fn document_extracts_statement_and_uses_criteria_and_traceability() {
    let doc = "\
---
id: REQ-999
titulo: Ejemplo
---

# REQ-999 — Ejemplo

## Contexto

Texto suelto de contexto que no es el enunciado normativo.

## Requisito

Añadir registro en la API.

## Criterios de aceptación

- [ ] Un test comprueba el estado 200.

## Trazabilidad

- `src/api.rs` — registro.
";
    let analysis = analyze_requirement_document(doc);
    assert_eq!(analysis.statement, "Añadir registro en la API.");
    assert!(analysis.has_acceptance_criteria);
    assert!(analysis.has_traceability);
    // Tarea de código sin objetivo/criterio EN EL ENUNCIADO, pero el documento
    // sí aporta objetivos rastreables y criterios: no debe marcar sin-*.
    assert!(
        codes(&analysis).is_empty(),
        "{codes:?}",
        codes = codes(&analysis)
    );
}

#[test]
fn document_without_criteria_or_traceability_still_warns() {
    let doc = "# X\n\n## Requisito\n\nAñadir registro en la API para usuarios.\n";
    let analysis = analyze_requirement_document(doc);
    assert!(!analysis.has_acceptance_criteria);
    assert!(!analysis.has_traceability);
    let cs = codes(&analysis);
    assert!(cs.iter().any(|c| c == "sin-objetivo"), "{cs:?}");
    assert!(cs.iter().any(|c| c == "sin-criterio"), "{cs:?}");
}

#[test]
fn placeholders_avoid_spanish_todo_and_template_req_xxx() {
    let text = "Todo requisito aprobado debe vivir en `.docs/requirements/REQ-XXX.md` y tener al menos una referencia REQ-XXX en el código o en un documento de implementación fuera del propio directorio de requisitos.";
    let warnings = analyze_requirement_text(text);
    assert!(
        warnings.iter().all(|w| w.code != "placeholder"),
        "{warnings:?}"
    );
}

#[test]
fn placeholders_require_exact_uppercase_markers() {
    let cases = [
        (
            "Implementar la sesión TODO en `src/auth.rs` y devolver 200 en el test.",
            "todo",
        ),
        (
            "Implementar la sesión TBD en `src/auth.rs` y devolver 200 en el test.",
            "tbd",
        ),
        (
            "Implementar la sesión FIXME en `src/auth.rs` y devolver 200 en el test.",
            "fixme",
        ),
        (
            "Implementar la sesión XXX en `src/auth.rs` y devolver 200 en el test.",
            "xxx",
        ),
        (
            "Implementar la sesión ??? en `src/auth.rs` y devolver 200 en el test.",
            "???",
        ),
    ];
    for (text, marker) in cases {
        let warnings = analyze_requirement_text(text);
        let placeholder = warnings.iter().find(|w| w.code == "placeholder");
        assert!(
            placeholder.is_some(),
            "sin placeholder para {text:?}: {warnings:?}"
        );
        assert!(
            placeholder.unwrap().message.contains(marker),
            "marcador {marker} ausente: {warnings:?}"
        );
    }
}

#[test]
fn description_heading_and_fallback_extraction() {
    let desc_doc = "\
# REQ-X — Ejemplo

## Descripción

El comando `lai verify` ejecuta la verificación.

## Criterios de aceptación

- [x] Devuelve PASS.
";
    let analysis = analyze_requirement_document(desc_doc);
    assert_eq!(
        analysis.statement,
        "El comando `lai verify` ejecuta la verificación."
    );
    assert!(analysis.has_acceptance_criteria);

    let plain = "# REQ-Y\n\nPrimer párrafo real del requisito.\n\nSegundo párrafo.\n";
    let analysis = analyze_requirement_document(plain);
    assert_eq!(analysis.statement, "Primer párrafo real del requisito.");
}

#[test]
fn objective_general_and_criteria_variants_and_implementation_references() {
    let doc = "\
# REQ-Z — Ejemplo

## Objetivo general

Medir la resolución de issues con modelos locales y criterios medibles.

## Criterios de aceptación de REQ-Z

- [ ] Campaña registrada n≥30.

## Referencias de implementación

- `lai_rust/src/commands.rs` — ejecución.
";
    let analysis = analyze_requirement_document(doc);
    assert_eq!(
        analysis.statement,
        "Medir la resolución de issues con modelos locales y criterios medibles."
    );
    assert!(analysis.has_acceptance_criteria);
    assert!(analysis.has_traceability);

    let moscow = "\
# REQ-W

## Requisito

El comando `lai mcp` expone herramientas locales.

## Criterios de aceptación (MoSCoW)

### Must Have
- Herramientas disponibles vía JSON-RPC.
";
    let analysis = analyze_requirement_document(moscow);
    assert!(analysis.has_acceptance_criteria);
    assert!(!analysis.has_traceability);
}

#[test]
fn deprecated_na_criteria_is_a_section_but_not_measurable() {
    let doc = "\
# REQ-D

## Requisito

Añadir registro en la API.

## Criterios de aceptación

N/A - Requisito deprecado.

## Trazabilidad

- `src/api.rs` — registro.
";
    let analysis = analyze_requirement_document(doc);
    // La sección existe y no está vacía (H2), pero «N/A - Requisito deprecado»
    // no aporta criterios medibles: sin-criterio no debe suprimirse.
    assert!(analysis.has_acceptance_criteria);
    assert!(analysis.has_traceability);
    let cs = codes(&analysis);
    assert!(cs.iter().any(|c| c == "sin-criterio"), "{cs:?}");
    assert!(cs.iter().all(|c| c != "sin-objetivo"), "{cs:?}");
}

#[test]
fn empty_document_warns_short() {
    let doc = "---\nid: REQ-1\n---\n# X\n\n## Requisito\n\n";
    let analysis = analyze_requirement_document(doc);
    let cs = codes(&analysis);
    assert_eq!(cs, vec!["vacio-corto".to_string()], "{cs:?}");
}

#[test]
fn mechanism_controls_can_warn_and_stay_quiet() {
    let ambiguous = analyze_requirement_text("Mejorar el rendimiento del proyecto.");
    assert!(ambiguous.iter().any(|w| w.code == "vago"), "{ambiguous:?}");
    let clear = analyze_requirement_text(
        "Fix `parse_token` in `src/parser.rs` so it returns None for empty input and raises ValueError for invalid input.",
    );
    assert!(clear.is_empty(), "{clear:?}");
    let todo_doc = analyze_requirement_document(
        "# X\n\n## Requisito\n\nAñadir TODO en `x.py` que devuelva 200 y pase el test.\n",
    );
    assert!(codes(&todo_doc).iter().any(|c| c == "placeholder"));
}
