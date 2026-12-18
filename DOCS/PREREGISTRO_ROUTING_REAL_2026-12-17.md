# Pre-registro — routing real 0.5b vs 3b, n=30 por clase (2026-12-17)

**Reglas:** 12, 15, 17, 18. **Requisito:** REQ-007 / REQ-054 (categoría 12, nota 65).
**Estado:** escrito antes de ejecutar el benchmark.

## 1. Pregunta

¿Puede el routing elegir el modelo local más barato (qwen2.5-coder:0.5b) para
clases donde iguala al mayor (qwen2.5-coder:3b) y reservar el mayor donde la
calidad cae, con evidencia medida n=30 por clase?

## 2. Diseño

- Modelos locales Ollama: `qwen2.5-coder:0.5b` (pequeño) y
  `qwen2.5-coder:3b` (mayor), `temperature=0`, `seed=42`, `num_predict=24`.
- Dos clases de tarea, **n=30 cada una** (60 tareas):
  1. `Classification` (30 mensajes de cliente → etiqueta
     `facturacion|soporte|ventas`).
  2. `CodeReview` (30 fragmentos cortos Python con especificación explícita →
     `BUG|OK`).
- Métricas por modelo y clase: exactitud (con IC95 Wilson), latencia media,
  tokens de prompt/generación. Grading automático determinista.
- Estrategias comparadas:
  - siempre-pequeño; siempre-grande;
  - **routing por clase**: usar pequeño si su exactitud está a ≤0.05 del mayor
    y su latencia media es ≤0.5× la del mayor; si no, usar mayor.
- Script reproducible: `scripts/routing_benchmark.py` (sin red externa; solo
  Ollama local 127.0.0.1:11434).

## 3. Predicción

- En al menos una clase, `acc(pequeño) >= acc(mayor) - 0.05` y
  `latencia(pequeño) <= 0.5 * latencia(mayor)`.
- La estrategia routing por clase logra exactitud global ≥ `acc(siempre-grande)
  - 0.02` con latencia media global ≤ 0.7× la de siempre-grande.
- Mecanismo activo: se registran tasas y latencias reales de ambos modelos en
  ambas clases; ninguno se sustituye por constante.

## 4. Falsación

Si no se cumple la predicción de ahorro/calidad, se documenta el resultado y
no se sube la categoría 12; no se ajustan umbrales sobre la misma muestra.

## 5. Límites

- Dos modelos locales pequeños en CPU; n=30 por clase es reportable pero mide
  tareas sintéticas y respuestas cortas.
- La latencia es proxy de coste en local (coste USD local 0).
- No cubre clases abiertas de edición/planificación ni modelos >3B.

## 6. Fuentes

RouteLLM arXiv:2406.18665 (routing coste/calidad); FrugalGPT arXiv:2305.05176
(cascadas/costes); `routing.rs` (REQ-007).
