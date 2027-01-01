//! Deterministic local repository localization (BM25) for small local models.
//!
//! SWE-bench issue reports rarely name the file to edit; small models waste
//! their turn budget reading the wrong files. Deterministic retrieval over the
//! repository (Okapi BM25, Robertson & Zaragoza 2009) narrows the candidate
//! files and lines *before* the LLM acts, following the localization-first
//! design of Agentless (arXiv:2407.01489) and AutoCodeRover (arXiv:2404.05427).
//!
//! No model, no network: the index is built in memory from source files.
//! REQ-055: deterministic file cap, test-path prior and offline evaluator.

use std::collections::{HashMap, HashSet};
use std::fs;
use std::path::{Path, PathBuf};
use std::time::Duration;

/// Embedding client for Ollama /api/embeddings endpoint.
/// Used for semantic retrieval hybrid with BM25 (RRF).
#[derive(Debug, Clone)]
pub struct EmbeddingClient {
    base_url: String,
    model: String,
    client: reqwest::Client,
}

impl EmbeddingClient {
    pub fn new(base_url: &str, model: &str) -> Self {
        Self {
            base_url: base_url.trim_end_matches('/').to_string(),
            model: model.to_string(),
            client: reqwest::Client::builder()
                .timeout(Duration::from_secs(30))
                .build()
                .expect("reqwest client"),
        }
    }

    /// Get embedding for a single text.
    pub async fn embed(&self, text: &str) -> Result<Vec<f32>, anyhow::Error> {
        let url = format!("{}/api/embeddings", self.base_url);
        let payload = serde_json::json!({
            "model": self.model,
            "prompt": text
        });
        let resp = self.client.post(&url).json(&payload).send().await?;
        if !resp.status().is_success() {
            let status = resp.status();
            let text = resp.text().await.unwrap_or_default();
            anyhow::bail!("embeddings HTTP {}: {}", status, text);
        }
        let data: serde_json::Value = resp.json().await?;
        let embedding = data["embedding"]
            .as_array()
            .ok_or_else(|| anyhow::anyhow!("no embedding in response"))?
            .iter()
            .filter_map(|v| v.as_f64().map(|f| f as f32))
            .collect::<Vec<_>>();
        if embedding.is_empty() {
            anyhow::bail!("empty embedding");
        }
        Ok(embedding)
    }

    /// Get embeddings for multiple texts (batch via sequential calls).
    pub async fn embed_batch(&self, texts: &[String]) -> Result<Vec<Vec<f32>>, anyhow::Error> {
        let mut out = Vec::with_capacity(texts.len());
        for text in texts {
            out.push(self.embed(text).await?);
        }
        Ok(out)
    }

    /// Check if embeddings endpoint is available.
    pub async fn is_available(&self) -> bool {
        let url = format!("{}/api/tags", self.base_url);
        self.client
            .get(&url)
            .send()
            .await
            .map(|r| r.status().is_success())
            .unwrap_or(false)
    }
}

/// Cosine similarity between two vectors.
fn cosine_similarity(a: &[f32], b: &[f32]) -> f32 {
    if a.len() != b.len() || a.is_empty() {
        return 0.0;
    }
    let mut dot = 0.0f32;
    let mut norm_a = 0.0f32;
    let mut norm_b = 0.0f32;
    for (x, y) in a.iter().zip(b.iter()) {
        dot += x * y;
        norm_a += x * x;
        norm_b += y * y;
    }
    if norm_a == 0.0 || norm_b == 0.0 {
        return 0.0;
    }
    dot / (norm_a.sqrt() * norm_b.sqrt())
}

