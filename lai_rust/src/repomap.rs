use once_cell::sync::Lazy;
use regex::Regex;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::collections::{BTreeSet, HashMap};
use std::fs;
use std::path::{Path, PathBuf};
use walkdir::WalkDir;

const REPOMAP_CACHE_VERSION: u32 = 1;
const REPOMAP_PARSER_VERSION: &str = "tree-sitter-v1";

/// Directorios que nunca aportan símbolos útiles y pueden ser enormes.
pub fn is_skipped_dir(name: &str) -> bool {
    matches!(
        name,
        ".git"
            | ".hg"
            | ".svn"
            | "target"
            | "node_modules"
            | "__pycache__"
            | ".venv"
            | "venv"
            | "env"
            | ".tox"
            | ".mypy_cache"
            | ".pytest_cache"
            | ".ruff_cache"
            | "dist"
            | "build"
            | ".next"
            | ".cache"
            | ".lai"
            | "coverage"
            | "vendor"
    )
}

/// Extrae declaraciones de Python y Rust de un archivo usando tree-sitter cuando está disponible,
/// y cae a extracción basada en regex para compatibilidad.
///
/// Antes el `repo_map` de `tools.rs` cortaba en el byte 4 (`async fn foo` se
/// convertía en `fn c fn foo`) y no veía `pub fn`/`pub struct`/`enum`/`trait`.
/// Una sola implementación evita que las dos rutas diverjan.
pub fn extract_symbols(content: &str, language: Option<&str>) -> Vec<SymbolInfo> {
    match language {
        Some("rust") => extract_symbols_tree_sitter(content, tree_sitter_rust::LANGUAGE.into()),
        Some("python") => extract_symbols_tree_sitter(content, tree_sitter_python::LANGUAGE.into()),
        Some("javascript") | Some("typescript") => {
            extract_symbols_tree_sitter(content, tree_sitter_javascript::LANGUAGE.into())
        }
        Some("go") => extract_symbols_tree_sitter(content, tree_sitter_go::LANGUAGE.into()),
        Some("cpp") | Some("c") => {
            extract_symbols_tree_sitter(content, tree_sitter_cpp::LANGUAGE.into())
        }
        _ => extract_symbols_regex(content),
    }
}

/// Extrae símbolos usando tree-sitter para un lenguaje específico
pub fn extract_symbols_tree_sitter(
    content: &str,
    language: tree_sitter::Language,
) -> Vec<SymbolInfo> {
    match extract_symbol_details_tree_sitter(content, language) {
        Some(details) => details
            .into_iter()
            .map(|detail| SymbolInfo {
                kind: detail.kind,
                name: detail.name,
                line: detail.line,
            })
            .collect(),
        None => extract_symbols_regex(content),
    }
}

/// Extrae símbolos con sus rangos de bytes. Devuelve `None` si el parser no
/// está disponible o no pudo parsear; el llamador decide el fallback.
pub fn extract_symbol_details_tree_sitter(
    content: &str,
    language: tree_sitter::Language,
) -> Option<Vec<SymbolDetail>> {
    let mut parser = tree_sitter::Parser::new();
    parser.set_language(&language).ok()?;
    let tree = parser.parse(content, None)?;
    let root = tree.root_node();
    let mut symbols = Vec::new();
    extract_symbol_details_from_node(&root, content, &mut symbols);
    Some(symbols)
}

