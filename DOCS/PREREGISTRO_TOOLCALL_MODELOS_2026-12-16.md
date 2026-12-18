# Pre-registro — selección de herramientas por modelo (2026-12-16)

**Reglas:** 12, 17, 18 y 22.
**Estado:** predicción escrita antes de medir.

## 1. Pregunta

Con los mismos esquemas, las mismas 105 peticiones y temperatura 0, ¿cambia la
selección de herramienta y el uso de `tool_calls` nativas entre modelos
locales?

## 2. Diseño

- Arnés `tests/tool_call_accuracy.rs` parametrizado con `LAI_TOOLCALL_MODEL`
  (por defecto `qwen2.5-coder:7b`); endpoint `LAI_TOOLCALL_BASE_URL`.
- Modelos: `qwen2.5-coder:7b` (línea base ya medida), `qwen3:8b`, `qwen3:1.7b`.
- Misma métrica: nombre de la primera tool call efectiva (nativa o parser),
  argumentos válidos, y `tool_calls` nativas.

## 3. Predicciones

- `qwen3:8b`: `tool_calls` nativas > 0 (a diferencia de qwen2.5-coder); selección
  efectiva ≥ 90/105.
- `qwen3:1.7b`: selección efectiva < 80/105 (modelo pequeño).
- La diferencia entre modelos será mayor que la observada entre descripciones
  (±2).

## 4. Falsación

- Si `qwen3:8b` también da 0 nativas y < 80/105, la limitación dominante es el
  endpoint/arnés, no el modelo.
- Si `qwen3:1.7b` ≥ 90/105, la tesis «modelos pequeños fallan más» no se sostiene
  en este conjunto.

## 5. Límites

- Selección y argumentos aislados; no ejecución (esa la mide el arnés e2e).
- Un prompt set del autor; puede favorecer ciertos nombres.
- `qwen3` puede activar thinking; se mide con la configuración por defecto del
  cliente (sin thinking explícito).
- n=105 por modelo; IC de Wilson, no comparación pareada formal.

## 6. Enmienda 2026-12-16 — `max_tokens` y thinking

La primera corrida de `qwen3:8b` usó `max_tokens=256` y produjo muchos
`NO-CALL`. Una petición simple con `curl` demuestra que el modelo **sí** emite
`tool_calls` nativas: el thinking de qwen3 consumía el presupuesto antes de la
llamada. El arnés pasa a `max_tokens=2048` (el margen de `auto` es 4096).
`qwen2.5-coder:7b` no se ve afectado (sus llamadas son cortas).

**Predicción (revisada):** `qwen3:8b` nativas > 0 y selección efectiva ≥ 90/105;
`qwen3:1.7b` selección < 80/105. **Falsación:** si con 2048 `qwen3:8b` sigue en
0 nativas y < 80/105, la limitación es del endpoint/arnés, no del modelo.

## 7. Enmienda 3 — `think=false` y 1024 tokens

La corrida con 2048 tokens agotó **3600 s** sin terminar (el thinking consume el
presupuesto). Verificado con `curl`: Ollama acepta `"think": false` y con 1024
tokens `qwen3:8b` emite `tool_calls` nativas en ~3,6 s.

El cliente nativo envía `think` cuando `LAI_OLLAMA_THINK=0/1`; el arnés pasa a
1024 tokens y la corrida de `qwen3` se ejecuta con `LAI_OLLAMA_THINK=0`.
`qwen2.5-coder:7b` no se ve afectado (no razona).

**Predicción:** nativas > 0 y selección ≥ 90/105 para `qwen3:8b`.
**Falsación:** 0 nativas o < 80/105.