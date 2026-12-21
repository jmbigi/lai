# Medición 2026-12-21 — Atribución del `0/105` nativo y del bug de streaming

**Regla 12:** denominador, IC, contexto.
**Regla 17:** fuentes externas contrastadas con medición local.
**Regla 18:** hipótesis escrita antes de medir; se falsa lo que corresponda.
**Regla 24:** verificado ejecutando, no leyendo.
**Estado:** medido en la máquina local. `n` pequeño: PRELIMINAR.

> Este documento existe porque durante varias rondas de discusión se atribuyó
> el `0/105` a tres causas distintas (modelo, shim, parser) **sin medirlo**. Aquí
> se mide. Las cifras son de esta máquina y este Ollama; no se extrapolan.

---

## 1. Entorno

| Dato | Valor |
|---|---|
| Ollama | **0.32.14** (release 2026-08-15) |
| Endpoint shim | `http://127.0.0.1:11434/v1/chat/completions` |
| Endpoint nativo | `http://127.0.0.1:11434/api/chat` |
| Modelos | `qwen2.5-coder:7b`, `qwen2.5:1.5b` (control), `qwen2.5:3b` |
| `stream` | `false` en todas las pruebas de esta sección |

## 2. Hipótesis y resultado

### H1 — «El `0/105` es un artefacto de la shim OpenAI-compat»

**Falsada.** Petición idéntica (`stream:false`, una herramienta `read_file`),
mismo modelo:

| Endpoint | `content` | `tool_calls` |
|---|---|---|
| `/v1/chat/completions` | `{"name": "read_file", "arguments": {"path": "config.py"}}` | ausente |
| `/api/chat` | idéntico | ausente |

Con el control `qwen2.5:1.5b`, **la misma petición** devuelve `tool_calls`
poblado en **ambos** endpoints (`finish_reason: "tool_calls"`). Es decir: shim y
endpoint nativo funcionan; este checkpoint no emite la forma.

### H2 — «El bug de streaming de la shim contamina nuestras mediciones»

**Falsada para la medición; cierta como riesgo de producto.**

- Todas las rutas de herramientas del cliente envían `stream: Some(false)`
  (`llm.rs`), incluida la que usa el test del `0/105`
  (`chat_with_native_tools_max_tokens`).
- Los issues que documentan el bug (`ollama#12557`, `open-webui#21768`,
  `litellm#35663`) son **todos** de streaming.
- Comprobado en local: `stream:true` con `qwen2.5:1.5b` **sí** devuelve
  `tool_calls` en 0.32.14. No se reproduce el bug en esta versión.

### H3 — «El modelo no emite `<tool_call>` ni siquiera marginalmente»

**Confirmada con `logprobs`.** Petición de tool call, `top_logprobs: 20`:| Dato | Valor |
|---|---|
| tokens generados | 17 |
| alternativas observadas | 500 |
| masa acumulada del top-20 en el primer token | **0.9995** |
| alternativas que contienen `<tool_call>` o `<|` (buscado por `bytes`) | **0** |
| primer token real | `{"` (logprob −0.225) |

No hay ninguna llamada que el parser pueda descartar: la forma nunca se genera.
Coherente con PEFT #4130 (filas de embedding de `<tool_call>` no entrenadas).

## 3. Instrumento disponible (corrige una afirmación previa)

Se afirmó que «sin `logprobs` no hay atribución». El método es correcto, pero el
instrumento **ya existía**: Ollama 0.32.14 devuelve `logprobs`/`top_logprobs` en
`/api/chat` y en el shim. No hizo falta actualizar nada; hizo falta usarlo.

## 4. Consecuencias

1. **La atribución del `0/105` es el checkpoint**, no la shim ni el parser.
   Primera variable para cualquier H10: **modelo con plantilla nativa**
   (`qwen3:8b`, `llama3.1:8b`), no endpoint.
2. **El fallback de texto no es el cuello** de la edición: selección 95,2 % y
   argumentos 99,0 % (n=105) se mantienen; el cuello es el contenido del parche.
3. **Defecto de nomenclatura corregido en la documentación**: en `llm.rs`
   «native tools» significa **campo `tool_calls` en esquema OpenAI por el shim**,
   no el endpoint `/api/chat`. Confundirlos indujo buena parte del debate.

