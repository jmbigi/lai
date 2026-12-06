use std::fs;
use std::path::{Path, PathBuf};
use walkdir::WalkDir;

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
    let mut parser = tree_sitter::Parser::new();
    if parser.set_language(&language).is_err() {
        return extract_symbols_regex(content);
    }

    let tree = match parser.parse(content, None) {
        Some(t) => t,
        None => return extract_symbols_regex(content),
    };

    let root = tree.root_node();
    let mut symbols = Vec::new();
    extract_symbols_from_node(&root, content, &mut symbols);
    symbols
}

#[allow(unreachable_patterns)]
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
            ("def", name)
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
    // For Rust, the name is typically the first identifier after the keyword
    for child in node.children(&mut node.walk()) {
        if child.kind() == "identifier" {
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
    // For Go, the name is typically an identifier
    for child in node.children(&mut node.walk()) {
        if child.kind() == "identifier" || child.kind() == "type_identifier" {
            return source[child.byte_range()].to_string();
        }
    }
    String::new()
}

fn extract_cpp_name(node: &tree_sitter::Node, source: &str, _kind: &str) -> String {
    // For C/C++, the name is in declarator or field_declarator
    for child in node.children(&mut node.walk()) {
        if child.kind() == "field_declarator" || child.kind() == "declarator" {
            for grandchild in child.children(&mut child.walk()) {
                if grandchild.kind() == "identifier" {
                    return source[grandchild.byte_range()].to_string();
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
#[derive(Debug, Clone)]
pub struct FileInfo {
    pub path: PathBuf,
    pub language: Option<String>,
    pub symbols: Vec<SymbolInfo>,
}
#[derive(Debug, Clone)]
pub struct SymbolInfo {
    pub kind: String,
    pub name: String,
    pub line: usize,
}
pub struct RepoMap {
    pub files: Vec<FileInfo>,
    pub root: PathBuf,
}
impl RepoMap {
    pub fn new(root: &Path) -> Self {
        Self {
            files: Vec::new(),
            root: root.to_path_buf(),
        }
    }
    pub fn build(root: &Path) -> Self {
        let mut map = Self::new(root);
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
            if language.is_none() {
                continue;
            }
            let symbols = fs::read_to_string(p)
                .map(|content| extract_symbols(&content, language))
                .unwrap_or_default();
            map.files.push(FileInfo {
                path: p.to_path_buf(),
                language: language.map(|s| s.to_string()),
                symbols,
            });
        }
        map
    }
    pub fn to_text(&self, max_chars: usize) -> String {
        let mut blocks = Vec::new();
        let mut used = 0;
        for file in &self.files {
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
            let bl = block.len();
            if used + bl > max_chars {
                blocks.push("... (truncated)".to_string());
                break;
            }
            blocks.push(block);
            used += bl;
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