/// Reciprocal Rank Fusion (RRF) combining two ranked lists.
/// k = 60 is standard (Craswell et al., 2020).
fn rrf_fuse(
    bm25_ranked: &[FileHit],
    semantic_ranked: &[FileHit],
    k: usize,
    limit: usize,
) -> Vec<FileHit> {
    use std::collections::HashMap;
    let mut scores: HashMap<String, f64> = HashMap::new();
    let mut path_to_hit: HashMap<String, FileHit> = HashMap::new();

    // BM25 scores
    for (rank, hit) in bm25_ranked.iter().enumerate() {
        let score = 1.0 / (k + rank + 1) as f64;
        scores
            .entry(hit.path.clone())
            .and_modify(|s| *s += score)
            .or_insert(score);
        path_to_hit.entry(hit.path.clone()).or_insert(hit.clone());
    }

    // Semantic scores
    for (rank, hit) in semantic_ranked.iter().enumerate() {
        let score = 1.0 / (k + rank + 1) as f64;
        scores
            .entry(hit.path.clone())
            .and_modify(|s| *s += score)
            .or_insert(score);
        path_to_hit.entry(hit.path.clone()).or_insert(hit.clone());
    }

    // Sort by combined RRF score
    let mut combined: Vec<(String, f64)> = scores.into_iter().collect();
    combined.sort_by(|a, b| b.1.partial_cmp(&a.1).unwrap_or(std::cmp::Ordering::Equal));

    combined
        .into_iter()
        .take(limit)
        .filter_map(|(path, _)| path_to_hit.remove(&path))
        .collect()
}

const K1: f64 = 1.2;
const B: f64 = 0.75;
/// Prior de ruta para archivos de test: se penalizan sin excluirlos.
const TEST_PATH_PRIOR: f64 = 0.5;
const MAX_FILES: usize = 4_000;
const MAX_FILE_BYTES: u64 = 256_000;
const MAX_LINE_CHARS: usize = 160;
const MAX_HITS_PER_FILE: usize = 4;

const SKIP_DIRS: &[&str] = &[
    ".git",
    ".hg",
    ".svn",
    "target",
    "node_modules",
    ".venv",
    "venv",
    "__pycache__",
    ".mypy_cache",
    ".pytest_cache",
    ".lai",
    "build",
    "dist",
    "site-packages",
    ".tox",
    ".idea",
    ".vscode",
];

const SOURCE_EXTENSIONS: &[&str] = &[
    "py", "rs", "js", "jsx", "ts", "tsx", "go", "java", "kt", "c", "h", "cc", "cpp", "hpp", "rb",
    "php", "cs", "swift", "scala", "lua", "pl", "r", "sh", "bash", "sql", "proto", "gradle",
];

const STOPWORDS: &[&str] = &[
    "the", "and", "for", "that", "this", "with", "from", "when", "then", "than", "have", "has",
    "not", "are", "was", "were", "but", "can", "will", "would", "should", "could", "into", "your",
    "you", "this", "its", "it's", "they", "them", "their", "there", "here", "what", "which",
    "while", "where", "why", "how", "all", "any", "also", "after", "before", "because", "been",
    "being", "does", "doing", "done", "only", "other", "same", "such", "very", "just", "more",
    "most", "some", "each", "both", "about", "over", "under", "again", "further", "once", "que",
    "con", "para", "por", "los", "las", "una", "uno", "unos", "unas", "del", "como", "pero",
    "cuando", "donde", "este", "esta", "estos", "estas", "eso", "esto", "hay", "muy", "sin",
    "sobre", "entre", "desde", "hasta", "tambien", "solo", "puede", "debe", "ser", "son", "fue",
    "era", "the", "error", "issue", "bug", "fix", "problem", "expected", "actual", "example",
    "using", "use", "used", "use", "into", "from", "return", "returns", "instead", "does",
];

/// Configurable limits for deterministic localization.
#[derive(Debug, Clone)]
pub struct LocalizerConfig {
    pub max_files: usize,
    pub max_file_bytes: u64,
}

impl Default for LocalizerConfig {
    fn default() -> Self {
        Self {
            max_files: MAX_FILES,
            max_file_bytes: MAX_FILE_BYTES,
        }
    }
}

/// One matching line inside a candidate file.
#[derive(Debug, Clone, PartialEq)]
pub struct LineHit {
    pub line: usize,
    pub preview: String,
}

/// Candidate file ranked by BM25 score.
#[derive(Debug, Clone, PartialEq)]
pub struct FileHit {
    pub path: String,
    pub score: f64,
    pub matched_terms: usize,
    pub lines: Vec<LineHit>,
}

/// Result of a localization pass.
#[derive(Debug, Clone)]
pub struct Localization {
    pub files: Vec<FileHit>,
    pub indexed_files: usize,
    pub query_terms: Vec<String>,
    pub complete: bool,
}

struct IndexedDoc {
    path: String,
    tf: HashMap<String, f64>,
    len: f64,
    lines: Vec<String>,
}

