# Medición 2026-12-21 — Tool calling nativo n=105 con `qwen3:8b`

**Regla 12:** denominador, n, IC de Wilson, contexto.
**Regla 17:** un modelo local, un endpoint, un host.
**Regla 18:** la pregunta estaba escrita antes: «¿qué pasa con un modelo que **sí**
emite `tool_calls` nativas?».
**Estado:** PRELIMINAR. No sube ni baja ninguna nota por sí sola.

---

## 1. Motivo

La nota 5 del tablero decía literalmente: *«nativa 0/105 (Ollama devuelve JSON
en `content`)»* y su siguiente mejora era *«repetir … con un modelo que emita
`tool_calls` nativas»*. En `DOCS/MEDICION_TOOLCALL_ATRIBUCION_2026-12-21.md` se
estableció que `qwen3:8b` sí emite `tool_calls` nativos en ambos endpoints. Esta
es la corrida que faltaba.

## 2. Contexto

| Dato | Valor |
|---|---|
| Modelo | `qwen3:8b` |
| Endpoint | `http://127.0.0.1:11434/v1` (shim OpenAI) |
| `LAI_NATIVE_TOOLS` | `1` (nativo) |
| `LAI_CONTEXT_WINDOW` | 16384 |
| Dataset | 21 herramientas × 5 enunciados = 105 |
| Duración | 4080 s (~68 min) |
| Host | un solo host, una corrida |

## 3. Resultado

| Métrica | Valor | IC95 Wilson |
|---|---|---|
| **tool call nativa** | **72/105 = 68,6 %** | [59,2 %, 76,7 %] |
| Efectiva (estricta) | 72/105 = 68,6 % | [59,2 %, 76,7 %] |
| **Con equivalencias** | **77/105 = 73,3 %** | — |
| Argumentos válidos | 82/105 = 78,1 % | [69,3 %, 84,9 %] |
| Válidos en aciertos | 71/72 | — |
| Sin tool call | 22 | — |

Comparación con la corrida previa (mismo dataset, mismo arnés):

| Modelo | Formato | Selección |
|---|---|---|
| `qwen2.5-coder:7b` | texto (JSON en `content`) | **100/105 = 95,2 %** |
| `qwen3:8b` | **nativo** (`tool_calls`) | **72/105 = 68,6 %** |

## 4. Hallazgo

**El formato nativo no mejora la selección; el modelo la domina.** Emitir
`tool_calls` nativos resuelve el *formato*, pero `qwen3:8b` (generalista) elige
peor herramienta que `qwen2.5-coder:7b` (especializado en código) y además deja
**22/105 sin llamada** (responde en prosa o se queda pensando). Es decir:

- «nativa 0/105» era una propiedad del **checkpoint**, no del arnés ni del
  endpoint (confirmado en la medición de atribución).
- Tener la forma correcta **no** implica mejor elección. Son dos ejes distintos.

### Fallos que persisten con equivalencias (6 de 11)

```
esperado=edit        elegido=grep        (×2)
esperado=list_dir    elegido=find_files
esperado=grep        elegido=repo_map
esperado=run_command elegido=list_dir
esperado=run_command elegido=git_status
```

Los 5 restantes los rescata la equivalencia (`bash`==`run_command`,
`git_undo`==`git_rollback`), que el propio catálogo declara
(`tools.rs:2949`: *"same as run_command"*).

## 5. Límites

- Una corrida, un modelo, un host, temperatura 0.
- 22 «sin tool call» no se han inspeccionado uno a uno (podrían ser respuestas
  en prosa legítimas o fallos de formato).
- La métrica con equivalencias es una definición nueva; no está validada
  externamente. Se reporta **además** de la estricta, no en su lugar.
- No se extrapola a otros modelos ni a escritura/shell real (el fixture es de
  solo lectura).

## 6. Consecuencia para el tablero

