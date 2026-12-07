//! context_budget.rs - Presupuesto de contexto para modelos locales pequeños.
//!
//! Los modelos locales suelen correr con ventanas de 8k-32k tokens. Un bucle
//! de agente que nunca recorta el historial acaba expulsando la tarea original
//! (el primer mensaje) y el modelo empieza a responder preguntas en vez de
//! editar código. Medido en el piloto del 2026-11-26: el `read_file` de un
//! archivo grande consumía la ventana entera.
//!
//! La estrategia sigue lo que hacen los agentes ligeros actuales
//! (mini-SWE-agent, harness de código con elisión): se conservan el mensaje de
//! sistema y la tarea, se mantienen intactos los turnos recientes y se
//! **eliden** los resultados de herramientas antiguos, que son el 90 % del
//! volumen. No se borran mensajes: cada `tool` debe seguir emparejado con su
//! `tool_call_id` o el protocolo de function calling se rompe.

use crate::llm::Message;
use std::collections::HashMap;

/// Hybrid RAG context budget - combines recency with semantic relevance
/// Hybrid RAG context budget - combines recency with semantic relevance
///
/// This module provides a hybrid approach to context budget management that
/// combines:
/// 1. Recency-based retention (recent messages always kept)
/// 2. Semantic relevance scoring using lightweight embeddings
/// 3. Key entity preservation (file paths, function names, error messages)
/// 4. Token budget awareness
///
/// Simple embedding using feature hashing for lightweight semantic similarity.
/// This avoids needing a full embedding model while still providing useful signals.
#[derive(Debug, Clone, Default)]
pub struct HybridRagBudget {
    /// Cache of message embeddings
    embeddings: HashMap<usize, Vec<f32>>,
    /// Embedding dimension
    dim: usize,
    /// Number of hash functions
    num_hashes: usize,
}

impl HybridRagBudget {
    pub fn new(dim: usize) -> Self {
        Self {
            embeddings: HashMap::new(),
            dim: dim.max(1),
            num_hashes: 4,
        }
    }

    /// Configura dimensión y número de hashes. Un cero se eleva a 1 para no
    /// provocar división por cero ni embeddings vacíos.
    pub fn with_hashes(dim: usize, num_hashes: usize) -> Self {
        Self {
            embeddings: HashMap::new(),
            dim: dim.max(1),
            num_hashes: num_hashes.max(1),
        }
    }

    /// Lee `LAI_RAG_DIM` (default 256) y `LAI_RAG_HASHES` (default 4).
    /// Valores inválidos conservan el default; no se convierten en 0.
    pub fn from_env() -> Self {
        let dim = std::env::var("LAI_RAG_DIM")
            .ok()
            .and_then(|v| v.trim().parse::<usize>().ok())
            .filter(|v| *v > 0)
            .unwrap_or(256);
        let num_hashes = std::env::var("LAI_RAG_HASHES")
            .ok()
            .and_then(|v| v.trim().parse::<usize>().ok())
            .filter(|v| *v > 0)
            .unwrap_or(4);
        Self::with_hashes(dim, num_hashes)
    }

    pub fn dim(&self) -> usize {
        self.dim
    }

    pub fn num_hashes(&self) -> usize {
        self.num_hashes
    }

    /// Compute a lightweight embedding for a text using feature hashing
    pub fn embed_text(&mut self, text: &str) -> Vec<f32> {
        let mut embedding = vec![0.0; self.dim];
        let words: Vec<&str> = text
            .split(|c: char| c.is_whitespace() || c.is_ascii_punctuation())
            .filter(|w| !w.is_empty() && w.len() > 2)
            .collect();

        for word in words {
            let word_lower = word.to_lowercase();
            let hash = Self::hash_string(&word_lower);

            // Multiple hash functions for better distribution
            for i in 0..self.num_hashes {
                let idx = ((hash.wrapping_mul(i as u64 + 1)) % self.dim as u64) as usize;
                embedding[idx] += 1.0;
            }
        }

        // Normalize
        let norm: f32 = embedding.iter().map(|x| x * x).sum::<f32>().sqrt();
        if norm > 0.0 {
            for x in &mut embedding {
                *x /= norm;
            }
        }
        embedding
    }

    fn hash_string(s: &str) -> u64 {
        let mut hash = 0xcbf29ce484222325u64; // FNV offset basis
        for byte in s.bytes() {
            hash ^= byte as u64;
            hash = hash.wrapping_mul(0x100000001b3u64); // FNV prime
        }
        hash
    }