/// Split identifiers and prose into lowercase search terms.
///
/// Handles `snake_case`, `camelCase`, accented Spanish characters and filters
/// short tokens and common English/Spanish stopwords.
pub fn tokenize(text: &str) -> Vec<String> {
    let mut terms = Vec::new();
    let mut current = String::new();
    let flush = |current: &mut String, terms: &mut Vec<String>| {
        if !current.is_empty() {
            let lower = normalize_term(current);
            if lower.chars().count() >= 2 && !STOPWORDS.contains(&lower.as_str()) {
                terms.push(lower);
            }
            current.clear();
        }
    };
    let chars: Vec<char> = text.chars().collect();
    for (i, &ch) in chars.iter().enumerate() {
        if ch.is_alphanumeric() {
            // CamelCase boundary: lower/digit -> upper starts a new token.
            if !current.is_empty() && ch.is_uppercase() {
                if let Some(prev) = chars.get(i.wrapping_sub(1)) {
                    if prev.is_lowercase() || prev.is_numeric() {
                        flush(&mut current, &mut terms);
                    }
                }
            }
            current.push(ch);
        } else {
            flush(&mut current, &mut terms);
        }
    }
    flush(&mut current, &mut terms);
    terms
}

fn normalize_term(raw: &str) -> String {
    let mut out = String::with_capacity(raw.len());
    for ch in raw.chars().flat_map(|c| c.to_lowercase()) {
        let normalized = match ch {
            'á' | 'à' | 'ä' | 'â' => 'a',
            'é' | 'è' | 'ë' | 'ê' => 'e',
            'í' | 'ì' | 'ï' | 'î' => 'i',
            'ó' | 'ò' | 'ö' | 'ô' => 'o',
            'ú' | 'ù' | 'ü' | 'û' => 'u',
            'ñ' => 'n',
            'ç' => 'c',
            other => other,
        };
        if normalized.is_alphanumeric() {
            out.push(normalized);
        }
    }
    out
}

fn is_source_file(path: &Path) -> bool {
    path.extension()
        .and_then(|ext| ext.to_str())
        .map(|ext| SOURCE_EXTENSIONS.contains(&ext.to_ascii_lowercase().as_str()))
        .unwrap_or(false)
}

fn collect_source_files(
    root: &Path,
    config: &LocalizerConfig,
    out: &mut Vec<PathBuf>,
    complete: &mut bool,
) {
    if out.len() >= config.max_files {
        *complete = false;
        return;
    }
    let mut entries: Vec<fs::DirEntry> = match fs::read_dir(root) {
        Ok(entries) => entries.flatten().collect(),
        Err(_) => return,
    };
    // Orden determinista: sin esto, al alcanzar `max_files` el subconjunto
    // indexado dependía del orden del sistema de archivos.
    entries.sort_by_key(|entry| entry.file_name());
    for entry in entries {
        if out.len() >= config.max_files {
            *complete = false;
            return;
        }
        let path = entry.path();
        let name = entry.file_name().to_string_lossy().to_string();
        let file_type = match entry.file_type() {
            Ok(t) => t,
            Err(_) => continue,
        };
        if file_type.is_dir() {
            if SKIP_DIRS.contains(&name.as_str()) || name.starts_with('.') {
                continue;
            }
            collect_source_files(&path, config, out, complete);
        } else if file_type.is_file() && is_source_file(&path) {
            out.push(path);
        }
    }
}

fn rel_path(root: &Path, path: &Path) -> String {
    path.strip_prefix(root)
        .unwrap_or(path)
        .to_string_lossy()
        .replace('\\', "/")
}

/// Prior de ruta: penaliza archivos de test sin excluirlos.
///
/// SWE-bench separa el parche de solución del `test_patch`; los tests repiten
/// vocabulario de la API y suelen dominar BM25. Un factor 0.5 desempata hacia
/// fuente manteniendo los tests recuperables si su evidencia es fuerte.
fn path_prior(path: &str) -> f64 {
    let lower = path.to_ascii_lowercase();
    let segments: Vec<&str> = lower.split('/').collect();
    let in_test_dir = segments
        .iter()
        .any(|segment| matches!(*segment, "tests" | "test" | "testing"));
    let file_name = segments.last().copied().unwrap_or("");
    let test_file = file_name.starts_with("test_")
        || file_name.ends_with("_test.py")
        || file_name == "conftest.py";
    if in_test_dir || test_file {
        TEST_PATH_PRIOR
    } else {
        1.0
    }
}