fn extract_symbol_details_from_node(
    node: &tree_sitter::Node,
    source: &str,
    symbols: &mut Vec<SymbolDetail>,
) {
    let node_type = node.kind();

    // Define which node types represent symbols we want to extract
    let (kind, name) = match node_type {
        // Rust
        "function_item" | "function_signature_item" => {
            let name = extract_rust_name(node, source, "function");
            ("fn", name)
        }
        "struct_item" => {
            let name = extract_rust_name(node, source, "struct");
            ("struct", name)
        }
        "enum_item" => {
            let name = extract_rust_name(node, source, "enum");
            ("enum", name)
        }
        "trait_item" => {
            let name = extract_rust_name(node, source, "trait");
            ("trait", name)
        }
        "impl_item" => {
            let name = extract_rust_name(node, source, "impl");
            ("impl", name)
        }
        "mod_item" => {
            let name = extract_rust_name(node, source, "mod");
            ("mod", name)
        }
        "const_item" | "static_item" => {
            let name = extract_rust_name(node, source, "const");
            ("const", name)
        }
        "macro_definition" => {
            let name = extract_rust_name(node, source, "macro");
            ("macro", name)
        }
        // Python
        "function_definition" => {
            let name = extract_python_name(node, source, "function");
            if name.is_empty() {
                // C/C++ usan el mismo kind; probar el declarador de C++.
                let name = extract_cpp_name(node, source, "function");
                ("fn", name)
            } else {
                ("def", name)
            }
        }
        "class_definition" => {
            let name = extract_python_name(node, source, "class");
            ("class", name)
        }
        "async_function_definition" => {
            let name = extract_python_name(node, source, "async function");
            ("async def", name)
        }
        // JavaScript/TypeScript / Go / C/C++
        // Note: function_declaration appears in JS/TS, Go, and C/C++
        // We handle them all here with language-specific extractors
        "function_declaration" | "function_expression" | "arrow_function" => {
            // This will be called for JS/TS, Go, and C/C++
            // The extractor functions will handle language-specific differences
            // since they check the node kind internally
            let name = extract_js_name(node, source, "function");
            if name.is_empty() {
                let name = extract_go_name(node, source, "function");
                if name.is_empty() {
                    let name = extract_cpp_name(node, source, "function");
                    ("fn", name)
                } else {
                    ("fn", name)
                }
            } else {
                ("fn", name)
            }
        }
        "class_declaration" => {
            let name = extract_js_name(node, source, "class");
            if name.is_empty() {
                let name = extract_cpp_name(node, source, "struct");
                ("struct", name)
            } else {
                ("class", name)
            }
        }
        "method_definition" => {
            let name = extract_js_name(node, source, "method");
            if name.is_empty() {
                let name = extract_go_name(node, source, "method");
                if name.is_empty() {
                    let name = extract_cpp_name(node, source, "struct");
                    ("method", name)
                } else {
                    ("method", name)
                }
            } else {
                ("method", name)
            }
        }
        // Go-specific
        "type_declaration" => {
            let name = extract_go_name(node, source, "type");
            ("type", name)
        }
        // C/C++
        "struct_specifier" | "class_specifier" => {
            let name = extract_cpp_name(node, source, "struct");
            ("struct", name)
        }
        _ => {
            // Not a symbol we care about, but still recurse into children
            let mut cursor = node.walk();
            for child in node.children(&mut cursor) {
                extract_symbol_details_from_node(&child, source, symbols);
            }
            return;
        }
    };

    if !name.is_empty() {
        let range = node.byte_range();
        symbols.push(SymbolDetail {
            kind: kind.to_string(),
            name: name.to_string(),
            line: node.start_position().row + 1,
            start_byte: range.start,
            end_byte: range.end,
        });
    }

    // Recursively process children
    let mut cursor = node.walk();
    for child in node.children(&mut cursor) {
        extract_symbol_details_from_node(&child, source, symbols);
    }
}