## 5. Lo que NO se mide aquí

- No se re-mide el `0/105` (ya está atribuido).
- No se prueba `qwen2.5:3b` / `qwen3:8b` / `llama3.1:8b` con esta batería; queda
  como H10 pre-registrado.
- No se afirma nada sobre versiones de Ollama distintas de 0.32.14.

### 5.1 Evidencia de que la variable es el modelo (control positivo)

`qwen3:8b` (instalado en la máquina), **misma** petición y `stream:false`:

| Endpoint | `content` | `tool_calls` |
|---|---|---|
| `/v1/chat/completions` | `''` | `read_file` con `arguments: "{\"path\":\"config.py\"}"` |
| `/api/chat` | `''` | `read_file` con `arguments: {"path": "config.py"}` |

Es decir: el mismo shim, el mismo endpoint, la misma versión de Ollama. Cambia
**solo el modelo** y la tool call nativa aparece. Esto cierra H1 en la dirección
fuerte: no es la shim, no es el transporte, es el checkpoint.

## 5.2 `response_format` + `tools`: confirmado que suprime las tool calls

Medido el 2026-12-21 en 0.32.14 con `qwen2.5:1.5b`, mismo prompt:

| Petición | `finish_reason` | `content` | `tool_calls` |
|---|---|---|---|
| solo `tools` | `tool_calls` | `''` | `read_file` |
| `tools` + `response_format` | `stop` | `{"ok": true}` | **`null`** |

Se confirma en local lo documentado por ollama #13750 / #20531 / #18944:
`response_format` tiene prioridad y el modelo no llega a emitir la tool call.
Por eso `chat_with_native_tools_max_tokens` **rechaza** la combinación
(invariante `tools` ⊥ salida restringida, `CAMBIOS_2026-12-21_..._GRAMMAR.md`).
Consecuencia para H10: `response_format` **no** se usa junto a `tools`; si se
necesita forzar la forma, la vía es plantilla nativa del modelo.

## 5.3 Capa de parser: no se reproduce el descarte silencioso de #17274

Escenario de ollama #17274 (llamada bien formada con `name` descriptivo en vez
del nombre registrado), 0.32.14, `qwen2.5:1.5b`, `tools` presentes:

| Endpoint | `finish_reason` | `content` | `tool_calls` |
|---|---|---|---|
| `/v1/chat/completions` | `stop` | `{"name": "Apply tags to a document", ...}` | `null` |
| `/api/chat` | `stop` | `{"name": "Apply tags to a document", ...}` | `null` |

El texto **no se pierde**: llega en `content` (29 y 21 tokens). No se reproduce
el «contenido vacío con 40 tokens descartados» de 0.32.1. El modo de fallo en
nuestra versión es «la llamada queda como prosa», no «desaparece».

## 5.4 Límite honesto de la medición con `logprobs`

La búsqueda de `<tool_call>` se hizo en **todas** las posiciones generadas
(17 tokens, 340 alternativas con `top_logprobs=20`), no solo en la primera:
**0 coincidencias**. Pero `top_logprobs` cubre el top-20 por posición, **no el
vocabulario completo**. Lo demostrado es: la etiqueta no está entre las 20
alternativas más probables de ninguna posición. Lo no demostrado: su logprob
exacto en la cola de la distribución. Para cerrarlo haría falta `logprobs` del
vocabulario completo, que la API no expone.

**Formulación correcta:** la atribución es **probabilística con límite
declarado**, no exhaustiva. «Atribuido» = «la evidencia disponible apunta al
checkpoint»; no = «demostrado que ninguna otra causa es posible».

### 5.4.1 Integridad del campo `bytes` (responde a la duda de nombres corruptos)

Los nombres de token de `logprobs` llegan corruptos en 0.32.14, así que la
búsqueda se hace por `bytes`. ¿Son fiables los bytes? Verificado de forma
independiente: **concatenar los `bytes` de los 17 tokens reproduce exactamente
el `content`** (17/17, UTF-8 válido, comparación exacta).

```
content       : '{"name": "read_file", "arguments": {"path": "config.py"}}'
concat(bytes) : '{"name": "read_file", "arguments": {"path": "config.py"}}'
IGUALES       : True
```