    /// Compute cosine similarity between two embeddings
    pub fn cosine_similarity(a: &[f32], b: &[f32]) -> f32 {
        if a.len() != b.len() {
            return 0.0;
        }
        let dot: f32 = a.iter().zip(b.iter()).map(|(x, y)| x * y).sum();
        let norm_a: f32 = a.iter().map(|x| x * x).sum::<f32>().sqrt();
        let norm_b: f32 = b.iter().map(|x| x * x).sum::<f32>().sqrt();
        if norm_a > 0.0 && norm_b > 0.0 {
            dot / (norm_a * norm_b)
        } else {
            0.0
        }
    }

    /// Score message relevance to a query
    pub fn score_relevance(&mut self, message_idx: usize, message: &Message, query: &str) -> f32 {
        let query_embedding = self.embed_text(query);

        let message_embedding = if let Some(emb) = self.embeddings.get(&message_idx) {
            emb.clone()
        } else {
            let emb = self.embed_text(&message.content);
            self.embeddings.insert(message_idx, emb.clone());
            emb
        };

        Self::cosine_similarity(&query_embedding, &message_embedding)
    }

    /// Extract key entities from text (file paths, function names, etc.)
    pub fn extract_key_entities(text: &str) -> Vec<String> {
        let mut entities = Vec::new();

        // File paths (simple heuristic)
        for part in text.split_whitespace() {
            if part.contains('/')
                && (part.ends_with(".py")
                    || part.ends_with(".rs")
                    || part.ends_with(".js")
                    || part.ends_with(".ts")
                    || part.ends_with(".go")
                    || part.ends_with(".cpp")
                    || part.ends_with(".c")
                    || part.ends_with(".h")
                    || part.ends_with(".hpp")
                    || part.ends_with(".json")
                    || part.ends_with(".toml")
                    || part.ends_with(".yaml")
                    || part.ends_with(".yml"))
            {
                entities.push(part.to_string());
            }
        }

        // Function/method calls (simple regex-like matching)
        for line in text.lines() {
            let trimmed = line.trim();
            let keyword_index = if trimmed.starts_with("fn ")
                || trimmed.starts_with("def ")
                || trimmed.starts_with("function ")
            {
                Some(1)
            } else if trimmed.starts_with("pub fn ") || trimmed.starts_with("async fn ") {
                // "pub fn" / "async fn": el nombre está tras el segundo token.
                Some(2)
            } else {
                None
            };
            if let Some(index) = keyword_index {
                let parts: Vec<&str> = trimmed.split_whitespace().collect();
                if let Some(part) = parts.get(index) {
                    let name = part.split('(').next().unwrap_or(part);
                    if !name.is_empty() {
                        entities.push(name.to_string());
                    }
                }
            }
        }

        // Error messages
        for line in text.lines() {
            if line.contains("error")
                || line.contains("Error")
                || line.contains("panic")
                || line.contains("Exception")
                || line.contains("failed")
                || line.contains("Failed")
            {
                entities.push(line.trim().to_string());
            }
        }

        entities
    }
}

/// RAG-enhanced condense that uses semantic relevance
pub fn condense_hybrid(
    messages: &mut [Message],
    max_chars: usize,
    keep_recent: usize,
    current_task: Option<&str>,
) -> CondenseStats {
    let mut rag = HybridRagBudget::from_env();

    // First, run the standard condense to get a baseline
    let stats = condense(messages, max_chars, keep_recent);

    // If we have a current task, we can do relevance-based refinement
    if let Some(task) = current_task {
        // Extract key entities from the task
        let task_entities = HybridRagBudget::extract_key_entities(task);

        // Score all messages for relevance
        let mut scored_messages: Vec<(usize, f32)> = Vec::new();
        for (idx, msg) in messages.iter().enumerate() {
            // Skip system and first user message (always kept)
            if idx == 0 || (idx == 1 && msg.role == "user") {
                continue;
            }

            // Score based on task entities
            let mut relevance = 0.0f32;
            for entity in &task_entities {
                if msg.content.contains(entity) {
                    relevance += 1.0;
                }
            }

            // Also use semantic similarity
            let semantic_score = rag.score_relevance(idx, msg, task);
            relevance += semantic_score;

            scored_messages.push((idx, relevance));
        }

        // Sort by relevance (ascending - least relevant first)
        scored_messages.sort_by(|a, b| a.1.partial_cmp(&b.1).unwrap_or(std::cmp::Ordering::Equal));

        // If we still need to reduce, we can consider removing low-relevance messages
        // But we're conservative - only do this if we're still over budget after standard condense
        let current_chars = total_chars(messages);
        if current_chars > max_chars {
            // Remove lowest relevance messages until we fit
            for (idx, _) in scored_messages {
                if total_chars(messages) <= max_chars {
                    break;
                }
                // No tocar los mensajes recientes protegidos por recencia.
                if idx >= messages.len().saturating_sub(keep_recent) {
                    continue;
                }
                // Don't remove if it's a tool result: el protocolo de function
                // calling exige que siga emparejado con su tool_call.
                if messages[idx].role == "tool" {
                    continue;
                }
                // Replace with summary marker
                messages[idx].content =
                    format!("[Message removed for budget: low relevance to '{}']", task);
            }
        }
    }

    stats
}

