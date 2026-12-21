# Pre-registro: SWE con salida JSON por líneas (2026-12-21)

**Estado:** congelado antes de ejecutar. **Reglas:** 12, 13, 18, 22, 24.
**Categoría 14.**

## Motivo

El modo bloque completo falló por prosa/compilación; el diff falló por archivo y
contexto. El modo **líneas** pide al modelo solo un JSON con `start_line`,
`end_line` y `new_content`, y el arnés aplica el reemplazo de forma determinista
y valida sintaxis. Reduce el formato a un objeto pequeño.

## Diseño

- Modelo: `qwen2.5-coder:7b` (Ollama GPU), mismas 5 instancias.
- Localización determinista (`locate_hint`) y ventana numerada ±40 líneas.
- Prompt: devolver solo JSON `{start_line, end_line, new_content}`; el arnés
  valida rango, reemplaza y compila; un reintento con el error.
- **Etapa 1:** 1 instancia (django). Si no hay parche, se publica el negativo y
  no se gasta el lote de 5.
- **Etapa 2:** si hay parche, 5 instancias; evaluación oficial y registro.

## Criterio

- **Señal:** ≥1 parche en la etapa 2 (vs 0 en todos los andamiajes previos).
- **Falsación:** 0 parches en la etapa 1 → el formato JSON por líneas no basta.
- Sin cambio de nota (14 sigue 45) con n=5; n≥30 y parches para afirmar.

---

Assisted-by: DeepSeek V4.1 Flash (refuseless) — agente; revisión humana operador (2026-12-20).