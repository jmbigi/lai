//! memory_store.rs - 4-tier memory system with provenance, invalidation, scope-aware reranking (v5.0)
//! Principles: Provenance tracking, tool-change invalidation, scope-aware reranking, confidence scoring
//! REQ-040: Almacén de memoria persistente de 4 niveles

use rusqlite::{params, Connection, OptionalExtension, Row};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::path::Path;
use std::sync::{Arc, Mutex};
use uuid::Uuid;

#[derive(clap::Subcommand, Debug, Clone, Serialize, Deserialize)]
pub enum CheckpointCommands {
    /// List checkpoints
    List,
    /// Show checkpoint details
    Show {
        #[arg(help = "Checkpoint ID")]
        id: String,
    },
    /// Create checkpoint
    Create {
        #[arg(help = "Description")]
        description: String,
    },
    /// Rollback to checkpoint
    Rollback {
        #[arg(help = "Checkpoint ID")]
        id: String,
    },
    /// Resume from checkpoint (re-run auto from that checkpoint)
    Resume {
        #[arg(help = "Checkpoint ID")]
        id: String,
        #[arg(long, help = "Task description to resume")]
        task: Option<String>,
    },
}

#[derive(clap::Subcommand, Debug, Clone, Serialize, Deserialize)]
pub enum MemoryCommands {
    /// List memories
    List {
        #[arg(long, help = "Memory type (semantic, episodic, working, documentary)")]
        r#type: Option<String>,
    },
    /// Search memories
    Search {
        #[arg(help = "Query")]
        query: String,
        #[arg(long, help = "Memory type")]
        r#type: Option<String>,
        #[arg(long, default_value = "10", help = "Max results")]
        limit: usize,
    },
    /// Store memory
    Store {
        #[arg(help = "Content")]
        content: String,
        #[arg(long, help = "Memory type")]
        r#type: String,
        #[arg(long, help = "Source")]
        source: String,
        #[arg(long, help = "Tags (comma-separated)")]
        tags: Option<String>,
    },
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, Hash)]
pub enum MemoryType {
    Semantic,    // Facts, patterns, learned knowledge
    Episodic,    // Specific task executions, tool results
    Working,     // Current task context, temporary
    Documentary, // Documentation, specs, decisions
}

impl MemoryType {
    pub fn from_string(s: &str) -> Option<Self> {
        match s.to_lowercase().as_str() {
            "semantic" => Some(MemoryType::Semantic),
            "episodic" => Some(MemoryType::Episodic),
            "working" => Some(MemoryType::Working),
            "documentary" => Some(MemoryType::Documentary),
            _ => None,
        }
    }

