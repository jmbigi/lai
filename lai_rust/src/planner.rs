//! planner.rs - DAG-based planner with SPEC.md generation (v5.0)
//! Principles: Determinism, Verification scope explicit, SPEC.md immutable after approval
//! REQ-041: Planificación DAG y ejecución estructurada

use crate::hierarchy::{Hierarchy, HierarchyPolicy};
use crate::routing::{
    ModelProfile, ModelRegistry, RiskLevel, RouteRequest, RoutingPolicy, TaskClass, TaskConstraint,
};
use crate::telemetry::{end_task_span, task_span};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::fs;
use std::path::Path;
use std::time::Instant;
use uuid::Uuid;

#[derive(clap::Subcommand, Debug, Clone, Serialize, Deserialize)]
pub enum PlanCommands {
    /// Generate plan from task
    Generate {
        #[arg(help = "Task description")]
        task: String,
        #[arg(
            long,
            default_value = "hybrid",
            help = "Planner mode: deterministic (no LLM decomposition), hybrid (default), or llm (full LLM planning)"
        )]
        planner: String,
        #[arg(
            long,
            help = "Budget de iteraciones para la fase de planificación (separado de la reparación)"
        )]
        plan_budget: Option<u32>,
        #[arg(
            long,
            help = "Budget de iteraciones para la fase de reparación (separado de la planificación)"
        )]
        repair_budget: Option<u32>,
    },
    /// Show SPEC.md
    Show {
        #[arg(help = "Plan ID")]
        id: String,
    },
    /// Execute plan
    Execute {
        #[arg(help = "Plan ID")]
        id: String,
        #[arg(long, default_value = "50", help = "Maximum steps to execute")]
        max_iterations: u32,
        #[arg(long, help = "Run verification after each successful step")]
        verify: bool,
        #[arg(
            long,
            help = "Auto-decompose Required/DepthLimit nodes before executing"
        )]
        decompose: bool,
        #[arg(
            long,
            visible_alias = "plan-only",
            help = "Show profile, budget and tools, then exit without inference or writes"
        )]
        dry_run: bool,
        #[arg(
            long,
            help = "Hard limit of total tokens for the session (default: LAI_SESSION_MAX_TOKENS or 1_000_000)"
        )]
        max_tokens: Option<u64>,
        #[arg(
            long,
            help = "Hard limit of total wall-clock seconds for the session (default: LAI_SESSION_MAX_SECS or 1800)"
        )]
        max_seconds: Option<u64>,
        #[arg(
            long,
            default_value = "hybrid",
            help = "Planner mode: deterministic (no LLM decomposition), hybrid (default), or llm (full LLM planning)"
        )]
        planner: String,
        #[arg(
            long,
            help = "Budget de iteraciones para la fase de planificación (separado de la reparación)"
        )]
        plan_budget: Option<u32>,
        #[arg(
            long,
            help = "Budget de iteraciones para la fase de reparación (separado de la planificación)"
        )]
        repair_budget: Option<u32>,
    },
    /// Decompose Required/DepthLimit nodes into executable steps
    Decompose {
        #[arg(help = "Plan ID")]
        id: String,
        #[arg(long, help = "Model to use for decomposition")]
        model: Option<String>,
        #[arg(long, default_value = "3", help = "Maximum depth")]
        max_depth: u32,
        #[arg(long, default_value = "5", help = "Maximum children per node")]
        max_children: u32,
        #[arg(long, default_value = "50", help = "Maximum total nodes")]
        max_nodes: u32,
        #[arg(long, default_value = "50000", help = "Token budget")]
        token_budget: u32,
        #[arg(long, default_value = "1800", help = "Time budget in seconds")]
        time_budget: u64,
    },
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Hash)]
pub enum VerificationLevel {
    Syntax = 1,
    Lint = 2,
    TypeCheck = 3,
    UnitTests = 4,
    IntegrationTests = 5,
    RegressionTests = 6,
    SecurityScan = 7,
    Performance = 8,
    /// Semantic validation: runs the specific test that was failing before the fix
    /// This is crucial for SWE quality - verifies the fix actually solves the bug
    SemanticValidation = 9,
    /// Formal verification of touched artifacts (Dafny/Z3/TLC). Fail-closed if
    /// the artifact exists and the verifier is missing or fails.
    Formal = 10,
    /// Model kind availability: checks that requested model kinds (e.g. SSM/Mamba)
    /// have local evidence/runtime support; flags unsupported models.
    ModelKind = 11,
}

impl VerificationLevel {
    pub fn from_u32(n: u32) -> Option<Self> {
        match n {
            1 => Some(VerificationLevel::Syntax),
            2 => Some(VerificationLevel::Lint),
            3 => Some(VerificationLevel::TypeCheck),
            4 => Some(VerificationLevel::UnitTests),
            5 => Some(VerificationLevel::IntegrationTests),
            6 => Some(VerificationLevel::RegressionTests),
            7 => Some(VerificationLevel::SecurityScan),
            8 => Some(VerificationLevel::Performance),
            9 => Some(VerificationLevel::SemanticValidation),
            10 => Some(VerificationLevel::Formal),
            11 => Some(VerificationLevel::ModelKind),
            _ => None,
        }
    }

    pub fn as_u32(&self) -> u32 {
        *self as u32
    }