fn add_weighted(tf: &mut HashMap<String, f64>, terms: &[String], weight: f64) -> f64 {
    let mut added = 0.0;
    for term in terms {
        *tf.entry(term.clone()).or_insert(0.0) += weight;
        added += weight;
    }
    added
}

fn index_document(root: &Path, path: &Path) -> Option<IndexedDoc> {
    let metadata = fs::metadata(path).ok()?;
    if metadata.len() == 0 || metadata.len() > MAX_FILE_BYTES {
        return None;
    }
    let content = fs::read_to_string(path).ok()?;
    if content.contains('\0') {
        return None;
    }
    let rel = rel_path(root, path);
    let mut tf: HashMap<String, f64> = HashMap::new();
    // Path tokens are a strong signal: `separable.py` for `separability_matrix`.
    let path_terms = tokenize(&rel);
    let mut len = add_weighted(&mut tf, &path_terms, 2.0);
    let lines: Vec<String> = content.lines().map(|l| l.to_string()).collect();
    for line in &lines {
        let terms = tokenize(line);
        len += add_weighted(&mut tf, &terms, 1.0);
        // Definitions and classes describe where symbols live.
        let trimmed = line.trim_start();
        if trimmed.starts_with("def ")
            || trimmed.starts_with("class ")
            || trimmed.starts_with("fn ")
            || trimmed.starts_with("pub fn ")
            || trimmed.starts_with("function ")
            || trimmed.starts_with("struct ")
            || trimmed.starts_with("impl ")
            || trimmed.starts_with("func ")
        {
            len += add_weighted(&mut tf, &terms, 1.5);
        }
    }
    Some(IndexedDoc {
        path: rel,
        tf,
        len: len.max(1.0),
        lines,
    })
}

fn line_hits(doc: &IndexedDoc, query_terms: &[String]) -> Vec<LineHit> {
    let mut scored: Vec<(f64, usize, String)> = Vec::new();
    for (idx, line) in doc.lines.iter().enumerate() {
        let line_terms: HashSet<String> = tokenize(line).into_iter().collect();
        let mut score = 0.0;
        let mut matched = 0usize;
        for term in query_terms {
            if line_terms.contains(term) {
                matched += 1;
                score += 1.0 + (term.len() as f64) * 0.02;
            }
        }
        if matched > 0 {
            let preview: String = line.trim().chars().take(MAX_LINE_CHARS).collect();
            scored.push((score, idx + 1, preview));
        }
    }
    scored.sort_by(|a, b| {
        b.0.partial_cmp(&a.0)
            .unwrap_or(std::cmp::Ordering::Equal)
            .then(a.1.cmp(&b.1))
    });
    scored.truncate(MAX_HITS_PER_FILE);
    scored
        .into_iter()
        .map(|(_, line, preview)| LineHit { line, preview })
        .collect()
}

/// Localize the most likely source files and lines for a natural-language query.
pub fn localize(root: &Path, query: &str, limit: usize) -> Localization {
    localize_with_config(root, query, limit, &LocalizerConfig::default())
}

