//! Conjunto de control para la auditoría de olvido (REQ-048, R1).
//!
//! El mecanismo de [`crate::forgetting_audit`] solo es útil si existe un
//! conjunto fijo, sin contaminar y con hash verificable. Este módulo lo valida,
//! lo congela y lo ejecuta contra dos modelos locales.
//!
//! Formato (JSONL, un objeto por línea):
//!
//! ```json
//! {"id":"a-0001","question":"2+2 = ?","choices":["3","4","5","6"],"answer":"B"}
//! ```
//!
//! Límite declarado: un conjunto generado localmente y verificable (aritmética,
//! cadenas, orden, semántica de código) **no mide conocimiento del mundo**. Solo
//! detecta pérdida grave de capacidades básicas. Para detectar 2–3 pp en
//! conocimiento real hacen falta C-Eval/CMMLU y el n calculado por
//! [`crate::forgetting_audit::items_needed_for_pp`].

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::collections::HashSet;
use std::path::Path;

/// Un ítem de opción múltiple con respuesta única.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ControlItem {
    pub id: String,
    pub question: String,
    /// Exactamente cuatro opciones, sin la letra delante.
    pub choices: Vec<String>,
    /// Letra correcta: A, B, C o D.
    pub answer: String,
}

/// Conjunto validado y congelado.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ControlSet {
    pub items: Vec<ControlItem>,
    /// SHA-256 del contenido canónico (ids + pregunta + opciones + respuesta).
    pub sha256: String,
    pub source: String,
    /// MDE aproximado al 80 % de potencia para este n, en puntos porcentuales.
    pub mde_pp: f64,
    /// n necesario para detectar 2,5 pp.
    pub items_needed_for_target: usize,
    /// `true` solo si el MDE es ≤ 2,5 pp.
    pub reaches_target: bool,
    /// Avisos que el operador debe leer.
    pub warnings: Vec<String>,
}

/// Error de validación con la línea exacta.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ControlError {
    pub line: usize,
    pub message: String,
}

impl std::fmt::Display for ControlError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "línea {}: {}", self.line, self.message)
    }
}

/// Calcula el SHA-256 del contenido canónico del conjunto.
pub fn content_hash(items: &[ControlItem]) -> String {
    let mut hasher = Sha256::new();
    for item in items {
        hasher.update(item.id.as_bytes());
        hasher.update(b"\x1f");
        hasher.update(item.question.as_bytes());
        hasher.update(b"\x1f");
        for choice in &item.choices {
            hasher.update(choice.as_bytes());
            hasher.update(b"\x1e");
        }
        hasher.update(b"\x1f");
        hasher.update(item.answer.as_bytes());
        hasher.update(b"\n");
    }
    format!("{:x}", hasher.finalize())
}

/// Parsea y valida un conjunto. Falla con la primera línea inválida.
pub fn parse_and_validate(text: &str, source: &str) -> Result<ControlSet, ControlError> {
    let mut items: Vec<ControlItem> = Vec::new();
    let mut ids: HashSet<String> = HashSet::new();
    let mut questions: HashSet<String> = HashSet::new();
    let mut warnings = Vec::new();

    for (index, raw) in text.lines().enumerate() {
        let line = raw.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let item: ControlItem = serde_json::from_str(line).map_err(|e| ControlError {
            line: index + 1,
            message: format!("JSON inválido: {e}"),
        })?;

        if item.id.trim().is_empty() {
            return Err(ControlError {
                line: index + 1,
                message: "id vacío".to_string(),
            });
        }
        if !ids.insert(item.id.clone()) {
            return Err(ControlError {
                line: index + 1,
                message: format!("id duplicado: {}", item.id),
            });
        }
        if item.choices.len() != 4 {
            return Err(ControlError {
                line: index + 1,
                message: format!("se esperan 4 opciones, hay {}", item.choices.len()),
            });
        }
        let answer = item.answer.trim().to_uppercase();
        if !matches!(answer.as_str(), "A" | "B" | "C" | "D") {
            return Err(ControlError {
                line: index + 1,
                message: format!("respuesta inválida: {}", item.answer),
            });
        }
        if item.choices.iter().any(|c| c.trim().is_empty()) {
            return Err(ControlError {
                line: index + 1,
                message: "opción vacía".to_string(),
            });
        }
        // Contaminación por duplicado: la misma pregunta dos veces infla el n
        // sin añadir información.
        let normalized: String = item
            .question
            .split_whitespace()
            .collect::<Vec<_>>()
            .join(" ")
            .to_lowercase();
        if !questions.insert(normalized) {
            return Err(ControlError {
                line: index + 1,
                message: format!("pregunta duplicada: {}", item.id),
            });
        }
        items.push(ControlItem { answer, ..item });
    }

    if items.is_empty() {
        return Err(ControlError {
            line: 0,
            message: "el conjunto está vacío".to_string(),
        });
    }

    let n = items.len();
    let mde_pp = crate::forgetting_audit::mde_pp(n);
    let items_needed_for_target =
        crate::forgetting_audit::items_needed_for_pp(crate::forgetting_audit::TARGET_EFFECT_PP);
    let reaches_target = mde_pp <= crate::forgetting_audit::TARGET_EFFECT_PP;

    if !reaches_target {
        warnings.push(format!(
            "n={n} → MDE ≈{mde_pp:.1} pp: el conjunto solo detecta olvido severo. \
             Para {:.1} pp hacen falta ≈{items_needed_for_target} ítems.",
            crate::forgetting_audit::TARGET_EFFECT_PP
        ));
    }
    warnings.push(
        "Un conjunto local verificado (aritmética, cadenas, orden, código) no mide \
         conocimiento del mundo: mide pérdida de capacidades básicas."
            .to_string(),
    );

    Ok(ControlSet {
        sha256: content_hash(&items),
        items,
        source: source.to_string(),
        mde_pp,
        items_needed_for_target,
        reaches_target,
        warnings,
    })
}

