//! Batería pre-registrada de recuperación de memoria (WP6, n=32).
//!
//! Referencia: `DOCS/PREREGISTRO_MEMORIA_RETRIEVAL_2026-12-17.md`.
//! Reproduce el sesgo de candidatos SQL: 65 distractores por tema con mayor
//! confianza que la memoria gold (confianza 0.1). Tus candidatos SQL actuales
//! usan `LIMIT limit*20` ordenado por confianza, por lo que la gold no llega a
//! puntuarse. Tras el fix, Recall@3 debe ser ≥0.90 y MRR ≥0.70.

use lai::memory_store::{MemoryEntry, MemoryStore, MemoryType};

fn episodic(content: &str, confidence: f32, tags: Vec<&str>) -> MemoryEntry {
    let mut entry = MemoryEntry::new(
        MemoryType::Episodic,
        content.to_string(),
        "auto".to_string(),
        None,
        None,
        tags.into_iter().map(|s| s.to_string()).collect(),
        confidence,
        None,
    );
    entry.confidence = confidence;
    entry
}

#[test]
fn memory_retrieval_n32_meets_preregistered_thresholds() {
    let dir = tempfile::tempdir().unwrap();
    let store = MemoryStore::new(dir.path()).unwrap();
    let n = 32usize;
    let mut gold_ids = Vec::new();

    for topic in 0..n {
        let topic_token = format!("topic{topic:02}");
        // 65 distractores con mayor confianza que la memoria gold.
        for j in 0..65 {
            store
                .store(episodic(
                    &format!("tarea {topic_token} distractor {j}"),
                    0.30,
                    vec![],
                ))
                .unwrap();
        }
        let gold = store
            .store(episodic(
                &format!("tarea {topic_token} fix bug parser token parse | resultado: aceptada"),
                0.10,
                vec!["parser"],
            ))
            .unwrap();
        gold_ids.push(gold);
    }

    let mut hits_at_3 = 0usize;
    let mut reciprocal_rank_sum = 0.0_f64;
    let mut missing = Vec::new();

    for (topic, gold_id) in gold_ids.iter().enumerate() {
        let query = format!("topic{topic:02} fix bug parser token parse");
        let results = store
            .search(&query, Some(MemoryType::Episodic), 3, false)
            .unwrap();
        let rank = results
            .iter()
            .position(|result| &result.entry.id == gold_id)
            .map(|index| index + 1);
        if let Some(rank) = rank {
            if rank <= 3 {
                hits_at_3 += 1;
            }
            reciprocal_rank_sum += 1.0 / rank as f64;
        } else {
            missing.push(topic);
        }
    }

    let recall_at_3 = hits_at_3 as f64 / n as f64;
    let mrr = reciprocal_rank_sum / n as f64;
    println!(
        "memoria n={n}: recall@3={recall_at_3:.3} ({hits_at_3}/{n}) MRR={mrr:.3} missing={missing:?}"
    );

    assert!(
        recall_at_3 >= 0.90,
        "Recall@3 {recall_at_3:.3} < 0.90; temas sin recuperar: {missing:?}"
    );
    assert!(mrr >= 0.70, "MRR {mrr:.3} < 0.70");
}

#[test]
fn invalidated_memories_are_excluded_by_default() {
    let dir = tempfile::tempdir().unwrap();
    let store = MemoryStore::new(dir.path()).unwrap();
    let mut invalidated = episodic(
        "tarea topicxx parser token | resultado: aceptada",
        0.9,
        vec!["parser"],
    );
    invalidated.invalidated_by = Some("hash-viejo".to_string());
    store.store(invalidated).unwrap();
    let valid = store
        .store(episodic(
            "tarea topicxx parser token | resultado: aceptada",
            0.9,
            vec!["parser"],
        ))
        .unwrap();
    let results = store
        .search("topicxx parser token", Some(MemoryType::Episodic), 5, false)
        .unwrap();
    assert_eq!(results.len(), 1);
    assert_eq!(results[0].entry.id, valid);
}