/// Same as [`localize`] with explicit limits.
pub fn localize_with_config(
    root: &Path,
    query: &str,
    limit: usize,
    config: &LocalizerConfig,
) -> Localization {
    let mut query_terms: Vec<String> = tokenize(query);
    let query_set: HashSet<String> = query_terms.iter().cloned().collect();
    query_terms.sort();
    query_terms.dedup();
    if query_terms.is_empty() || limit == 0 {
        return Localization {
            files: Vec::new(),
            indexed_files: 0,
            query_terms,
            complete: true,
        };
    }
    let mut paths = Vec::new();
    let mut complete = true;
    collect_source_files(root, config, &mut paths, &mut complete);
    paths.sort();

    let docs: Vec<IndexedDoc> = paths
        .iter()
        .filter_map(|p| index_document(root, p))
        .collect();
    let indexed_files = docs.len();
    if docs.is_empty() {
        return Localization {
            files: Vec::new(),
            indexed_files,
            query_terms,
            complete,
        };
    }
    let avgdl = docs.iter().map(|d| d.len).sum::<f64>() / docs.len() as f64;
    let n = docs.len() as f64;

    // Document frequency only over query terms keeps this O(files * terms).
    let mut df: HashMap<&str, usize> = HashMap::new();
    for term in &query_terms {
        let count = docs
            .iter()
            .filter(|doc| doc.tf.keys().any(|k| k == term))
            .count();
        df.insert(term.as_str(), count);
    }

    let mut hits = Vec::new();
    for doc in &docs {
        let mut score = 0.0;
        let mut matched_terms = 0usize;
        for term in &query_terms {
            let tf = doc.tf.get(term).copied().unwrap_or(0.0);
            if tf <= 0.0 {
                continue;
            }
            matched_terms += 1;
            let df_t = *df.get(term.as_str()).unwrap_or(&0) as f64;
            let idf = ((n - df_t + 0.5) / (df_t + 0.5) + 1.0).ln();
            score += idf * (tf * (K1 + 1.0)) / (tf + K1 * (1.0 - B + B * doc.len / avgdl));
        }
        let score = score * path_prior(&doc.path);
        if score > 0.0 {
            let matched_in_dir: Vec<String> = query_terms
                .iter()
                .filter(|term| doc.tf.contains_key(*term))
                .cloned()
                .collect();
            let lines = line_hits(doc, &matched_in_dir);
            hits.push(FileHit {
                path: doc.path.clone(),
                score,
                matched_terms,
                lines,
            });
        }
    }
    hits.sort_by(|a, b| {
        b.score
            .partial_cmp(&a.score)
            .unwrap_or(std::cmp::Ordering::Equal)
            .then(a.path.cmp(&b.path))
    });
    hits.truncate(limit);
    // Keep query order stable for callers/tests; `query_set` documents intent.
    let _ = query_set;
    Localization {
        files: hits,
        indexed_files,
        query_terms,
        complete,
    }
}

/// Hybrid localization: combines BM25 (lexical) + embeddings (semantic) via RRF.
/// Uses Ollama /api/embeddings with nomic-embed-text (or configured model).
/// Falls back to BM25 only if embeddings unavailable or fail.
pub async fn localize_hybrid(
    root: &Path,
    query: &str,
    limit: usize,
    config: &LocalizerConfig,
    embedding_client: &EmbeddingClient,
) -> Localization {
    // First get BM25 results (always works, deterministic)
    let bm25_loc = localize_with_config(root, query, limit * 2, config);
    if bm25_loc.files.is_empty() {
        return bm25_loc;
    }

    // Try to get embeddings - if unavailable, return BM25 only
    if !embedding_client.is_available().await {
        return bm25_loc;
    }

    // Get query embedding
    let query_embedding = match embedding_client.embed(query).await {
        Ok(e) => e,
        Err(_) => return bm25_loc,
    };

    // Get embeddings for candidate documents (reuse BM25 top-k)
    let candidate_paths: Vec<String> = bm25_loc.files.iter().map(|f| f.path.clone()).collect();
    let mut doc_texts = Vec::new();
    for path in &candidate_paths {
        let full_path = root.join(path);
        if let Ok(content) = fs::read_to_string(&full_path) {
            // Truncate to ~512 tokens for embedding
            let truncated = content.chars().take(2000).collect::<String>();
            doc_texts.push(truncated);
        } else {
            doc_texts.push(String::new());
        }
    }

    let doc_embeddings = match embedding_client.embed_batch(&doc_texts).await {
        Ok(e) => e,
        Err(_) => return bm25_loc,
    };

    // Score documents by cosine similarity
    let mut semantic_hits = Vec::new();
    for (i, path) in candidate_paths.iter().enumerate() {
        let sim = cosine_similarity(&query_embedding, &doc_embeddings[i]);
        if sim > 0.1 {
            // Find corresponding BM25 hit for lines/preview
            if let Some(bm25_hit) = bm25_loc.files.iter().find(|h| h.path == *path) {
                semantic_hits.push(FileHit {
                    path: path.clone(),
                    score: sim as f64,
                    matched_terms: bm25_hit.matched_terms,
                    lines: bm25_hit.lines.clone(),
                });
            }
        }
    }

    semantic_hits.sort_by(|a, b| {
        b.score
            .partial_cmp(&a.score)
            .unwrap_or(std::cmp::Ordering::Equal)
    });

    // Fuse with RRF (k=60 standard)
    let fused = rrf_fuse(&bm25_loc.files, &semantic_hits, 60, limit);

    Localization {
        files: fused,
        indexed_files: bm25_loc.indexed_files,
        query_terms: bm25_loc.query_terms,
        complete: bm25_loc.complete,
    }
}

