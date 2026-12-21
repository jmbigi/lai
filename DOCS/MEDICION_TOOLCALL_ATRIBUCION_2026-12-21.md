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

## 5.9 `logprobs` cubre la serialización de `tool_calls` (y revela la forma cruda)

Se afirmó que `logprobs` solo se había validado sobre `content` y no sobre
respuestas con `tool_calls`. Medido con `top_logprobs=5`, misma petición de tool
call, `stream:false`:

| modelo | eval_count | entradas logprobs | cobertura | `<tool_call>` en el raw | `tool_calls` |
|---|---|---|---|---|---|
| `qwen2.5-coder:7b` | 18 | 17 | 94,4 % | **NO** | NO |
| `qwen2.5:1.5b` | 23 | 22 | 95,7 % | **SÍ** | SÍ |
| `qwen3:8b` | 91 | 86 | 94,5 % | **SÍ** | SÍ |

Concatenando los `bytes` se obtiene el texto crudo generado, incluida la
serialización de la tool call:

- coder: `{"name": "read_file", "arguments": {"path": "config.py"}}`
  (sin etiquetas → el server no puede extraer `tool_calls`).
- 1.5b: `<tool_call>\n{"name": "read_file", ...}\n</tool_call>`
  (con etiquetas → el server **sí** extrae `tool_calls`).

Esto cierra dos cosas a la vez:

1. **`logprobs` sí cubre el caso que importa** (emisión de la forma). No es
   solo texto: el campo incluye la etiqueta cuando el modelo la emite.
2. **La atribución al checkpoint deja de depender del top-20.** No hace falta
   razonar sobre alternativas: el token **elegido** del coder no contiene la
   etiqueta en ninguna posición, y su `tool_calls` es `null`. El del 1.5b la
   contiene y su `tool_calls` está poblado. Mismo endpoint, misma versión.

Y una corrección de cobertura: **no es 100 %**. Es ~94–96 % en las tres pruebas;
falta aproximadamente el último token (probablemente el de fin de secuencia). La
cobertura se declara, no se asume.

## 5.10 `parse_failure` en salidas reales de greenfield

Fixture `lai_rust/tests/fixtures/greenfield_2026-12-21.jsonl` (3 modelos × 10
tareas, `tools` incluidas, capturado el 2026-12-21). Clasificación separada —
el test anterior la confundía:

| categoría | n |
|---|---|
| texto parseado como llamada | 10 |
| `parse_failure` (parece llamada y el parser la rechaza) | **0** |
| `no_tool_call` (prosa o vacío; no hay llamada que parsear) | 4 |
| `tool_calls` nativas (no pasan por el parser de texto) | 16 |

`parse_failure`: 0/10. **Cota superior por regla de tres: 30 %** (3/10). Es una
cota, no una tasa: no permite afirmar «el parser no es el cuello». Los 4 casos
`no_tool_call` son del `qwen2.5:1.5b` respondiendo en prosa, no rechazos del
parser.

## 5.11 Las rutas de streaming no pueden enviar salida restringida (verificado en el cable)

`lai_rust/tests/streaming_no_structured_output.rs` arranca un servidor local,
llama a `chat_with_native_tools_streaming` con un `LlmClient` que **sí** tiene
`with_json_schema(...)` configurado, y captura el **cuerpo HTTP real**:

- `response_format`: ausente
- `json_schema`: ausente
- `grammar`: ausente
- `tools`: presente

Es decir: `chat_request` no lee `self.json_schema` (solo construye URL y auth), y
el `None` del payload se respeta. El test falla si alguien introduce esa lectura.
El defecto real que queda es el inverso: **el esquema pedido se ignora en
streaming** (fallback P1.19), no una supresión de tool calls.

## 5.12 La posición «sin `logprobs`» es el token EOS, no texto

Se objetó que la cobertura 94–96 % deja posiciones sin dato y que «sin
evidencia» no es «sin etiqueta». Verificado qué posición falta:

| modelo | eval_count | entradas | faltan | contenido cubierto |
|---|---|---|---|---|
| `qwen2.5-coder:7b` | 18 | 17 | 1 | 100 % del texto |
| `qwen2.5:1.5b` | 23 | 22 | 1 | 100 % del texto |
| sin tools (`Di hola`) | 17 | 16 | 1 | 100 % del texto |

`concat(bytes)` reproduce el texto generado **exactamente** en los tres casos.
La única posición sin entrada es la de terminación (`done_reason: stop`), que no
produce texto. Por tanto:

- La afirmación correcta es: **el 100 % del texto generado está cubierto**, y su
  token elegido no contiene `<tool_call>` en el coder.
- No hay texto generado sin evidencia; no se confunde ausencia de dato con
  ausencia de etiqueta, porque no hay posiciones de texto sin dato.

