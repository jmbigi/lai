# Pre-registro — precisión de tool calling n=105 (2026-12-16)

**Reglas:** 12, 17, 18.
**Requisito:** REQ-051 (selección de herramientas).
**Estado:** predicción escrita antes de ejecutar la medición.

> **Enmienda 2026-12-16 (antes de la primera llamada).** El perfil `full` tiene
> 21 herramientas, no 20: el set queda en 21 × 5 = **105 peticiones**. La
> condición se mantiene en n ≥ 100. No se ejecutó ninguna llamada con n=100: la
> primera corrida abortó en la comprobación de tamaño antes de contactar al
> modelo.

## 1. Pregunta

¿Con qué precisión elige la herramienta correcta `qwen2.5-coder:7b` cuando
recibe los esquemas reales de lai (perfil `full`) y una petición en lenguaje
natural?

## 2. Diseño

- Modelo: `qwen2.5-coder:7b` servido por Ollama en `127.0.0.1:11434/v1`.
- Herramientas: las del perfil `full` de `ToolRegistry` (21 esquemas reales).
- Estímulo: 105 peticiones en español, 5 por herramienta (21 herramientas), con una
  correcta inequívoca.
- Temperatura 0. Una llamada nativa por petición (`tool_choice: auto`).
- Métrica primaria: acierto exacto del **nombre** de la primera tool call
  nativa. Sin llamada o llamada inválida cuenta como fallo. El fallback textual
  no se cuenta (se reporta aparte si aparece).
- Secundaria: aciertos con IC de Wilson 95 %.

## 3. Predicción

- Acierto ≥ 63/105 (≥ 60 %).
- El IC 95 % inferior debe superar 50 %.

## 4. Falsación

- Si el acierto es < 52/105, la afirmación «el modelo elige bien las
  herramientas con los esquemas de lai» queda refutada para este modelo y
  perfil. No se sube ninguna nota por esta corrida; se documenta el resultado.
- Si hay menos de 105 llamadas válidas por error de infraestructura, la corrida
  es inválida y no se reporta como medición.

## 5. Enmienda 2 — selección efectiva con fallback textual

La primera medición (nativa) dio **0/105**: Ollama 0.32.14 devuelve el tool call
como JSON en `content` (`{"name": "read_file", "arguments": {...}}`), no en
`message.tool_calls`. Ese resultado es un hallazgo sobre el endpoint y se
reporta tal cual; no se usa para subir ninguna nota.

Como `auto` sí consume esos JSON mediante sus parsers de texto
(`parse_tool_calls_from_text`), la pregunta relevante para lai es la selección
**efectiva**: nombre de la primera tool call nativa o, si no hay, del primer
bloque JSON/XML/`tool_call` del texto.

**Predicción:** acierto efectivo ≥ 60 % (≥ 63/105) y IC 95 % inferior > 50 %.

**Falsación:** < 50 % (52/105) o más de 5 peticiones sin ninguna llamada
parseable. Se reportan ambas métricas (nativa y efectiva) por separado.

## 6. Enmienda 3 — validez de argumentos

La selección correcta no garantiza que los argumentos sean usables. Para cada
llamada efectiva (nativa o de texto) se valida el objeto `arguments` contra el
esquema JSON de la herramienta **elegida**: campos `required` presentes y tipos
de `properties` correctos (los campos extra se permiten).

**Predicción:** ≥ 80 % de las 105 peticiones (≥ 84/105) producen argumentos
válidos según el esquema.

**Falsación:** < 60 % (63/105). Se reportan por separado los argumentos válidos
en llamadas correctas y en incorrectas.

## 7. Límites

- Mide selección de herramienta, no corrección de argumentos ni ejecución.
- Un solo modelo y un solo perfil; no se extrapola a otros modelos.
- El vocabulario de las peticiones es del autor: puede favorecer nombres de
  herramientas; se documenta como sesgo posible.
- n=105 permite IC de Wilson; no detecta diferencias pequeñas entre prompts.