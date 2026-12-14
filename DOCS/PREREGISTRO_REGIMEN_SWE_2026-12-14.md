# Pre-registro: régimen SWE viable (2026-12-14)

**Regla 18.** Antes de ejecutar la corrección. **Reglas:** 11 (medir una
variable), 12 (Wilson), 13 (registro), 17 (fuentes), 18 (equidad).

**Autor:** agente (Muse Spark). **Revisión humana:** pendiente.

---

## 1. Diagnóstico (medido hoy)

El piloto con `qwen2.5-coder:7b` + perfil full produjo 0 parches:
el modelo no emite `tool_calls` nativos (probe en vivo: `finish=stop`,
JSON en texto) y en el bucle emite placeholders (`<path-to-file>`,
`<required>`) hasta agotar iteraciones. Con el mismo probe mínimo,
`qwen3:1.7b` sí emite `tool_calls` nativos. La tabla interna
`MODELOS_LOCALES.md` ya lo documentaba; el piloto usó el modelo
equivocado para el régimen.

## 2. Hipótesis y predicciones

**H1:** con un modelo de tool calling nativo verificado (`qwen3:1.7b`,
rápido en CPU) y el mismo arnés, el piloto produce ≥1 parche evaluable
(no vacío) en 5 instancias, sin errores de infraestructura nuevos.

| Métrica | Predicción | Falsación |
|---|---|---|
| Parches no vacíos (de 5) | ≥1 | 0 (régimen aún inviable) |
| Errores de infraestructura | 0 nuevos | ≥1 atribuible al arnés |
| Registro Regla 13 | fila completa o ninguna | fila parcial |

n=5: exploratorio/PRELIMINAR. No se afirma tasa SWE; se afirma solo
viabilidad del régimen (hay parches evaluables que el harness puntúa).

## 3. Protocolo (una variable: el modelo)

1. Mismo binario SWE, mismas 5 instancias, mismo perfil full y timeout.
2. Único cambio: `MODEL=qwen3:1.7b` (nativo verificado hoy por probe).
3. Contexto: declarar el real de Ollama durante la corrida; si el
   preflight avisa <8192, se reinicia Ollama con
   `OLLAMA_CONTEXT_LENGTH=16384` **antes** de la corrida (queda en el
   registro como contexto efectivo, no se oculta).
4. Registro solo con la corrida evaluada completa; estimación Wilson
   PRELIMINAR con denominador explícito.

## 4. Referencias

- Probe local 2026-12-14 (arriba) + `DOCS/MODELOS_LOCALES.md` (tabla medida).
- SWE-agent (arXiv:2405.15793): el diseño de la interfaz agéntica
  (herramientas/retroalimentación) cambia el rendimiento más que el
  modelo desnudo; contexto y nº de herramientas importan.
- Ollama tool calling docs (capabilities por modelo).