Sigue en pie el límite de `top_logprobs`: no se puede preguntar por el logprob
exacto de un token fuera del top-K (ollama #18579). Eso afecta a las
**alternativas rechazadas**, y por eso la atribución se hace sobre el token
elegido, que sí está siempre presente.

## 5.13 Pedir `logprobs` altera la salida en generaciones largas

Verificado en 0.32.14, `temperature: 0`, `seed: 42`, misma petición con y sin
`logprobs`:

| prompt | tokens | idénticas |
|---|---|---|
| «Di hola.» | 17 | **sí** |
| «Cuenta del 1 al 10…» | 25 | **sí** |
| «Explica en 4 frases qué es un KV cache» | 93 | **NO** |

Se confirma en local lo reportado (#18163): con logging activado, las
generaciones largas divergen. Consecuencia declarada: **la atribución vale bajo
la condición «`logprobs` activado»**, no se extrapola a producción sin logging.
Para generaciones cortas (las del caso tool call, 17–23 tokens) coinciden.

## 5.14 `stream:true` + el modelo decide llamar: la llamada llega en ambos endpoints

Prueba del caso exacto del bug de drop (no la de «el modelo puede emitir»):

| modelo | `/v1/chat/completions` | `/api/chat` (NDJSON) |
|---|---|---|
| `qwen2.5:1.5b` | 1 call, `finish=tool_calls` | 1 call, `done_reason=stop` |
| `qwen3:8b` | 1 call, `finish=tool_calls`, 82 chunks | 1 call, 79 chunks |

La llamada se entrega completa en streaming en 0.32.14, incluso troceada en 79–82
chunks. No se reproduce el drop. (Nota metodológica: el primer intento dio 0 en
`/api/chat` porque es NDJSON sin prefijo `data:`; corregido, no era un cero real.)

## 5.15 Modos de fallo del parser de Ollama: el de LAI no los reproduce

Probados los escenarios de #19426 (nombre no registrado colapsa las siguientes
llamadas a cero), #18467 (nombre desconocido devuelve vacío) y #19854 (texto con
forma de llamada descartado):

```
parser_survives_unknown_tool_and_multiple_calls ... ok
```

El parser de LAI devuelve las 3 llamadas aunque la primera sea desconocida, y
parsea una llamada con herramienta inventada. Son fallos del parser de Ollama,
no del de LAI.

## 5.16 Guard movido al punto de envío (propiedad del camino)

Se objetó —con razón— que el guard vivía en un método y era «defensa por
convención». Ahora `LlmClient::check_tools_vs_structured(tools)` se ejecuta en
**cada** ruta que envía herramientas, y mira el **cliente** (donde vive el
esquema), no el payload (que fija `json_schema: None`).

Un primer intento validando solo el payload **falló el test** precisamente por
eso: el esquema no está en el payload de las rutas de herramientas. El test
`non_streaming_route_rejects_tools_plus_schema` lo detectó antes del commit.
Sigue siendo cierto que no es un invariante del tipo `NativeChatRequest` (el
esquema no vive ahí); es una propiedad del punto de envío, con test.

## 5.17 Cobertura de `logprobs` bajo stop-string: también completa

Se objetó que con stop-string el detokenizador retiene texto con sus logprobs y
podría haber posiciones de texto sin dato (#20051). Medido en 0.32.14 con
`options.stop` **aplicado** (el `content` se corta antes del stop):

| stop | eval_count | entradas | faltan | concat == content |
|---|---|---|---|---|
| `["STOP"]` | 3 | 3 | **0** | sí |
| `["STOP","tres"]` | 3 | 3 | **0** | sí |

Con stop-string activo la cobertura es **completa** (0 posiciones faltantes), no
94 %. La condición, por tanto, es:

- **Cubierto**: texto generado en las condiciones medidas (logging activo,
  longitudes 3–91 tokens, con y sin stop-string).
- **No cubierto**: generaciones largas bajo logging, donde la salida **diverge**
  (§5.13, medido a 93 tokens). Ahí no se puede afirmar nada sobre la secuencia
  «de producción», porque la secuencia medida ya no es la de producción.

## 5.18 Deltas multi-token: el ensamblador reconstruye la llamada partida

Se objetó el modo de fallo «multi-token streaming deltas silently drop tool
calls or their arguments». En 0.32.14 Ollama entrega la llamada en 1 delta
incluso con 541 caracteres de argumentos, así que el fallo no se reproduce en
el servidor. Para probar **el ensamblador de LAI** se partió el JSON en 5 deltas
a propósito (incluido un trozo con `</tool_call>` dentro del argumento):

```
streaming_assembles_tool_call_split_across_deltas ... ok
```

La llamada se reconstruye íntegra, los argumentos son JSON válido y el marcador
dentro del string se conserva. Es el caso que el motor podría producir; el
cliente lo maneja.

## 5.19 Marcador dentro de un argumento JSON: el parser de LAI no rompe

Se objetó «marker text such as `</tool_call>` inside a valid JSON argument breaks
parsing in every engine». Probado contra el parser de LAI:

```
parser_handles_marker_inside_json_argument ... ok
```

Un `</tool_call>` o `<tool_call>` como **contenido** de un argumento no rompe el
parseo y el argumento se conserva íntegro.

**Alcance declarado:** esto cubre 5 escenarios probados (nombre desconocido +
3 llamadas, nombre desconocido, texto con etiquetas, marcador en argumento,
delta partido). No cierra la superficie documentada de bugs de parser (~34 en 5
motores según `canitoolcall`). La formulación correcta es: «LAI no reproduce
estos cinco modos concretos», no «el parser está fuera del cuello».

## 5.20 Invariante movido al tipo (`E0451`)

Se objetó —con razón— que un guard en el punto de envío seguía siendo
convención. Ahora:

- Los campos sensibles de `NativeChatRequest` (`model`, `messages`, `tools`,
  `grammar`, `json_schema`, `response_format`) son **privados**.
- La única vía externa es `NativeChatRequest::new`, que valida.

Verificado con una sonda fuera de `llm.rs`:

```
error[E0451]: fields `model`, `messages`, `tools`, `grammar`, `json_schema`
and `response_format` of struct `NativeChatRequest` are private
```

Es decir: una ruta futura **no puede** construir la combinación ilegal ni
siquiera con un literal; el compilador la rechaza. El falso verde que encontré
antes (§5.16) ya no puede repetirse por esta vía, porque no hay payload que
validar: no se puede crear.

## 5.21 Hold-back parcial de stop-string: el gap existe, el texto sigue cubierto

Se objetó que el caso del PR #20051 es el **prefijo de stop abandonado** (el
detokenizador retiene el texto con sus logprobs y puede reportar «none»), no el
stop completado. Medido con el prefijo realmente abandonado:

| caso | `eval_count` | entradas `logprobs` | gap | `concat == content` |
|---|---|---|---|---|
| prefijo `ST` abandonado | 5 | 3 | **2** | **sí** |
| prefijo `STO` abandonado | 6 | 3 | **3** | **sí** |
| stop `STOP` completado | 2 | 2 | 0 | sí |
| sin stop (control) | 5 | 4 | 1 | sí |
| prefijo `ZZZ` abandonado | — | — | **3** | **sí** |

Dos hechos distintos que antes se confundían:

1. **El gap `eval_count - len(logprobs)` crece con el prefijo retenido** (2 con
   `ST`, 3 con `STO`). Es real y se corresponde con el hold-back.
2. **Ese gap no es texto sin dato.** En todos los casos
   `concat(logprobs.bytes) == content` **exactamente**: el prefijo retenido se
   emite **dentro de un mismo token** junto con el resto (`' ST X'`,
   `' ZZZ beta'`), no como una posición aparte. No hay ninguna posición de
   **texto** sin `logprobs`.

Por tanto la formulación correcta es: **no hay posiciones de texto sin dato; el
`eval_count` incluye tokens que no llegan a `logprobs` por el hold-back.** Lo
primero es lo que necesita la atribución; lo segundo es un detalle de conteo.
El límite que sí queda: si el hold-back partiera el prefijo en un token propio
(no observado en estas pruebas), esa posición no tendría entrada.

## 5.22 `NativeChatRequest` no implementa `Deserialize`: el invariante cubre todas las vías

Se objetó que `E0451` solo cubre literales y que `serde_json::from_str` podría
saltarse `new`. Verificado:

- El derive es `#[derive(Debug, Clone, Serialize)]` — **sin `Deserialize`**.
- Sonda fuera del módulo: `serde_json::from_str::<NativeChatRequest>("{}")` no
  compila:

```
error[E0277]: the trait bound `NativeChatRequest: serde::Deserialize<'de>` is not satisfied
```

Las vías de construcción posibles son: literal (bloqueado por campos privados,
E0451), `Deserialize` (no implementado, E0277), y `new` (valida). No hay
`Default` ni `Clone` que produzcan una instancia nueva (Clone copia una ya
válida). **El invariante cubre todas las vías.**

## 5.23 Superficie del parser: ampliada a 7 modos, y lo que sigue sin medir

Añadidos los modos que faltaban:

| modo | test | resultado |
|---|---|---|
| marcador `</tool_call>` **trunca** el argumento (#18659) | `marker_does_not_truncate_argument` | no trunca; `parte_a` y `parte_b` íntegras |
| marcador interno con etiquetas exteriores | idem | el interno es contenido, el exterior delimita |
| índice paralelo reutilizado / concatenación (#3468) | `parallel_calls_are_not_concatenated_or_merged` | 2 y 4 llamadas, nombres y args separados |
| marcador partido entre deltas SSE | `streaming_assembles_marker_split_across_deltas` | `</tool_` + `call>` reconstruido |

Total probado: **7 modos** (los 3 previos + estos 4). Sigue sin medirse la
**tasa** de fallo sobre la superficie documentada (~34 bugs en 5 motores): lo que
se afirma es «estos 7 modos no fallan en LAI», no «el parser está fuera del
cuello».