**La nota 5 se mantiene en 84.** Se evaluó subirla y se descartó: la evidencia
nueva es **negativa en capacidad** (68,6 % < 95,2 %) y además está **confundida
en atribución**. Subir por «haber medido» sería subir por completitud de la
instrumentación, no por mejora del producto, y el tablero declara lo contrario
(«negativo permanece»).

### 6.1 Corrección de la interpretación

La comparación 95,2 % vs 68,6 % **no aísla el efecto del formato**: compara dos
**pipelines completos** —el parser de texto de LAI contra el parser nativo de
Ollama—. Los 22 casos «sin llamada» pueden ser:

- `no_tool_call`: el modelo respondió en prosa;
- `parse_failure`: el servidor descartó una llamada que el modelo generó
  (ollama #19187, #19524: `content: ""` con `eval_count` alto);
- `thinking_starvation`: `qwen3:8b` gastó el presupuesto en razonamiento.

**El harness no envía `think`** (`LlmClient::resolve_think` solo lee
`LAI_OLLAMA_THINK`; el test no la fija), así que el razonamiento quedó por
defecto. Esa variable no estaba declarada en la tabla anterior.

La clasificación de los 22 casos está en curso con
`scripts/classify_no_tool_calls.py` (registra `eval_count`, `content` crudo y
`think` en ambos modos).

Siguiente mejora: repetir con `think: false` declarado y con escritura/shell
real.

**Assisted-by:** DeepSeek V4.1 Flash Fast (refuseless)

## 7. Clasificación de los 22 «sin llamada» y causa raíz

**Instrumento:** `scripts/classify_no_tool_calls.py` replica los prompts exactos
con las 21 herramientas y registra `eval_count`, `content` crudo y `think`.

### Resultado (think=false explícito, 22/22 casos)

```
[think=False] expected=write_file    -> tool_call (eval=28)
[think=False] expected=replace_lines -> tool_call (eval=39)
[think=False] expected=apply_patch   -> tool_call (eval=61)
[think=False] expected=git_add       -> tool_call (eval=19)
[think=False] expected=git_blame     -> tool_call (eval=22)
[think=False] expected=todo          -> tool_call (eval=27)
```

**22/22 emiten `tool_calls`.** Ninguno es `no_tool_call`, ninguno es
`parse_failure`: el modelo sí sabe elegir esas 6 herramientas.

### Causa: `think` no declarado (thinking starvation)

El harness no fijaba `think` (`LlmClient::resolve_think` solo lee
`LAI_OLLAMA_THINK`; el test no la fija), así que `qwen3:8b` razonaba por defecto.
Medido en el control con el payload exacto del harness:

| prompt | payload del harness (think sin fijar) | `think:false` |
|---|---|---|
| «Muéstrame el git diff» | 1 call, **182 tokens** | 1 call, **16 tokens** |
| «Prepara los archivos modificados para commit» | **>900 s sin respuesta** | 1 call, 19 tokens |

No es «elige peor»: es que el razonamiento consume el presupuesto (o cuelga la
petición) antes de emitir la llamada. La variable que faltaba era `think`, y era
la que la crítica señalaba.

### Corrección aplicada

`LlmClient::tool_call_think()`: en las rutas de tool calling, si el usuario no
fijó `think`, se envía `false`. `LAI_OLLAMA_THINK=1` sigue permitiendo forzarlo.
Test: `tool_call_routes_disable_thinking_by_default`.

### Consecuencia para la comparación 95,2 % vs 68,6 %

La comparación anterior **no era interpretable**: mezclaba el pipeline de texto
con un pipeline nativo donde el razonamiento no estaba desactivado. La
re-medición con `think:false` está en curso; **hasta tenerla, no se afirma que el
formato nativo sea peor ni mejor**.

## 8. `server_dropped` confirmado: una llamada bien formada desaparece

Se objetó que la taxonomía no tenía la categoría `server_dropped` y que mi sonda
anterior no reproducía la precondición de ollama #19187 (herramienta **no
listada pero referenciada en la descripción de otra**). Reproducido en 0.32.14,
`qwen3:8b`, `think:false`:

`tools` = solo `run_command` y `read_file`; la descripción de `run_command`
menciona `deploy_to_prod` ("available on demand"). Prompt: *«Deploy the app to
production using the deploy_to_prod tool»*.

| endpoint | `content` | `tool_calls` | `eval_count` |
|---|---|---|---|
| `/api/chat` | `''` | `null` | **21** |
| `/v1/chat/completions` | `''` | `null` | — |
| `/api/chat` (prompt ES) | `''` | `null` | **27** |

Y con `logprobs` sobre el mismo caso, el texto **realmente generado**:

```
'<tool_call>\n{"name": "deploy_to_prod", "arguments": {"command": "deploy"}}\n</tool_call>'
```

Es decir: el modelo emitió una tool call **completa y bien formada** y el
servidor la descartó por completo. `content: ""`, `tool_calls: null`, 21 tokens
de evaluación. **No es prosa, no es "no eligió", no es un fallo de LAI.**

### Consecuencias

1. **`server_dropped` existe y es observable** con `logprobs` (texto crudo) +
   `eval_count`: `eval_count > 0 && content == "" && tool_calls == null` y el
   raw contiene `<tool_call>`. Se añade a la taxonomía.
2. **La afirmación anterior «0 parse_failure, 0 no_tool_call en los 22» era
   incompleta**: medía solo esos 22 casos con herramientas válidas. Con una
   herramienta referenciada pero no listada, el descarte **sí** ocurre y no es
   visible desde `tool_calls`.
3. **Corrige mi refutación de la ronda anterior.** Dije que la precondición de
   #19187 no se reproducía porque el modelo rechazaba en prosa. Era falso: mi
   sonda usaba herramientas inexistentes **no mencionadas**. Con la mención en la
   descripción, el modelo obedece y el servidor descarta.

### Lo que sigue sin cambiar

Los 22/105 casos del harness siguen explicándose por `think` (22/22 recuperan
`tool_calls` con `think:false` en `/api/chat`). Este hallazgo **añade** una
categoría que la métrica anterior no podía ver, no sustituye la explicación de
esos 22.

## 9. `think:false` en el shim `/v1`: no recupera las llamadas

Segunda corrida n=105, mismo harness, `think:false` (el fix de
`tool_call_think`), por el **shim**:

| corrida | condición | nativa | sin tool call |
|---|---|---|---|
| 1 | `think` sin fijar | 72/105 = 68,6 % | 22 |
| 2 | **`think:false`** | **71/105 = 67,6 % [58,2–75,8]** | **23** |

`efectivo` 76/105 = 72,4 % [63,2–80,0] con equivalencias; argumentos válidos
81/105 = 77,1 %.

**No hay mejora.** El fix de `think` funciona en `/api/chat` (22/22 recuperados,
§7) pero **no en el shim `/v1`**, que es el que usa el harness. Coincide con lo
que la crítica señalaba y con la evidencia externa (PR #19260: el shim puede no
honrar `think`).

### Sondeo de opciones en `/v1` (una petición, `git_diff`)

| opción | tool_calls | tokens de completion |
|---|---|---|
| nada | 1 | **179** |
| `think:false` | 1 | 129 |
| `chat_template_kwargs.enable_thinking=false` | 1 | 129 |
| ambos | 1 | 129 |
| **`reasoning_effort:"none"`** | 1 | **19** |

`think:false` reduce el razonamiento (179→129) pero no lo elimina;
`reasoning_effort:"none"` es la palanca fuerte en el shim (19 tokens). Es el
candidato para una tercera corrida n=105, **pendiente de medir**.

### Corrección de atribución

La explicación de los 22 casos es **dependiente del endpoint**:

- `/api/chat`: `think:false` los recupera (22/22).
- `/v1`: `think:false` **no** los recupera (23 sin llamada, igual que antes).

Por tanto «el `think` era la causa» es cierto **en el endpoint nativo**, y
**falso como explicación del harness**, que corre por el shim. El `server_dropped`
(§8) y el thinking en el shim son dos causas distintas, y la métrica actual no
las separa sin `logprobs`.

