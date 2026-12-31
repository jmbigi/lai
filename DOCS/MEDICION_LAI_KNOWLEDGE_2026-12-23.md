# Medición — Conocimiento de LAI en modelo local (piloto exploratorio, 2026-12-23)

**Reglas:** 12, 18, 22, 24. **Requisito:** REQ-062 / Regla Primera.
**Estado:** **exploratorio** (sin pre-registro previo; se declara). No demuestra
mejora; el resultado es negativo.

## 1. Qué se hizo

- Base de conocimiento Q&A de LAI: 20 pares de entrenamiento y 8 de test
  retenidos, derivados de `DOCUMENTACION_REGLAS.md`, `AGENTS.md`, `README.md`,
  arquitectura y ADR (`experiments/lai_knowledge/`).
- Modelo `Qwen2.5-1.5B-Instruct`, QLoRA 4-bit, rank 8, lr 3e-5, 10 épocas,
  `max_seq_len` 384, GPU local, seed 42. **200 pasos**, train_loss 0,12.
- Evaluación: chat template, generación greedy, 80 tokens; acierto si la
  respuesta contiene un término de cada grupo de palabras clave (sin acentos).

## 2. Resultado

| Brazo | Aciertos |
|---|---:|
| Base 1.5B | **1/8** |
| Adaptador LAI (200 pasos) | **0/8** |

- El adaptador **no mejora** y además empeora: respuestas como
  “VFE = Very Early Detection”, “EIG = Eigenvector-based faulty extraction”,
  “is_local_url carga pesos locales” son incorrectas.
- La base tampoco domina los conceptos: 1/8 (solo `is_local_url`).
- No es solo el scorer: las respuestas son factualmente erróneas, no
  paráfrasis válidas.

## 3. Lectura

- 20 ejemplos y 200 pasos **no instalan conocimiento factual** en un 1.5B; el
  fine-tuning puede degradar respuestas que la base ya tenía.
- El conocimiento del proyecto es **recuperable** (docs versionados); la
  estrategia correcta probablemente es **RAG + respuestas con cita**, no
  memorización en pesos.
- Cualquier afirmación de mejora exige una campaña pre-registrada con n≥30 y
  un scorer más robusto (o evaluación humana/LLM local con rúbrica).

## 4. Próxima estrategia (pre-registrada)

1. **RAG**: indexar DOCS/AGENTS/REQ/ADR y responder con recuperación + cita;
   medir contra la base sin RAG.
2. **Más datos** (≥200 Q&A verificados) si se insiste en fine-tuning; validación
   y early stopping; control de olvido.
3. Scorer: además de keywords, comprobar que la respuesta **cita** la fuente o
   contiene la definición completa.
4. n≥30 preguntas retenidas y McNemar; publicar negativo si no hay mejora.

`DOCS/PREREGISTRO_LAI_KNOWLEDGE_2026-12-23.md`.

## 5. Límites

n=8 test, 20 train, un modelo 1.5B, scorer por keywords; exploratorio, sin
pre-registro (declarado). No generaliza a otros modelos ni a RAG.

## 6. Artefactos

`experiments/lai_knowledge/{build.py,train.jsonl,test.jsonl,eval_qa.py,results/}`,
adaptador local `experiments/lai_knowledge/adapter_15b/` (artefacto, no
publicado).

Assisted-by: DeepSeek V4.1 Flash (opencode)
Revisado-por: pendiente de revisión humana
