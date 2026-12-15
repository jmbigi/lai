# CAMBIOS_2026-12-15_INFERENCIA_ACTIVA_MEMORIA

**Fecha:** 2026-12-15
**Reglas aplicables:** 0, 4, 6, 10, 12, 15, 16, 17, 18
**Estado:** implementado y probado en tests; sin campaña e2e de memoria
**Assisted-by:** OpenCode (DeepSeek V4.1 Flash Fast); revisión humana pendiente

---

## Objetivo

Sustituir dos piezas que estaban cableadas pero eran heurísticas o incompletas:

1. **Inferencia activa en selección de herramientas (`tool_rag`)**: dejó de usar
   constantes estáticas por nombre de herramienta y calcula EIG/EFE exactos con
   un POMDP binario dependiente de la consulta (`información de Lindley`).
2. **Recuperación de memoria episódica (`memory_store`)**: dejó de exigir que
   la tarea nueva contuviera la tarea antigua completa; ahora indexa por tokens
   significativos y puntúa solapamiento, resultado aceptado y recencia.

---

## Antes

### `tool_rag.rs`
- `estimate_tool_eig_static` devolvía constantes (`grep=0.8`, `read_file=0.6`,
  `edit=0.3`, ...) independientemente de la consulta.
- `select_tools` marcaba `used_active_inference=true` sin EIG real.
- `generate_plan` inventaba `total_vfe=0.5` y `total_efe=total_eig+0.5`.

### `memory_store.rs`
- `MemoryStore::search` filtraba con `content LIKE %query% OR tags LIKE %query%`
  usando la tarea completa: dos tareas equivalentes con distinto fraseo no se
  recuperaban.
- La puntuación solo daba bonus si el contenido contenía la consulta entera.
- Sin tests de recuperación.

---

## Después

### Inferencia activa exacta (`lai_rust/src/tool_rag.rs`)
- Para cada herramienta se construye un POMDP binario:
  - estados ocultos: `irrelevante` / `relevante`;
  - observaciones: `sin evidencia` / `evidencia`;
  - creencia previa derivada de la relevancia consulta-herramienta (tokens en
    español/inglés y sinónimos por herramienta);
  - matriz de observación según clase: herramientas epistémicas
    (`read_file`, `grep`, `find_files`, `list_dir`, `repo_map`, `load_tools`)
    con mayor sensibilidad; herramientas pragmáticas (`edit`, `write_file`,
    `apply_patch`, ejecución) con sensibilidad menor.
- `información_gain` y `one_step_efe` exactos de `active_inference.rs` calculan
  EIG y EFE por herramienta.
- `select_tools` incluye una herramienta si `EIG > umbral` **o** su relevancia
  previa es alta (`>= 0.5`), evitando descartar herramientas de edición por su
  bajo valor puramente epistémico.
- `generate_plan` usa los valores exactos; `total_vfe = 0.0` (no se inventa un
  valor no calculado) y `total_efe` es la suma de EFE reales.

### Recuperación de memoria (`lai_rust/src/memory_store.rs`)
- `query_tokens` normaliza acentos, separa por no alfanumérico/underscore,
  descarta stopwords español/inglés y tokens de <3 letras.
- `search` filtra por OR de tokens (LIKE por token) con límite de candidatos
  `(limit*20).max(limit).min(500)` y reordena en memoria.
- `compute_relevance_score` añade cobertura de tokens (`0.35 * matched/total`),
  coincidencia de tokens en etiquetas (`+0.1`), bonus de resultado aceptado
  (`+0.08` si contiene `resultado: aceptada`) además de confianza, coincidencia
  exacta, recencia y accesos.
- `determine_match_type` clasifica `Exact`, `Keyword` (solapamiento de tokens),
  `Tag` o `Hybrid`.

---

## Referencias (Regla 17)

- Lindley, D. V. (1956). On a measure of the information provided by an
  experiment. *Annals of Mathematical Statistics*, 27(4), 986–1005. Base del
  expected information gain (mutual information) usado como EIG.
- Da Costa, L., Parr, T., Sajid, N., Veselic, S., Neacsu, V., & Friston, K.
  (2020). Active inference on discrete state-spaces: a synthesis.
  *Journal of Mathematical Psychology*, 99, 102447. arXiv:2001.07203.
- Robertson, S., & Zaragoza, H. (2009). The Probabilistic Relevance Framework:
  BM25 and Beyond. *Foundations and Trends in Information Retrieval*, 3(4),
  333–389. Fundamento de recuperación léxica por términos.
- Shinn, N., Cassano, F., Gopinath, A., Narasimhan, K., & Yao, S. (2023).
  Reflexion: Language Agents with Verbal Reinforcement Learning. arXiv:2303.11366.
  Memoria episódica de feedback para reintentos.
- Cormack, G. V., Clarke, C. L. A., & Buettcher, S. (2009). Reciprocal Rank
  Fusion outperforms Condorcet and individual rank learning methods. SIGIR 2009.
  Fusión híbrida ya existente en `memory_store`.
- Buscador/implementación Rust local: no se usa nube ni API keys (Regla 0/4).

---

## Verificación ejecutada

- `cargo test --lib` (línea base tras cambios): **733 passed, 0 failed, 11 ignored**.
- Nuevos tests:
  - `tool_rag`: `exact_eig_depends_on_query_and_tool_class` y
    `select_tools_reports_exact_nonconstant_eig_values` (4 tests de `tool_rag`
    en verde).
  - `memory_store::retrieval_tests`: 3 tests (normalización de acentos y
    stopwords; recuperación de memoria parafraseada; aceptada por delante de
    rechazada) en verde.
- `cargo clippy --all-targets -- -D warnings`: sin diagnósticos tras corregir
  `sql.push(')')` y simplificar el `if` anidado de `tool_rag`.
- `python scripts/check_metarules.py` (110), `check_docs_index.py`,
  `check_docs_stats.py` y `check_tests.py`: OK tras añadir este documento.

---

## Puntajes honestos y límites

| Capacidad | Antes | Después | Evidencia / límite |
|---|---:|---:|---|
| Inferencia activa / EIG | 35 | 80 | EIG/EFE exactos cableados en selección de herramientas y plan; tests unitarios. No hay aún medición e2e de mejora de tareas contra la heurística estática. |
| Memoria entre sesiones | 45 | 60 | Recuperación por tokens, solapamiento y resultado aceptado con 3 tests. No se ejecutó campaña controlada de `auto` con/sin memoria; no se declara mejora de tasa de éxito. |
| SWE | 25 | 25 | Sin modelo mayor ni campaña nueva medida. |
| Especialistas LoRA | 45 | 45 | Heldout 0/36 vs base 0/36. |
| Otros | — | sin cambio | No se inflan notas sin evidencia nueva. |