/// Fusión por rangos recíprocos (Reciprocal Rank Fusion, RRF).
///
/// Combina varias ordenaciones sin necesidad de normalizar sus puntuaciones,
/// que es el problema de mezclar coseno (0..1) con recuentos de entidades
/// (0..n). Para cada mensaje: `score = Σ 1/(k + rank_i)`, donde `k` amortigua
/// la influencia de los primeros puestos (valor habitual 60).
///
/// Ordenaciones que se fusionan (Oleada 2.2 del plan maestro):
/// 1. **Recencia** — lo más nuevo primero.
/// 2. **Similitud semántica** con la tarea (embeddings por feature hashing).
/// 3. **Entidades** de la tarea presentes en el mensaje (rutas, símbolos, errores).
///
/// Ventaja frente a sumar puntuaciones: si un mensaje es el mejor en una sola
/// señal pero malo en las demás, RRF lo penaliza menos que una media ponderada,
/// y si es consistentemente bueno, sube. Es el criterio que usa la recuperación
/// híbrida estándar.
pub fn condense_rrf(
    messages: &mut [Message],
    max_chars: usize,
    keep_recent: usize,
    current_task: Option<&str>,
    rrf_k: f32,
) -> CondenseStats {
    let chars_before = total_chars(messages);
    let mut stats = CondenseStats {
        chars_before,
        chars_after: chars_before,
        elided: 0,
    };
    if chars_before <= max_chars || messages.is_empty() {
        return stats;
    }

    let n = messages.len();
    let protected = |idx: usize| -> bool {
        // Sistema, primer mensaje de usuario y la cola reciente no se tocan.
        idx == 0
            || (idx == 1 && messages[idx].role == "user")
            || idx >= n.saturating_sub(keep_recent)
            // Un resultado de herramienta debe seguir emparejado con su tool_call.
            || messages[idx].role == "tool"
    };

    // 1) Recencia: el índice mayor es el más reciente.
    let mut recency: Vec<usize> = (0..n).collect();
    recency.sort_by(|a, b| b.cmp(a));

    // 2) Similitud semántica.
    let mut semantic_rank: Vec<usize> = (0..n).collect();
    let mut entity_rank: Vec<usize> = (0..n).collect();
    if let Some(task) = current_task {
        let mut rag = HybridRagBudget::from_env();
        let entities = HybridRagBudget::extract_key_entities(task);
        let mut sem: Vec<(usize, f32)> = (0..n)
            .map(|i| (i, rag.score_relevance(i, &messages[i], task)))
            .collect();
        sem.sort_by(|a, b| b.1.partial_cmp(&a.1).unwrap_or(std::cmp::Ordering::Equal));
        semantic_rank = sem.into_iter().map(|(i, _)| i).collect();

        let mut ent: Vec<(usize, usize)> = (0..n)
            .map(|i| {
                let hits = entities
                    .iter()
                    .filter(|e| messages[i].content.contains(e.as_str()))
                    .count();
                (i, hits)
            })
            .collect();
        ent.sort_by_key(|(_, hits)| std::cmp::Reverse(*hits));
        entity_rank = ent.into_iter().map(|(i, _)| i).collect();
    }

    // 3) Fusión RRF.
    let mut fused = vec![0.0f32; n];
    let mut add_ranking = |order: &[usize]| {
        for (rank, &idx) in order.iter().enumerate() {
            fused[idx] += 1.0 / (rrf_k + rank as f32);
        }
    };
    add_ranking(&recency);
    if current_task.is_some() {
        add_ranking(&semantic_rank);
        add_ranking(&entity_rank);
    }

    // 4) Eliminar los de menor puntuación fusionada hasta caber.
    let mut removable: Vec<usize> = (0..n).filter(|i| !protected(*i)).collect();
    removable.sort_by(|a, b| {
        fused[*a]
            .partial_cmp(&fused[*b])
            .unwrap_or(std::cmp::Ordering::Equal)
    });

    // Marcador corto a propósito: sustituir un mensaje de 40 caracteres por un
    // aviso de 90 no reduce nada y podía dejar el total por encima del
    // presupuesto (bug detectado por `rrf_keeps_messages_relevant_to_the_task`).
    const MARKER: &str = "[elided]";
    let mut chars = chars_before;
    for idx in removable {
        if chars <= max_chars {
            break;
        }
        let len = messages[idx].content.chars().count();
        let marker_len = MARKER.chars().count();
        // Solo se sustituye si de verdad ahorra espacio.
        if len <= marker_len {
            continue;
        }
        chars = chars.saturating_sub(len).saturating_add(marker_len);
        messages[idx].content = MARKER.to_string();
        stats.elided += 1;
    }
    stats.chars_after = total_chars(messages);
    stats
}

