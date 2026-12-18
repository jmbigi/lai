# Pre-registro — routing real H3: 1.5b vs 3b en extracción disjunta (2026-12-17)

**Reglas:** 12, 15, 17, 18. **Requisito:** REQ-007 (categoría 12).
**Estado:** escrito antes de ejecutar la corrida H3.

## 1. Contexto

- H1 (Classification/CodeReview, 0.5b vs 3b) y H2 (Extraction, 0.5b vs 3b)
  fueron refutadas: 0.5b no iguala calidad al 3b.
- H3 evalúa el **modelo intermedio** `qwen2.5-coder:1.5b` frente a
  `qwen2.5-coder:3b` en una muestra **nueva y disjunta** de 30 extracciones
  `P-####` (códigos y textos nunca usados en H1/H2). Se mantienen los mismos
  umbrales pre-registrados: paridad de exactitud (`acc(1.5b) >= acc(3b) - 0.05`)
  y latencia `lat(1.5b) <= 0.5 * lat(3b)`.

## 2. Diseño

- 30 textos nuevos con código `P-####` y el mismo few-shot de extracción;
  respuestas esperadas solo el código; normalización mayúsculas/espacios.
- Modelos locales Ollama: `qwen2.5-coder:1.5b` y `qwen2.5-coder:3b`,
  `temperature=0`, `seed=42`, `num_predict=24`, CPU, 127.0.0.1:11434.
- Grading exacto determinista; script `scripts/routing_benchmark.py --suite
  extraction_h3 --models qwen2.5-coder:1.5b qwen2.5-coder:3b`.

## 3. Predicción

1. `acc(1.5b) >= acc(3b) - 0.05` y `lat(1.5b) <= 0.5 * lat(3b)` en la muestra
   nueva de 30 tareas de extracción.
2. Si (1) se cumple, la clase `Extraction` puede usar 1.5b con paridad de
   calidad y latencia ≤0.5× frente a 3b; se implementará una prueba
   determinista del router con umbral de calidad medido y se evaluará subir la
   categoría 12 de 65 a 70 (no más: una sola clase y tareas sintéticas).

## 4. Falsación

Si falla (1), H3 se refuta, se documenta y la categoría 12 permanece en 65.

## 5. Límites

- Una clase sintética (`Extraction`) y dos modelos locales en CPU.
- La latencia es proxy de coste local (coste USD 0); no cubre clases abiertas
  ni modelos >3B.

## 6. Fuentes

RouteLLM arXiv:2406.18665; FrugalGPT arXiv:2305.05176; `routing.rs`.