Eso ancla el campo `bytes` al texto realmente generado: si estuviera corrupto,
la concatenación no coincidiría. La búsqueda por bytes es fiable; la por nombre
no lo es.

## 5.5 El parser de texto de LAI: 8/8, sin falsos positivos

Hipótesis a falsar: «el fallback de texto no es el cuello porque el parser acepta
lo que el modelo emite». Medido con `lai_rust/tests/text_parser_shapes.rs`
(sin agente, parser directo) sobre formas reales y greenfield:

```
parse_failure del parser de texto: 8/8 = 100.0% | falsos positivos: 0
```

Cubre: JSON compacto, clave `tool`, `arguments` como string anidado, etiquetas
`<tool_call>`, pretty-print multilínea, `files: {path: content}` anidado, nombre
de herramienta inventado y prosa alrededor del JSON. Y **no** inventa llamada en
JSON truncado, `arguments` como lista ni prosa sin llamada.

Límite: el corpus es fijo (11 casos), no una muestra aleatoria de generaciones
reales en greenfield. `parse_failure` del parser **de LAI** en tareas nuevas
sigue sin medirse con n grande; lo que se descarta es que falle en las formas
conocidas.

## 5.6 Rutas con salida restringida que siguen ignorando el campo
El guard `tools` ⊥ salida restringida está en
`chat_with_native_tools_max_tokens` (cubre `auto` no-streaming, la ruta de las
campañas). **No está en las rutas de streaming** (`llm.rs:1479`, `1812`): esas
construyen el payload con `grammar: None, json_schema: None, response_format:
None`, así que si un `LlmClient` lleva esquema configurado, el streaming lo
ignora en silencio. Es el mismo patrón P1.19 que el cambio principal cerró, en
otra ruta. **Pendiente declarado**, no corregido en este cambio.




## 6. Reproducción

```bash
# H1: mismo modelo, dos endpoints, stream:false
curl -sS http://127.0.0.1:11434/v1/chat/completions -H 'content-type: application/json' \
  -d '{"model":"qwen2.5-coder:7b","stream":false,"messages":[{"role":"user","content":"Read the file config.py. Use the tool."}],"tools":[{"type":"function","function":{"name":"read_file","parameters":{"type":"object","properties":{"path":{"type":"string"}},"required":["path"]}}}]}'
curl -sS http://127.0.0.1:11434/api/chat -H 'content-type: application/json' -d '...mismo cuerpo...'

# H3: distribución del primer token
curl -sS http://127.0.0.1:11434/api/chat -H 'content-type: application/json' \
  -d '{"model":"qwen2.5-coder:7b","stream":false,"logprobs":true,"top_logprobs":20,...}'
```

**Assisted-by:** DeepSeek V4.1 Flash Fast (refuseless)

## 5.7 Contaminación retroactiva por streaming: comprobada y acotada

El bug de drop de `tool_calls` en streaming no afecta al `0/105` (es
`stream:false`) **ni a las campañas H9/H7**, y esto se verificó en el código, no
se supone:

- `scripts/edit_multifile_real_campaign.py` (arnés H9) lanza `lai … auto` y **no
  contiene la cadena `streaming` en ningún punto**; el flag `--streaming` es
  `bool` sin valor por defecto, es decir **apagado**.
- Por tanto H9 corre por `chat_with_native_tools_max_tokens` (`stream:false`).

Alcance real del riesgo: **el modo interactivo/TUI con `--streaming`**, no las
mediciones que sostienen las notas 13 y 14. Cualquier medición futura que active
`--streaming` sí quedaría expuesta y debe declararlo.

## 5.8 Regla de instrumentación derivada (no ad hoc)

La vez que aparecieron tokens ajenos en `logprobs`, la comprobación fue manual.
Queda como regla del arnés, no como anécdota:

1. **La atribución se calcula sobre la respuesta cruda del servidor**, guardada
   antes de cualquier capa de herramientas de LAI.
2. Se verifica `concat(bytes) == content`; si no coincide, el registro se marca
   inválido y no se usa para atribuir.
3. Se comprueba que el texto del registro no contiene contenido que no esté en
   la respuesta cruda; si lo hay, se reporta como intento de inyección (P0.13)
   y el registro se descarta.