/// Condense with RAG that also preserves key technical content
pub fn condense_rag_preserving(
    messages: &mut [Message],
    max_chars: usize,
    keep_recent: usize,
    current_task: Option<&str>,
) -> CondenseStats {
    // First run standard condense
    let mut stats = condense(messages, max_chars, keep_recent);

    // If we have a task, enhance with RAG
    if let Some(task) = current_task {
        let task_entities = HybridRagBudget::extract_key_entities(task);

        // Find messages with high technical relevance (file paths, functions, errors)
        let mut technical_messages: Vec<usize> = Vec::new();
        for (idx, msg) in messages.iter().enumerate() {
            let msg_entities = HybridRagBudget::extract_key_entities(&msg.content);
            let overlap = task_entities
                .iter()
                .filter(|e| {
                    msg_entities
                        .iter()
                        .any(|me| me.contains(e.as_str()) || e.contains(me.as_str()))
                })
                .count();
            if overlap > 0 {
                technical_messages.push(idx);
            }
        }

        // These messages are more important - ensure they're not elided
        // The standard condense already protects recent messages, but we can also
        // mark these as important
        for idx in technical_messages {
            if idx >= messages.len().saturating_sub(keep_recent) {
                continue; // Already protected by recency
            }
            // If this message was elided, restore a summary
            if messages[idx].role == "tool" && messages[idx].content.contains("elidida") {
                // Keep the elided version but note it's technically relevant
                messages[idx].content.push_str(&format!(
                    "\n[Note: This output contains references to: {}]",
                    task_entities.join(", ")
                ));
            }
        }
    }

    stats.chars_after = total_chars(messages);
    stats
}

/// Estimación conservadora de tokens: ~3 caracteres por token en código.
///
/// No sustituye al tokenizador del modelo (no está disponible sin cargarlo),
/// pero sobreestima ligeramente, que es el lado seguro para un presupuesto.
pub fn estimate_tokens(text: &str) -> usize {
    text.chars().count() / 3 + 1
}

/// Caracteres disponibles para el historial a partir de la ventana del modelo.
///
/// Se reserva el 40 % para el prompt de sistema, las herramientas y la
/// respuesta. El resultado se mide en caracteres porque es lo que podemos
/// contar sin tokenizador.
pub fn budget_chars_from_window(window_tokens: usize) -> usize {
    (window_tokens * 3 * 60) / 100
}

/// Ventana de contexto declarada por el operador (`LAI_CONTEXT_WINDOW`).
///
/// Por defecto 32768, el valor con el que se midió el piloto. No se consulta
/// al servidor: un valor supuesto nunca debe presentarse como medido.
pub fn context_window_from_env() -> usize {
    std::env::var("LAI_CONTEXT_WINDOW")
        .ok()
        .and_then(|value| value.trim().parse::<usize>().ok())
        .filter(|value| *value >= 512) // Allow smaller windows for low-end hardware
        .unwrap_or(32_768)
}

/// Resultado de una condensación, para poder registrarlo en la telemetría.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct CondenseStats {
    pub chars_before: usize,
    pub chars_after: usize,
    pub elided: usize,
}

