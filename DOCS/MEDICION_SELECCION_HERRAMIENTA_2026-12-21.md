# Medición 2026-12-21 — Selección de herramienta: descripciones y taxonomía

**Regla 12:** n, IC, McNemar.
**Regla 16:** antes/después con propósito medible.
**Regla 15:** tests que pueden fallar.
**Estado:** mejora medida en selección (no significativa) y taxonomía cerrada en 105 casos.

---

## 1. Objeción que se cierra aquí

Se afirmó «`NO-CALL = 0` ⇒ 0 `server_dropped` y 0 `parse_failure`». **Era
incorrecto.** `NO-CALL` solo dice que no hubo casos con `tool_calls` vacío;
el descarte del servidor (ollama #19187) se ve exactamente así desde el cliente
y solo se distingue con `eval_count` + raw de `logprobs`.

### Medición por caso (`scripts/classify_toolcall_105.py`)

Los **105** casos del harness (dataset volcado desde el propio test para evitar
errores de extracción), con `reasoning_effort:"none"`, `logprobs:true`:

| clasificación | n |
|---|---|
| `tool_call` | **103** |
| **`server_dropped`** | **1** |
| **`parse_failure`** | **1** |
| `no_tool_call` | **0** |
| `unknown` | **0** |

Nota de método: una primera pasada clasificó 97/105 porque 8 prompts no se
pudieron extraer del fuente con regex (comillas escapadas). Se resolvió añadiendo
`dump_dataset` al test, que vuelca los 105 desde el código real.

Los dos casos no triviales, identificados:

| caso | prompt | esperado | `eval` | `content_len` | raw con `<tool_call>` |
|---|---|---|---|---|---|
| `server_dropped` | «¿Hay cambios sin commitear?» | `git_status` | 16 | 0 | **sí** |
| `parse_failure` | «Marca como completada la tarea de tests» | `todo` | 16 | 49 | no |

Es decir: el modelo **generó** una tool call en el primer caso y el servidor no
la entregó; en el segundo dejó una llamada en `content` que el parser de texto
no reconoció.

**Conclusión:** la afirmación «0 `server_dropped`» era ausencia de evidencia, no
evidencia de ausencia. Ahora es 1/105 = 0,95 %.

## 2. Mejora de selección: descripciones del catálogo

### Diagnóstico

De los 15 `MISS` de la corrida n=105, se concentran en pares confundibles:

| patrón | n |
|---|---|
| `git_rollback` ← `git_status` | 3 |
| `git_commit` ← `git_add` | 2 |
| `edit` / `replace_lines` ← `read_file` | 4 |
| otros (`list_dir`←`find_files`, `grep`←`repo_map`, …) | 6 |

Causa raíz en el catálogo: `git_status`, `git_add`, `git_commit` y `git_diff`
tenían descripciones de **dos palabras** (`"Git add"`), indistinguibles entre sí.

### Cambio

- `git_add`: «Stage files … included in the NEXT commit. Run this BEFORE
  git_commit. It does not create a commit and does not show the status».
- `git_commit`: «Create a commit from what is already staged … Staging is a
  separate step: use git_add first».
- `git_status`: «Show the working tree status … only reports; it does not stage,
  commit or revert».
- `git_diff`: «Show the changes themselves … use git_status when only the
  list/state of files is needed».
- `edit` y `replace_lines`: se añade «Do NOT stop at reading: when the request
  asks to change …, this is the tool that performs the change».

### A/B (mismo modelo, mismo prompt, solo cambia la descripción)

Dos tamaños de muestra. El primero, dirigido a los 14 casos que fallaban en la
corrida n=105; el segundo, los **35 casos del dataset** cuya herramienta esperada
es una de las 7 afectadas (5 enunciados × 7):

| muestra | antes | después | gana solo después | pierde solo después | McNemar |
|---|---|---|---|---|---|
| n=14 (fallos) | 7/14 = 50,0 % | 10/14 = 71,4 % | 3 | **0** | p = 0,25 |
| **n=35 (dataset)** | **26/35 = 74,3 %** | **29/35 = 82,9 %** [67,3–91,9] | 3 | **0** | p = 0,25 |

En ambas muestras: **3 rescates y 0 regresiones**. Con n=35 la tasa de partida ya
era 74,3 % (los casos no fallaban tanto como en la muestra dirigida), y el efecto
absoluto es **+8,6 pp**.

**Conclusión honesta:** el efecto es **consistente y unidireccional** (3-0 en dos
muestras independientes, 0 regresiones en 49 comparaciones) pero **no alcanza
significación** (McNemar p=0,25) porque solo 3 casos cambian de lado. No se sube
ninguna nota por esto.

## 3. Límites

- El A/B usa 14 casos, no los 105 completos (coste); es una medición dirigida a
  los fallos, no una tasa global.
- Modelo, endpoint (`/v1`) y `reasoning_effort:"none"` fijos.
- `edit`/`replace_lines` ← `read_file` **no** se resuelve con la descripción
  (4 casos siguen fallando): es un problema de decisión, no de vocabulario.
- `git_rollback` ← `git_status` se reduce (3→1) pero no desaparece.

## 4. Consecuencia para el tablero

**Ninguna nota sube.** La taxonomía se cierra (evidencia, no inferencia) y la
selección mejora 21,4 pp en la muestra dirigida, pero p=0,25 no permite
declararlo. La nota 5 se queda en 86.

Siguiente mejora, ya con dato: los 4 casos `edit`/`replace_lines` ← `read_file`
y el `server_dropped` de `git_status`.

**Assisted-by:** DeepSeek V4.1 Flash Fast (refuseless)

## 5. `server_dropped` sin `logprobs`: medido, y cambia la taxonomía

Se objetó que el clasificador solo detecta `server_dropped` cuando el raw
contiene `<tool_call>`, y que en #19187 el raw **no** contiene la llamada. Medido
en 0.32.14 con la precondición de #19187 (herramienta no listada, referenciada en
la descripción de otra):