    pub fn as_str(&self) -> &'static str {
        match self {
            MemoryType::Semantic => "semantic",
            MemoryType::Episodic => "episodic",
            MemoryType::Working => "working",
            MemoryType::Documentary => "documentary",
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MemoryEntry {
    pub id: String,
    pub memory_type: MemoryType,
    pub content: String,
    pub source: String,
    pub tool_name: Option<String>,
    pub tool_definition_hash: Option<String>,
    pub tags: Vec<String>,
    pub confidence: f32,      // 0.0 - 1.0
    pub relevance_score: f32, // Computed at query time
    pub created_at: String,
    pub last_accessed: String,
    pub access_count: u32,
    pub invalidated_by: Option<String>, // tool_definition_hash that invalidated this
    pub invalidated_at: Option<String>,
    pub task_id: Option<String>,
    pub metadata: HashMap<String, serde_json::Value>,
}

impl MemoryEntry {
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        memory_type: MemoryType,
        content: String,
        source: String,
        tool_name: Option<String>,
        tool_definition_hash: Option<String>,
        tags: Vec<String>,
        confidence: f32,
        task_id: Option<String>,
    ) -> Self {
        let now = chrono::Utc::now().to_rfc3339();
        Self {
            id: Uuid::new_v4().to_string(),
            memory_type,
            content,
            source,
            tool_name,
            tool_definition_hash,
            tags,
            confidence,
            relevance_score: 0.0,
            created_at: now.clone(),
            last_accessed: now,
            access_count: 0,
            invalidated_by: None,
            invalidated_at: None,
            task_id,
            metadata: HashMap::new(),
        }
    }

    pub fn is_valid(&self) -> bool {
        self.invalidated_by.is_none()
    }

    pub fn invalidate(&mut self, tool_hash: &str) {
        self.invalidated_by = Some(tool_hash.to_string());
        self.invalidated_at = Some(chrono::Utc::now().to_rfc3339());
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SearchResult {
    pub entry: MemoryEntry,
    pub score: f32,
    pub match_type: MatchType,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub enum MatchType {
    Exact,
    Semantic,
    Tag,
    Keyword,
    Hybrid,
}

pub struct MemoryStore {
    conn: Arc<Mutex<Connection>>,
}

impl MemoryStore {
    pub fn new(working_dir: &Path) -> Result<Self, String> {
        let db_path = working_dir.join(".lai").join("memory.db");
        if let Some(parent) = db_path.parent() {
            std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
        }

        let conn = Connection::open(&db_path).map_err(|e| e.to_string())?;
        let conn = Arc::new(Mutex::new(conn));

        let store = Self { conn };
        store.init_schema()?;
        Ok(store)
    }

    fn init_schema(&self) -> Result<(), String> {
        let conn = self.conn.lock().unwrap();

        conn.execute_batch(
            r#"
            CREATE TABLE IF NOT EXISTS memories (
                id TEXT PRIMARY KEY,
                memory_type TEXT NOT NULL,
                content TEXT NOT NULL,
                source TEXT NOT NULL,
                tool_name TEXT,
                tool_definition_hash TEXT,
                tags TEXT NOT NULL,  -- JSON array
                confidence REAL NOT NULL,
                relevance_score REAL NOT NULL DEFAULT 0.0,
                created_at TEXT NOT NULL,
                last_accessed TEXT NOT NULL,
                access_count INTEGER NOT NULL DEFAULT 0,
                invalidated_by TEXT,
                invalidated_at TEXT,
                task_id TEXT,
                metadata TEXT NOT NULL,  -- JSON object
                embedding BLOB  -- Optional: for semantic search
            );

            CREATE INDEX IF NOT EXISTS idx_memories_type ON memories(memory_type);
            CREATE INDEX IF NOT EXISTS idx_memories_tool_hash ON memories(tool_definition_hash);
            CREATE INDEX IF NOT EXISTS idx_memories_task ON memories(task_id);
            CREATE INDEX IF NOT EXISTS idx_memories_created ON memories(created_at);
            CREATE INDEX IF NOT EXISTS idx_memories_invalidated ON memories(invalidated_by);

            CREATE TABLE IF NOT EXISTS tool_definitions (
                definition_hash TEXT PRIMARY KEY,
                tool_name TEXT NOT NULL,
                input_schema TEXT NOT NULL,
                output_schema TEXT NOT NULL,
                annotations TEXT,
                provider_identity TEXT,
                pinned_version TEXT,
                scope_expiry TEXT,
                created_at TEXT NOT NULL,
                validated_at TEXT,
                is_valid INTEGER NOT NULL DEFAULT 1
            );

            CREATE TABLE IF NOT EXISTS memory_links (
                from_id TEXT NOT NULL,
                to_id TEXT NOT NULL,
                link_type TEXT NOT NULL,  -- "causes", "references", "supersedes", "related"
                created_at TEXT NOT NULL,
                PRIMARY KEY (from_id, to_id, link_type),
                FOREIGN KEY (from_id) REFERENCES memories(id),
                FOREIGN KEY (to_id) REFERENCES memories(id)
            );

            CREATE INDEX IF NOT EXISTS idx_memory_links_from ON memory_links(from_id);
            CREATE INDEX IF NOT EXISTS idx_memory_links_to ON memory_links(to_id);
            "#,
        )
        .map_err(|e| e.to_string())?;

        Ok(())
    }

    pub fn store(&self, entry: MemoryEntry) -> Result<String, String> {
        let conn = self.conn.lock().unwrap();

        let tags_json = serde_json::to_string(&entry.tags).map_err(|e| e.to_string())?;
        let metadata_json = serde_json::to_string(&entry.metadata).map_err(|e| e.to_string())?;

        conn.execute(
            r#"
            INSERT INTO memories (
                id, memory_type, content, source, tool_name, tool_definition_hash,
                tags, confidence, relevance_score, created_at, last_accessed,
                access_count, invalidated_by, invalidated_at, task_id, metadata
            ) VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)
            "#,
            params![
                entry.id,
                entry.memory_type.as_str(),
                entry.content,
                entry.source,
                entry.tool_name,
                entry.tool_definition_hash,
                tags_json,
                entry.confidence,
                entry.relevance_score,
                entry.created_at,
                entry.last_accessed,
                entry.access_count,
                entry.invalidated_by,
                entry.invalidated_at,
                entry.task_id,
                metadata_json,
            ],
        )
        .map_err(|e| e.to_string())?;

        Ok(entry.id)
    }

    pub fn store_many(&self, entries: Vec<MemoryEntry>) -> Result<Vec<String>, String> {
        let mut ids = Vec::new();
        for entry in entries {
            ids.push(self.store(entry)?);
        }
        Ok(ids)
    }

    pub fn search(
        &self,
        query: &str,
        memory_type: Option<MemoryType>,
        limit: usize,
        include_invalidated: bool,
    ) -> Result<Vec<SearchResult>, String> {
        let conn = self.conn.lock().unwrap();

        let mut sql = String::from(
            "SELECT id, memory_type, content, source, tool_name, tool_definition_hash,
                    tags, confidence, relevance_score, created_at, last_accessed,
                    access_count, invalidated_by, invalidated_at, task_id, metadata
             FROM memories WHERE 1=1",
        );

        let mut params_vec: Vec<Box<dyn rusqlite::ToSql>> = Vec::new();

        if let Some(mt) = memory_type {
            sql.push_str(" AND memory_type = ?");
            params_vec.push(Box::new(mt.as_str().to_string()));
        }

        if !include_invalidated {
            sql.push_str(" AND invalidated_by IS NULL");
        }

        // Búsqueda por tokens significativos, no por la tarea completa. Antes
        // `content LIKE %query%` exigía que la tarea nueva contuviera literalmente
        // la tarea antigua entera, por lo que tareas similares con otro fraseo no
        // recuperaban nada. Ahora se recuperan candidatos con al menos un token
        // compartido y se puntúan por solapamiento.
        let tokens = query_tokens(query);
        if tokens.is_empty() {
            sql.push_str(" AND (content LIKE ? OR tags LIKE ?)");
            let like_pattern = format!("%{}%", query);
            params_vec.push(Box::new(like_pattern.clone()));
            params_vec.push(Box::new(like_pattern));
        } else {
            sql.push_str(" AND (");
            for (idx, token) in tokens.iter().enumerate() {
                if idx > 0 {
                    sql.push_str(" OR ");
                }
                sql.push_str("content LIKE ? OR tags LIKE ?");
                let pattern = format!("%{}%", token);
                params_vec.push(Box::new(pattern.clone()));
                params_vec.push(Box::new(pattern));
            }
            sql.push(')');
        }

        // Candidatos: todos los que coinciden por token. Antes se ordenaba por
        // confianza y se cortaba a limit*20 antes de puntuar por solapamiento:
        // una memoria relevante con menor confianza quedaba fuera del Top y
        // nunca se puntuaba (medido en WP6: Recall@3 0/32 con 65 distractores
        // de mayor confianza). El ranking real se hace en Rust y se trunca a
        // `limit` al final.
        let params_refs: Vec<&dyn rusqlite::ToSql> =
            params_vec.iter().map(|b| b.as_ref()).collect();

        let mut stmt = conn.prepare(&sql).map_err(|e| e.to_string())?;
        let rows = stmt
            .query_map(&params_refs[..], |row| self.row_to_entry(row))
            .map_err(|e| e.to_string())?;

        let mut results = Vec::new();
        for row in rows {
            let entry = row.map_err(|e| e.to_string())?;
            let score = self.compute_relevance_score(&entry, query);
            let match_type = self.determine_match_type(&entry, query);
            results.push(SearchResult {
                entry,
                score,
                match_type,
            });
        }

        // Sort by relevance score (hybrid: confidence * keyword_match * recency)
        results.sort_by(|a, b| {
            b.score
                .partial_cmp(&a.score)
                .unwrap_or(std::cmp::Ordering::Equal)
        });

        // `limit` es un límite real: la SQL usa limit*20 para puntuar y el
        // resultado no se truncaba, así que un search(limit=5) podía devolver
        // hasta 100 entradas y contaminar el contexto.
        results.truncate(limit.max(1));

        // Personalización: registrar el uso de lo que se devuelve. Sin esto
        // `access_count` y `last_accessed` nunca avanzaban y la relevancia por
        // uso quedaba congelada (el ranking siempre veía count=0).
        let now = chrono::Utc::now().to_rfc3339();
        for result in &results {
            conn.execute(
                "UPDATE memories SET access_count = access_count + 1, last_accessed = ? WHERE id = ?",
                [&now, &result.entry.id],
            )
            .map_err(|e| format!("No se pudo registrar el acceso a la memoria: {e}"))?;
        }

        Ok(results)
    }

    pub fn search_semantic(
        &self,
        query: &str,
        memory_type: Option<MemoryType>,
        limit: usize,
    ) -> Result<Vec<SearchResult>, String> {
        // For now, fall back to keyword search
        // When embeddings are enabled, this would use vector similarity
        self.search(query, memory_type, limit, false)
    }

    pub fn search_hybrid(
        &self,
        query: &str,
        memory_type: Option<MemoryType>,
        limit: usize,
        scope: SearchScope,
    ) -> Result<Vec<SearchResult>, String> {
        let keyword_results = self.search(query, memory_type.clone(), limit * 2, false)?;
        let semantic_results = self.search_semantic(query, memory_type, limit * 2)?;

        // Reciprocal Rank Fusion
        let mut scores: HashMap<String, (f32, MemoryEntry, MatchType)> = HashMap::new();

        for (rank, result) in keyword_results.iter().enumerate() {
            let rrf_score = 1.0 / (60.0 + rank as f32 + 1.0);
            scores
                .entry(result.entry.id.clone())
                .and_modify(|(s, _, _)| *s += rrf_score)
                .or_insert((rrf_score, result.entry.clone(), result.match_type.clone()));
        }

        for (rank, result) in semantic_results.iter().enumerate() {
            let rrf_score = 1.0 / (60.0 + rank as f32 + 1.0);
            scores
                .entry(result.entry.id.clone())
                .and_modify(|(s, _, _)| *s += rrf_score)
                .or_insert((rrf_score, result.entry.clone(), result.match_type.clone()));
        }

        let mut combined: Vec<SearchResult> = scores
            .into_values()
            .map(|(score, entry, match_type)| SearchResult {
                entry,
                score,
                match_type,
            })
            .collect();

        // Apply scope-aware reranking
        // Per shelfmark evidence: reranking helps code but HURTS memory retrieval (-10.5 pp)
        // So we do NOT rerank for memory scope
        if scope != SearchScope::Memory {
            combined.sort_by(|a, b| {
                b.score
                    .partial_cmp(&a.score)
                    .unwrap_or(std::cmp::Ordering::Equal)
            });
        } else {
            // For memory, use original order (confidence + recency)
            combined.sort_by(|a, b| {
                b.entry
                    .confidence
                    .partial_cmp(&a.entry.confidence)
                    .unwrap_or(std::cmp::Ordering::Equal)
                    .then_with(|| b.entry.last_accessed.cmp(&a.entry.last_accessed))
            });
        }

        combined.truncate(limit);
        Ok(combined)
    }
}

/// Search scope for reranking policy
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SearchScope {
    Code,
    Standards,
    Memory,
}

/// Normaliza texto y devuelve tokens significativos para recuperar memoria.
///
/// Se eliminan acentos, se separa por caracteres no alfanuméricos/underscore y
/// se descartan stopwords muy frecuentes y tokens de menos de 3 letras. Así
/// dos tareas con el mismo tema pero distinto fraseo comparten tokens
/// (`crear`/`crea`, `pytest`, `funcion`, `archivo`) en vez de exigir la cadena
/// completa de la tarea antigua.
fn query_tokens(text: &str) -> Vec<String> {
    const STOPWORDS: &[&str] = &[
        "the",
        "and",
        "for",
        "with",
        "that",
        "this",
        "from",
        "into",
        "your",
        "you",
        "are",
        "was",
        "were",
        "will",
        "have",
        "has",
        "had",
        "not",
        "but",
        "can",
        "que",
        "con",
        "por",
        "para",
        "los",
        "las",
        "una",
        "uno",
        "unos",
        "unas",
        "del",
        "de",
        "la",
        "el",
        "en",
        "y",
        "o",
        "un",
        "una",
        "es",
        "son",
        "como",
        "mas",
        "pero",
        "sus",
        "le",
        "lo",
        "se",
        "al",
        "si",
        "no",
        "crea",
        "crear",
        "crear",
        "haz",
        "hacer",
        "archivo",
        "archivos",
        "file",
        "files",
        "task",
        "tarea",
        "contenido",
        "content",
        "using",
        "use",
        "usa",
        "usar",
        "from",
        "import",
        "return",
        "def",
        "function",
        "module",
        "modulo",
        "test",
        "tests",
        "pytest",
        "codigo",
        "code",
        "este",
        "esta",
        "that",
        "then",
        "than",
        "all",
        "any",
        "one",
        "two",
        "new",
    ];
    let mut out = Vec::new();
    let mut current = String::new();
    let flush = |current: &mut String, out: &mut Vec<String>| {
        let token = std::mem::take(current);
        if token.len() >= 3 && !STOPWORDS.contains(&token.as_str()) && !out.contains(&token) {
            out.push(token);
        }
    };
    for ch in text.chars().flat_map(|c| c.to_lowercase()) {
        let normalized = match ch {
            'á' | 'à' | 'ä' | 'â' => 'a',
            'é' | 'è' | 'ë' | 'ê' => 'e',
            'í' | 'ì' | 'ï' | 'î' => 'i',
            'ó' | 'ò' | 'ö' | 'ô' => 'o',
            'ú' | 'ù' | 'ü' | 'û' => 'u',
            'ñ' => 'n',
            c if c.is_ascii_alphanumeric() => c,
            _ => ' ',
        };
        if normalized == ' ' {
            flush(&mut current, &mut out);
        } else {
            current.push(normalized);
        }
    }
    flush(&mut current, &mut out);
    out
}

fn token_matches(query_token: &str, candidate: &str) -> bool {
    query_token == candidate
        || (query_token.len() >= 4
            && candidate.len() >= 4
            && (candidate.starts_with(query_token) || query_token.starts_with(candidate)))
}

impl MemoryStore {
    fn compute_relevance_score(&self, entry: &MemoryEntry, query: &str) -> f32 {
        let mut score = entry.confidence;

        // Keyword match boost
        let query_lower = query.to_lowercase();
        let content_lower = entry.content.to_lowercase();
        if content_lower.contains(&query_lower) {
            score += 0.3;
        }

        // Solapamiento de tokens (cobertura de la consulta). Es lo que permite
        // recuperar tareas episódicas similares aunque no sean idénticas.
        let q_tokens = query_tokens(query);
        let c_tokens = query_tokens(&entry.content);
        if !q_tokens.is_empty() && !c_tokens.is_empty() {
            let matched = q_tokens
                .iter()
                .filter(|t| c_tokens.iter().any(|c| token_matches(t, c)))
                .count();
            let coverage = matched as f32 / q_tokens.len() as f32;
            score += 0.35 * coverage;
        }

        // Tag match boost (token o frase)
        let any_tag_match = entry.tags.iter().any(|tag| {
            let tag_lower = tag.to_lowercase();
            tag_lower.contains(&query_lower)
                || (!q_tokens.is_empty() && q_tokens.iter().any(|t| tag_lower.contains(t.as_str())))
        });
        if any_tag_match {
            score += 0.1;
        }

        // Resultado de la tarea: una memoria de una tarea aceptada ayuda más
        // que una del mismo tema que fue rechazada.
        if content_lower.contains("resultado: aceptada") {
            score += 0.08;
        }

        // Recency boost (exponential decay over 30 days)
        if let Ok(created) = chrono::DateTime::parse_from_rfc3339(&entry.created_at) {
            let age_days =
                (chrono::Utc::now() - created.with_timezone(&chrono::Utc)).num_days() as f32;
            if age_days < 30.0 {
                score += 0.1 * (1.0 - age_days / 30.0);
            }
        }

        // Access frequency boost
        score += (entry.access_count as f32).ln().max(0.0) * 0.05;

        score.min(1.0)
    }

    fn determine_match_type(&self, entry: &MemoryEntry, query: &str) -> MatchType {
        let query_lower = query.to_lowercase();
        let content_lower = entry.content.to_lowercase();

        if content_lower == query_lower {
            return MatchType::Exact;
        }
        if content_lower.contains(&query_lower) {
            return MatchType::Keyword;
        }
        let q_tokens = query_tokens(query);
        let c_tokens = query_tokens(&entry.content);
        if !q_tokens.is_empty()
            && q_tokens
                .iter()
                .any(|t| c_tokens.iter().any(|c| token_matches(t, c)))
        {
            return MatchType::Keyword;
        }
        for tag in &entry.tags {
            let tag_lower = tag.to_lowercase();
            if tag_lower.contains(&query_lower)
                || (!q_tokens.is_empty() && q_tokens.iter().any(|t| tag_lower.contains(t.as_str())))
            {
                return MatchType::Tag;
            }
        }
        MatchType::Hybrid
    }

    pub fn get(&self, id: &str) -> Result<Option<MemoryEntry>, String> {
        let conn = self.conn.lock().unwrap();

        let mut stmt = conn
            .prepare(
                "SELECT id, memory_type, content, source, tool_name, tool_definition_hash,
                    tags, confidence, relevance_score, created_at, last_accessed,
                    access_count, invalidated_by, invalidated_at, task_id, metadata
             FROM memories WHERE id = ?",
            )
            .map_err(|e| e.to_string())?;

        let entry = stmt
            .query_row([id], |row| self.row_to_entry(row))
            .optional()
            .map_err(|e| e.to_string())?;

        // Update access count
        if entry.is_some() {
            let now_str = chrono::Utc::now().to_rfc3339();
            conn.execute(
                "UPDATE memories SET access_count = access_count + 1, last_accessed = ? WHERE id = ?",
                [&now_str, id],
            ).map_err(|e| e.to_string())?;
        }

        Ok(entry)
    }

    pub fn update(&self, entry: &MemoryEntry) -> Result<(), String> {
        let conn = self.conn.lock().unwrap();

        let tags_json = serde_json::to_string(&entry.tags).map_err(|e| e.to_string())?;
        let metadata_json = serde_json::to_string(&entry.metadata).map_err(|e| e.to_string())?;

        conn.execute(
            r#"
            UPDATE memories SET
                content = ?, source = ?, tool_name = ?, tool_definition_hash = ?,
                tags = ?, confidence = ?, relevance_score = ?, last_accessed = ?,
                access_count = ?, invalidated_by = ?, invalidated_at = ?, metadata = ?
            WHERE id = ?
            "#,
            params![
                entry.content,
                entry.source,
                entry.tool_name,
                entry.tool_definition_hash,
                tags_json,
                entry.confidence,
                entry.relevance_score,
                entry.last_accessed,
                entry.access_count,
                entry.invalidated_by,
                entry.invalidated_at,
                metadata_json,
                entry.id,
            ],
        )
        .map_err(|e| e.to_string())?;

        Ok(())
    }

    pub fn invalidate_by_tool_hash(&self, tool_definition_hash: &str) -> Result<u64, String> {
        let conn = self.conn.lock().unwrap();

        let now = chrono::Utc::now().to_rfc3339();
        let rows = conn.execute(
            "UPDATE memories SET invalidated_by = ?, invalidated_at = ? WHERE tool_definition_hash = ? AND invalidated_by IS NULL",
            [tool_definition_hash, &now, tool_definition_hash],
        ).map_err(|e| e.to_string())?;

        Ok(rows as u64)
    }

    /// Invalida memorias que referencian un archivo modificado (REQ-040:
    /// invalidación por obsolescencia al cambiar un archivo referenciado).
    ///
    /// Una memoria referencia un archivo si tiene el tag `file:<ruta>`
    /// (p. ej. `lai memory store --tags file:src/x.rs ...`), o si
    /// `metadata["file"]` es la ruta, o si `metadata["files"]` (array de
    /// strings) la contiene. La comparación normaliza `\` → `/` y un prefijo
    /// `./`. Devuelve cuántas memorias quedaron invalidadas.
    pub fn invalidate_by_file_change(&self, changed_path: &str) -> Result<u64, String> {
        let target = normalize_memory_path(changed_path);
        let victims: Vec<String> = {
            let conn = self.conn.lock().unwrap();
            let mut stmt = conn
                .prepare("SELECT id, tags, metadata FROM memories WHERE invalidated_by IS NULL")
                .map_err(|e| e.to_string())?;
            let rows = stmt
                .query_map([], |row| {
                    let id: String = row.get(0)?;
                    let tags_json: String = row.get(1)?;
                    let metadata_json: String = row.get(2)?;
                    Ok((id, tags_json, metadata_json))
                })
                .map_err(|e| e.to_string())?;
            let mut victims = Vec::new();
            for row in rows {
                let (id, tags_json, metadata_json) = row.map_err(|e| e.to_string())?;
                let tags: Vec<String> = serde_json::from_str(&tags_json).unwrap_or_default();
                let metadata: HashMap<String, serde_json::Value> =
                    serde_json::from_str(&metadata_json).unwrap_or_default();
                if references_file(&tags, &metadata, &target) {
                    victims.push(id);
                }
            }
            victims
        };
        if victims.is_empty() {
            return Ok(0);
        }
        let now = chrono::Utc::now().to_rfc3339();
        let marker = format!("file-changed:{target}");
        let conn = self.conn.lock().unwrap();
        for id in &victims {
            conn.execute(
                "UPDATE memories SET invalidated_by = ?, invalidated_at = ? WHERE id = ?",
                [&marker, &now, id],
            )
            .map_err(|e| e.to_string())?;
        }
        Ok(victims.len() as u64)
    }

    pub fn register_tool_definition(&self, tool_def: ToolDefinition) -> Result<(), String> {
        let conn = self.conn.lock().unwrap();

        let input_schema =
            serde_json::to_string(&tool_def.input_schema).map_err(|e| e.to_string())?;
        let output_schema =
            serde_json::to_string(&tool_def.output_schema).map_err(|e| e.to_string())?;
        let annotations = tool_def
            .annotations
            .map(|a| serde_json::to_string(&a).unwrap_or_default());

        conn.execute(
            r#"
            INSERT OR REPLACE INTO tool_definitions (
                definition_hash, tool_name, input_schema, output_schema, annotations,
                provider_identity, pinned_version, scope_expiry, created_at, validated_at, is_valid
            ) VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, 1)
            "#,
            params![
                tool_def.definition_hash,
                tool_def.tool_name,
                input_schema,
                output_schema,
                annotations,
                tool_def.provider_identity,
                tool_def.pinned_version,
                tool_def.scope_expiry,
                chrono::Utc::now().to_rfc3339(),
                chrono::Utc::now().to_rfc3339(),
            ],
        )
        .map_err(|e| e.to_string())?;

        Ok(())
    }

    pub fn verify_tool_definition(&self, definition_hash: &str) -> Result<bool, String> {
        let conn = self.conn.lock().unwrap();

        let is_valid: bool = conn
            .query_row(
                "SELECT is_valid FROM tool_definitions WHERE definition_hash = ?",
                [definition_hash],
                |row| row.get(0),
            )
            .optional()
            .map_err(|e| e.to_string())?
            .unwrap_or(false);

        Ok(is_valid)
    }

    pub fn list_memories(
        &self,
        memory_type: Option<MemoryType>,
        limit: usize,
    ) -> Result<Vec<MemoryEntry>, String> {
        let conn = self.conn.lock().unwrap();

        let mut sql = String::from(
            "SELECT id, memory_type, content, source, tool_name, tool_definition_hash,
                    tags, confidence, relevance_score, created_at, last_accessed,
                    access_count, invalidated_by, invalidated_at, task_id, metadata
             FROM memories WHERE invalidated_by IS NULL",
        );

        let mut params_vec: Vec<Box<dyn rusqlite::ToSql>> = Vec::new();

        if let Some(mt) = memory_type {
            sql.push_str(" AND memory_type = ?");
            params_vec.push(Box::new(mt.as_str().to_string()));
        }

        sql.push_str(" ORDER BY last_accessed DESC LIMIT ?");
        params_vec.push(Box::new(limit as i64));

        let params_refs: Vec<&dyn rusqlite::ToSql> =
            params_vec.iter().map(|b| b.as_ref()).collect();

        let mut stmt = conn.prepare(&sql).map_err(|e| e.to_string())?;
        let rows = stmt
            .query_map(&params_refs[..], |row| self.row_to_entry(row))
            .map_err(|e| e.to_string())?;

        let mut entries = Vec::new();
        for row in rows {
            entries.push(row.map_err(|e| e.to_string())?);
        }

        Ok(entries)
    }

    pub fn cleanup_old_working_memories(&self, max_age_days: i64) -> Result<u64, String> {
        let conn = self.conn.lock().unwrap();

        let cutoff = chrono::Utc::now() - chrono::Duration::days(max_age_days);
        let cutoff_str = cutoff.to_rfc3339();

        let rows = conn
            .execute(
                "DELETE FROM memories WHERE memory_type = 'working' AND created_at < ?",
                [cutoff_str],
            )
            .map_err(|e| e.to_string())?;

        Ok(rows as u64)
    }

    fn row_to_entry(&self, row: &Row) -> rusqlite::Result<MemoryEntry> {
        let memory_type_str: String = row.get(1)?;
        let tags_json: String = row.get(6)?;
        let metadata_json: String = row.get(15)?;

        let tags: Vec<String> = serde_json::from_str(&tags_json).unwrap_or_default();
        let metadata: HashMap<String, serde_json::Value> =
            serde_json::from_str(&metadata_json).unwrap_or_default();

        Ok(MemoryEntry {
            id: row.get(0)?,
            memory_type: MemoryType::from_string(&memory_type_str).unwrap_or(MemoryType::Semantic),
            content: row.get(2)?,
            source: row.get(3)?,
            tool_name: row.get(4)?,
            tool_definition_hash: row.get(5)?,
            tags,
            confidence: row.get(7)?,
            relevance_score: row.get(8)?,
            created_at: row.get(9)?,
            last_accessed: row.get(10)?,
            access_count: row.get(11)?,
            invalidated_by: row.get(12)?,
            invalidated_at: row.get(13)?,
            task_id: row.get(14)?,
            metadata,
        })
    }

    pub fn add_link(&self, from_id: &str, to_id: &str, link_type: &str) -> Result<(), String> {
        let conn = self.conn.lock().unwrap();

        let now_str = chrono::Utc::now().to_rfc3339();
        conn.execute(
            "INSERT OR IGNORE INTO memory_links (from_id, to_id, link_type, created_at) VALUES (?, ?, ?, ?)",
            [from_id, to_id, link_type, &now_str],
        ).map_err(|e| e.to_string())?;

        Ok(())
    }

    pub fn get_links(&self, id: &str) -> Result<Vec<(String, String, String)>, String> {
        let conn = self.conn.lock().unwrap();

        let mut stmt = conn
            .prepare(
                "SELECT from_id, to_id, link_type FROM memory_links WHERE from_id = ? OR to_id = ?",
            )
            .map_err(|e| e.to_string())?;

        let rows = stmt
            .query_map([id, id], |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)))
            .map_err(|e| e.to_string())?;

        let mut links = Vec::new();
        for row in rows {
            links.push(row.map_err(|e| e.to_string())?);
        }

        Ok(links)
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ToolDefinition {
    pub definition_hash: String,
    pub tool_name: String,
    pub input_schema: serde_json::Value,
    pub output_schema: serde_json::Value,
    pub annotations: Option<serde_json::Value>,
    pub provider_identity: String,
    pub pinned_version: String,
    pub scope_expiry: String, // RFC3339
}

impl ToolDefinition {
    pub fn compute_hash(
        tool_name: &str,
        input_schema: &serde_json::Value,
        output_schema: &serde_json::Value,
        annotations: &Option<serde_json::Value>,
    ) -> String {
        use sha2::{Digest, Sha256};
        let mut hasher = Sha256::new();
        hasher.update(tool_name.as_bytes());
        hasher.update(serde_json::to_vec(input_schema).unwrap_or_default());
        hasher.update(serde_json::to_vec(output_schema).unwrap_or_default());
        if let Some(a) = annotations {
            hasher.update(serde_json::to_vec(a).unwrap_or_default());
        }
        hex::encode(hasher.finalize())
    }
}

/// Normaliza una ruta para comparar referencias de memoria: separadores `/`,
/// sin prefijo `./` ni espacios extremos.
fn normalize_memory_path(path: &str) -> String {
    let trimmed = path.trim().replace('\\', "/");
    trimmed.strip_prefix("./").unwrap_or(&trimmed).to_string()
}

/// ¿La memoria (tags + metadata) referencia `normalized_path`?
/// Ver `MemoryStore::invalidate_by_file_change`.
fn references_file(
    tags: &[String],
    metadata: &HashMap<String, serde_json::Value>,
    normalized_path: &str,
) -> bool {
    let tag_hit = tags.iter().any(|t| {
        t.strip_prefix("file:")
            .is_some_and(|p| normalize_memory_path(p) == normalized_path)
    });
    if tag_hit {
        return true;
    }
    if metadata
        .get("file")
        .and_then(|v| v.as_str())
        .is_some_and(|p| normalize_memory_path(p) == normalized_path)
    {
        return true;
    }
    metadata
        .get("files")
        .and_then(|v| v.as_array())
        .is_some_and(|arr| {
            arr.iter()
                .filter_map(|v| v.as_str())
                .any(|p| normalize_memory_path(p) == normalized_path)
        })
}

#[cfg(test)]
mod retrieval_tests {
    use super::*;

    fn episodic(content: &str, tags: Vec<&str>) -> MemoryEntry {
        MemoryEntry::new(
            MemoryType::Episodic,
            content.to_string(),
            "test".to_string(),
            None,
            None,
            tags.into_iter().map(|s| s.to_string()).collect(),
            0.5,
            None,
        )
    }

    #[test]
    fn search_respects_limit_and_updates_access_stats() {
        let dir = tempfile::tempdir().unwrap();
        let store = MemoryStore::new(dir.path()).unwrap();
        for index in 0..5 {
            store
                .store(episodic(
                    &format!("csv parser numero {index}"),
                    vec!["csv", "parser"],
                ))
                .unwrap();
        }

        let first = store.search("csv", None, 2, false).unwrap();
        assert_eq!(first.len(), 2, "limit debe truncar el resultado");
        assert!(
            first.iter().all(|result| result.entry.access_count == 0),
            "la lectura previa al update no debe traer accesos"
        );

        let second = store.search("csv", None, 2, false).unwrap();
        assert_eq!(second.len(), 2);
        assert!(
            second.iter().all(|result| result.entry.access_count >= 1),
            "search debe registrar el acceso de lo devuelto"
        );
    }

    #[test]
    fn query_tokens_normalize_accents_and_drop_stopwords() {
        let tokens = query_tokens("Crear una función que parsee el CSV y los archivos");
        assert!(tokens.contains(&"funcion".to_string()));
        assert!(tokens.contains(&"parsee".to_string()));
        assert!(tokens.contains(&"csv".to_string()));
        assert!(!tokens.contains(&"una".to_string()));
        assert!(!tokens.contains(&"los".to_string()));
        assert!(query_tokens("   ...   ").is_empty());
    }

    #[test]
    fn search_recovers_paraphrased_episodic_memory() {
        let dir = tempfile::tempdir().unwrap();
        let store = MemoryStore::new(dir.path()).unwrap();
        store
            .store(episodic(
                "tarea: script python para parsear csv | resultado: aceptada | archivos: parser.py",
                vec!["auto", "csv"],
            ))
            .unwrap();
        store
            .store(episodic(
                "tarea: crear servidor http en node | resultado: aceptada | archivos: server.js",
                vec!["auto"],
            ))
            .unwrap();

        let results = store
            .search(
                "Create a Python function to parse a CSV file",
                Some(MemoryType::Episodic),
                5,
                false,
            )
            .unwrap();
        assert!(!results.is_empty(), "debe recuperar memoria similar");
        assert!(results[0].entry.content.contains("csv"));
        assert_eq!(results[0].match_type, MatchType::Keyword);
        assert!(results[0].score > results[0].entry.confidence);
    }

    #[test]
    fn accepted_memory_outranks_rejected_same_topic() {
        let dir = tempfile::tempdir().unwrap();
        let store = MemoryStore::new(dir.path()).unwrap();
        store
            .store(episodic(
                "tarea: implementar parser csv con pytest | resultado: rechazada | motivos: tests fallan",
                vec!["auto"],
            ))
            .unwrap();
        store
            .store(episodic(
                "tarea: implementar parser csv con pytest | resultado: aceptada | archivos: parser.py",
                vec!["auto"],
            ))
            .unwrap();
        let results = store
            .search(
                "implementar parser csv pytest",
                Some(MemoryType::Episodic),
                5,
                false,
            )
            .unwrap();
        assert_eq!(results.len(), 2);
        assert!(results[0].entry.content.contains("aceptada"));
        assert!(results[0].score > results[1].score);
    }
}

#[cfg(test)]
mod file_invalidation_tests {
    use super::*;

    fn entry_with(
        content: &str,
        tags: Vec<&str>,
        metadata: Vec<(&str, serde_json::Value)>,
    ) -> MemoryEntry {
        let mut entry = MemoryEntry::new(
            MemoryType::Semantic,
            content.to_string(),
            "test".to_string(),
            None,
            None,
            tags.into_iter().map(str::to_string).collect(),
            0.9,
            None,
        );
        for (k, v) in metadata {
            entry.metadata.insert(k.to_string(), v);
        }
        entry
    }

    #[test]
    fn invalidate_by_file_change_matches_tag_metadata_and_normalizes() {
        let dir = tempfile::tempdir().unwrap();
        let store = MemoryStore::new(dir.path()).unwrap();
        let by_tag = entry_with(
            "el parser csv vive en parser.py",
            vec!["file:src/parser.rs"],
            vec![],
        );
        let by_meta_file = entry_with(
            "nota sobre config",
            vec![],
            vec![("file", serde_json::json!("config.yaml"))],
        );
        let by_meta_files = entry_with(
            "varios archivos",
            vec![],
            vec![("files", serde_json::json!(["src/a.rs", "src/b.rs"]))],
        );
        let unrelated = entry_with("sin relación", vec!["otra"], vec![]);
        for e in [by_tag, by_meta_file, by_meta_files, unrelated] {
            store.store(e).unwrap();
        }

        // Ruta con separador Windows y prefijo `./` normaliza igual.
        assert_eq!(
            store
                .invalidate_by_file_change(".\\src\\parser.rs")
                .unwrap(),
            1
        );
        assert_eq!(store.invalidate_by_file_change("config.yaml").unwrap(), 1);
        assert_eq!(store.invalidate_by_file_change("src/b.rs").unwrap(), 1);
        // Segunda pasada: ya invalidada, no cuenta de nuevo.
        assert_eq!(store.invalidate_by_file_change("src/parser.rs").unwrap(), 0);
        // Archivo no referenciado no invalida nada.
        assert_eq!(store.invalidate_by_file_change("README.md").unwrap(), 0);

        // Las invalidadas salen de búsquedas normales pero siguen visibles
        // con include_invalidated (trazabilidad de la invalidación).
        let found = store.search("parser", None, 5, false).unwrap();
        assert!(found.is_empty());
        let all = store.search("parser", None, 5, true).unwrap();
        assert_eq!(all.len(), 1);
        assert_eq!(
            all[0].entry.invalidated_by.as_deref(),
            Some("file-changed:src/parser.rs")
        );
        let active = store.list_memories(None, 10).unwrap();
        assert_eq!(active.len(), 1);
        assert!(active[0].content.contains("sin relación"));
    }

    #[test]
    fn references_file_handles_slashes_and_dot_slash() {
        let tags = vec!["file:./src/x.rs".to_string()];
        let meta = HashMap::new();
        assert!(references_file(
            &tags,
            &meta,
            &normalize_memory_path("src/x.rs")
        ));
        assert!(references_file(
            &tags,
            &meta,
            &normalize_memory_path(".\\src\\x.rs")
        ));
        assert!(!references_file(
            &tags,
            &meta,
            &normalize_memory_path("src/y.rs")
        ));
    }
}