impl CondenseStats {
    pub fn changed(&self) -> bool {
        self.chars_after < self.chars_before
    }
}

fn total_chars(messages: &[Message]) -> usize {
    messages
        .iter()
        .map(|message| message.content.chars().count())
        .sum()
}

/// Sustituye un resultado de herramienta por un marcador de una línea.
fn elide(content: &str) -> String {
    // Antes se sustituía por un marcador de una línea. El modelo, sin nada que
    // leer, volvía a pedir el mismo archivo y gastaba turnos: en la corrida
    // n=62 del 2026-11-28 hubo hasta 16 condensaciones por instancia y muchas
    // sesiones terminaron sin editar. Ahora se conserva un extracto (cabeza y
    // cola) para que el contenido siga siendo utilizable.
    const KEEP_CHARS: usize = 1_200;
    let total = content.chars().count();
    if total <= KEEP_CHARS {
        return content.to_string();
    }
    let head: String = content.chars().take(KEEP_CHARS / 2).collect();
    let tail: String = content
        .chars()
        .rev()
        .take(KEEP_CHARS / 2)
        .collect::<String>()
        .chars()
        .rev()
        .collect();
    format!(
        "{head}\n\n[... salida elidida: {} caracteres omitidos de una lectura \
         anterior; el extracto de arriba y el de abajo son reales. Pide un rango \
         concreto con read_file (start_line/end_line) si necesitas el resto ...]\n\n{tail}",
        total - KEEP_CHARS
    )
}

/// Recorta un texto largo conservando cabeza y cola.
fn truncate_keep_ends(text: &str, max_chars: usize) -> String {
    if text.chars().count() <= max_chars {
        return text.to_string();
    }
    let keep = max_chars / 2;
    let head: String = text.chars().take(keep).collect();
    let tail: String = text
        .chars()
        .rev()
        .take(keep)
        .collect::<String>()
        .chars()
        .rev()
        .collect();
    let omitted = text.chars().count() - head.chars().count() - tail.chars().count();
    format!("{head}\n\n[... {omitted} caracteres omitidos ...]\n\n{tail}")
}

/// Condensa el historial hasta `max_chars` sin romper el protocolo de tools.
///
/// - Conserva siempre el mensaje de sistema (índice 0) y la tarea original
///   (primer mensaje de usuario).
/// - Conserva intactos los últimos `keep_recent` mensajes.
/// - Elide los resultados de herramientas antiguos.
/// - Si aún no cabe, recorta el contenido de los mensajes de asistente
///   antiguos y, como último recurso, la cola del mensaje de sistema.
///
/// Devuelve estadísticas; si no había nada que hacer, `changed()` es `false`.
pub fn condense(messages: &mut [Message], max_chars: usize, keep_recent: usize) -> CondenseStats {
    let chars_before = total_chars(messages);
    let mut stats = CondenseStats {
        chars_before,
        chars_after: chars_before,
        elided: 0,
    };

    if chars_before <= max_chars || messages.len() <= keep_recent + 2 {
        return stats;
    }

    let keep_recent = keep_recent.min(messages.len().saturating_sub(2));
    let protected_until = messages.len().saturating_sub(keep_recent);
    // El primer mensaje de usuario es la tarea: no se toca.
    let first_user = messages
        .iter()
        .position(|message| message.role == "user")
        .unwrap_or(usize::MAX);

    for (index, message) in messages
        .iter_mut()
        .enumerate()
        .take(protected_until)
        .skip(1)
    {
        if index == first_user {
            continue;
        }
        if message.role == "tool" && message.content.chars().count() > 200 {
            message.content = elide(&message.content);
            stats.elided += 1;
        }
    }

    // Segundo paso: si aun así no cabe (ventanas de 1k-4k tokens con turnos
    // recientes grandes), se eliden también las salidas de herramientas de los
    // turnos recientes, salvo la última: el modelo necesita ver el resultado de
    // lo que acaba de ejecutar.
    if total_chars(messages) > max_chars {
        let last = messages.len().saturating_sub(1);
        for message in messages.iter_mut().take(last).skip(protected_until) {
            if message.role == "tool" && message.content.chars().count() > 200 {
                message.content = elide(&message.content);
                stats.elided += 1;
            }
        }
    }

    // Tercer paso: recortar contenido largo de turnos antiguos de asistente.
    let current = total_chars(messages);
    if current > max_chars {
        let overflow = current - max_chars;
        for index in 1..protected_until {
            if index == first_user {
                continue;
            }
            let message = &mut messages[index];
            if message.role != "assistant" {
                continue;
            }
            let len = message.content.chars().count();
            if len > 400 {
                let target = len.saturating_sub(overflow.min(len / 2)).max(400);
                message.content = truncate_keep_ends(&message.content, target);
            }
            if total_chars(messages) <= max_chars {
                break;
            }
        }
    }

    // Último recurso: recortar la cola del contexto de sistema. Se conserva la
    // cabeza, que es donde el prompt pone las reglas y la tarea.
    let current = total_chars(messages);
    if current > max_chars && !messages.is_empty() {
        let overflow = current - max_chars;
        let len = messages[0].content.chars().count();
        let target = len.saturating_sub(overflow).max(1_000);
        messages[0].content = truncate_keep_ends(&messages[0].content, target);
    }

    stats.chars_after = total_chars(messages);
    stats
}

