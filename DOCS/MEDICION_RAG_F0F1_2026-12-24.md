# Medición RAG F0/F1 — corpus y recuperación offline (2026-12-24)

**Reglas:** 0, 12, 15, 17, 18, 22, 24, 26.
**Categoría:** 14 (la nota **no** cambia con esta medición).
**Plan:** `DOCS/PLAN_RAG_SWE_2026-12-24.md`.
**Estado:** preflight de datos y recuperación; **no** es una medición de
resolución SWE ni usa el oráculo oculto.

## 1. F0 — corpus

- Fuente: `princeton-nlp/SWE-bench`, split `train` (streaming).
- Corpus: **2 500** instancias, **15 repositorios**, parches single-file `.py`
  no-test, sin `test_patch`.
- Repos de evaluación excluidos: django, sympy, sphinx, matplotlib,
  scikit-learn. IDs de `SWE-bench Verified` excluidos: 500.
- SHA-256 del corpus:
  `3b9f99b1315638b1066c16d59e3e6ea5d71beecc7358a02406afa0ed613b2598`.
- Script: `experiments/swe_rag/collect_corpus.py`; metadatos:
  `experiments/swe_rag/corpus.meta.json`.
- **G0: pasa** (0 IDs de evaluación, 0 tests, hashes congelados). El proceso
  terminó con un aborto de TensorFlow al finalizar, después de escribir el
  corpus; no afecta a los datos.

## 2. F1 — auditoría de recuperación offline

Índice híbrido BM25/TF-IDF + embeddings locales `all-MiniLM-L6-v2`, top-5,
con y sin la ruta del archivo en la consulta. No usa tests ni el oráculo.

| Régimen | Consultas | same_file@5 | same_dir@5 | same_repo@5 | Jaccard issue@5 | coseno top-1 |
|---|---:|---:|---:|---:|---:|---:|
| **Same-repo** (contexto de código) | 221 | **0,973** | 1,593 | 4,62/5 | 0,160 | 0,646 |
| Same-repo, solo issue | 221 | **0,751** | 1,353 | 4,52/5 | 0,162 | 0,642 |
| **Cross-repo** (correcciones train) | 157 | **0,070** | 0,013 | 0/5 | 0,073 | 0,552 |
| Cross-repo, solo issue | 157 | **0,038** | 0,006 | 0/5 | 0,073 | 0,551 |

### Lectura

- La recuperación **dentro del mismo repositorio** es fuerte: en ~97 % de las
  consultas el top-5 incluye el mismo archivo (75 % aun sin pasar la ruta en la
  consulta), y casi 5/5 resultados son del mismo repo.
- La recuperación **entre repositorios** es débil para R2: solo 7 % comparte
  archivo y el solapamiento de issue es 0,07. El coseno semántico (0,55) no se
  traduce en una correspondencia estructural.
- Por tanto, la puerta G1 se cumple para **R1 (contexto del mismo repo)** y
  **no se cumple para R2 (correcciones de otros repos)** con este corpus.
  Ejecutar R2 completo sería gastar GPU sin señal de recuperación.

## 3. Decisión

1. **No ejecutar R2 cross-repo** con el corpus actual.
2. Priorizar **R1**: índice de funciones/bloques del repositorio de la tarea,
   recuperación local y prompt con contexto; después medir en las 29 tareas.
3. Si R1 no muestra señal, **no** se insiste con el mismo RAG; se documenta el
   negativo y se para.
4. R2 solo se reconsidera con un corpus **del mismo repositorio** (historia de
   fixes/PRs) o con una recuperación estructural demostrada, no con issues de
   otros repos.

## 4. Límites

- Estas métricas miden **recuperación**, no corrección ni resolución.
- El corpus de 2 500 ejemplos no cubre todos los repos ni funciones; la
  recuperación cross-repo podría mejorar con otro corpus, pero no se asume.
- La ruta del archivo ayuda a same-repo; por eso se reporta también la variante
  solo-issue.
- Sin tests ocultos en ningún paso.

## 5. Evidencia

- `experiments/swe_rag/corpus.jsonl`, `corpus.meta.json`
- `experiments/swe_rag/retrieval_audit.json`
- `experiments/swe_rag/collect_corpus.py`, `retrieval_audit.py`
- `DOCS/PLAN_RAG_SWE_2026-12-24.md`

Assisted-by: DeepSeek V4.1 Flash (opencode)
Revisado-por: pendiente de revisión humana