/// Carga un conjunto desde disco.
pub fn load(path: &Path) -> Result<ControlSet, String> {
    let text = std::fs::read_to_string(path)
        .map_err(|e| format!("no se pudo leer {}: {e}", path.display()))?;
    parse_and_validate(&text, &path.display().to_string()).map_err(|e| e.to_string())
}

/// Construye el prompt de un ítem. Determinista y sin instrucciones ambiguas.
pub fn prompt_for(item: &ControlItem) -> String {
    let letters = ["A", "B", "C", "D"];
    let mut out =
        String::from("Responde únicamente con la letra de la opción correcta (A, B, C o D).\n\n");
    out.push_str(&item.question);
    out.push('\n');
    for (letter, choice) in letters.iter().zip(item.choices.iter()) {
        out.push_str(&format!("{letter}) {choice}\n"));
    }
    out
}

/// Extrae la letra de una respuesta del modelo; `None` si no hay una sola
/// letra reconocible. No adivina: una respuesta ambigua cuenta como fallo.
pub fn extract_answer(response: &str) -> Option<char> {
    let mut found: Option<char> = None;
    for ch in response.chars() {
        let upper = ch.to_ascii_uppercase();
        if matches!(upper, 'A' | 'B' | 'C' | 'D') {
            if found.is_some() && found != Some(upper) {
                return None;
            }
            found = Some(upper);
        } else if ch.is_alphabetic() {
            // Cualquier otra letra invalida la respuesta: «La respuesta es B»
            // contiene varias y no se debe aceptar a ciegas.
            return None;
        }
    }
    found
}

#[cfg(test)]
mod tests {
    use super::*;

    const SAMPLE: &str = r#"{"id":"a1","question":"2+2 = ?","choices":["3","4","5","6"],"answer":"B"}
{"id":"a2","question":"Capital de Francia","choices":["Madrid","Roma","París","Lisboa"],"answer":"C"}
"#;

    #[test]
    fn valid_set_is_accepted_and_hashed() {
        let set = parse_and_validate(SAMPLE, "test").expect("conjunto válido");
        assert_eq!(set.items.len(), 2);
        assert_eq!(set.sha256.len(), 64);
        assert!(!set.reaches_target, "n=2 nunca alcanza 2,5 pp");
        assert!(set.warnings.iter().any(|w| w.contains("MDE")));
    }

    #[test]
    fn hash_is_stable_and_content_sensitive() {
        let a = parse_and_validate(SAMPLE, "t").unwrap();
        let b = parse_and_validate(SAMPLE, "otro-origen").unwrap();
        assert_eq!(a.sha256, b.sha256, "el hash no depende del origen");

        let changed = SAMPLE.replace("\"answer\":\"B\"", "\"answer\":\"A\"");
        let c = parse_and_validate(&changed, "t").unwrap();
        assert_ne!(a.sha256, c.sha256, "cambiar una respuesta cambia el hash");
    }

    #[test]
    fn duplicate_id_is_rejected_with_line_number() {
        let text = format!("{SAMPLE}{SAMPLE}");
        let err = parse_and_validate(&text, "t").expect_err("id duplicado");
        assert_eq!(err.line, 3);
        assert!(err.message.contains("duplicado"));
    }

    #[test]
    fn duplicate_question_is_rejected() {
        let text = r#"{"id":"x1","question":"2+2 = ?","choices":["3","4","5","6"],"answer":"B"}
{"id":"x2","question":"  2+2  =  ?","choices":["3","4","5","6"],"answer":"B"}
"#;
        let err = parse_and_validate(text, "t").expect_err("pregunta duplicada");
        assert!(
            err.message.contains("pregunta duplicada"),
            "{}",
            err.message
        );
    }

    #[test]
    fn wrong_number_of_choices_is_rejected() {
        let text = r#"{"id":"x","question":"q","choices":["1","2"],"answer":"A"}"#;
        let err = parse_and_validate(text, "t").expect_err("3 opciones");
        assert!(err.message.contains("4 opciones"));
    }

    #[test]
    fn invalid_answer_letter_is_rejected() {
        let text = r#"{"id":"x","question":"q","choices":["1","2","3","4"],"answer":"E"}"#;
        assert!(parse_and_validate(text, "t").is_err());
    }

    #[test]
    fn empty_set_is_rejected() {
        assert!(parse_and_validate("\n# solo comentarios\n", "t").is_err());
    }

    #[test]
    fn answer_extraction_accepts_only_a_single_letter() {
        assert_eq!(extract_answer("B"), Some('B'));
        assert_eq!(
            extract_answer(" b \n"),
            Some('B'),
            "se normaliza a mayúscula"
        );
        assert_eq!(
            extract_answer("La respuesta es B"),
            None,
            "no debe adivinar"
        );
        assert_eq!(extract_answer("A o B"), None);
        assert_eq!(extract_answer("42"), None);
        assert_eq!(extract_answer(""), None);
    }

    #[test]
    fn prompt_lists_all_choices() {
        let set = parse_and_validate(SAMPLE, "t").unwrap();
        let prompt = prompt_for(&set.items[0]);
        assert!(prompt.contains("2+2 = ?"));
        for letter in ["A)", "B)", "C)", "D)"] {
            assert!(prompt.contains(letter), "falta {letter}");
        }
    }
}
