# Pre-registro: SWE con localización determinista (v3) — 2026-12-21

**Estado:** congelado antes de ejecutar. **Reglas:** 12, 13, 17, 18, 22, 24.
**Categoría 14.** **Fuentes:** SWE-agent (arXiv:2405.15793: la interfaz
agente-computadora importa) y Agentless (arXiv:2407.01489: localización →
reparación → validación sin agente complejo).

## Motivo

Pilotos SWE: 0,5B (prosa), 3B (`edit_not_found`/`repeat_identical`), 7B
(`finished_without_edit`); `--edit-hint` no bastó. El 7B explora y edita poco;
el cuello observado es **localizar el archivo correcto y aplicar el cambio**.

## Cambio (una variable: pista de localización determinista)

- `swebench/locate_hint.py`: puntúa ficheros del repo por palabras clave del
  issue (ruta ×4, contenido) y añade al prompt una lista corta de archivos
  candidatos con 2 líneas de ejemplo. Determinista, sin red, sin modelo.
- Se activa con `--locate-hint` en `swebench/run_eval.py`.
- **Etapa 1 (diagnóstico):** 1 instancia (django) con 7B, 8 iteraciones, sin
  `--edit-hint`. Se inspecciona además `git status` (diagnóstico añadido al
  arnés) para entender los parches vacíos previos.
- **Etapa 2:** si la etapa 1 produce parche, 5 instancias con 7B; evaluación
  oficial y registro (Regla 13).

## Criterio (exploratorio)

- **Señal:** ≥1 parche en 5 con `--locate-hint` (vs 0/5 sin él).
- **Falsación:** 0 parches en la etapa 1 → la pista no basta; se publica el
  negativo y se revisa el siguiente cuello (edición/contenido).
- Sin cambio de nota (14 sigue 45) con n=5: PRELIMINAR; n≥30 para afirmar.

---

Assisted-by: DeepSeek V4.1 Flash (refuseless) — agente; revisión humana operador (2026-12-20).