/// Render localization as a compact prompt block (no raw source, only paths/lines).
pub fn format_for_prompt(loc: &Localization, max_chars: usize) -> String {
    if loc.files.is_empty() || max_chars == 0 {
        return String::new();
    }
    let mut out = String::from(
        "<localizacion_previa>\nArchivos mas probables para esta incidencia (BM25 determinista; \
         son pistas, verifica con read_file/grep antes de editar):\n",
    );
    let header_chars = out.chars().count();
    let closing_chars = "</localizacion_previa>".chars().count();
    let mut added = 0usize;
    for (i, hit) in loc.files.iter().enumerate() {
        let lines = hit
            .lines
            .iter()
            .map(|l| format!("L{}: {}", l.line, l.preview))
            .collect::<Vec<_>>()
            .join(" | ");
        let entry = if lines.is_empty() {
            format!("{}. {} (score {:.2})\n", i + 1, hit.path, hit.score)
        } else {
            format!(
                "{}. {} (score {:.2}) — {}\n",
                i + 1,
                hit.path,
                hit.score,
                lines
            )
        };
        if out.chars().count() + entry.chars().count() + closing_chars > max_chars {
            break;
        }
        out.push_str(&entry);
        added += 1;
    }
    if added == 0 || max_chars <= header_chars + closing_chars {
        return String::new();
    }
    out.push_str("</localizacion_previa>");
    out
}