#[cfg(test)]
mod tests {
    use super::*;

    fn message(role: &str, content: &str) -> Message {
        Message {
            role: role.to_string(),
            content: content.to_string(),
            tool_calls: None,
            tool_call_id: None,
            name: None,
        }
    }

    #[test]
    fn short_conversations_are_untouched() {
        let mut messages = vec![message("system", "reglas"), message("user", "tarea")];
        let before = messages.clone();
        let stats = condense(&mut messages, 10_000, 4);
        assert!(!stats.changed());
        assert_eq!(messages.len(), before.len());
        assert_eq!(messages[0].content, "reglas");
        assert_eq!(messages[1].content, "tarea");
    }

    #[test]
    fn old_tool_outputs_are_elided_and_recent_ones_kept() {
        let big = "x".repeat(5_000);
        let mut messages = vec![
            message("system", "reglas"),
            message("user", "tarea"),
            message("assistant", "leo el archivo"),
            message("tool", &big),
            message("assistant", "edito"),
            message("tool", &big),
            message("assistant", "reciente"),
        ];

        let stats = condense(&mut messages, 8_000, 2);

        assert!(stats.changed());
        assert_eq!(stats.elided, 1, "solo el tool antiguo se elide");
        assert!(
            messages[3].content.contains("elidida"),
            "{}",
            messages[3].content
        );
        assert_eq!(messages[5].content, big, "el tool reciente se conserva");
        assert_eq!(messages[0].content, "reglas");
        assert_eq!(messages[1].content, "tarea");
    }

    #[test]
    fn recent_tool_outputs_are_elided_when_the_budget_is_very_small() {
        let big = "y".repeat(3_000);
        let mut messages = vec![
            message("system", "reglas"),
            message("user", "tarea"),
            message("assistant", "uno"),
            message("tool", &big),
            message("assistant", "dos"),
            message("tool", &big),
            message("assistant", "tres"),
            message("tool", &big),
        ];

        // keep_recent=4 protege los últimos 4 mensajes; aun así el presupuesto
        // obliga a elidir el tool intermedio y conservar solo el último.
        let stats = condense(&mut messages, 2_000, 4);

        assert!(stats.changed());
        assert!(
            messages[7].content.starts_with("yyy"),
            "el último resultado se conserva"
        );
        assert!(messages[3].content.contains("elidida"));
        assert!(messages[5].content.contains("elidida"));
    }

    #[test]
    fn system_and_task_survive_even_when_budget_is_tiny() {
        let mut messages = vec![
            message("system", &"s".repeat(8_000)),
            message("user", "arregla el bug de base.py"),
            message("assistant", &"a".repeat(8_000)),
            message("tool", &"t".repeat(8_000)),
            message("assistant", "final"),
        ];

        condense(&mut messages, 6_000, 1);

        assert!(messages[0].content.starts_with("ssss"));
        assert_eq!(messages[1].content, "arregla el bug de base.py");
        assert!(messages[4].content == "final");
    }

    #[test]
    fn estimate_and_budget_are_conservative() {
        assert_eq!(estimate_tokens("abc"), 2);
        assert!(budget_chars_from_window(8_192) < budget_chars_from_window(32_768));
        assert_eq!(budget_chars_from_window(10_000), 18_000);
    }

    #[test]
    fn truncate_keep_ends_marks_the_omission() {
        let text = "a".repeat(1_000);
        let out = truncate_keep_ends(&text, 100);
        assert!(out.chars().count() < 1_000);
        assert!(out.contains("omitidos"));
    }

