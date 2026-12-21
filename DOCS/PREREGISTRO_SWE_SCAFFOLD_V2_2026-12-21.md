# Pre-registro: andamiaje SWE v2 para el 3B (2026-12-21)

**Estado:** congelado antes de ejecutar. **Reglas:** 12, 13, 18, 22, 24.

## Motivo

El piloto SWE del 3B adaptado dio 0/5 parches, pero **sí emitió tool calls**:
2 `tool_repeat_identical`, 2 `tool_edit_not_found`, 1 `explored_without_edit`.
La hipótesis es que el cuello es la **recuperación de la edición**, no el tamaño
ni el tool calling.

## Diseño (una variable: andamiaje)

- Modelo: `lai-v10-3b` (QLoRA 4-bit), mismo backend Ollama GPU.
- Instancias: las mismas 5 del piloto (django, pytest, scikit-learn, sphinx,
  sympy).
- Cambio: `--edit-hint` (si `edit` no encuentra el fragmento, leer y usar
  `replace_lines` o `write_file` completo; no repetir la misma edición) y
  `--max-iterations 15` (antes 8). Nada más cambia.
- **Etapa 1 (diagnóstico):** 1 instancia (django). Si no hay parche, se declara
  que la guía no basta y no se gasta el lote completo.
- **Etapa 2:** si la etapa 1 produce parche, 5 instancias con el mismo
  andamiaje; se evalúa con el harness oficial y se registra (Regla 13).

## Criterio

- **Señal exploratoria:** ≥1 parche en 5 con v2 (vs 0/5 con v1). Es
  PRELIMINAR; no demuestra capacidad SWE.
- **Falsación:** 0 parches en 5 → el andamiaje v2 no resuelve el cuello; se
  publica el negativo y se exploran otras causas (localización/contenido).
- **Ningún cambio de nota** (categoría 14 sigue 45) sin n≥30 y confirmación
  pre-registrada.

---

Assisted-by: DeepSeek V4.1 Flash (refuseless) — agente; revisión humana operador (2026-12-20).