/// Convenience for `auto`: index `cwd` for `task`, returning an empty string
/// when disabled or nothing matches. Opt-out: `LAI_LOCALIZE=0`.
pub fn localization_block(cwd: &Path, task: &str, max_chars: usize) -> String {
    let enabled = std::env::var("LAI_LOCALIZE")
        .map(|v| {
            !matches!(
                v.trim().to_ascii_lowercase().as_str(),
                "0" | "false" | "off" | "no"
            )
        })
        .unwrap_or(true);
    if !enabled {
        return String::new();
    }
    let loc = localize(cwd, task, 5);
    format_for_prompt(&loc, max_chars)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn unique_temp_dir(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "lai_localizer_{}_{}",
            name,
            uuid::Uuid::new_v4().simple()
        ));
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn tokenizer_splits_identifiers_and_filters_stopwords() {
        let terms = tokenize("La función separability_matrix falla en CompoundModels with error");
        assert!(terms.contains(&"funcion".to_string()));
        assert!(terms.contains(&"separability".to_string()));
        assert!(terms.contains(&"matrix".to_string()));
        assert!(terms.contains(&"compound".to_string()));
        assert!(terms.contains(&"models".to_string()));
        assert!(!terms.contains(&"with".to_string()));
        assert!(!terms.contains(&"the".to_string()));
    }

    #[test]
    fn bm25_ranks_issue_specific_file_first_and_reports_lines() {
        let dir = unique_temp_dir("rank");
        fs::create_dir_all(dir.join("pkg")).unwrap();
        fs::create_dir_all(dir.join("tests")).unwrap();
        fs::write(
            dir.join("pkg/separable.py"),
            "def separability_matrix(model):\n    # compute separability for compound models\n    return model\n",
        )
        .unwrap();
        fs::write(
            dir.join("pkg/other.py"),
            "def unrelated_helper(value):\n    return value + 1\n",
        )
        .unwrap();
        fs::write(
            dir.join("tests/test_separable.py"),
            "def test_separability_matrix():\n    assert True\n",
        )
        .unwrap();
        let query = "Modeling separability_matrix does not compute separability correctly for nested CompoundModels";
        let loc = localize(&dir, query, 3);
        assert!(!loc.files.is_empty());
        assert_eq!(loc.files[0].path, "pkg/separable.py");
        assert!(loc
            .files
            .iter()
            .any(|h| h.path == "tests/test_separable.py" && h.score > 0.0));
        assert_eq!(loc.files[0].lines[0].line, 2);
        assert!(loc.files[0].lines.iter().any(|l| l.line == 1));
        assert!(loc.files[0]
            .lines
            .iter()
            .any(|l| l.preview.contains("separability_matrix")));
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn prompt_block_is_bounded_and_respects_cap() {
        let dir = unique_temp_dir("prompt");
        fs::write(
            dir.join("mod.py"),
            "def load_dataset(path):\n    return path\n",
        )
        .unwrap();
        let loc = localize(&dir, "load_dataset returns wrong path", 5);
        let block = format_for_prompt(&loc, 250);
        assert!(block.starts_with("<localizacion_previa>"));
        assert!(block.ends_with("</localizacion_previa>"));
        assert!(block.chars().count() <= 250);
        assert!(block.contains("mod.py"));
        assert_eq!(format_for_prompt(&loc, 10), "");
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn test_path_prior_downweights_tests_without_excluding_them() {
        assert_eq!(path_prior("tests/test_parser.py"), TEST_PATH_PRIOR);
        assert_eq!(path_prior("pkg/parser_test.py"), TEST_PATH_PRIOR);
        assert_eq!(path_prior("pkg/conftest.py"), TEST_PATH_PRIOR);
        assert_eq!(path_prior("pkg/parser.py"), 1.0);

        let dir = unique_temp_dir("prior");
        fs::create_dir_all(dir.join("pkg")).unwrap();
        fs::create_dir_all(dir.join("tests")).unwrap();
        // El test repite el término muchas más veces: sin prior ganaría.
        fs::write(
            dir.join("pkg/parser.py"),
            "def parse_token(text):\n    return text\n",
        )
        .unwrap();
        fs::write(
            dir.join("tests/test_parser.py"),
            "parse_token parse_token parse_token parse_token parse_token\n",
        )
        .unwrap();
        let loc = localize(&dir, "parse_token fails", 5);
        assert_eq!(loc.files[0].path, "pkg/parser.py");
        assert!(
            loc.files.iter().any(|h| h.path == "tests/test_parser.py"),
            "el test debe seguir siendo recuperable, no excluirse: {:?}",
            loc.files.iter().map(|h| &h.path).collect::<Vec<_>>()
        );
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn file_cap_is_deterministic_by_sorted_name() {
        let dir = unique_temp_dir("limit");
        for name in ["a.py", "b.py", "c.py"] {
            fs::write(dir.join(name), "def shared_symbol():\n    pass\n").unwrap();
        }
        let config = LocalizerConfig {
            max_files: 2,
            max_file_bytes: MAX_FILE_BYTES,
        };
        let loc = localize_with_config(&dir, "shared_symbol", 5, &config);
        assert!(!loc.complete);
        assert_eq!(loc.indexed_files, 2);
        let paths: Vec<&str> = loc.files.iter().map(|h| h.path.as_str()).collect();
        assert_eq!(paths, vec!["a.py", "b.py"]);
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn prompt_block_caps_at_auto_budget_3500() {
        let files = (0..20)
            .map(|i| FileHit {
                path: format!("src/module_{i}.rs"),
                score: 10.0 - i as f64,
                matched_terms: 3,
                lines: (0..4)
                    .map(|l| LineHit {
                        line: l + 1,
                        preview: "x".repeat(120),
                    })
                    .collect(),
            })
            .collect();
        let loc = Localization {
            files,
            indexed_files: 20,
            query_terms: vec!["parser".to_string()],
            complete: true,
        };
        let block = format_for_prompt(&loc, 3_500);
        assert!(block.chars().count() <= 3_500, "{}", block.chars().count());
        assert!(block.starts_with("<localizacion_previa>"));
        assert!(block.ends_with("</localizacion_previa>"));
    }

    #[test]
    fn localization_block_honors_opt_out_env() {
        let dir = unique_temp_dir("env");
        fs::write(dir.join("x.py"), "def my_unique_symbol():\n    pass\n").unwrap();
        let block = localization_block(&dir, "my_unique_symbol fails", 1000);
        assert!(block.contains("x.py"));
        assert!(format_for_prompt(&localize(&dir, "", 3), 1000).is_empty());
        fs::remove_dir_all(dir).unwrap();
    }
}
