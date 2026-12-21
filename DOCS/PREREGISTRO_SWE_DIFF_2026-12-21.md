# Pre-registro: SWE con diff unificado (2026-12-21)

**Estado:** congelado antes de ejecutar. **Reglas:** 12, 13, 17, 18, 22, 24.
**Categoría 14.** **Fuente:** Agentless (arXiv:2407.01489) — reparación como
parche, no como conversación de herramientas.

## Motivo

Los andamiajes probados fallan porque el modelo no copia el `old_string`
exacto (76 % de similitud) o genera bloques que no compilan. Un **diff
unificado** evita copiar contexto a mano: el modelo solo declara líneas
cambiadas y `git apply --recount` lo aplica de forma determinista.

## Diseño (una variable: formato de salida)

- Modelo: `qwen2.5-coder:7b` (Ollama, GPU), mismas 5 instancias.
- Localización determinista (`locate_hint`) para elegir fichero.
- Prompt: devolver un diff unificado entre `DIFF_START`/`DIFF_END`, rutas
  `a/<file>`/`b/<file>`, contexto suficiente; sin markdown.
- Aplicación: `git apply --recount --check` y luego `git apply`; si falla, un
  reintento con el error. Nada de edición por texto exacto.
- **Etapa 1:** 1 instancia (django). Si no hay parche, se publica el negativo y
  no se gasta el lote de 5.
- **Etapa 2:** si hay parche, 5 instancias; evaluación oficial y registro.

## Criterio

- **Señal:** ≥1 parche en la etapa 2 (vs 0/5 en todos los andamiajes previos).
- **Falsación:** 0 parches en la etapa 1 → el formato diff no basta; el cuello
  sigue siendo el contenido del parche.
- Sin cambio de nota (14 sigue 45) con n=5; n≥30 y parches para afirmar.

---

Assisted-by: DeepSeek V4.1 Flash (refuseless) — agente; revisión humana operador (2026-12-20).