#[allow(unreachable_patterns)]
#[allow(dead_code)]
fn extract_symbols_from_node(
    node: &tree_sitter::Node,
    source: &str,
    symbols: &mut Vec<SymbolInfo>,
) {
    let node_type = node.kind();

    // Define which node types represent symbols we want to extract
    let (kind, name) = match node_type {
        // Rust
        "function_item" | "function_signature_item" => {
            let name = extract_rust_name(node, source, "function");
            ("fn", name)
        }
        "struct_item" => {
            let name = extract_rust_name(node, source, "struct");
            ("struct", name)
        }
        "enum_item" => {
            let name = extract_rust_name(node, source, "enum");
            ("enum", name)
        }
        "trait_item" => {
            let name = extract_rust_name(node, source, "trait");
            ("trait", name)
        }
        "impl_item" => {
            let name = extract_rust_name(node, source, "impl");
            ("impl", name)
        }
        "mod_item" => {
            let name = extract_rust_name(node, source, "mod");
            ("mod", name)
        }
        "const_item" | "static_item" => {
            let name = extract_rust_name(node, source, "const");
            ("const", name)
        }
        "macro_definition" => {
            let name = extract_rust_name(node, source, "macro");
            ("macro", name)
        }
        // Python
        "function_definition" => {
            let name = extract_python_name(node, source, "function");
            if name.is_empty() {
                // C/C++ usan el mismo kind; probar el declarador de C++.
                let name = extract_cpp_name(node, source, "function");
                ("fn", name)
            } else {
                ("def", name)
            }
        }
        "class_definition" => {
            let name = extract_python_name(node, source, "class");
            ("class", name)
        }
        "async_function_definition" => {
            let name = extract_python_name(node, source, "async function");
            ("async def", name)
        }
        // JavaScript/TypeScript / Go / C/C++
        // Note: function_declaration appears in JS/TS, Go, and C/C++
        // We handle them all here with language-specific extractors
        "function_declaration" | "function_expression" | "arrow_function" => {
            // This will be called for JS/TS, Go, and C/C++
            // The extractor functions will handle language-specific differences
            // since they check the node kind internally
            let name = extract_js_name(node, source, "function");
            if name.is_empty() {
                let name = extract_go_name(node, source, "function");
                if name.is_empty() {
                    let name = extract_cpp_name(node, source, "function");
                    ("fn", name)
                } else {
                    ("fn", name)
                }
            } else {
                ("fn", name)
            }
        }
        "class_declaration" => {
            let name = extract_js_name(node, source, "class");
            if name.is_empty() {
                let name = extract_cpp_name(node, source, "struct");
                ("struct", name)
            } else {
                ("class", name)
            }
        }
        "method_definition" => {
            let name = extract_js_name(node, source, "method");
            if name.is_empty() {
                let name = extract_go_name(node, source, "method");
                if name.is_empty() {
                    let name = extract_cpp_name(node, source, "struct");
                    ("method", name)
                } else {
                    ("method", name)
                }
            } else {
                ("method", name)
            }
        }
        // Go-specific
        "type_declaration" => {
            let name = extract_go_name(node, source, "type");
            ("type", name)
        }
        // C/C++
        "struct_specifier" | "class_specifier" => {
            let name = extract_cpp_name(node, source, "struct");
            ("struct", name)
        }
        _ => {
            // Not a symbol we care about, but still recurse into children
            let mut cursor = node.walk();
            for child in node.children(&mut cursor) {
                extract_symbols_from_node(&child, source, symbols);
            }
            return;
        }
    };

    if !name.is_empty() {
        symbols.push(SymbolInfo {
            kind: kind.to_string(),
            name: name.to_string(),
            line: node.start_position().row + 1,
        });
    }

    // Recursively process children
    let mut cursor = node.walk();
    for child in node.children(&mut cursor) {
        extract_symbols_from_node(&child, source, symbols);
    }
}

fn extract_rust_name(node: &tree_sitter::Node, source: &str, _kind: &str) -> String {
    // For Rust, el nombre de fn es `identifier`; struct/enum/trait usan
    // `type_identifier`.
    for child in node.children(&mut node.walk()) {
        if child.kind() == "identifier" || child.kind() == "type_identifier" {
            return source[child.byte_range()].to_string();
        }
    }
    String::new()
}

fn extract_python_name(node: &tree_sitter::Node, source: &str, _kind: &str) -> String {
    // For Python, the name is the identifier child
    for child in node.children(&mut node.walk()) {
        if child.kind() == "identifier" {
            return source[child.byte_range()].to_string();
        }
    }
    String::new()
}

fn extract_js_name(node: &tree_sitter::Node, source: &str, _kind: &str) -> String {
    // For JS/TS, the name can be in identifier or property_identifier
    for child in node.children(&mut node.walk()) {
        if child.kind() == "identifier" || child.kind() == "property_identifier" {
            return source[child.byte_range()].to_string();
        }
    }
    String::new()
}

fn extract_go_name(node: &tree_sitter::Node, source: &str, _kind: &str) -> String {
    // For Go, the name is typically an identifier; en `type X struct{}` el
    // nombre vive dentro de `type_spec`.
    for child in node.children(&mut node.walk()) {
        if child.kind() == "identifier" || child.kind() == "type_identifier" {
            return source[child.byte_range()].to_string();
        }
        if child.kind() == "type_spec" {
            for grandchild in child.children(&mut child.walk()) {
                if grandchild.kind() == "type_identifier" || grandchild.kind() == "identifier" {
                    return source[grandchild.byte_range()].to_string();
                }
            }
        }
    }
    String::new()
}