    #[test]
    fn embedding_is_normalized_and_zero_for_empty_text() {
        let mut rag = HybridRagBudget::with_hashes(64, 4);
        let embedding = rag.embed_text("parse the token stream");
        assert_eq!(embedding.len(), 64);
        let norm: f32 = embedding.iter().map(|x| x * x).sum::<f32>().sqrt();
        assert!((norm - 1.0).abs() < 1e-5, "norm = {norm}");

        let empty = rag.embed_text("   ...   ");
        assert!(empty.iter().all(|x| *x == 0.0));
    }

    #[test]
    fn cosine_similarity_handles_identity_orthogonality_and_length_mismatch() {
        let mut rag = HybridRagBudget::with_hashes(32, 4);
        let a = rag.embed_text("parser token error");
        let b = rag.embed_text("parser token error");
        assert!((HybridRagBudget::cosine_similarity(&a, &b) - 1.0).abs() < 1e-5);

        let zero = vec![0.0; 32];
        assert_eq!(HybridRagBudget::cosine_similarity(&a, &zero), 0.0);
        assert_eq!(HybridRagBudget::cosine_similarity(&a, &[1.0; 8]), 0.0);
    }

    #[test]
    fn score_relevance_ranks_matching_text_higher_and_caches_embeddings() {
        let mut rag = HybridRagBudget::with_hashes(128, 4);
        let matching = message("assistant", "fix parser token overflow");
        let unrelated = message("assistant", "update the changelog typography");
        let query = "parser token overflow";

        let high = rag.score_relevance(0, &matching, query);
        let low = rag.score_relevance(1, &unrelated, query);
        assert!(high > low, "high={high} low={low}");

        // Segunda llamada usa la caché y devuelve el mismo valor.
        let cached = rag.score_relevance(0, &matching, query);
        assert_eq!(high, cached);
        assert_eq!(rag.embeddings.len(), 2);
    }

    #[test]
    fn extract_key_entities_finds_paths_functions_and_errors() {
        let text =
            "see src/parser/token.rs\npub fn parse_token() {\n}\nerror[E0308]: mismatched types";
        let entities = HybridRagBudget::extract_key_entities(text);
        assert!(entities.iter().any(|e| e == "src/parser/token.rs"));
        assert!(entities.iter().any(|e| e == "parse_token"));
        assert!(entities.iter().any(|e| e.contains("E0308")));
    }

    #[test]
    fn with_hashes_never_accepts_zero() {
        let rag = HybridRagBudget::with_hashes(0, 0);
        assert_eq!(rag.dim(), 1);
        assert_eq!(rag.num_hashes(), 1);
    }

    fn msg(role: &str, content: &str) -> Message {
        Message {
            role: role.into(),
            content: content.into(),
            tool_calls: None,
            tool_call_id: None,
            name: None,
        }
    }

    #[test]
    fn rrf_keeps_messages_relevant_to_the_task() {
        let mut messages = vec![
            msg("system", "You are a coding agent."),
            msg("user", "Fix the parser in src/parser.rs"),
            msg("assistant", "irrelevant chatter about weather and holidays"),
            msg(
                "assistant",
                "looking at src/parser.rs to understand tokenization",
            ),
            msg("assistant", "more unrelated text about cooking recipes"),
            msg("user", "latest message"),
        ];
        // Total ≈209; con 140 solo hay que quitar dos mensajes, así que el
        // relevante (índice 3) debe sobrevivir.
        let stats = condense_rrf(
            &mut messages,
            140,
            1,
            Some("src/parser.rs tokenization bug"),
            60.0,
        );
        assert!(stats.changed(), "debe reducir al superar el presupuesto");
        // El sistema y el primer usuario nunca se tocan.
        assert_eq!(messages[0].content, "You are a coding agent.");
        assert_eq!(messages[1].content, "Fix the parser in src/parser.rs");
        // El mensaje con la ruta de la tarea debe sobrevivir.
        assert!(
            messages[3].content.contains("src/parser.rs"),
            "el mensaje relevante no debe eliminarse: {:?}",
            messages[3].content
        );
        // El más reciente está protegido.
        assert_eq!(messages[5].content, "latest message");
    }

