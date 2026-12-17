# Pre-registro — routing real H2: extracción estructurada (2026-12-17)

**Reglas:** 12, 15, 17, 18. **Requisito:** REQ-007 (categoría 12).
**Estado:** escrito antes de ejecutar la corrida de extracción.

## 1. Contexto y separación de H1

H1 (clasificación y revisión de código, n=30 por clase) fue **refutada**:
qwen2.5-coder:0.5b obtuvo 3/30 y 15/30 frente a 21/30 y 26/30 de 3b, sin
clase donde igualara la calidad al 3b. H2 usa una **clase de tarea y muestra
disjuntas** (extracción de códigos `P-####`, n=30 nunca usadas antes) y los
**mismos umbrales pre-registrados** en H1 (calidad a ≤0.05 del mayor y latencia
≤0.5× la del mayor). No se ajustan umbrales sobre la muestra de H1.

## 2. Diseño

- 30 textos cortos con un código de pedido `P-####` y un bloque few-shot de 2
  ejemplos; respuesta esperada solo el código.
- Modelos locales: `qwen2.5-coder:0.5b` y `qwen2.5-coder:3b` (Ollama,
  `temperature=0`, `seed=42`, `num_predict=24`).
- Grading exacto tras normalizar mayúsculas/espacios.
- Estrategia combinada (con datos ya medidos de H1 + H2):
  - `classification` y `code_review` → 3b (0.5b no igualó calidad);
  - `extraction` → 0.5b si H2 cumple su predicción; si no, 3b.
- Script: `scripts/routing_benchmark.py --suite extraction`.

## 3. Predicción

1. En `extraction`, `acc(0.5b) >= acc(3b) - 0.05` y
   `latencia(0.5b) <= 0.5 * latencia(3b)`.
2. Con la estrategia combinada sobre las 90 tareas (30 por clase), la latencia
   media global es ≤0.85× la de siempre-3b y la exactitud ≥ siempre-3b − 0.02.

## 4. Falsación

Si falla (1) o (2), H2 se declara refutada, se documenta el resultado y no se
sube la categoría 12 (la nota queda en 65).

## 5. Límites

- Tres clases sintéticas cortas, dos modelos locales pequeños, CPU.
- La latencia es proxy de coste local (coste USD 0).
- No evalúa clases abiertas ni modelos >3B.

## 6. Fuentes

RouteLLM arXiv:2406.18665; FrugalGPT arXiv:2305.05176; `routing.rs`.