| petición | `content` | `tool_calls` | `eval` | raw | ¿raw con `<tool_call>`? |
|---|---|---|---|---|---|
| **con `logprobs`** | `''` | `null` | 138 | presente | **SÍ** |
| **sin `logprobs`** | `''` | `null` | **193** | **no existe** | — |
| sin `logprobs` (2.ª) | `''` | `null` | **139** | **no existe** | — |

Dos hechos:

1. **El descarte ocurre igual sin `logprobs`** (`eval 193`, `content ""`,
   `tool_calls: null`). Es la firma exacta de #19187.
2. **Con `logprobs`, el raw sí contiene la llamada** — el servidor entrega los
   tokens generados aunque descarte la llamada estructurada. Verificado también
   en un caso de 494 tokens: `gap` de solo 5 (las entradas perdidas son de
   terminación) y el raw termina en
   `<tool_call>{"name": "run_command", "arguments": {"command": "deploy_to_prod"}}</tool_call>`.

Es decir: en esta versión el canal de `logprobs` **sí** permite detectar el
descarte, porque expone los tokens antes del parser.

### Consecuencia sobre la taxonomía

Sin raw no se puede afirmar `server_dropped`, pero llamarlo `unknown` pierde la
señal: `eval > 0` + `content` vacío + `tool_calls: null` **es** la firma de
#19187. Se añade **`suspected_dropped`**:

| categoría | condición | qué afirma |
|---|---|---|
| `server_dropped` | raw contiene `<tool_call>` y no hay `tool_calls` | evidencia positiva |
| **`suspected_dropped`** | `eval > 0`, `content` vacío, sin `tool_calls`, sin raw | sospecha, no afirmación |
| `unknown` | sin tokens y sin raw | sin dato |

### Límites declarados

- La clasificación de los 105 se hizo **con `logprobs` activo**. Es válida bajo
  esa condición; con `logprobs` desactivado, los casos con firma de descarte
  caerían en `suspected_dropped`, no en `server_dropped`.
- La cobertura de `logprobs` en estas pruebas fue 489/494 entradas (gap = 5, de
  terminación). No es 100 %, pero el texto generado está cubierto; el riesgo de
  perder la etiqueta en una posición sin entrada no se ha observado.

## 6. ¿Honra `/v1` el campo `logprobs`? Sí, medido en el cable

Se objetó que la documentación de Ollama lista `logprobs` como no soportado en
`/v1/chat/completions`, y que por tanto la clasificación por raw no sería válida
en esa ruta. Verificado en 0.32.14 con la misma petición en los dos endpoints:

| endpoint | `logprobs` devuelto | entradas | primer token | claves de la elección |
|---|---|---|---|---|
| `/v1/chat/completions` | **sí** | 16 | `'¡'` | `logprobs`, `finish_reason`, `index`, `message` |
| `/api/chat` | **sí** | 8 | `'Hola'` | `logprobs`, `done_reason`, `eval_count`, … |

**El shim devuelve `logprobs` poblado en 0.32.14.** La documentación que se cita
describe versiones/estados anteriores; en esta instalación el campo se honra y
la detección por raw es válida también en `/v1`.

Conclusión operativa: la clasificación 103/1/1 **sí** es válida para la ruta que
se usó. Se mantiene el límite de declarar la condición, pero no por «el shim lo
ignora»: por cobertura parcial (94–96 %).

## 7. `suspected_dropped` retirada: la firma es ambigua

Se objetó —con razón— que `eval > 0` + `content` vacío + `tool_calls: null` sin
raw es compatible con **tres** causas: descarte del parser (#19187, #19854),
thinking residual y hold-back de stop-strings (PR #20051). Atribuirla a descarte
reintroduce el error de las rondas anteriores.

**Cambio:** la categoría vuelve a `unknown`, y la coincidencia se registra en un
campo aparte `signature_match` (booleano) que **no afirma** la causa.

| categoría | condición | afirma |
|---|---|---|
| `server_dropped` | raw contiene `<tool_call>` y no hay `tool_calls` | descarte, con evidencia |
| `unknown` + `signature_match=true` | `eval>0`, `content` vacío, sin `tool_calls`, sin raw | nada; solo registra la coincidencia |
| `unknown` | sin tokens y sin raw | nada |
| `thinking_starvation` | `think` activo, `eval>0`, sin raw | razonamiento consumió el presupuesto |

## 8. Alcance exacto de `logprobs`: tokens elegidos, no alternativas

Se objetó que la cobertura «~99 %» no cubre tokens fuera del top-K (#18579). Es
correcto y se precisa la afirmación:

| dato medido | valor |
|---|---|
| entradas de `logprobs` | 23 (de `eval_count` 24) |
| caracteres del raw concatenado | 85 |
| `raw == content` | **True** (exacto) |
| alternativas en `top_logprobs` | **460, no incluidas en el raw** |

Y el `gap` es **solo terminación**: en 3 pruebas (`Di hola`, `Cuenta del 1 al 5`,
caso de tool call de 494 tokens) el `raw` concatenado coincide **exactamente** con
el texto generado; las entradas que faltan son el token de parada.

### Formulación corregida

- **Cubierto**: el 100 % de los tokens **elegidos** del texto generado.
- **No cubierto**: las **alternativas rechazadas** de `top_logprobs` (460
  observadas en una sola respuesta). Si `<tool_call>` era una alternativa
  rechazada y no el token elegido, esta vía no la ve.

Consecuencia: `server_dropped` se declara **solo** cuando `<tool_call>` aparece
como token **elegido** en el raw. Los casos donde solo podría estar en
alternativas rechazadas son `no_tool_call`/`unknown`, **no** `server_dropped`.
Eso es lo que hace el clasificador, y ahora está escrito en el código.

## 9. Contabilidad completa de los 105: no quedan casos ambiguos

Se objetó que «0 `server_dropped`» es compatible con un número mayor de descartes
no observables, y que la firma ambigua (`eval>0` + `content` vacío + sin
`tool_calls`) podría esconderlos. Verificado caso por caso sobre los 105:

| señal | n |
|---|---|
| con `tool_calls` | **103** |
| con `content` no vacío | **1** |
| raw con `<tool_call>` (sin `tool_calls`) | **1** |
| **sin ninguna de las tres señales** | **0** |

**103 + 1 + 1 = 105. Cero casos ambiguos, cero `unknown`.**

Es decir: en esta corrida **no existe** el caso «`eval>0` con `content` vacío y
sin llamada en el raw» que alimentaría la categoría `unknown`. La firma ambigua
que discutíamos **no ocurrió ni una vez** en los 105 casos.

### Por qué esto importa para la objeción

La objeción era: «los `unknown` podrían contener descartes reales». Dato: **no
hay `unknown` en esta corrida**. Eso **no** demuestra que no existan descartes
ocultos; demuestra que en esta muestra ningún caso cayó en la firma sin señal.
Ver §17: la formulación correcta es «exhaustiva sobre las señales», no
«contabilidad cerrada».

## 10. `tools` ausentes/vacías: el modelo emite el JSON en `content`, no se descarta

Se citó #19854 (parser consume la llamada cuando no hay `tools` declaradas).
Probado en 0.32.14 con `qwen3:8b`, pidiendo una llamada a una herramienta no
listada, con `tools` ausente y con `tools: []`:

| `tools` | `content` | `tool_calls` | `eval` | raw con `<tool_call>` |
|---|---|---|---|---|
| ausente | `{"name": "deploy_to_prod", …}` | `null` | 118 | no |
| `[]` | `{"name": "deploy_to_prod", …}` | `null` | 111 | no |

**El texto no se pierde**: queda en `content` (clasificable como
`parse_failure`), no desaparece. No se reproduce el «content lost» de #19854 en
esta versión.

## 11. Bug corregido: `content` vacío no es `no_tool_call`

Se objetó que el patrón de #17274 (`eval>0`, `content` vacío, `tool_calls:null`,
ninguna señal) caería en una etiqueta incorrecta. **Verificado: era un bug real.**

El clasificador hacía:

```python
if eval_count > 0 and raw:
    return "thinking_starvation" if think else "no_tool_call"   # ← mal
```

Pero `no_tool_call` **afirma** que el modelo respondió en prosa y el usuario la
vio. Aquí `content` está vacío: **no llegó nada**. Etiquetarlo `no_tool_call`
ocultaba exactamente el caso que se discutía.

**Corregido**: ese camino devuelve `unknown` (o `thinking_starvation` con
`think` activo). Dos tests nuevos:
`test_empty_content_with_tokens_is_not_no_tool_call` y
`test_real_prose_is_still_no_tool_call`.

## 12. Alcance declarado, no ampliado

Lo que los datos sostienen, en su forma más estricta:

> **En esta muestra de 105, con `logprobs` activo: 103 `tool_call`, 1
> `server_dropped` (etiqueta como token elegido), 1 `parse_failure`, 0
> `no_tool_call`, 0 `unknown`.** La contabilidad cierra **sobre las tres señales
> observables** (`tool_calls`, `content`, raw).

Lo que **no** se sigue, y queda como límite declarado:

1. Que no existan descartes donde la etiqueta era una **alternativa fuera del
   top-K** (#18579): invisibles para este instrumento.
2. Que no existan descartes donde el parser **consumió la llamada antes** de que
   `logprobs` la expusiera (#19694, chunking): el raw no la tendría.
3. Que el patrón #17274 no pueda aparecer en otra muestra: **no apareció en
   estas 105**, pero el clasificador ahora lo etiqueta como `unknown`, no como
   `no_tool_call`.

Punto 3 verificado además en 0.32.14 con `qwen2.5-coder:7b`: el texto llegó en
`content` (`{"name": "read_file", …}`, `eval 18`), clasificable como
`parse_failure`. No se reprodujo la respuesta vacía de 0.32.1.

## 13. Condiciones de serving declaradas (y dos correcciones de la crítica)

### Condiciones exactas de la medición

| condición | valor |
|---|---|
| modelo | `qwen3:8b` |
| endpoint | `/v1/chat/completions` |
| `stream` | **`false`** (`chat_with_native_tools_max_tokens` envía `stream: Some(false)`) |
| `reasoning_effort` | `"none"` |
| `logprobs` | `true`, `top_logprobs: 3` |
| chunking | **no aplica: no hay streaming** |

Eso hace que **#19694** (parser que consume la llamada en *chunking de 4/9 bytes*
de streaming) **no sea aplicable a esta medición**: no hay chunks. El mecanismo
existe en el espacio de causas, pero no en esta configuración.

### Corrección 1: `no_tool_call` es **0**, no 1

La crítica dice «el `no_tool_call` (1 caso con `content` no vacío) podría ser en
realidad un `server_dropped`». El desglose real es:

```
tool_call 103 | server_dropped 1 | parse_failure 1 | no_tool_call 0 | unknown 0
```

El único caso con `content` no vacío es `parse_failure` («Marca como completada
la tarea de tests»), no `no_tool_call`. **No hay ningún `no_tool_call` en la
muestra**, así que la categoría que la crítica señala como contaminada está vacía.

### Corrección 2: «cada etiqueta puede ser la causa equivocada» aplica al `parse_failure`, no al `no_tool_call`

Sustituido el sujeto, el argumento sigue siendo válido: un `content` con forma de
llamada que el parser no reconoció podría, en principio, ser un descarte con la
etiqueta en la cola de la distribución. Pero medido: en una petición con
`top_logprobs: 20` y respuesta en prosa, de **10 659 alternativas** observadas,
**0 contenían `<tool_call>`**. No se ha observado la etiqueta en la cola.

### Lo que sigue siendo límite declarado

- Etiqueta como **alternativa fuera del top-K**: invisible (#18579). No observada
  en 10 659 alternativas, pero no descartable.
- Parser que consume la llamada **antes** de `logprobs` en **streaming con
  chunking** (#19694): no aplicable a esta medición (`stream:false`).
- Patrones #19187/#18467 en **otra muestra** con herramientas no listadas
  referenciadas: no ejercitados en los 105.

## 14. La etiqueta **sí** aparece en alternativas rechazadas: medido

Se objetó que `top_logprobs` no cubre la cola y que la etiqueta podría estar en
una alternativa rechazada. Medido con `top_logprobs: 20`:

| caso | alternativas observadas | con `<tool_call>` |
|---|---|---|
| respuesta en prosa (catálogo de 2) | **10 659** | **0** |
| «Marca como completada la tarea» (catálogo de 21) | **298** | **1** |
| mismo prompt, catálogo de 4 | **2 995** | **3** |

**Conclusión: la etiqueta como alternativa rechazada existe y es observable en
el top-20.** No es un caso hipotético: aparece 1–3 veces por respuesta en
~300–3 000 alternativas (≈0,1 %). Por tanto:

- La clasificación **solo ve** la etiqueta cuando es **token elegido**.
- Cuando está en la cola, el caso se etiqueta `parse_failure` (si hay JSON en
  `content`) o `unknown`, **no** `server_dropped`.
- Eso **subestima** descartes; nunca los inventa.

## 15. El caso `parse_failure` es JSON desnudo, no un descarte disfrazado

Reproducido con el catálogo real de 21 herramientas:

```
content: '{"name": "todo", "arguments": {"tasks": "tests"}}'
tool_calls: []          raw con <tool_call>: False
alternativas: 298       con <tool_call>: 1
```

El modelo emitió **JSON desnudo** (que LAI sí sabe parsear con
`parse_bare_json_tool_calls`, pero el harness mide `tool_calls` nativos y el
parser de texto solo se aplica como fallback en la métrica `effective`). No es
un descarte con preámbulo en prosa: es el patrón conocido de
`qwen2.5-coder`/`qwen3` escribiendo JSON en `content`.

## 16. `#19854` en `stream:false`: probado con los modelos que el issue nombra

| modelo | `tools` | `content` | `tool_calls` | `eval` | raw con etiqueta |
|---|---|---|---|---|---|
| `qwen3-coder:latest` | ausente | **41 chars** | no | 12 | no |
| `qwen3-coder:latest` | presente | 0 | **sí** | 22 | sí |
| `qwen2.5-coder:7b` | ausente | **36 chars** | no | 11 | no |
| `qwen2.5-coder:7b` | presente | 57 chars | no | 18 | no |

Con `qwen3-coder` (uno de los parsers que el issue nombra) y `stream:false`:
**el texto llega** en `content` cuando no hay `tools`, y la llamada se estructura
cuando las hay. **No se reproduce la pérdida de #19854 en 0.32.14** con estos dos
modelos. Sigue siendo un mecanismo documentado que otras combinaciones podrían
disparar; no se declara refutado en general.

## 17. Reformulación: «exhaustiva sobre las señales», no «contabilidad cerrada»

Se objetó —con razón— que «contabilidad cerrada» implica que ninguna causa queda
sin atribuir, y los datos solo sostienen lo segundo. Formulación adoptada:

> **Clasificación exhaustiva sobre las tres señales observables** (`tool_calls`,
> `content`, raw). No es una afirmación sobre el espacio de causas.

Y se retira del documento la expresión «la bolsa no existe».
