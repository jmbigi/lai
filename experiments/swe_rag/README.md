# RAG SWE (categoría 14) — preflight F0/F1

Corpus y auditoría de recuperación para el plan
`DOCS/PLAN_RAG_SWE_2026-12-24.md`. No es una medición de resolución.

## Resultado

- Corpus: **2 500** parches reales, **15 repos**, sin repos/IDs de evaluación
  ni tests; SHA-256 `3b9f99b1315638b1066c16d59e3e6ea5d71beecc7358a02406afa0ed613b2598`.
- **Same-repo** (R1): `same_file@5` **0,973** con ruta / **0,751** solo issue;
  `same_repo@5` 4,62/5. **G1 pasa.**
- **Cross-repo** (R2): `same_file@5` **0,070** / **0,038**; Jaccard issue
  0,073. **G1 no pasa.**
- Decisión: no ejecutar R2 cross-repo; priorizar R1 (contexto del mismo repo).
  R1 se ejecutó y fue **negativo: 0/29; 11 parches, 18 vacíos**, frente al
  control 18 parches/0 resueltas. El contexto no ayudó. Evidencia:
  `DOCS/MEDICION_R1_SAME_REPO_2026-12-24.md`.

## Comandos

```bash
python3 experiments/swe_rag/collect_corpus.py
python3 experiments/swe_rag/retrieval_audit.py
```

## Artefactos

- `corpus.jsonl`, `corpus.meta.json`
- `retrieval_audit.json`
- `experiments/swe_rag/*.py`

Los datos y embeddings son locales; no hay cloud ni API keys. El corpus no
incluye django/sympy/sphinx/matplotlib/scikit-learn ni tests ocultos.

Assisted-by: DeepSeek V4.1 Flash (opencode)
Revisado-por: pendiente de revisión humana