fn extract_cpp_name(node: &tree_sitter::Node, source: &str, _kind: &str) -> String {
    // For C/C++, the name is in declarator, function_declarator or field_declarator;
    // en class/struct el nombre es un type_identifier directo.
    for child in node.children(&mut node.walk()) {
        if child.kind() == "type_identifier" {
            return source[child.byte_range()].to_string();
        }
        if matches!(
            child.kind(),
            "field_declarator" | "declarator" | "function_declarator" | "pointer_declarator"
        ) {
            for grandchild in child.children(&mut child.walk()) {
                if grandchild.kind() == "identifier" {
                    return source[grandchild.byte_range()].to_string();
                }
                // `int (*fn)()`: el identifier puede estar más profundo.
                if grandchild.kind() == "function_declarator"
                    || grandchild.kind() == "pointer_declarator"
                {
                    for great in grandchild.children(&mut grandchild.walk()) {
                        if great.kind() == "identifier" {
                            return source[great.byte_range()].to_string();
                        }
                    }
                }
            }
        }
    }
    String::new()
}

/// Fallback: extracción basada en regex para lenguajes sin tree-sitter o en caso de error
pub fn extract_symbols_regex(content: &str) -> Vec<SymbolInfo> {
    let mut symbols = Vec::new();

    for (index, line) in content.lines().enumerate() {
        let trimmed = line.trim_start();
        let (kind, rest) = if let Some(r) = trimmed.strip_prefix("pub async fn ") {
            ("fn", r)
        } else if let Some(r) = trimmed.strip_prefix("async fn ") {
            ("fn", r)
        } else if let Some(r) = trimmed.strip_prefix("pub fn ") {
            ("fn", r)
        } else if let Some(r) = trimmed.strip_prefix("fn ") {
            ("fn", r)
        } else if let Some(r) = trimmed.strip_prefix("pub struct ") {
            ("struct", r)
        } else if let Some(r) = trimmed.strip_prefix("struct ") {
            ("struct", r)
        } else if let Some(r) = trimmed.strip_prefix("pub enum ") {
            ("enum", r)
        } else if let Some(r) = trimmed.strip_prefix("enum ") {
            ("enum", r)
        } else if let Some(r) = trimmed.strip_prefix("pub trait ") {
            ("trait", r)
        } else if let Some(r) = trimmed.strip_prefix("trait ") {
            ("trait", r)
        } else if let Some(r) = trimmed.strip_prefix("pub mod ") {
            ("mod", r)
        } else if let Some(r) = trimmed.strip_prefix("mod ") {
            ("mod", r)
        } else if let Some(r) = trimmed.strip_prefix("pub const ") {
            ("const", r)
        } else if let Some(r) = trimmed.strip_prefix("const ") {
            ("const", r)
        } else if let Some(r) = trimmed.strip_prefix("async def ") {
            ("def", r)
        } else if let Some(r) = trimmed.strip_prefix("def ") {
            ("def", r)
        } else if let Some(r) = trimmed.strip_prefix("class ") {
            ("class", r)
        } else if let Some(r) = trimmed.strip_prefix("function ") {
            ("fn", r)
        } else if let Some(r) = trimmed.strip_prefix("const ") {
            ("const", r)
        } else {
            continue;
        };

        let name = rest
            .split(|c: char| c == '(' || c == '{' || c == '<' || c == ':' || c.is_whitespace())
            .next()
            .unwrap_or("")
            .trim();
        if !name.is_empty() {
            symbols.push(SymbolInfo {
                kind: kind.to_string(),
                name: name.to_string(),
                line: index + 1,
            });
        }
    }

    symbols
}
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FileInfo {
    pub path: PathBuf,
    pub language: Option<String>,
    pub symbols: Vec<SymbolInfo>,
    /// Nombres de funciones/métodos invocados, usados para aproximar un grafo
    /// de referencias entre archivos (no es un PageRank completo).
    #[serde(default)]
    pub call_names: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SymbolInfo {
    pub kind: String,
    pub name: String,
    pub line: usize,
}

/// Símbolo con información de rango para detección de renombrados/eliminaciones.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SymbolDetail {
    pub kind: String,
    pub name: String,
    pub line: usize,
    pub start_byte: usize,
    pub end_byte: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct CachedFile {
    path: PathBuf,
    language: Option<String>,
    hash: String,
    symbols: Vec<SymbolInfo>,
    #[serde(default)]
    call_names: Vec<String>,
}

#[derive(Debug, Serialize, Deserialize)]
struct RepoMapCache {
    version: u32,
    parser: String,
    files: Vec<CachedFile>,
}

pub struct RepoMap {
    pub files: Vec<FileInfo>,
    pub root: PathBuf,
}

static CALL_RE: Lazy<Regex> = Lazy::new(|| Regex::new(r"\b([A-Za-z_][A-Za-z0-9_]*)\s*\(").unwrap());

fn is_call_keyword(name: &str) -> bool {
    matches!(
        name,
        "if" | "for"
            | "while"
            | "match"
            | "switch"
            | "return"
            | "fn"
            | "def"
            | "function"
            | "class"
            | "struct"
            | "enum"
            | "impl"
            | "trait"
            | "mod"
            | "const"
            | "static"
            | "let"
            | "var"
            | "new"
            | "sizeof"
            | "typeof"
            | "catch"
            | "with"
            | "assert"
            | "print"
    )
}

/// Extrae llamadas léxicas (`nombre(`) para construir un grafo aproximado de
/// referencias. Es deliberadamente conservador: no sustituye a un analizador
/// semántico, pero es barato, cacheable y suficiente para ordenar el mapa.
pub fn extract_call_names(content: &str) -> Vec<String> {
    let mut names = BTreeSet::new();
    for capture in CALL_RE.captures_iter(content) {
        if let Some(name) = capture.get(1) {
            let name = name.as_str();
            if name.len() > 1 && !is_call_keyword(name) {
                names.insert(name.to_string());
            }
        }
    }
    names.into_iter().collect()
}

fn content_hash(content: &str) -> String {
    let mut hasher = Sha256::new();
    hasher.update(content.as_bytes());
    format!("{:x}", hasher.finalize())
}

impl RepoMap {
    pub fn new(root: &Path) -> Self {
        Self {
            files: Vec::new(),
            root: root.to_path_buf(),
        }
    }

    /// Ruta canónica de la caché incremental dentro del workspace.
    pub fn cache_path(root: &Path) -> PathBuf {
        root.join(".lai").join("repomap-cache.json")
    }

    pub fn build(root: &Path) -> Self {
        Self::build_with_cache(root, None)
    }

    /// Construye el mapa reutilizando `.lai/repomap-cache.json` e invalidando
    /// por SHA-256 del contenido y versión del parser.
    pub fn build_cached(root: &Path) -> Self {
        let cache_path = Self::cache_path(root);
        Self::build_with_cache(root, Some(&cache_path))
    }

    pub fn build_with_cache(root: &Path, cache_path: Option<&Path>) -> Self {
        let cached = cache_path.and_then(Self::load_cache);
        let mut cache_changed = cached.is_none();
        let cached = cached.unwrap_or_default();

        let mut map = Self::new(root);
        let mut new_cache_files = Vec::new();

        for entry in WalkDir::new(root)
            .sort_by_file_name()
            .into_iter()
            .filter_entry(|e| {
                !e.file_type().is_dir() || !is_skipped_dir(&e.file_name().to_string_lossy())
            })
            .filter_map(|e| e.ok())
        {
            let p = entry.path();
            if !p.is_file() {
                continue;
            }
            let ext = p.extension().and_then(|e| e.to_str()).unwrap_or("");
            let language = match ext {
                "py" => Some("python"),
                "rs" => Some("rust"),
                "js" | "jsx" => Some("javascript"),
                "ts" | "tsx" => Some("typescript"),
                "go" => Some("go"),
                "cpp" | "cc" | "cxx" | "hpp" | "hh" => Some("cpp"),
                "c" | "h" => Some("c"),
                _ => None,
            };
            let Some(language) = language else {
                continue;
            };

            let content = match fs::read_to_string(p) {
                Ok(content) => content,
                Err(_) => continue,
            };
            let language_owned = language.to_string();
            let relative = p.strip_prefix(root).unwrap_or(p).to_path_buf();
            let hash = content_hash(&content);

            let (symbols, call_names) = match cached.get(&relative) {
                Some(entry)
                    if entry.hash == hash && entry.language.as_deref() == Some(language) =>
                {
                    (entry.symbols.clone(), entry.call_names.clone())
                }
                _ => {
                    cache_changed = true;
                    (
                        extract_symbols(&content, Some(language)),
                        extract_call_names(&content),
                    )
                }
            };

            map.files.push(FileInfo {
                path: p.to_path_buf(),
                language: Some(language_owned.clone()),
                symbols: symbols.clone(),
                call_names: call_names.clone(),
            });
            new_cache_files.push(CachedFile {
                path: relative,
                language: Some(language_owned),
                hash,
                symbols,
                call_names,
            });
        }

        if let Some(cache_path) = cache_path {
            if cache_changed || !cache_path.exists() {
                let cache = RepoMapCache {
                    version: REPOMAP_CACHE_VERSION,
                    parser: REPOMAP_PARSER_VERSION.to_string(),
                    files: new_cache_files,
                };
                if let Err(e) = Self::write_cache(cache_path, &cache) {
                    eprintln!(
                        "Aviso: no se pudo escribir la caché de repo map '{}': {e}",
                        cache_path.display()
                    );
                }
            }
        }

        map
    }

    fn load_cache(path: &Path) -> Option<HashMap<PathBuf, CachedFile>> {
        let text = fs::read_to_string(path).ok()?;
        let cache: RepoMapCache = serde_json::from_str(&text).ok()?;
        if cache.version != REPOMAP_CACHE_VERSION || cache.parser != REPOMAP_PARSER_VERSION {
            return None;
        }
        Some(
            cache
                .files
                .into_iter()
                .map(|file| (file.path.clone(), file))
                .collect(),
        )
    }

    fn write_cache(path: &Path, cache: &RepoMapCache) -> Result<(), String> {
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent)
                .map_err(|e| format!("creando '{}': {e}", parent.display()))?;
        }
        let tmp = path.with_extension("json.tmp");
        let json = serde_json::to_string(cache).map_err(|e| format!("serializando caché: {e}"))?;
        fs::write(&tmp, json).map_err(|e| format!("escribiendo '{}': {e}", tmp.display()))?;
        fs::rename(&tmp, path).map_err(|e| format!("renombrando '{}': {e}", path.display()))
    }

    /// Puntuación aproximada de importancia: cuántas llamadas de otros
    /// archivos apuntan a símbolos definidos aquí.
    fn reference_scores(&self) -> Vec<usize> {
        let mut definitions: HashMap<&str, Vec<usize>> = HashMap::new();
        for (idx, file) in self.files.iter().enumerate() {
            let mut seen = BTreeSet::new();
            for symbol in &file.symbols {
                if seen.insert(symbol.name.as_str()) {
                    definitions
                        .entry(symbol.name.as_str())
                        .or_default()
                        .push(idx);
                }
            }
        }

        let mut scores = vec![0usize; self.files.len()];
        for (caller_idx, file) in self.files.iter().enumerate() {
            let mut seen = BTreeSet::new();
            for call in &file.call_names {
                if !seen.insert(call.as_str()) {
                    continue;
                }
                if let Some(targets) = definitions.get(call.as_str()) {
                    for &target in targets {
                        if target != caller_idx {
                            scores[target] = scores[target].saturating_add(1);
                        }
                    }
                }
            }
        }
        scores
    }

    fn query_score(&self, file: &FileInfo, query: &str) -> usize {
        let query = query.to_lowercase();
        let mut score = 0;
        let rel = file
            .path
            .strip_prefix(&self.root)
            .unwrap_or(&file.path)
            .to_string_lossy()
            .to_lowercase();
        if rel.contains(&query) {
            score += 5;
        }
        for symbol in &file.symbols {
            if symbol.name.to_lowercase().contains(&query) {
                score += 3;
            }
        }
        if file
            .call_names
            .iter()
            .any(|call| call.to_lowercase().contains(&query))
        {
            score += 1;
        }
        score
    }

    fn ranked_indices(&self, query: Option<&str>) -> Vec<usize> {
        let references = self.reference_scores();
        let query = query.map(str::trim).filter(|q| !q.is_empty());
        let mut indices: Vec<usize> = (0..self.files.len()).collect();
        indices.sort_by(|&a, &b| {
            let file_a = &self.files[a];
            let file_b = &self.files[b];
            let qa = query.map_or(0, |q| self.query_score(file_a, q));
            let qb = query.map_or(0, |q| self.query_score(file_b, q));
            qb.cmp(&qa)
                .then_with(|| references[b].cmp(&references[a]))
                .then_with(|| file_b.symbols.len().cmp(&file_a.symbols.len()))
                .then_with(|| file_a.path.cmp(&file_b.path))
        });
        indices
    }

    pub fn to_text(&self, max_chars: usize) -> String {
        self.to_text_with_query(max_chars, None)
    }

    /// Igual que `to_text`, pero prioriza archivos relevantes para `query`
    /// (ruta/símbolos/llamadas) y luego por referencias entrantes. Evita que
    /// el truncado por orden alfabético deje fuera el archivo importante.
    pub fn to_text_with_query(&self, max_chars: usize, query: Option<&str>) -> String {
        let mut blocks = Vec::new();
        let mut used = 0usize;
        for idx in self.ranked_indices(query) {
            let file = &self.files[idx];
            if file.symbols.is_empty() {
                continue;
            }
            let rel_path = file.path.strip_prefix(&self.root).unwrap_or(&file.path);
            let block = format!(
                "{}:\n{}",
                rel_path.display(),
                file.symbols
                    .iter()
                    .map(|s| format!("  {} {}", s.kind, s.name))
                    .collect::<Vec<_>>()
                    .join("\n")
            );
            let block_len = block.chars().count();
            if used + block_len > max_chars {
                let remaining = max_chars.saturating_sub(used);
                if remaining > 32 {
                    blocks.push(block.chars().take(remaining).collect::<String>());
                }
                blocks.push("... (truncated)".to_string());
                break;
            }
            blocks.push(block);
            used += block_len;
        }
        if blocks.is_empty() {
            "(no symbols found)".to_string()
        } else {
            blocks.join("\n\n")
        }
    }

    pub fn find_symbol(&self, name: &str) -> Vec<&FileInfo> {
        self.files
            .iter()
            .filter(|f| f.symbols.iter().any(|s| s.name == name))
            .collect()
    }

    pub fn files_by_language(&self, language: &str) -> Vec<&FileInfo> {
        self.files
            .iter()
            .filter(|f| f.language.as_deref() == Some(language))
            .collect()
    }
}
impl Default for RepoMap {
    fn default() -> Self {
        Self::new(Path::new("."))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::TempDir;

    #[test]
    fn extracts_calls_and_filters_keywords() {
        let names = extract_call_names("fn main() { if ready() { helper(); } }");
        assert!(names.contains(&"main".to_string()));
        assert!(names.contains(&"ready".to_string()));
        assert!(names.contains(&"helper".to_string()));
        assert!(!names.contains(&"if".to_string()));
    }

    #[test]
    fn incremental_cache_invalidates_changed_file() {
        let dir = TempDir::new().unwrap();
        std::fs::write(dir.path().join("a.rs"), "pub fn first() {}\n").unwrap();
        let cache = RepoMap::cache_path(dir.path());

        let first = RepoMap::build_with_cache(dir.path(), Some(&cache));
        assert_eq!(first.files.len(), 1);
        assert!(first.files[0].symbols.iter().any(|s| s.name == "first"));
        assert!(cache.exists());

        std::fs::write(
            dir.path().join("a.rs"),
            "pub fn first() {}\npub fn second() {}\n",
        )
        .unwrap();
        let second = RepoMap::build_with_cache(dir.path(), Some(&cache));
        assert!(second.files[0].symbols.iter().any(|s| s.name == "second"));
    }

    #[test]
    fn ranking_prioritizes_query_and_incoming_references() {
        let dir = TempDir::new().unwrap();
        std::fs::write(dir.path().join("defs.rs"), "pub fn helper() {}\n").unwrap();
        std::fs::write(
            dir.path().join("caller.rs"),
            "fn main() { helper(); }\npub fn zzz() {}\n",
        )
        .unwrap();
        std::fs::write(dir.path().join("zzz.rs"), "pub fn unrelated() {}\n").unwrap();

        let map = RepoMap::build(dir.path());
        let text = map.to_text_with_query(10_000, Some("helper"));
        let pos_defs = text.find("defs.rs").unwrap();
        let pos_caller = text.find("caller.rs").unwrap();
        assert!(
            pos_defs < pos_caller,
            "defs.rs debe ir antes que caller.rs:\n{text}"
        );
        assert!(!map.to_text(20).is_empty());
    }

    fn names(content: &str, language: &str) -> Vec<String> {
        extract_symbols(content, Some(language))
            .into_iter()
            .map(|s| s.name)
            .collect()
    }

    #[test]
    fn tree_sitter_extracts_symbols_for_each_language() {
        let rust = "pub struct Token {}\npub fn parse() {}\nimpl Token { fn new() {} }\n";
        let rust_names = names(rust, "rust");
        assert!(rust_names.contains(&"Token".to_string()), "{rust_names:?}");
        assert!(rust_names.contains(&"parse".to_string()), "{rust_names:?}");
        assert!(rust_names.contains(&"new".to_string()), "{rust_names:?}");

        let python = "class Parser:\n    def parse(self):\n        pass\n";
        let python_names = names(python, "python");
        assert!(
            python_names.contains(&"Parser".to_string()),
            "{python_names:?}"
        );
        assert!(
            python_names.contains(&"parse".to_string()),
            "{python_names:?}"
        );

        let js = "function parse() {}\nclass Token {}\n";
        let js_names = names(js, "javascript");
        assert!(js_names.contains(&"parse".to_string()), "{js_names:?}");
        assert!(js_names.contains(&"Token".to_string()), "{js_names:?}");

        let go = "package p\nfunc Parse() {}\ntype Token struct{}\n";
        let go_names = names(go, "go");
        assert!(go_names.contains(&"Parse".to_string()), "{go_names:?}");
        assert!(go_names.contains(&"Token".to_string()), "{go_names:?}");

        let cpp = "class Token {};\nint parse() { return 0; }\n";
        let cpp_names = names(cpp, "cpp");
        assert!(cpp_names.contains(&"Token".to_string()), "{cpp_names:?}");
        assert!(cpp_names.contains(&"parse".to_string()), "{cpp_names:?}");
    }

    #[test]
    fn unknown_language_falls_back_to_regex() {
        let source = "def hello():\n    pass\nclass Thing:\n    pass\n";
        let symbols = extract_symbols(source, Some("cobol"));
        let names: Vec<_> = symbols.iter().map(|s| s.name.as_str()).collect();
        assert!(names.contains(&"hello"), "{names:?}");
        assert!(names.contains(&"Thing"), "{names:?}");
    }

    #[test]
    fn builds_a_multi_language_repository_map() {
        let dir = TempDir::new().unwrap();
        std::fs::write(dir.path().join("lib.rs"), "pub fn rust_entry() {}\n").unwrap();
        std::fs::write(dir.path().join("app.py"), "def python_entry():\n    pass\n").unwrap();
        std::fs::write(dir.path().join("web.js"), "function jsEntry() {}\n").unwrap();
        std::fs::write(
            dir.path().join("main.go"),
            "package main\nfunc goEntry() {}\n",
        )
        .unwrap();
        std::fs::write(
            dir.path().join("native.cpp"),
            "int cppEntry() { return 0; }\n",
        )
        .unwrap();
        std::fs::write(dir.path().join("README.md"), "# not code\n").unwrap();

        let map = RepoMap::build(dir.path());
        for symbol in [
            "rust_entry",
            "python_entry",
            "jsEntry",
            "goEntry",
            "cppEntry",
        ] {
            assert!(
                !map.find_symbol(symbol).is_empty(),
                "missing {symbol}: {:#?}",
                map.files
                    .iter()
                    .map(|f| (&f.path, &f.symbols))
                    .collect::<Vec<_>>()
            );
        }
        assert_eq!(map.files_by_language("rust").len(), 1);
        assert_eq!(map.files_by_language("python").len(), 1);
        assert_eq!(map.files_by_language("go").len(), 1);
        assert_eq!(map.files_by_language("cpp").len(), 1);

        let text = map.to_text_with_query(10_000, Some("python_entry"));
        assert!(text.contains("app.py"), "{text}");
        assert!(text.contains("python_entry"), "{text}");
    }
}
