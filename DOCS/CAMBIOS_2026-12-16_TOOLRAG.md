# Cambio 2026-12-16 — Tool RAG: coste por consulta y recall real de la heurística

**Reglas:** 10, 12, 17, 18 y 22.
**Pre-registro:** `DOCS/PREREGISTRO_TOOLRAG_2026-12-16.md`.
**Estado:** coste corregido; recall medido y por debajo de la predicción.

---

## 1. Problema

`tool_classifier` intentaba DeBERTa en **cada** consulta lanzando
`python3` + torch y recargando ~565 MB de modelo. En la medición de recall
(n=105) eso supuso **1595 s**; además, el test de recall comparaba mal
`&String` con `&&str`, así que el primer resultado no era fiable.

## 2. Antes → después (fechado 2026-12-16)

| Medición | Antes | Después |
|---|---|---|
| 105 consultas con DeBERTa por consulta | 1595 s | — |
| Primera consulta lenta + resto por palabras clave | — | **12,7 s** |
| Con `LAI_TOOL_CLASSIFIER=0` (forzado) | — | **0,00 s** |

Cambio: timeout de 15 s con `run_with_timeout`; si el modelo no existe, la
variable lo desactiva, la inferencia falla **o tarda >3 s**, se usa la heurística
por palabras clave durante el resto del proceso.

## 3. Recall medido (heurística por palabras clave, n=105)

| Métrica | Resultado | IC 95 % (Wilson) |
|---|---|---|
| recall@1 | 43/105 = **41,0 %** | [32,1; 50,5] |
| recall@3 | 55/105 = **52,4 %** | [42,9; 61,7] |
| recall@5 | 55/105 = **52,4 %** | [42,9; 61,7] |

Predicción del pre-registro: recall@5 ≥ 60 %. **No se cumple** (52,4 %);
falsación (<45 %) tampoco se alcanza. La heurística queda por debajo de lo
necesario para un filtro previo fiable.

Herramientas con prompts no recuperados: `apply_patch`, `edit`, `find_files`,
`git_add`, `git_blame`, `git_diff`, `git_rollback`, `git_status`, `git_undo`,
`grep`, `list_dir`, `load_tools`, `read_file`, `repo_map`, `run_command`,
`todo`, `write_file`. La causa es vocabulario estrecho: «abre», «contenido»,
«localiza», «enumera» o «estado de git» no están cubiertos.

## 4. Investigación aplicada (Regla 17)

- TinyAgent (arXiv:2409.00608): clasificador DeBERTa-v3-small para selección de
  herramientas; el clasificador debe ejecutarse en un servicio, no por proceso.
- SEAL (arXiv:2409.15523): Recall@K como métrica de recuperación de APIs,
  separada de la selección final (aquí K=1/3/5).
- Gorilla (NeurIPS 2024): *retriever-aware training*; la recuperación importa y
  la documentación de la herramienta es la señal.
- `tool_rag.rs`/`tool_classifier.rs`: la ruta DeBERTa no tiene servidor
  persistente; de ahí el coste.

## 5. Funcionalidad

- `lai_rust/src/tool_classifier.rs`: `DEBERTA_DISABLED` (proceso), timeout de
  15 s, degradación tras >3 s o fallo, `LAI_TOOL_CLASSIFIER=0`.
- `lai_rust/tests/tool_call_accuracy.rs`: test `keyword_tool_rag_recall`
  (determinista) con recall@1/3/5 y lista de herramientas no recuperadas.
- `AGENTS.md` y `.docs/knowledge/arquitectura.md`: contrato del fallback.

## 6. Evidencia

| Comando | Resultado |
|---|---|
| `cargo test --test tool_call_accuracy keyword_tool_rag_recall` (con DeBERTa) | 12,7 s; recall@5 52,4 % |
| `LAI_TOOL_CLASSIFIER=0 cargo test --test tool_call_accuracy keyword_tool_rag_recall` | 0,00 s; recall@5 52,4 % |
| `cargo test --lib tool_classifier::tests` | 2/2; 20 consultas con modelo ausente en <2 s (sin lanzar Python) |

## 7. Límites y siguiente paso

- Recall mide recuperación, no selección final del LLM.
- Un conjunto de prompts del autor; el vocabulario puede favorecer ciertas
  frases.
- **No se amplía el vocabulario a posteriori sobre el mismo conjunto**
  (sobreajuste). Siguiente paso pre-registrado: recuperación léxica (TF-IDF/BM25)
  sobre nombre + descripción + parámetros de cada herramienta, medida con el
  mismo protocolo y umbral ≥70 % de recall@5; si no lo alcanza, se revierte.

## 8. Autoría y uso de IA

Assisted-by: DeepSeek V4.1 Flash 1214 Free (opencode)
Revisado-por: pendiente de revisión humana