    #[test]
    fn rrf_elides_irrelevant_messages_first() {
        let mut messages = vec![
            msg("system", "sys"),
            msg("user", "task"),
            msg("assistant", "zzz completely unrelated zzz"),
            msg("assistant", "target_symbol is here"),
            msg("user", "recent"),
        ];
        condense_rrf(&mut messages, 60, 1, Some("target_symbol"), 60.0);
        assert!(
            messages[2].content == "[elided]",
            "el mensaje irrelevante debe eliminarse primero: {:?}",
            messages[2].content
        );
        assert!(messages[3].content.contains("target_symbol"));
    }

    #[test]
    fn rrf_does_nothing_when_under_budget() {
        let mut messages = vec![msg("system", "s"), msg("user", "u")];
        let before: Vec<String> = messages.iter().map(|m| m.content.clone()).collect();
        let stats = condense_rrf(&mut messages, 10_000, 1, Some("task"), 60.0);
        assert!(!stats.changed());
        let after: Vec<String> = messages.iter().map(|m| m.content.clone()).collect();
        assert_eq!(before, after);
    }

    #[test]
    fn rrf_never_elides_tool_results() {
        // Un resultado de herramienta debe seguir emparejado con su tool_call.
        let mut messages = vec![
            msg("system", "s"),
            msg("user", "task about alpha"),
            msg("tool", "x".repeat(200).as_str()),
            msg("user", "recent"),
        ];
        condense_rrf(&mut messages, 50, 1, Some("alpha"), 60.0);
        assert!(
            messages[2].content.starts_with("xxxx"),
            "el mensaje tool no debe eliminarse"
        );
    }

    #[test]
    fn rrf_without_task_uses_recency_only() {
        let mut messages = vec![
            msg("system", "s"),
            msg("user", "u"),
            msg("assistant", "old message with plenty of text to remove"),
            msg("assistant", "newer message also long enough to be elided"),
            msg("user", "recent"),
        ];
        // Total ≈100; con 40 hay que elidir hasta dos mensajes.
        condense_rrf(&mut messages, 40, 1, None, 60.0);
        // Sin tarea, lo más reciente se protege y lo más antiguo cae primero.
        assert_eq!(messages[4].content, "recent");
        assert_eq!(messages[2].content, "[elided]");
    }

    #[test]
    fn rrf_stats_are_consistent() {
        let mut messages = vec![
            msg("system", "s"),
            msg("user", "task"),
            msg("assistant", "a".repeat(500).as_str()),
            msg("user", "recent"),
        ];
        let stats = condense_rrf(&mut messages, 100, 1, Some("task"), 60.0);
        assert_eq!(stats.chars_after, total_chars(&messages));
        assert!(stats.elided >= 1);
        assert!(stats.chars_after <= stats.chars_before);
    }

    #[test]
    fn rrf_elided_message_is_marked_not_silently_dropped() {
        let mut messages = vec![
            msg("system", "s"),
            msg("user", "task"),
            msg("assistant", "filler ".repeat(50).as_str()),
            msg("user", "recent"),
        ];
        condense_rrf(&mut messages, 80, 1, Some("task"), 60.0);
        assert!(
            messages[2].content == "[elided]",
            "el hueco debe declararse, no quedar vacío: {:?}",
            messages[2].content
        );
    }

    #[test]
    fn condense_hybrid_respects_budget_and_keeps_task() {
        let big = "z".repeat(6_000);
        let mut paired_tool = message("tool", &big);
        paired_tool.tool_call_id = Some("call-1".into());
        let mut messages = vec![
            message("system", "reglas del proyecto"),
            message("user", "arregla el parser"),
            message("assistant", &big),
            message("assistant", "otro turno largo"),
            message("assistant", &big),
            paired_tool,
            message("assistant", "reciente"),
        ];
        let stats = condense_hybrid(&mut messages, 4_000, 2, Some("arregla el parser"));

        assert_eq!(messages[0].content, "reglas del proyecto");
        assert_eq!(messages[1].content, "arregla el parser");
        assert!(stats.changed(), "debe haber reducido el historial");
        assert!(
            stats.chars_after < stats.chars_before,
            "chars_after={} chars_before={}",
            stats.chars_after,
            stats.chars_before
        );
        // El resultado de herramienta reciente (protegido por recencia) se
        // conserva; el mensaje de asistente de baja relevancia puede elidirse.
        assert!(
            messages[5].content.contains("zzz"),
            "el tool reciente no debe elidirse por completo"
        );
    }
}
