# CAMBIOS 2026-12-09 — `lai init`: progreso de descarga real

**Regla 10:** antes/después. **Regla 17:** la API de Ollama se comprobó en vivo.
**Reglas:** P1.26 (sin éxito ni estado falsos), P0.1 (evidencia).

---

## 1. Antes

La pantalla de descarga decía, literalmente:

```
Progreso simulado - ollama no expone progreso granular
```

Y la barra de progreso mostraba el avance **entre pasos del asistente**
(15 %, 30 %, 55 %…), no el de la descarga. Consecuencias:

- El usuario no sabía cuánto faltaba (la captura del operador muestra «30 %»
  cuando la descarga real iba por otro punto).
- La frase era **falsa**: Ollama sí publica progreso granular.

Evidencia de que es falso (comprobado en vivo el 2026-12-09):

```bash
$ curl -s -X POST http://127.0.0.1:11434/api/pull \
       -d '{"model":"nomic-embed-text","stream":true}'
{"status":"pulling manifest"}
{"status":"pulling 970aa74c0a90","digest":"sha256:970a…","total":274290656,"completed":274290656}
{"status":"pulling c71d239df917","digest":"sha256:c71d…","total":11357,"completed":11357}
```

Cada línea trae `total` y `completed`: porcentaje exacto por capa.

## 2. Después

| Cambio | Detalle |
|---|---|
| `parse_pull_line` | Parsea el NDJSON de `/api/pull`: estado, `percent`, `detail` legible, `done`, `error`. Tolera ruido no-JSON. |
| `human_bytes` | Formatea como Ollama (`2.4 GB / 9.0 GB`). |
| `download_via_api` | Descarga con `POST /api/pull` en streaming, actualiza el progreso y redibuja como máximo 5 veces/s. |
| Barra de progreso | En el paso de descarga muestra el **porcentaje real** de Ollama; en el resto, el avance entre pasos. |
| Fallback | Si la API no responde, se usa `ollama pull` y la UI **dice** que no habrá progreso granular. Ya no se simula nada. |
| Errores | Un `{"error": …}` en el stream aborta con el mensaje de Ollama, no con un genérico. |

## 3. Verificación

| Comando | Resultado |
|---|---|
| `cargo test --lib init_wizard` | **11 passed** (6 nuevos del parser) |
| `cargo test --lib` | 698 passed, 0 failed, 14 ignored |
| `cargo fmt --check` / `clippy -D warnings` | OK |
| `curl POST /api/pull` | Formato confirmado (`total`/`completed` por línea) |

## 4. Límite

El progreso por capa no da un ETA fiable por sí solo (Ollama lo calcula en el
CLI con la velocidad media). No se inventa un tiempo restante: se muestran
bytes y porcentaje, que son datos.

## 5. Declaración de IA

```text
Assisted-by: DeepSeek V4.1 Flash Fast (refuseless) vía OpenCode
Revisado-por: pendiente (operador de lai)
```