    pub fn name(&self) -> &'static str {
        match self {
            VerificationLevel::Syntax => "syntax",
            VerificationLevel::Lint => "lint",
            VerificationLevel::TypeCheck => "type_check",
            VerificationLevel::UnitTests => "unit_tests",
            VerificationLevel::IntegrationTests => "integration_tests",
            VerificationLevel::RegressionTests => "regression_tests",
            VerificationLevel::SecurityScan => "security_scan",
            VerificationLevel::Performance => "performance",
            VerificationLevel::SemanticValidation => "semantic_validation",
            VerificationLevel::Formal => "formal",
            VerificationLevel::ModelKind => "model_kind",
        }
    }

    pub fn description(&self) -> &'static str {
        match self {
            VerificationLevel::Syntax => "Syntax validation (compile/parse)",
            VerificationLevel::Lint => "Static analysis (linting, formatting)",
            VerificationLevel::TypeCheck => "Type checking (mypy, rustc --emit=metadata)",
            VerificationLevel::UnitTests => "Unit test execution",
            VerificationLevel::IntegrationTests => "Integration test execution",
            VerificationLevel::RegressionTests => "Regression test suite",
            VerificationLevel::SecurityScan => "Security scanning (bandit, cargo audit)",
            VerificationLevel::Performance => "Performance benchmarks",
            VerificationLevel::SemanticValidation => "Semantic validation: runs the specific failing test to verify the fix actually resolves the bug",
            VerificationLevel::Formal => "Formal verification of touched artifacts (.dfy/.smt2/.tla) with Dafny/Z3/TLC (fail-closed)",
            VerificationLevel::ModelKind => "Local model-kind/runtime support and evidence check (experimental; no external model verifier yet)",
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct VerificationScope {
    pub in_scope: Vec<VerificationLevel>,
    pub out_of_scope: Vec<VerificationLevel>,
    pub rationale: String,
}

impl Default for VerificationScope {
    fn default() -> Self {
        Self {
            in_scope: vec![
                VerificationLevel::Syntax,
                VerificationLevel::Lint,
                VerificationLevel::TypeCheck,
                VerificationLevel::UnitTests,
            ],
            out_of_scope: vec![
                VerificationLevel::IntegrationTests,
                VerificationLevel::RegressionTests,
                VerificationLevel::SecurityScan,
                VerificationLevel::Performance,
            ],
            rationale: "Default scope covers basic correctness verification".to_string(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PlanStep {
    pub id: String,
    pub name: String,
    pub description: String,
    pub tool: Option<String>,
    pub arguments: serde_json::Value,
    pub depends_on: Vec<String>,
    pub verification_scope: VerificationScope,
    pub estimated_tokens: u32,
    pub risk_level: String,
    /// Casos de aceptación ejecutables de ESTE paso (`expr == esperado`).
    ///
    /// Si está vacío, el paso solo se somete a la verificación estática. Con
    /// casos, el paso no se considera completado hasta que pasan: es lo que
    /// convierte un plan en una cadena de sub-objetivos verificables en vez de
    /// una sola promesa al final.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub contract: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Plan {
    pub id: String,
    pub task_description: String,
    pub created_at: String,
    pub updated_at: String,
    pub steps: Vec<PlanStep>,
    pub verification_scope: VerificationScope,
    pub total_estimated_tokens: u32,
    pub status: PlanStatus,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub enum PlanStatus {
    Draft,
    Approved,
    Executing,
    Completed,
    Failed,
    Blocked,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Spec {
    pub id: String,
    pub version: u32,
    pub task_description: String,
    pub acceptance_criteria: Vec<String>,
    pub verification_scope: VerificationScope,
    pub constraints: Vec<String>,
    pub assumptions: Vec<String>,
    pub created_at: String,
    pub approved_at: Option<String>,
    pub approved_by: Option<String>,
    pub plan_id: Option<String>,
}

/// Aviso determinista sobre la calidad de un requisito (Regla 17/ISO 29148).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RequirementWarning {
    pub code: String,
    pub message: String,
}

impl RequirementWarning {
    fn new(code: &str, message: &str) -> Self {
        Self {
            code: code.to_string(),
            message: message.to_string(),
        }
    }
}

fn normalize_requirement_text(text: &str) -> String {
    text.to_lowercase()
        .chars()
        .map(|c| match c {
            'á' | 'à' | 'ä' | 'â' => 'a',
            'é' | 'è' | 'ë' | 'ê' => 'e',
            'í' | 'ì' | 'ï' | 'î' => 'i',
            'ó' | 'ò' | 'ö' | 'ô' => 'o',
            'ú' | 'ù' | 'ü' | 'û' => 'u',
            'ñ' => 'n',
            other => other,
        })
        .collect()
}

fn contains_term(haystack: &str, term: &str) -> bool {
    let mut start = 0;
    while let Some(pos) = haystack[start..].find(term) {
        let abs = start + pos;
        let before = haystack[..abs].chars().next_back();
        let after = haystack[abs + term.len()..].chars().next();
        let before_ok = before.map(|c| !c.is_alphanumeric()).unwrap_or(true);
        let after_ok = after.map(|c| !c.is_alphanumeric()).unwrap_or(true);
        if before_ok && after_ok {
            return true;
        }
        start = abs + term.len().max(1);
    }
    false
}

const VAGUE_TERMS: &[&str] = &[
    "mejorar",
    "mejora",
    "mejor",
    "optimizar",
    "optimiza",
    "adecuado",
    "adecuada",
    "apropiado",
    "apropiada",
    "rapido",
    "rapida",
    "rapidamente",
    "bueno",
    "buena",
    "varios",
    "varias",
    "algunos",
    "algunas",
    "algo",
    "etc",
    "etcetera",
    "quizas",
    "mantenible",
    "robusto",
    "robusta",
    "escalable",
    "moderno",
    "moderna",
    "improve",
    "improvement",
    "better",
    "optimize",
    "appropriate",
    "adequate",
    "some",
    "something",
    "various",
    "maybe",
    "perhaps",
    "nice",
    "good",
    "reasonable",
    "properly",
    "proper",
    "clean",
    "cleaner",
    "elegant",
    "as needed",
    "if needed",
    "and so on",
];

const CODE_TASK_VERBS: &[&str] = &[
    "add",
    "implement",
    "create",
    "fix",
    "refactor",
    "update",
    "modify",
    "edit",
    "change",
    "remove",
    "rename",
    "move",
    "write",
    "build",
    "anadir",
    "implementar",
    "crear",
    "corregir",
    "arreglar",
    "refactorizar",
    "actualizar",
    "modificar",
    "editar",
    "cambiar",
    "eliminar",
    "renombrar",
    "mover",
    "escribir",
    "generar",
];

const VERIFIABLE_TERMS: &[&str] = &[
    "test",
    "tests",
    "pytest",
    "cargo test",
    "assert",
    "should",
    "must",
    "return",
    "returns",
    "raise",
    "raises",
    "exit",
    "status",
    "expected",
    "example",
    "debe",
    "devuelve",
    "devuelva",
    "devuelven",
    "retorna",
    "retorne",
    "lanza",
    "lance",
    "ejemplo",
    "acceptance",
    "criterio",
    "output",
    "resultado",
    "http",
    "json",
    "comprueba",
    "compruebe",
];

const REQ_SOURCE_EXTENSIONS: &[&str] = &[
    "py", "rs", "js", "ts", "tsx", "jsx", "go", "java", "kt", "c", "h", "cpp", "rb", "php", "md",
    "json", "yaml", "yml", "toml", "txt", "sh", "sql", "html", "css",
];

fn has_code_target(task: &str) -> bool {
    if task.contains('`') {
        return true;
    }
    if task.contains("()")
        || task.contains("def ")
        || task.contains("class ")
        || task.contains("fn ")
    {
        return true;
    }
    for raw in task.split_whitespace() {
        let token = raw.trim_matches(|c: char| {
            matches!(
                c,
                ',' | '.' | ':' | ';' | ')' | '(' | '"' | '\'' | '[' | ']' | '{' | '}'
            )
        });
        if token.is_empty() {
            continue;
        }
        if token.contains('/') || token.contains('\\') {
            return true;
        }
        if let Some((stem, ext)) = token.rsplit_once('.') {
            if !stem.is_empty()
                && REQ_SOURCE_EXTENSIONS.contains(&ext.to_ascii_lowercase().as_str())
            {
                return true;
            }
        }
        if token.contains('_')
            && token.chars().any(|c| c.is_alphabetic())
            && token.chars().all(|c| c.is_alphanumeric() || c == '_')
        {
            return true;
        }
        let mut chars = token.chars();
        if let Some(first) = chars.next() {
            if first.is_lowercase() && token.len() >= 4 && token.chars().any(|c| c.is_uppercase()) {
                return true;
            }
        }
    }
    false
}

fn has_verifiable_detail(task: &str, normalized: &str) -> bool {
    if task.chars().any(|c| c.is_ascii_digit()) {
        return true;
    }
    if task.contains("==") || task.contains("->") || task.contains("=>") || task.contains('`') {
        return true;
    }
    VERIFIABLE_TERMS
        .iter()
        .any(|term| contains_term(normalized, term))
}

/// Resultado del análisis de un documento de requisito estructurado.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RequirementDocumentAnalysis {
    pub statement: String,
    pub has_acceptance_criteria: bool,
    pub has_traceability: bool,
    pub warnings: Vec<RequirementWarning>,
}

fn flush_placeholder_token(token: &str, markers: &mut Vec<&'static str>) {
    let trimmed = token.trim_matches('-');
    let code = match trimmed {
        "TODO" => "todo",
        "TBD" | "tbd" => "tbd",
        "FIXME" | "fixme" => "fixme",
        "XXX" => "xxx",
        _ => return,
    };
    if !markers.contains(&code) {
        markers.push(code);
    }
}

/// Detecta marcadores placeholder por token exacto, evitando falsos positivos
/// reales en español («Todo requisito…») y en convenciones de nombre
/// (`REQ-XXX.md`).
fn find_placeholders(original: &str) -> Vec<&'static str> {
    let mut markers: Vec<&'static str> = Vec::new();
    let mut token = String::new();
    for ch in original.chars() {
        if ch.is_alphanumeric() || ch == '_' || ch == '-' {
            token.push(ch);
        } else {
            flush_placeholder_token(&token, &mut markers);
            token.clear();
        }
    }
    flush_placeholder_token(&token, &mut markers);
    if original.contains("???") && !markers.contains(&"???") {
        markers.push("???");
    }
    markers
}

fn strip_yaml_frontmatter(markdown: &str) -> &str {
    if let Some(rest) = markdown.strip_prefix("---\n") {
        if let Some(pos) = rest.find("\n---\n") {
            return &rest[pos + 5..];
        }
    }
    markdown
}

fn collapse_whitespace(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

fn markdown_sections(body: &str) -> (Vec<String>, Vec<(String, String)>) {
    let mut preamble: Vec<String> = Vec::new();
    let mut sections: Vec<(String, String)> = Vec::new();
    let mut current: Option<(String, Vec<String>)> = None;
    for line in body.lines() {
        let trimmed = line.trim();
        if let Some(rest) = trimmed.strip_prefix("## ") {
            if let Some((name, lines)) = current.take() {
                sections.push((name, lines.join("\n")));
            }
            current = Some((rest.trim().to_string(), Vec::new()));
            continue;
        }
        if let Some((_, lines)) = current.as_mut() {
            lines.push(line.to_string());
        } else {
            preamble.push(line.to_string());
        }
    }
    if let Some((name, lines)) = current.take() {
        sections.push((name, lines.join("\n")));
    }
    (preamble, sections)
}

const STATEMENT_SECTION_PRIORITY: [&str; 7] = [
    "requisito",
    "requerimiento",
    "requirement",
    "descripcion",
    "description",
    "objetivo general",
    "objetivo",
];

fn heading_matches(heading: &str, key: &str) -> bool {
    let normalized = normalize_requirement_text(heading);
    let normalized = normalized.trim().trim_end_matches(':').trim();
    normalized == key || normalized.starts_with(&format!("{key} "))
}

fn extract_requirement_statement_from_sections(
    preamble: &[String],
    sections: &[(String, String)],
) -> String {
    for key in STATEMENT_SECTION_PRIORITY {
        if let Some((_, text)) = sections
            .iter()
            .find(|(heading, text)| heading_matches(heading, key) && !text.trim().is_empty())
        {
            return collapse_whitespace(text);
        }
    }
    let mut paragraph: Vec<&str> = Vec::new();
    for raw in preamble {
        let line = raw.trim();
        if line.starts_with('#') {
            continue;
        }
        if line.is_empty() {
            if !paragraph.is_empty() {
                break;
            }
            continue;
        }
        paragraph.push(line);
    }
    if paragraph.is_empty() {
        if let Some((_, text)) = sections.iter().find(|(_, text)| !text.trim().is_empty()) {
            return collapse_whitespace(text);
        }
    }
    collapse_whitespace(&paragraph.join(" "))
}

fn section_has_list_item(body: &str) -> bool {
    body.lines().map(str::trim).any(|line| {
        if line.is_empty() || line.starts_with('#') {
            return false;
        }
        line.starts_with('-')
            || line.starts_with('*')
            || line
                .chars()
                .next()
                .map(|c| c.is_ascii_digit())
                .unwrap_or(false)
    })
}

fn is_criteria_heading(heading: &str) -> bool {
    let normalized = normalize_requirement_text(heading);
    let normalized = normalized.trim();
    normalized.contains("criterios de aceptacion")
        || normalized.contains("criterio de aceptacion")
        || normalized.contains("acceptance criteria")
        || normalized.starts_with("criterios")
}

fn has_acceptance_criteria_section(sections: &[(String, String)]) -> bool {
    sections
        .iter()
        .any(|(heading, body)| is_criteria_heading(heading) && !body.trim().is_empty())
}

fn has_measurable_acceptance_criteria(sections: &[(String, String)]) -> bool {
    sections
        .iter()
        .any(|(heading, body)| is_criteria_heading(heading) && section_has_list_item(body))
}

fn has_traceability_section(sections: &[(String, String)]) -> bool {
    sections.iter().any(|(heading, body)| {
        let normalized = normalize_requirement_text(heading);
        let normalized = normalized.trim();
        let heading_ok = normalized.contains("trazabilidad")
            || normalized.contains("traceability")
            || normalized.contains("referencias de implementacion")
            || normalized.contains("implementation reference");
        heading_ok && !body.trim().is_empty() && has_code_target(body)
    })
}

fn analyze_requirement_text_internal(
    task: &str,
    document_has_criteria: bool,
    document_has_target: bool,
) -> Vec<RequirementWarning> {
    let trimmed = task.trim();
    let normalized = normalize_requirement_text(trimmed);
    let words = trimmed.split_whitespace().count();
    if trimmed.is_empty() || trimmed.chars().count() < 15 || words < 3 {
        return vec![RequirementWarning::new(
            "vacio-corto",
            "El requisito está vacío o es demasiado corto para ser verificable.",
        )];
    }

    let mut warnings = Vec::new();
    let placeholders = find_placeholders(trimmed);
    if !placeholders.is_empty() {
        warnings.push(RequirementWarning::new(
            "placeholder",
            &format!(
                "Contiene placeholder(s) sin resolver: {}.",
                placeholders.join(", ")
            ),
        ));
    }

    let vague: Vec<&str> = VAGUE_TERMS
        .iter()
        .copied()
        .filter(|term| contains_term(&normalized, term))
        .collect();
    if !vague.is_empty() {
        warnings.push(RequirementWarning::new(
            "vago",
            &format!(
                "Usa términos vagos sin criterio medible: {}.",
                vague.join(", ")
            ),
        ));
    }

    let is_code_task = CODE_TASK_VERBS
        .iter()
        .any(|verb| contains_term(&normalized, verb));
    if is_code_task {
        if !document_has_target && !has_code_target(trimmed) {
            warnings.push(RequirementWarning::new(
                "sin-objetivo",
                "Tarea de código sin archivo ni símbolo objetivo identificable.",
            ));
        }
        if !document_has_criteria && !has_verifiable_detail(trimmed, &normalized) {
            warnings.push(RequirementWarning::new(
                "sin-criterio",
                "No indica criterio de aceptación, ejemplo ni resultado esperado verificable.",
            ));
        }
    }

    warnings
}

/// Analiza un enunciado de requisito en busca de ambigüedad determinista.
///
/// No comprende semántica: marca señales léxicas observables (texto vacío,
/// términos vagos, placeholders, falta de archivo/símbolo objetivo en una
/// tarea de código y falta de criterio verificable). Referencia: ISO/IEC/IEEE
/// 29148:2018 (requisitos no ambiguos y verificables).
pub fn analyze_requirement_text(task: &str) -> Vec<RequirementWarning> {
    analyze_requirement_text_internal(task, false, false)
}

/// Analiza un documento de requisito estructurado (frontmatter + secciones `##`).
///
/// Extrae el enunciado normativo (`Requisito` > `Descripción` >
/// `Objetivo general`, o primer párrafo tras el H1), detecta secciones de
/// criterios de aceptación y trazabilidad/referencias de implementación, y usa
/// esa evidencia documental para no marcar `sin-criterio`/`sin-objetivo`
/// cuando el documento sí aporta criterios u objetivos rastreables.
pub fn analyze_requirement_document(markdown: &str) -> RequirementDocumentAnalysis {
    let cleaned = markdown.replace("\r\n", "\n");
    let body = strip_yaml_frontmatter(&cleaned);
    let (preamble, sections) = markdown_sections(body);
    let statement = extract_requirement_statement_from_sections(&preamble, &sections);
    let has_acceptance_criteria = has_acceptance_criteria_section(&sections);
    let has_measurable_criteria = has_measurable_acceptance_criteria(&sections);
    let has_traceability = has_traceability_section(&sections);
    let warnings =
        analyze_requirement_text_internal(&statement, has_measurable_criteria, has_traceability);
    RequirementDocumentAnalysis {
        statement,
        has_acceptance_criteria,
        has_traceability,
        warnings,
    }
}

impl Spec {
    pub fn new(task_description: &str) -> Self {
        Self {
            id: Uuid::new_v4().to_string(),
            version: 1,
            task_description: task_description.to_string(),
            acceptance_criteria: Vec::new(),
            verification_scope: VerificationScope::default(),
            constraints: Vec::new(),
            assumptions: Vec::new(),
            created_at: chrono::Utc::now().to_rfc3339(),
            approved_at: None,
            approved_by: None,
            plan_id: None,
        }
    }

    pub fn to_markdown(&self) -> String {
        let mut md = String::new();
        md.push_str(&format!("# SPEC: {}\n\n", self.task_description));
        md.push_str(&format!("**ID**: {}\n", self.id));
        md.push_str(&format!("**Version**: {}\n", self.version));
        md.push_str(&format!("**Created**: {}\n", self.created_at));
        if let Some(approved_at) = &self.approved_at {
            md.push_str(&format!(
                "**Approved**: {} by {}\n",
                approved_at,
                self.approved_by.as_deref().unwrap_or("unknown")
            ));
        }
        md.push('\n');

        md.push_str("## Acceptance Criteria\n\n");
        if self.acceptance_criteria.is_empty() {
            md.push_str("*None specified*\n\n");
        } else {
            for (i, criterion) in self.acceptance_criteria.iter().enumerate() {
                md.push_str(&format!("{}. {}\n", i + 1, criterion));
            }
            md.push('\n');
        }

        let requirement_warnings = self.requirement_warnings();
        if !requirement_warnings.is_empty() {
            md.push_str("## Requirements Warnings\n\n");
            for warning in &requirement_warnings {
                md.push_str(&format!("- **{}**: {}\n", warning.code, warning.message));
            }
            md.push('\n');
        }

        md.push_str("## Verification Scope\n\n");
        md.push_str("### In Scope\n\n");
        for level in &self.verification_scope.in_scope {
            md.push_str(&format!(
                "- **Level {} - {}**: {}\n",
                level.as_u32(),
                level.name(),
                level.description()
            ));
        }
        md.push_str("\n### Out of Scope\n\n");
        for level in &self.verification_scope.out_of_scope {
            md.push_str(&format!(
                "- **Level {} - {}**: {}\n",
                level.as_u32(),
                level.name(),
                level.description()
            ));
        }
        md.push_str(&format!(
            "\n**Rationale**: {}\n\n",
            self.verification_scope.rationale
        ));

        if !self.constraints.is_empty() {
            md.push_str("## Constraints\n\n");
            for constraint in &self.constraints {
                md.push_str(&format!("- {}\n", constraint));
            }
            md.push('\n');
        }

        if !self.assumptions.is_empty() {
            md.push_str("## Assumptions\n\n");
            for assumption in &self.assumptions {
                md.push_str(&format!("- {}\n", assumption));
            }
            md.push('\n');
        }

        md.push_str("---\n");
        md.push_str("*This SPEC is immutable after approval. Any changes require human review.*\n");

        md
    }

    pub fn save(&self, path: &Path) -> std::io::Result<()> {
        fs::write(path, self.to_markdown())
    }

    /// Avisos deterministas de ambigüedad del requisito (REQ-054, cat. 2).
    pub fn requirement_warnings(&self) -> Vec<RequirementWarning> {
        analyze_requirement_text(&self.task_description)
    }
}

/// Extrae el objeto JSON de una respuesta de LLM.
///
/// Los modelos pequeños no siempre respetan «solo JSON»: añaden bloques
/// markdown o texto alrededor. `serde_json::from_str` sobre la respuesta
/// completa falla aunque el JSON sea válido dentro de un fence. Esta función
/// quita los bloques ```json ... ```, recorta desde el primer `{` hasta el
/// último `}` y parsea; si falla, el error incluye el inicio de la respuesta
/// para poder diagnosticar sin volcar la salida entera.
pub(crate) fn extract_json_object(response: &str) -> Result<serde_json::Value, String> {
    let mut candidate = response.trim().to_string();
    if let Some(start) = candidate.find("```") {
        let after = &candidate[start + 3..];
        let after = after.strip_prefix("json").unwrap_or(after);
        if let Some(end) = after.find("```") {
            candidate = after[..end].trim().to_string();
        }
    }
    let first = candidate.find('{');
    let last = candidate.rfind('}');
    let slice = match (first, last) {
        (Some(a), Some(b)) if b > a => &candidate[a..=b],
        _ => candidate.as_str(),
    };
    serde_json::from_str(slice).map_err(|e| {
        let preview: String = response.chars().take(160).collect();
        format!("respuesta no es JSON ({e}); inicio: {preview:?}")
    })
}

/// Normaliza un paso propuesto por el LLM contra el registro real de
/// herramientas.
///
/// El modelo no es una fuente de verdad sobre la interfaz: en una corrida real
/// (2026-12-07) propuso `"tool": "mkdir -p src/test"` y `"arguments": null`, lo
/// que abortaba TODO el plan con `invalid type: null, expected a map`. El
/// principio del proyecto es que el LLM **propone** y la capa determinista
/// **filtra** (Regla P1.32). Aquí se aplican dos normalizaciones conservadoras y
/// explícitas, nunca silenciosas:
///
/// 1. `arguments` ausente o `null` → `{}` (hay herramientas sin argumentos).
/// 2. `tool` que no es una herramienta conocida pero **parece un comando de
///    shell** (contiene espacios) → `bash` con `{"command": <texto>}`. Es una
///    reinterpretación del campo, no una invención de la acción.
///
/// Cualquier otro caso devuelve `Err(motivo)` para que el paso se descarte con
/// su razón, en vez de romper el plan completo.
/// Extensiones de código que el Atomizer considera señal de proyecto.
const SOURCE_EXTENSIONS: &[&str] = &[
    "py", "rs", "js", "ts", "jsx", "tsx", "go", "java", "c", "cpp",
];

/// Cuenta archivos de código en el directorio de trabajo (para el Atomizer).
///
/// Solo el nivel superior y sin recorrer directorios grandes: el Atomizer
/// necesita una señal barata, no un inventario.
pub fn count_workspace_source_files(cwd: &std::path::Path) -> usize {
    const SKIP: &[&str] = &[
        "target",
        "node_modules",
        ".git",
        "venv",
        ".venv",
        "__pycache__",
    ];
    let Ok(entries) = fs::read_dir(cwd) else {
        return 0;
    };
    entries
        .filter_map(|e| e.ok())
        .filter(|e| {
            let path = e.path();
            if path.is_dir() {
                let name = e.file_name().to_string_lossy().to_string();
                if SKIP.contains(&name.as_str()) {
                    return false;
                }
                // Un directorio con código cuenta como señal de proyecto.
                return fs::read_dir(&path)
                    .map(|d| {
                        d.filter_map(|x| x.ok()).any(|x| {
                            x.path()
                                .extension()
                                .and_then(|s| s.to_str())
                                .is_some_and(|ext| SOURCE_EXTENSIONS.contains(&ext))
                        })
                    })
                    .unwrap_or(false);
            }
            path.extension()
                .and_then(|s| s.to_str())
                .is_some_and(|ext| SOURCE_EXTENSIONS.contains(&ext))
        })
        .count()
}

/// Parsea el `verification_scope` de un paso del plan.
///
/// Usa `.get()` y no `scope["clave"]`: indexar un `serde_json::Map` con una
/// clave ausente **entra en pánico** («no entry found for key»). El modelo omite
/// campos con frecuencia, y eso abortaba el proceso entero —medido: panic en
/// `planner.rs` con un plan cuyo paso no traía `out_of_scope`—. Un campo que
/// falta se trata como ausente, no como error fatal.
fn parse_verification_scope(step_val: &serde_json::Value) -> VerificationScope {
    let Some(scope) = step_val["verification_scope"].as_object() else {
        return VerificationScope::default();
    };

    let levels = |key: &str| -> Vec<VerificationLevel> {
        scope
            .get(key)
            .and_then(|v| v.as_array())
            .map(|arr| {
                arr.iter()
                    .filter_map(|v| {
                        v.as_u64()
                            .and_then(|n| VerificationLevel::from_u32(n as u32))
                    })
                    .collect()
            })
            .unwrap_or_default()
    };

    VerificationScope {
        in_scope: levels("in_scope"),
        out_of_scope: levels("out_of_scope"),
        rationale: scope
            .get("rationale")
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .to_string(),
    }
}

fn normalize_step(
    raw: &serde_json::Value,
    known_tools: &std::collections::HashSet<String>,
) -> Result<(Option<String>, serde_json::Value, Vec<String>), String> {
    let mut notes = Vec::new();

    let arguments = match raw.get("arguments") {
        None | Some(serde_json::Value::Null) => serde_json::json!({}),
        Some(v @ serde_json::Value::Object(_)) => v.clone(),
        Some(other) => {
            return Err(format!(
                "arguments debe ser un objeto, no {}",
                json_kind(other)
            ))
        }
    };

    let tool = match raw.get("tool").and_then(|v| v.as_str()) {
        // Algunos modelos escriben la cadena "null"/"none" en lugar de null.
        None | Some("") | Some("null") | Some("none") | Some("N/A") | Some("-") => None,
        Some(name) if known_tools.contains(name) => Some(name.to_string()),
        Some(name) if name.contains(char::is_whitespace) => {
            // El modelo puso un comando en el campo `tool`.
            notes.push(format!(
                "herramienta '{name}' no existe; se reinterpreta como bash"
            ));
            return Ok((
                Some("bash".to_string()),
                serde_json::json!({ "command": name }),
                notes,
            ));
        }
        Some(name) => {
            return Err(format!(
                "herramienta desconocida '{name}' (no es un comando de shell)"
            ))
        }
    };

    Ok((tool, arguments, notes))
}

fn json_kind(v: &serde_json::Value) -> &'static str {
    match v {
        serde_json::Value::Null => "null",
        serde_json::Value::Bool(_) => "bool",
        serde_json::Value::Number(_) => "number",
        serde_json::Value::String(_) => "string",
        serde_json::Value::Array(_) => "array",
        serde_json::Value::Object(_) => "object",
    }
}

pub struct Planner {
    llm_base_url: String,
    llm_model: String,
    allow_remote: bool,
}

impl Planner {
    pub fn new(llm_base_url: &str, llm_model: &str) -> Self {
        Self {
            llm_base_url: llm_base_url.to_string(),
            llm_model: llm_model.to_string(),
            allow_remote: false,
        }
    }

    pub fn with_allow_remote(mut self, allow_remote: bool) -> Self {
        self.allow_remote = allow_remote;
        self
    }

    pub async fn generate_spec(
        &self,
        task: &str,
        context: &str,
        planner_mode: &str,
    ) -> Result<Spec, String> {
        if planner_mode == "deterministic" {
            return Self::generate_spec_deterministic(task);
        }
        let prompt = format!(
            r#"You are a senior software engineer creating a SPEC.md for a development task.

TASK: {}

CONTEXT:
{}

Create a comprehensive SPEC.md with:
1. Clear acceptance criteria (numbered, testable)
2. Verification scope (which levels 1-8 are in/out of scope)
3. Constraints (technical, architectural, security)
4. Assumptions

Output ONLY valid JSON matching this schema:
{{
  "acceptance_criteria": ["criterion 1", "criterion 2"],
  "verification_scope": {{
    "in_scope": [1, 2, 3, 4],
    "out_of_scope": [5, 6, 7, 8],
    "rationale": "explanation"
  }},
  "constraints": ["constraint 1"],
  "assumptions": ["assumption 1"]
}}

No markdown, no explanations, only JSON."#,
            task, context
        );

        let client = crate::llm::LlmClient::new(self.llm_base_url.clone(), self.llm_model.clone())
            .with_allow_remote(self.allow_remote);
        // El JSON de un plan puede superar 4096 tokens; truncado deja de ser
        // válido. Se pide más salida y se toleran fences markdown.
        let response = client
            .chat_text_with_max_tokens(&prompt, 8192)
            .await
            .map_err(|e| e.to_string())?;

        let parsed = extract_json_object(&response)
            .map_err(|e| format!("Failed to parse LLM response: {e}"))?;

        let mut spec = Spec::new(task);
        spec.acceptance_criteria = parsed["acceptance_criteria"]
            .as_array()
            .map(|arr| {
                arr.iter()
                    .filter_map(|v| v.as_str().map(|s| s.to_string()))
                    .collect()
            })
            .unwrap_or_default();

        if let Some(scope) = parsed["verification_scope"].as_object() {
            let in_scope = scope
                .get("in_scope")
                .and_then(|v| v.as_array())
                .map(|arr| {
                    arr.iter()
                        .filter_map(|v| {
                            v.as_u64()
                                .and_then(|n| VerificationLevel::from_u32(n as u32))
                        })
                        .collect()
                })
                .unwrap_or_default();
            let out_of_scope = scope
                .get("out_of_scope")
                .and_then(|v| v.as_array())
                .map(|arr| {
                    arr.iter()
                        .filter_map(|v| {
                            v.as_u64()
                                .and_then(|n| VerificationLevel::from_u32(n as u32))
                        })
                        .collect()
                })
                .unwrap_or_default();
            let rationale = scope
                .get("rationale")
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .to_string();
            spec.verification_scope = VerificationScope {
                in_scope,
                out_of_scope,
                rationale,
            };
        }

        spec.constraints = parsed["constraints"]
            .as_array()
            .map(|arr| {
                arr.iter()
                    .filter_map(|v| v.as_str().map(|s| s.to_string()))
                    .collect()
            })
            .unwrap_or_default();

        spec.assumptions = parsed["assumptions"]
            .as_array()
            .map(|arr| {
                arr.iter()
                    .filter_map(|v| v.as_str().map(|s| s.to_string()))
                    .collect()
            })
            .unwrap_or_default();

        Ok(spec)
    }

    /// Generate a deterministic SPEC without LLM, using static analysis.
    fn generate_spec_deterministic(task: &str) -> Result<Spec, String> {
        let mut spec = Spec::new(task);

        // Generate acceptance criteria from task keywords
        let lower_task = task.to_lowercase();
        if lower_task.contains("add")
            || lower_task.contains("implement")
            || lower_task.contains("create")
        {
            spec.acceptance_criteria
                .push("Function/method is implemented and compiles".to_string());
            spec.acceptance_criteria
                .push("Code follows project style guidelines".to_string());
            spec.acceptance_criteria
                .push("Basic tests pass".to_string());
        } else if lower_task.contains("fix") || lower_task.contains("bug") {
            spec.acceptance_criteria
                .push("Bug is reproduced and fixed".to_string());
            spec.acceptance_criteria
                .push("Regression test added".to_string());
            spec.acceptance_criteria
                .push("No new warnings introduced".to_string());
        } else if lower_task.contains("refactor") {
            spec.acceptance_criteria
                .push("Code structure improved without behavior change".to_string());
            spec.acceptance_criteria
                .push("All existing tests still pass".to_string());
            spec.acceptance_criteria
                .push("Code complexity reduced".to_string());
        } else {
            spec.acceptance_criteria
                .push("Task completed successfully".to_string());
            spec.acceptance_criteria
                .push("No regressions introduced".to_string());
        }

        // Default verification scope
        spec.verification_scope = VerificationScope {
            in_scope: vec![
                VerificationLevel::Syntax,
                VerificationLevel::Lint,
                VerificationLevel::TypeCheck,
                VerificationLevel::UnitTests,
            ],
            out_of_scope: vec![
                VerificationLevel::IntegrationTests,
                VerificationLevel::RegressionTests,
                VerificationLevel::SecurityScan,
                VerificationLevel::Performance,
            ],
            rationale: "Standard verification scope for deterministic planning".to_string(),
        };

        // Default constraints and assumptions
        spec.constraints = vec![
            "Must compile without errors".to_string(),
            "Must follow project conventions".to_string(),
        ];
        spec.assumptions = vec![
            "Standard library available".to_string(),
            "Build system configured".to_string(),
        ];

        Ok(spec)
    }

    pub async fn generate_plan(&self, spec: &Spec, repo_map: &str) -> Result<Plan, String> {
        let prompt = format!(
            r#"You are a senior software engineer creating an execution plan from a SPEC.

SPEC:
{}

REPO MAP:
{}

Create a detailed execution plan as a DAG of steps.

PATH RULES (a step that violates them fails the task):
- Create files at the repository ROOT with exactly the path the task names.
  Do NOT invent subdirectories such as `src/` unless the task says so.
- Use only tools from this list: read_file, write_file, edit, replace_lines,
  apply_patch, list_dir, grep, find_files, bash, run_command, run_python.
  For shell commands use tool "bash" with {{"command": "..."}}, never put the
  command in the "tool" field.
- Every step's "arguments" MUST be a JSON object (never null).

Each step must:
1. Have a unique ID
2. Have a clear name and description
3. Specify which tool to use (read_file, write_file, run_command, grep, etc.).
   Use null when the step requires reasoning and no tool applies.
4. List dependencies (step IDs this step depends on)
5. Declare verification scope (which levels 1-8 are in/out of scope for this step)
6. Estimate token cost
7. Assess risk level (low/medium/high/critical)

Output ONLY valid JSON matching this schema:
{{
  "steps": [
    {{
      "id": "step-1",
      "name": "Analyze codebase",
      "description": "Read key files to understand structure",
      "tool": "read_file",
      "arguments": {{"path": "src/main.rs"}},
      "depends_on": [],
      "verification_scope": {{
        "in_scope": [1],
        "out_of_scope": [2,3,4,5,6,7,8],
        "rationale": "Initial exploration only"
      }},
      "estimated_tokens": 2000,
      "risk_level": "low"
    }}
  ],
  "total_estimated_tokens": 5000
}}

No markdown, no explanations, only JSON."#,
            spec.to_markdown(),
            repo_map
        );

        let client = crate::llm::LlmClient::new(self.llm_base_url.clone(), self.llm_model.clone())
            .with_allow_remote(self.allow_remote);
        let response = client
            .chat_text_with_max_tokens(&prompt, 8192)
            .await
            .map_err(|e| e.to_string())?;

        let parsed = extract_json_object(&response)
            .map_err(|e| format!("Failed to parse LLM response: {e}"))?;

        let mut steps = Vec::new();
        let mut total_tokens = 0u32;
        // Registro real de herramientas: la validación no depende de lo que el
        // modelo crea que existe.
        let known_tools: std::collections::HashSet<String> = crate::tools::ToolRegistry::new()
            .tools
            .keys()
            .cloned()
            .collect();

        if let Some(steps_arr) = parsed["steps"].as_array() {
            for step_val in steps_arr {
                let verification_scope = parse_verification_scope(step_val);

                let (tool, arguments, notes) = match normalize_step(step_val, &known_tools) {
                    Ok(triple) => triple,
                    Err(reason) => {
                        let id = step_val["id"].as_str().unwrap_or("?");
                        eprintln!("⚠ Paso '{id}' descartado: {reason}");
                        continue;
                    }
                };
                for note in &notes {
                    eprintln!("ℹ {}", note);
                }
                let step = PlanStep {
                    id: step_val["id"].as_str().unwrap_or("").to_string(),
                    name: step_val["name"].as_str().unwrap_or("").to_string(),
                    description: step_val["description"].as_str().unwrap_or("").to_string(),
                    tool,
                    arguments,
                    depends_on: step_val["depends_on"]
                        .as_array()
                        .map(|arr| {
                            arr.iter()
                                .filter_map(|v| v.as_str().map(|s| s.to_string()))
                                .collect()
                        })
                        .unwrap_or_default(),
                    verification_scope,
                    estimated_tokens: step_val["estimated_tokens"].as_u64().unwrap_or(1000) as u32,
                    risk_level: step_val["risk_level"]
                        .as_str()
                        .unwrap_or("medium")
                        .to_string(),
                    contract: step_val["contract"]
                        .as_array()
                        .map(|arr| {
                            arr.iter()
                                .filter_map(|v| v.as_str().map(|s| s.to_string()))
                                .collect()
                        })
                        .unwrap_or_default(),
                };
                total_tokens += step.estimated_tokens;
                steps.push(step);
            }
        }

        // Los pasos descartados dejan huérfanos a sus dependientes: se podan
        // en cascada y se informa de cada uno, en vez de dejar un plan que el
        // validador rechazará con «Dependencia inexistente».
        loop {
            let present: std::collections::HashSet<String> =
                steps.iter().map(|s| s.id.clone()).collect();
            let before = steps.len();
            steps.retain(|s| {
                let missing: Vec<&String> = s
                    .depends_on
                    .iter()
                    .filter(|d| !present.contains(*d))
                    .collect();
                if missing.is_empty() {
                    true
                } else {
                    eprintln!(
                        "⚠ Paso '{}' descartado: depende de {} que no existe",
                        s.id,
                        missing
                            .iter()
                            .map(|m| m.as_str())
                            .collect::<Vec<_>>()
                            .join(", ")
                    );
                    false
                }
            });
            if steps.len() == before {
                break;
            }
        }
        if steps.is_empty() {
            return Err("el modelo no propuso ningún paso ejecutable".to_string());
        }

        let plan = Plan {
            id: Uuid::new_v4().to_string(),
            task_description: spec.task_description.clone(),
            created_at: chrono::Utc::now().to_rfc3339(),
            updated_at: chrono::Utc::now().to_rfc3339(),
            steps,
            verification_scope: spec.verification_scope.clone(),
            total_estimated_tokens: total_tokens,
            status: PlanStatus::Draft,
        };

        Ok(plan)
    }

    pub fn validate_dag(&self, plan: &Plan) -> Result<(), String> {
        validate_plan_dag(plan)
    }

    pub fn topological_order(&self, plan: &Plan) -> Vec<PlanStep> {
        topological_order(plan)
    }

    pub fn save_plan(&self, plan: &Plan, path: &Path) -> std::io::Result<()> {
        let json = serde_json::to_string_pretty(plan).unwrap();
        fs::write(path, json)
    }

    pub fn load_plan(path: &Path) -> Result<Plan, String> {
        load_plan_from_path(path)
    }
}

/// Valida IDs unicos, dependencias existentes y ausencia de ciclos.
pub fn validate_plan_dag(plan: &Plan) -> Result<(), String> {
    let step_ids: HashSet<String> = plan.steps.iter().map(|s| s.id.clone()).collect();
    if step_ids.len() != plan.steps.len() {
        return Err("El plan contiene IDs de paso duplicados".to_string());
    }

    for step in &plan.steps {
        for dep in &step.depends_on {
            if !step_ids.contains(dep) {
                return Err(format!(
                    "Dependencia inexistente: el paso {} depende de {}",
                    step.id, dep
                ));
            }
        }
    }

    let mut in_degree: HashMap<String, usize> = HashMap::new();
    let mut adj: HashMap<String, Vec<String>> = HashMap::new();

    for step in &plan.steps {
        in_degree.insert(step.id.clone(), 0);
        adj.insert(step.id.clone(), Vec::new());
    }

    for step in &plan.steps {
        for dep in &step.depends_on {
            *in_degree.get_mut(&step.id).unwrap() += 1;
            adj.get_mut(dep).unwrap().push(step.id.clone());
        }
    }

    let mut queue: Vec<String> = in_degree
        .iter()
        .filter(|(_, &d)| d == 0)
        .map(|(k, _)| k.clone())
        .collect();
    let mut processed = 0;

    while let Some(node) = queue.pop() {
        processed += 1;
        for neighbor in adj.get(&node).unwrap_or(&Vec::new()) {
            let deg = in_degree.get_mut(neighbor).unwrap();
            *deg -= 1;
            if *deg == 0 {
                queue.push(neighbor.clone());
            }
        }
    }

    if processed != plan.steps.len() {
        return Err("El plan contiene ciclos".to_string());
    }

    Ok(())
}

/// Orden topologico determinista: menor id primero.
pub fn topological_order(plan: &Plan) -> Vec<PlanStep> {
    let mut in_degree: BTreeMap<String, usize> = BTreeMap::new();
    let mut adj: BTreeMap<String, Vec<String>> = BTreeMap::new();

    for step in &plan.steps {
        in_degree.insert(step.id.clone(), 0);
        adj.insert(step.id.clone(), Vec::new());
    }

    for step in &plan.steps {
        for dep in &step.depends_on {
            if let Some(degree) = in_degree.get_mut(&step.id) {
                *degree = degree.saturating_add(1);
            }
            if let Some(neighbors) = adj.get_mut(dep) {
                neighbors.push(step.id.clone());
            }
        }
    }

    let mut ready: BTreeSet<String> = in_degree
        .iter()
        .filter(|(_, degree)| **degree == 0)
        .map(|(id, _)| id.clone())
        .collect();
    let mut result = Vec::new();

    while let Some(node) = ready.pop_first() {
        if let Some(step) = plan.steps.iter().find(|step| step.id == node) {
            result.push(step.clone());
        }
        if let Some(neighbors) = adj.get(&node) {
            for neighbor in neighbors {
                if let Some(degree) = in_degree.get_mut(neighbor) {
                    *degree = degree.saturating_sub(1);
                    if *degree == 0 {
                        ready.insert(neighbor.clone());
                    }
                }
            }
        }
    }

    result
}

pub fn save_plan_to_path(plan: &Plan, path: &Path) -> Result<(), String> {
    let json = serde_json::to_string_pretty(plan).map_err(|e| e.to_string())?;
    fs::write(path, json).map_err(|e| e.to_string())
}

pub fn load_plan_from_path(path: &Path) -> Result<Plan, String> {
    let content = fs::read_to_string(path).map_err(|e| e.to_string())?;
    serde_json::from_str(&content).map_err(|e| e.to_string())
}

/// Compara ids de modelo ignorando mayusculas y el separador `:`/`-`
/// (`qwen3-8b` y `qwen3:8b` son el mismo modelo en registros distintos).
fn same_model(a: &str, b: &str) -> bool {
    let norm = |s: &str| s.trim().to_ascii_lowercase().replace('-', ":");
    norm(a) == norm(b)
}

// Firma con los parámetros del generador de planes; refactor a struct pendiente.
#[allow(clippy::too_many_arguments)]
pub async fn create_plan_from_task(
    task: &str,
    llm_base_url: &str,
    llm_model: &str,
    allow_remote: bool,
    working_dir: &Path,
    auto_decompose: bool,
    max_iterations: u32,
    planner_mode: &str,
    plan_budget: Option<u32>,
    repair_budget: Option<u32>,
) -> Result<(Spec, Plan, Hierarchy), String> {
    let task_id = format!("plan-{}", Uuid::new_v4());
    task_span(&task_id, "plan_generation", task);
    let start = Instant::now();

    // REQ-007: el registro decide el perfil; no se asume un unico modelo.
    let registry = ModelRegistry::from_env_or_single(llm_base_url, llm_model)?;
    // El `--model` explicito del usuario manda: si NINGUN perfil del registro
    // corresponde al modelo pedido (id o model), se usa ese modelo con el
    // `--base-url` dado en vez de enrutar a un modelo distinto. Sin esto,
    // `lai plan generate --model X` ignoraba X y acababa en 404 contra el
    // endpoint del registro (medido 2026-12-30).
    let registry = if registry
        .profiles()
        .iter()
        .any(|p| same_model(&p.id, llm_model) || same_model(&p.model, llm_model))
    {
        registry
    } else {
        let context_window = std::env::var("LAI_CONTEXT_WINDOW")
            .ok()
            .and_then(|value| value.parse::<u32>().ok())
            .filter(|value| *value >= 1024)
            .unwrap_or(32768);
        println!(
            "Aviso: modelo '{llm_model}' no esta en el registro; \
             se usa directo con {llm_base_url} (sin routing REQ-007)."
        );
        let profile = ModelProfile::new(llm_model, llm_base_url, llm_model)
            .with_context(context_window, 4096.min(context_window))
            .with_task_classes(TaskClass::all())
            .with_evidence("Perfil sintetico: modelo pedido via --model y ausente del registro");
        ModelRegistry::new(vec![profile])?
    };
    let routing_policy = RoutingPolicy {
        allow_remote,
        ..RoutingPolicy::default()
    };

    // Build context
    let context = build_project_context(working_dir);

    // REQ-007: SPEC es una tarea abierta; se enruta al perfil mayor capaz.
    let spec_request = RouteRequest {
        task_class: TaskClass::Planning,
        constraint: TaskConstraint::OpenEnded,
        risk: RiskLevel::Medium,
        estimated_prompt_tokens: estimate_tokens(&[task, &context]),
        estimated_completion_tokens: 2048,
        requires_reasoning: true,
    };
    let spec_route = registry
        .route(&spec_request, &routing_policy)
        .map_err(|e| format!("Routing de SPEC fallo: {}", e))?;
    println!(
        "Routing SPEC: {} ({})",
        spec_route.selected.id, spec_route.reason
    );
    for warning in &spec_route.warnings {
        println!("  Aviso: {}", warning);
    }
    let spec_planner = Planner::new(&spec_route.selected.endpoint, &spec_route.selected.model)
        .with_allow_remote(allow_remote);

    // Generate SPEC
    let mut spec = spec_planner
        .generate_spec(task, &context, planner_mode)
        .await?;
    spec.id = task_id.clone();

    let requirement_warnings = spec.requirement_warnings();
    for warning in &requirement_warnings {
        println!(
            "  Aviso de requisito [{}]: {}",
            warning.code, warning.message
        );
    }

    // Save SPEC
    let spec_path = working_dir.join("SPEC.md");
    spec.save(&spec_path).map_err(|e| e.to_string())?;

    // Build repo map
    let repo_map = crate::repomap::RepoMap::build(working_dir);
    let repo_map_text = repo_map.to_text(8000);

    // REQ-007: el PLAN es una tarea con esquema; se prefiere el perfil menor
    // capaz y se deja el mayor como fallback explicito.
    let spec_markdown = spec.to_markdown();
    let plan_request = RouteRequest {
        task_class: TaskClass::Decomposition,
        constraint: TaskConstraint::SchemaBound,
        risk: RiskLevel::Medium,
        estimated_prompt_tokens: estimate_tokens(&[&spec_markdown, &repo_map_text]),
        estimated_completion_tokens: 2048,
        requires_reasoning: false,
    };
    let plan_route = registry
        .route(&plan_request, &routing_policy)
        .map_err(|e| format!("Routing de PLAN fallo: {}", e))?;
    println!(
        "Routing PLAN: {} ({})",
        plan_route.selected.id, plan_route.reason
    );
    for warning in &plan_route.warnings {
        println!("  Aviso: {}", warning);
    }

    // Generate Plan - respect planner_mode
    let mut plan = if planner_mode == "deterministic" {
        println!("🔧 Planner mode: deterministic (no LLM decomposition)");
        generate_deterministic_plan(&spec, &repo_map_text, &registry, &routing_policy).await?
    } else {
        println!(
            "🧠 Planner mode: {} (using LLM for plan generation)",
            planner_mode
        );
        let plan_planner = Planner::new(&plan_route.selected.endpoint, &plan_route.selected.model)
            .with_allow_remote(allow_remote);
        plan_planner.generate_plan(&spec, &repo_map_text).await?
    };
    plan.id = task_id.clone();
    spec.plan_id = Some(plan.id.clone());

    // Validate DAG
    if planner_mode != "deterministic" {
        let plan_planner = Planner::new(&plan_route.selected.endpoint, &plan_route.selected.model)
            .with_allow_remote(allow_remote);
        plan_planner
            .validate_dag(&plan)
            .map_err(|e| e.to_string())?;
    }

    // REQ-008: arbol determinista y resumen de coste.
    let mut hierarchy = Hierarchy::from_plan(
        &plan,
        &registry,
        &routing_policy,
        HierarchyPolicy::default(),
    )?;

    // Save plan and tree
    let plan_path = working_dir.join("PLAN.json");
    save_plan_to_path(&plan, &plan_path)?;
    let tree_path = working_dir.join("PLAN_TREE.json");
    hierarchy.save(&tree_path)?;

    // Update SPEC with plan_id
    spec.save(&spec_path).map_err(|e| e.to_string())?;

    println!(
        "Arbol guardado: {} ({} nodos, profundidad {})",
        tree_path.display(),
        hierarchy.node_count,
        hierarchy.max_depth_reached
    );
    println!("{}", hierarchy.cost_summary().render());
    for warning in &hierarchy.warnings {
        println!("  Aviso: {}", warning);
    }

    end_task_span(
        &task_id,
        true,
        start.elapsed(),
        &format!(
            "Generated plan with {} steps and {} hierarchy nodes",
            plan.steps.len(),
            hierarchy.node_count
        ),
    );

    // Auto-decompose and execute if requested (Fase 2)
    if auto_decompose {
        println!(
            "Auto-descomposición y ejecución activada (max_iterations: {})...",
            max_iterations
        );
        let mut hierarchy_mut = hierarchy;
        let exec_result = hierarchy_mut
            .execute_tree(
                &registry,
                &routing_policy,
                max_iterations,
                plan_budget,
                repair_budget,
            )
            .await?;
        println!(
            "Ejecución completada: success={} state={:?} steps={} failed_step={:?}",
            exec_result.success,
            exec_result.final_state,
            exec_result.completed_steps.len(),
            exec_result.failed_step
        );
        // Actualizar la jerarquía devuelta con la mutada
        hierarchy = hierarchy_mut;
    }

    Ok((spec, plan, hierarchy))
}

/// Decide si una tarea merece descomposición en pasos (rol **Atomizer**).
///
/// ROMA (arXiv:2602.01848) define el Atomizer como el rol que «decide whether a
/// task should be decomposed». Sin él, lai planificaba también tareas de un solo
/// archivo: medido el 2026-12-08, `t1_merge` («crea merge_intervals.py con una
/// función») generó **5 pasos: 1 de trabajo + 4 de verificación**. Eso no es
/// descomponer complejidad, es envolver un paso con comprobaciones.
///
/// La decisión es determinista y barata (sin LLM): solo se descompone cuando hay
/// señales de complejidad real. Ante la duda, **no** descompone, porque el coste
/// del plan (SPEC + DAG + presupuesto de pasos) solo se justifica si aporta.
///
/// `workspace_files` es el número de archivos de código del directorio de
/// trabajo; 0 indica tarea greenfield sobre un proyecto vacío.
pub fn should_decompose(task: &str, workspace_files: usize) -> bool {
    let lower = task.to_lowercase();

    // Señales de trabajo multi-paso/multi-archivo.
    const MULTI_FILE_MARKERS: &[&str] = &[
        "endpoint",
        "api",
        "módulo",
        "modulo",
        "migrar",
        "migrate",
        "refactor",
        "refactoriza",
        "varios archivos",
        "múltiples archivos",
        "multi-archivo",
        "integrar",
        "integrate",
        "añade y actualiza",
        "add and update",
        "extiende",
        "extend",
        "clase",
        "class",
        "servicio",
        "service",
        "base de datos",
        "database",
        "schema",
        "esquema",
        "pipeline",
        "arquitectura",
        "architecture",
        "sistema",
        "system",
    ];
    // Señales de tarea simple: un archivo, una función.
    const SINGLE_UNIT_MARKERS: &[&str] = &[
        "una función",
        "una funcion",
        "a function",
        "un archivo",
        "one file",
        "single file",
        "crea ",
        "create ",
        "escribe ",
        "write ",
        "corrige ",
        "fix ",
        "edita ",
        "edit ",
    ];

    let multi = MULTI_FILE_MARKERS.iter().any(|m| lower.contains(m));
    if multi {
        return true;
    }

    // Greenfield con un único entregable trivial: no hay dependencias que coordinar.
    // No basta con "crea " o "escribe ": una tarea greenfield con múltiples
    // Requisitos (formatos, casos de error, validaciones) SI necesita plan.
    let single = SINGLE_UNIT_MARKERS.iter().any(|m| lower.contains(m));
    if single && workspace_files == 0 {
        // Complejidad implícita: múltiples requisitos, casos de error, formatos específicos.
        const COMPLEXITY_MARKERS: &[&str] = &[
            "formato",
            "format",
            "validad",
            "validat",
            "caso",
            "casos",
            "error",
            "raise",
            "valueerror",
            "exception",
            "excepción",
            "vacío",
            "empty",
            "múltiple",
            "multiple",
            "varios",
            "several",
            "h/",
            "m/",
            "s/",
            "horas",
            "minutos",
            "segundos",
            "parse",
            "convert",
            "convierte",
            "transform",
        ];
        let has_complexity = COMPLEXITY_MARKERS.iter().any(|m| lower.contains(m));
        if !has_complexity {
            return false;
        }
        // Tiene marcadores de complejidad → merece plan aunque sea greenfield.
        return true;
    }

    // Proyecto con código existente y tarea no trivial: descomponer.
    workspace_files > 0
}

fn estimate_tokens(texts: &[&str]) -> u32 {
    let chars: usize = texts.iter().map(|text| text.chars().count()).sum();
    u32::try_from(chars / 4).unwrap_or(u32::MAX).max(256)
}

fn build_project_context(working_dir: &Path) -> String {
    let mut parts = Vec::new();

    // README
    for readme in ["README.md", "README.txt", "README.rst"] {
        let path = working_dir.join(readme);
        if path.exists() {
            if let Ok(content) = fs::read_to_string(&path) {
                parts.push(format!(
                    "=== {} ===\n{}",
                    readme,
                    content.chars().take(5000).collect::<String>()
                ));
                break;
            }
        }
    }

    // AGENTS.md
    let agents_path = working_dir.join("AGENTS.md");
    if agents_path.exists() {
        if let Ok(content) = fs::read_to_string(&agents_path) {
            parts.push(format!(
                "=== AGENTS.md ===\n{}",
                content.chars().take(5000).collect::<String>()
            ));
        }
    }

    // Key files
    let key_files = [
        "Cargo.toml",
        "pyproject.toml",
        "package.json",
        "go.mod",
        "Dockerfile",
        "Makefile",
        ".gitignore",
    ];
    for kf in key_files {
        let path = working_dir.join(kf);
        if path.exists() {
            if let Ok(content) = fs::read_to_string(&path) {
                parts.push(format!(
                    "=== {} ===\n{}",
                    kf,
                    content.chars().take(2000).collect::<String>()
                ));
            }
        }
    }

    // Structure
    if let Ok(entries) = fs::read_dir(working_dir) {
        let mut dirs = Vec::new();
        let mut files = Vec::new();
        for entry in entries.filter_map(|e| e.ok()) {
            let name = entry.file_name().to_string_lossy().to_string();
            if name.starts_with('.') {
                continue;
            }
            if entry.path().is_dir() {
                dirs.push(name);
            } else {
                files.push(name);
            }
        }
        dirs.sort();
        files.sort();
        parts.push(format!(
            "=== STRUCTURE ===\nDirs: {}\nFiles: {}",
            dirs.join(", "),
            files.join(", ")
        ));
    }

    parts.join("\n\n")
}

/// Generate a deterministic plan without LLM, using hierarchy routing and
/// static analysis. Used when planner_mode == "deterministic".
pub async fn generate_deterministic_plan(
    spec: &Spec,
    // El plan determinista no consulta el modelo ni el mapa del repo: se deriva
    // de los criterios de aceptación. Se conservan en la firma para que el
    // llamador sea intercambiable con el planificador LLM.
    _repo_map: &str,
    _registry: &crate::routing::ModelRegistry,
    _routing_policy: &crate::routing::RoutingPolicy,
) -> Result<Plan, String> {
    // Build a minimal plan from the spec's acceptance criteria
    // Each criterion becomes a step that can be executed with available tools
    let mut steps = Vec::new();
    let mut total_tokens = 0u32;

    // Step 1: Analyze codebase (read key files)
    steps.push(PlanStep {
        id: "step-1".to_string(),
        name: "Analyze codebase structure".to_string(),
        description: "Read key files to understand project structure and locate relevant code"
            .to_string(),
        tool: Some("read_file".to_string()),
        arguments: serde_json::json!({"path": "src/"}),
        depends_on: vec![],
        verification_scope: VerificationScope::default(),
        estimated_tokens: 1000,
        risk_level: "low".to_string(),
        contract: vec![],
    });
    total_tokens += 1000;

    // Step 2: Search for relevant code
    steps.push(PlanStep {
        id: "step-2".to_string(),
        name: "Find relevant code".to_string(),
        description: "Search for functions/classes related to the task".to_string(),
        tool: Some("grep".to_string()),
        arguments: serde_json::json!({"pattern": "TODO", "path": "."}),
        depends_on: vec!["step-1".to_string()],
        verification_scope: VerificationScope::default(),
        estimated_tokens: 500,
        risk_level: "low".to_string(),
        contract: vec![],
    });
    total_tokens += 500;

    // Add steps for each acceptance criterion
    for (i, criterion) in spec.acceptance_criteria.iter().enumerate() {
        let step_num = i + 3;
        steps.push(PlanStep {
            id: format!("step-{}", step_num),
            name: format!(
                "Implement: {}",
                criterion.chars().take(50).collect::<String>()
            ),
            description: format!("Implement acceptance criterion: {}", criterion),
            // Un planificador determinista NO puede inventar la ruta ni el
            // contenido del archivo a partir de prosa. Antes emitía un paso que
            // escribía un archivo literal llamado "TODO" con contenido
            // placeholder, lo que produce basura en el disco. Sin herramienta,
            // el ejecutor lo reporta como «skipped» en vez de escribir algo
            // falso; el paso queda como criterio a resolver por el modelo.
            tool: None,
            arguments: serde_json::json!({}),
            depends_on: vec!["step-2".to_string()],
            verification_scope: VerificationScope::default(),
            estimated_tokens: 2000,
            risk_level: "medium".to_string(),
            contract: vec![criterion.clone()],
        });
        total_tokens += 2000;
    }

    // Final verification step
    steps.push(PlanStep {
        id: format!("step-{}", steps.len() + 1),
        name: "Run verification".to_string(),
        description: "Run syntax check, linter, and tests to verify implementation".to_string(),
        tool: Some("run_command".to_string()),
        arguments: serde_json::json!({"command": "cargo test", "timeout": 120}),
        depends_on: steps.iter().map(|s| s.id.clone()).collect(),
        verification_scope: VerificationScope {
            in_scope: vec![
                VerificationLevel::Syntax,
                VerificationLevel::Lint,
                VerificationLevel::TypeCheck,
                VerificationLevel::UnitTests,
            ],
            out_of_scope: vec![
                VerificationLevel::IntegrationTests,
                VerificationLevel::RegressionTests,
                VerificationLevel::SecurityScan,
                VerificationLevel::Performance,
            ],
            rationale: "Full verification of all implemented changes".to_string(),
        },
        estimated_tokens: 500,
        risk_level: "low".to_string(),
        contract: vec![],
    });
    total_tokens += 500;

    let plan = Plan {
        id: format!("plan-{}", uuid::Uuid::new_v4()),
        task_description: spec.task_description.clone(),
        created_at: chrono::Utc::now().to_rfc3339(),
        updated_at: chrono::Utc::now().to_rfc3339(),
        steps,
        verification_scope: VerificationScope::default(),
        total_estimated_tokens: total_tokens,
        status: PlanStatus::Draft,
    };

    // Validate DAG (no cycles, valid dependencies)
    validate_dag_static(&plan).map_err(|e| e.to_string())?;

    Ok(plan)
}

/// Static DAG validation without LLM
fn validate_dag_static(plan: &Plan) -> Result<(), String> {
    use std::collections::{HashMap, HashSet};

    let mut step_ids = HashSet::new();
    for step in &plan.steps {
        if !step_ids.insert(&step.id) {
            return Err(format!("Duplicate step ID: {}", step.id));
        }
    }

    for step in &plan.steps {
        for dep in &step.depends_on {
            if !step_ids.contains(dep) {
                return Err(format!(
                    "Step {} depends on non-existent step: {}",
                    step.id, dep
                ));
            }
        }
    }

    // Check for cycles using Kahn's algorithm
    let mut in_degree: HashMap<String, usize> = HashMap::new();
    let mut graph: HashMap<String, Vec<String>> = HashMap::new();

    for step in &plan.steps {
        in_degree.entry(step.id.clone()).or_insert(0);
        graph.entry(step.id.clone()).or_default();
    }

    for step in &plan.steps {
        for dep in &step.depends_on {
            graph.entry(dep.clone()).or_default().push(step.id.clone());
            *in_degree.entry(step.id.clone()).or_insert(0) += 1;
        }
    }

    let mut queue: Vec<String> = in_degree
        .iter()
        .filter(|(_, &deg)| deg == 0)
        .map(|(k, _)| k.clone())
        .collect();

    let mut processed = 0;
    while let Some(node) = queue.pop() {
        processed += 1;
        for neighbor in graph.get(&node).unwrap_or(&vec![]) {
            let deg = in_degree.get_mut(neighbor).unwrap();
            *deg -= 1;
            if *deg == 0 {
                queue.push(neighbor.clone());
            }
        }
    }

    if processed != plan.steps.len() {
        return Err("Cycle detected in plan DAG".to_string());
    }

    Ok(())
}

#[cfg(test)]
mod step_normalization_tests {
    use super::*;
    use std::collections::HashSet;

    fn tools() -> HashSet<String> {
        ["read_file", "write_file", "bash", "run_command", "edit"]
            .iter()
            .map(|s| s.to_string())
            .collect()
    }

    /// Regresión: un `arguments: null` abortaba TODO el plan con
    /// `invalid type: null, expected a map` (observado 2026-12-07).
    #[test]
    fn null_arguments_become_an_empty_object() {
        let raw = serde_json::json!({"tool": "read_file", "arguments": null});
        let (tool, args, notes) = normalize_step(&raw, &tools()).unwrap();
        assert_eq!(tool.as_deref(), Some("read_file"));
        assert_eq!(args, serde_json::json!({}));
        assert!(notes.is_empty());
    }

    #[test]
    fn missing_arguments_become_an_empty_object() {
        let raw = serde_json::json!({"tool": "read_file"});
        let (_, args, _) = normalize_step(&raw, &tools()).unwrap();
        assert_eq!(args, serde_json::json!({}));
    }

    /// Regresión: el modelo emitió `"tool": "null"` como cadena.
    #[test]
    fn literal_null_string_means_no_tool() {
        for value in ["null", "none", "N/A", "-", ""] {
            let raw = serde_json::json!({"tool": value, "arguments": {}});
            let (tool, _, _) = normalize_step(&raw, &tools()).unwrap();
            assert!(
                tool.is_none(),
                "'{value}' debería ser ausencia de herramienta"
            );
        }
    }

    /// Regresión: el modelo puso un comando de shell en el campo `tool`.
    #[test]
    fn shell_command_in_tool_field_becomes_bash() {
        let raw = serde_json::json!({"tool": "mkdir -p src/test", "arguments": null});
        let (tool, args, notes) = normalize_step(&raw, &tools()).unwrap();
        assert_eq!(tool.as_deref(), Some("bash"));
        assert_eq!(args, serde_json::json!({"command": "mkdir -p src/test"}));
        assert_eq!(notes.len(), 1, "la reinterpretación debe quedar registrada");
    }

    /// Una herramienta desconocida que no es un comando se rechaza con motivo.
    #[test]
    fn unknown_tool_is_rejected_with_a_reason() {
        let raw = serde_json::json!({"tool": "inventar_archivo", "arguments": {}});
        let err = normalize_step(&raw, &tools()).unwrap_err();
        assert!(err.contains("desconocida"), "{err}");
    }

    #[test]
    fn non_object_arguments_are_rejected() {
        let raw = serde_json::json!({"tool": "read_file", "arguments": "path=algo"});
        let err = normalize_step(&raw, &tools()).unwrap_err();
        assert!(err.contains("objeto"), "{err}");
    }

    /// El JSON del plan puede venir en un fence markdown: no debe fallar.
    #[test]
    fn extracts_json_from_markdown_fence() {
        let response = "Aquí está el plan:\n```json\n{\"steps\": []}\n```\nListo.";
        let parsed = extract_json_object(response).unwrap();
        assert_eq!(parsed["steps"], serde_json::json!([]));
    }

    #[test]
    fn extract_json_reports_the_start_of_an_invalid_response() {
        let err = extract_json_object("no soy json en absoluto").unwrap_err();
        assert!(err.contains("no soy json"), "{err}");
    }

    /// Regresión: un `verification_scope` sin todas las claves entraba en
    /// pánico («no entry found for key») y abortaba el proceso entero.
    /// Medido con qwen3:8b: el plan omitió `out_of_scope` y el binario hizo
    /// panic en planner.rs.
    #[test]
    fn verification_scope_with_missing_keys_does_not_panic() {
        let step = serde_json::json!({
            "id": "s1",
            "name": "paso",
            "verification_scope": {"in_scope": [1, 2]}
        });
        let scope = parse_verification_scope(&step);
        assert_eq!(
            scope.in_scope,
            vec![VerificationLevel::Syntax, VerificationLevel::Lint]
        );
        assert!(scope.out_of_scope.is_empty());
        assert_eq!(scope.rationale, "");
    }

    #[test]
    fn verification_scope_absent_returns_default() {
        let step = serde_json::json!({"id": "s1"});
        let scope = parse_verification_scope(&step);
        // Sin `verification_scope`, se usa el default documentado del tipo
        // (sintaxis, lint, tipos y tests unitarios dentro del alcance).
        assert_eq!(scope, VerificationScope::default());
        assert!(scope.in_scope.contains(&VerificationLevel::UnitTests));
    }

    // ---- Atomizer (ROMA): decidir si la tarea merece descomposición ----

    #[test]
    fn atomizer_skips_greenfield_single_file() {
        // Caso medido: t1_merge generó 5 pasos para una tarea de un archivo.
        assert!(!should_decompose(
            "Create merge_intervals.py with a function merge_intervals(intervals)",
            0
        ));
    }

    #[test]
    fn atomizer_skips_single_function_task() {
        assert!(!should_decompose(
            "escribe una función que sume dos números",
            0
        ));
    }

    #[test]
    fn atomizer_decomposes_complex_greenfield() {
        // Tarea greenfield con múltiples requisitos: formato, casos de error, validaciones.
        assert!(should_decompose(
            "Create parse_duration.py with parse_duration(s) that converts '1h30m', '90s', '2h' to seconds. Empty string returns 0. Raise ValueError on unknown unit.",
            0
        ));
        // Greenfield con validaciones y casos edge.
        assert!(should_decompose(
            "crea un archivo con una función que valide y convierta formatos, manejando errores y casos vacíos",
            0
        ));
    }

    #[test]
    fn atomizer_accepts_multi_file_work() {
        assert!(should_decompose(
            "añade un endpoint que use el modelo existente y actualiza los tests",
            3
        ));
        assert!(should_decompose("refactoriza el módulo de pagos", 0));
    }

    #[test]
    fn atomizer_accepts_work_in_existing_project() {
        // Proyecto con código y tarea no trivial: descomponer.
        assert!(should_decompose("arregla el cálculo de totales", 12));
    }

    #[test]
    fn atomizer_does_not_decompose_ambiguous_empty_workspace() {
        // Ante la duda, no descompone: el plan solo se justifica si aporta.
        assert!(!should_decompose("haz algo útil", 0));
    }

    #[test]
    fn verification_scope_reads_all_keys_when_present() {
        let step = serde_json::json!({
            "verification_scope": {
                "in_scope": [1],
                "out_of_scope": [3],
                "rationale": "solo lo necesario"
            }
        });
        let scope = parse_verification_scope(&step);
        assert_eq!(scope.in_scope, vec![VerificationLevel::Syntax]);
        assert_eq!(scope.out_of_scope, vec![VerificationLevel::TypeCheck]);
        assert_eq!(scope.rationale, "solo lo necesario");
    }
}
