# Pre-registro: piloto SWE con el 7B local (2026-12-21)

**Estado:** congelado antes de ejecutar. **Reglas:** 12, 13, 18, 22, 24.
**Categoría 14.**

## Motivo

El 0,5B no produce parches (prosa, sin ediciones); el 3B sí emite tool calls
pero falla al editar (`edit_not_found`, `repeat_identical`). Falta la
comparación de tamaño: ¿el 7B local, que ya resuelve edición multifile en H9
(8/30), produce algún parche SWE?

## Diseño

- Modelo: `qwen2.5-coder:7b` (Ollama, local, GPU).
- Mismas 5 instancias del piloto (django, pytest, scikit-learn, sphinx, sympy).
- Mismo arnés: `lai auto`, perfil atómico, 8 iteraciones, 1.200 s, red host.
- Sin `--edit-hint` (comparación con el piloto base 0,5B/3B).
- Evaluación oficial y registro en `registry.jsonl` (Regla 13).

## Criterio (exploratorio)

- **≥1 parche en 5** → la edición mejora con tamaño; repetir n≥30 antes de
  cualquier afirmación y registrar el andamiaje.
- **0 parches en 5** → el cuello es el andamiaje/edición, no el tamaño; se
  publica el negativo.
- **Ningún cambio de nota** (categoría 14 sigue 45) con n=5: PRELIMINAR.

---

Assisted-by: DeepSeek V4.1 Flash (refuseless) — agente; revisión humana operador (2026-12-20).