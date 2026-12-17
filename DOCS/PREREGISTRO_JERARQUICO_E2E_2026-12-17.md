# Pre-registro — e2e jerárquico guionizado n≥10 (WP7, 2026-12-17)

**Reglas:** 12, 15, 16, 17, 18.
**Requisito:** REQ-009, REQ-010, REQ-054 (categoría 16, nota 70).
**Estado:** escrito antes de implementar y medir.

## 1. Pregunta

¿La ruta `lai auto --structured-planning` ejecuta realmente el árbol
jerárquico de punta a punta (descomposición + hojas + tests + checkpoints) sin
caer en fallback silencioso al recorrido plano, en n≥10 corridas sobre
proyectos reales?

## 2. Diseño

- Batería `lai_rust/tests/hierarchy_e2e_battery.rs`, **n=10 corridas** de
  `lai auto --structured-planning` contra servidor HTTP guionizado (mock
  OpenAI-compatible) sobre fixtures pytest reales con 2–3 archivos.
- El mock responde JSON válido para la descomposición jerárquica y tool calls
  para las hojas; registrar peticiones para comprobar que se llamó a la
  descomposición.
- **Mecanismo activo:** la salida debe indicar ejecución jerárquica completada
  y NO debe aparecer el aviso de fallback (`se reintenta con el ejecutor
  secuencial`); si aparece, el caso cuenta como fallo.
- Caso de fallo de hoja: verificar que el árbol reporta el nodo fallido y no
  declara éxito; comprobar checkpoints/rollback.
- Fuentes: ReCAP arXiv:2510.23822 (planificación jerárquica); LLMCompiler
  arXiv:2312.04511 (descomposición/PLAN); ROMA arXiv:2602.01848 (atomizer).

## 3. Predicción

- 10/10 corridas completan la ruta jerárquica real y dejan tests verdes.
- 0/10 avisos de fallback silencioso.
- Al menos 1 caso de hoja fallida termina sin declarar éxito y sin corromper
  archivos.

## 4. Falsación

Si alguna corrida cae a fallback, no completa o declara éxito falso, se
documenta el fallo, se corrige si es producto y se repite; si persiste, no se
sube la nota.

## 5. Límites

- Modelo guionizado; no mide calidad de un LLM real. La nota máxima con esta
  evidencia es 75 (no cruza a ≥80 sin corrida real con modelo local).
- Fixtures pequeños; no cubre descomposición semántica de tareas largas
  reales (eso queda para una campaña con modelo real).