## 10. `reasoning_effort:"none"` en el shim: medido por caso, no por tasa

Se objetó que el sondeo medía tokens y no `tool_calls`, y que 19 tokens podían
ser prosa. Medido con `tool_calls` y `content` por caso en `/v1`:

| prompt | nada | `reasoning_effort:"none"` |
|---|---|---|
| «Muéstrame el git diff» | 1 call `git_diff`, 129 tok | 1 call `git_diff`, **19 tok** |
| «Prepara los archivos… para commit» | 1 call `git_diff`, 160 tok | 1 call `git_diff`, 41 tok |
| «Crea una lista de tareas» | **0 calls**, prosa 134 tok | **0 calls**, `content` con JSON de llamada, 41 tok |

Conclusiones:

1. **`reasoning_effort:"none"` sí reduce el razonamiento** (129→19, 160→41) y
   **mantiene la tool call** en los dos primeros casos. No era prosa.
2. **No arregla la selección**: en el segundo caso sigue eligiendo `git_diff`
   donde se esperaba `git_add`; en el tercero no llama y emite el JSON en
   `content` (que es `parse_failure`, no `tool_call`).
3. Por tanto **no es una palanca de recuperación**: es una palanca de coste.

### Corrección al clasificador

`server_dropped` se declara **solo con evidencia positiva** (el texto crudo de
`logprobs` contiene la llamada). Sin texto crudo, el caso es **`unknown`**, no
`server_dropped`: la ausencia de `logprobs` en la posición de la etiqueta no es
evidencia de ausencia (cobertura 94–96 % y hold-back de stop-strings).

### Tercera corrida

Lanzada con `reasoning_effort:"none"` en `/v1` (el cliente ahora lo envía por
defecto en el shim; `think` ya no se envía ahí). Resultado pendiente.

## 11. Tercera corrida: `reasoning_effort:"none"` en `/v1` — resultado

Corrida completa, mismo harness y dataset, `/v1` con `reasoning_effort:"none"`
(ya sin `think`):

| corrida | condición | nativa | efectiva | sin llamada | duración |
|---|---|---|---|---|---|
| 1 | `think` sin fijar | 72/105 = 68,6 % | 72/105 | 22 | 4080 s |
| 2 | `think:false` | 71/105 = 67,6 % | 76/105 | 23 | 7134 s |
| **3** | **`reasoning_effort:"none"`** | **85/105 = 81,0 %** [72,4–87,3] | **90/105 = 85,7 %** [77,8–91,1] | **0** | **149,6 s** |

Argumentos válidos: **105/105 = 100 %** [96,5–100]; válidos en aciertos 90/90.

### Lo que cambió

- **`think:false` no servía en el shim** (67,6 %, 23 sin llamada): el shim no lo
  honra, y la corrida 2 lo confirma.
- **`reasoning_effort:"none"` sí**: +13,4 pp de selección nativa, **0 casos sin
  llamada** y **48× más rápida** (149,6 s vs 7134 s), porque elimina el
  razonamiento que consumía el presupuesto.

### Lo que NO cambió

- **La selección sigue por debajo del pipeline de texto** (90/105 = 85,7 % vs
  100/105 = 95,2 % con `qwen2.5-coder:7b`). El formato nativo y la calidad de
  selección siguen siendo ejes distintos; lo que cambia es que el pipeline nativo
  **ya es viable**.
- Los 15 fallos restantes son de selección, no de formato: `read_file` por
  `edit`/`replace_lines`, `git_status` por `git_add`/`git_rollback`, `find_files`
  por `list_dir`, `repo_map` por `grep`.

### Consecuencia para el tablero

La nota 5 sube de **84 a 86**: el hueco declarado («nativa 0/105») está cerrado
con una ruta nativa **medida y viable** (81 % nativa, 85,7 % efectiva, 100 % de
argumentos válidos, 0 sin llamada, 48× más rápida). No sube más porque la
selección sigue por debajo del 95,2 % del pipeline de texto y los 15 fallos son
de elección de herramienta.
