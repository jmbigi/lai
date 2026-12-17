# Pre-registro — recall del Tool RAG por palabras clave (2026-12-16)

**Reglas:** 12, 17, 18 y 22.
**Estado:** predicción escrita antes de medir.

## 1. Pregunta

`tool_rag` filtra herramientas con un clasificador; sin el modelo DeBERTa usa una
heurística de palabras clave. ¿Qué recall tiene esa heurística sobre las mismas
105 peticiones de la medición de tool calling?

## 2. Diseño

- `ToolClassifier::classify(prompt)` (fallback por palabras clave) para cada una
  de las 105 peticiones del arnés de tool calling.
- Ranking por `probabilities` (desc); recall@1, @3 y @5 = herramienta esperada
  presente en el top-k.
- Se registran las herramientas esperadas que nunca aparecen en el universo de
  etiquetas/palabras clave (p. ej. `git_status`, `git_diff`).

## 3. Predicción

- recall@5 ≥ 0.60 (≥ 63/105).
- recall@1 ≥ 0.35.
- Se espera que las herramientas `git_*` no cubiertas por las palabras clave
  reduzcan el recall (hallazgo esperado).

## 4. Falsación

- recall@5 < 0.45 (47/105): la heurística no sirve como filtro previo y debe
  reemplazarse o ampliarse antes de usarla en `auto`.
- Si el recall@5 es ≥ 0.90, la heurística es suficiente y no hace falta el
  clasificador DeBERTa para este conjunto.

## 5. Límites

- Mide recall de recuperación, no selección final del LLM.
- El conjunto lo escribió el autor y usa vocabulario español.
- El clasificador DeBERTa no se evalúa (modelo no disponible aquí).
- El filtro es opt-in en `auto`; no cambia el comportamiento por defecto.