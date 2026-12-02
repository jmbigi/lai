# Cambios 2026-12-01 — Benchmark experimental de harness: lai vs OpenCode (modelo cloud)

Registro según **Regla 10**. Continúa `DOCS/ESTADO_2026-11-30.md`.

> **Naturaleza del documento.** Es un registro de un **experimento de harness**,
> no una medición de la capacidad de lai. lai se ejecutó contra un endpoint
> **cloud** con `--allow-remote`, lo que es una **excepción explícita y
> autorizada a la Regla 4**, concedida por el operador para esta prueba. Los
> números de aquí **no pueden citarse como capacidad de lai** (Regla 12) ni
> usarse para afirmar superioridad sobre OpenCode: `n = 12` por harness es
> **PRELIMINAR** y los intervalos de confianza se solapan.

---

## 0. Objetivo y pregunta

Pregunta que se quería responder: *¿el harness de lai (bucle agéntico,
herramientas, presupuesto de contexto) es mejor que el de OpenCode?*

Para separar **harness** de **modelo**, ambos se ejecutaron contra el **mismo
modelo y el mismo endpoint**. Así la diferencia observada se atribuye a cómo
cada harness formula el prompt, qué herramientas expone y cómo encadena turnos,
no a la capacidad del modelo.

## 1. Cómo se ejecutó lai con un LLM cloud (excepción a la Regla 4)

Esto es el punto que más conviene dejar claro, porque el comportamiento por
defecto de lai es **rechazar** cualquier endpoint no local.

### 1.1 La guarda que se está saltando

`lai_rust/src/llm.rs` implementa la Regla 4 en dos capas:

| Capa | Dónde | Qué hace |
|---|---|---|
| Comprobación de endpoint | `LlmClient::check_endpoint()` (`llm.rs:407`) | Si `!is_local_url(base_url)` y no se autorizó, aborta con `Regla 4: el endpoint '…' no es local` |
| Política de redirecciones | `reqwest::redirect::Policy::custom` (`llm.rs:342`) | Una redirección también es tráfico saliente: si el destino no es local, la bloquea |

`LlmClient::with_allow_remote(true)` (`llm.rs:399`) pone `allow_remote = true` y
además activa el flag compartido `allow_remote_redirects`, así que **ambas**
capas quedan abiertas. Es decir: `--allow-remote` no es un "modo debug", es
exactamente el interruptor previsto para este caso, y sin él la petición nunca
sale de la máquina.

### 1.2 La invocación real

```bash
# La clave se pasa por entorno; no hay fichero de credenciales de lai.
export LAI_API_KEY="sk-or-v1-…"

lai \
  --base-url https://openrouter.ai/api/v1 \
  --model nvidia/nemotron-3.5-lightning:free \
  --allow-remote \
  auto "Make every test in test_calc.py pass. Do not modify test_calc.py." \
  --max-iterations 8
```

Detalles que importan y que costó descubrir:

1. **`--base-url`, `--model` y `--allow-remote` son argumentos de nivel superior.**
   Van **antes** del subcomando `auto`. Si se pasan después, clap falla con
   `unexpected argument`.
2. **`--base-url` debe incluir `/v1`**, porque `llm.rs:423` concatena
   literalmente `format!("{}/chat/completions", base_url)`.
3. **La API key sólo se lee de `LAI_API_KEY`** (`llm.rs:363`). No hay flag
   `--api-key` ni fichero de configuración de credenciales.
4. **El endpoint tiene que ser compatible OpenAI** (`POST /chat/completions` con
   `tools`). OpenRouter lo es.
5. La guarda local (`is_local_url`) sigue activa para todo lo demás: sólo se
   abrió lo que `--allow-remote` abre explícitamente.

En Windows la invocación se hizo desde un `.ps1` porque el quoting anidado de
`powershell -Command` rompía los argumentos con `:` y `/`.

### 1.3 Qué endpoints se probaron antes de encontrar uno usable

| Endpoint | Credencial | Resultado |
|---|---|---|
| `api.refuseless.com/v1` (proveedor por defecto de OpenCode) | cualquiera del `auth.json` | **403** en `/models`. Inservible. |
| `api.deepseek.com/v1` | clave `deepseek` | 200, modelos `deepseek-flash` y `deepseek-v4-pro` (ctx 1 M). Válido, pero es otro proveedor. |
| `api.kilo.ai/api/gateway` | bearer `anonymous` | 462 modelos, sin crédito. **Pero** su listado y sus ids aceptados divergen: `nvidia/nemotron-3-super-120b-a12b:free` aparece en `/models` y devuelve `404 model_not_found` al invocarlo. |
| `openrouter.ai/api/v1` | clave `openrouter` | 200, 434 modelos. **Vía usada.** |

La clave de OpenRouter tiene **0,10 USD/día** de presupuesto, así que la única
opción realista eran los modelos `:free`. Dos candidatos fallaron:

- `nvidia/nemotron-3-super-120b-a12b:free` → `404 This model is unavailable for free`.
- `nvidia/nemotron-3-ultra-550b-a55b:free` → cola de tier gratuito, > 300 s sin
  responder, cero archivos escritos (con OpenCode).

**Modelo finalmente usado en ambos harness: `nvidia/nemotron-3.5-lightning:free`**
(ctx 1 M declarado, `tools=true`, coste 0).

### 1.4 Comprobación posterior: la lentitud de `ultra-550b` era transitoria

Al día siguiente se volvió a probar `nvidia/nemotron-3-ultra-550b-a55b:free`,
que en la primera pasada había agotado el tiempo:

| Harness | Corrida 1 | Corrida 2 |
|---|---:|---:|
| lai | 56,3 s ✅ | 5,6 s ✅ / 9,0 s ✅ |
| OpenCode | > 300 s (timeout) | **6,5 s ✅** |

Dos conclusiones:

1. **La cola del tier gratuito es transitoria.** El mismo modelo y el mismo
   harness pasaron de >300 s a 6 s. Cualquier comparación de tiempo con
   `:free` mide la cola del proveedor, no el harness. Es la razón por la que
   §4.2 no da valor a las diferencias de tiempo.
2. **No hay ningún mecanismo de lai que haga «funcionar» un modelo que OpenCode
   no puede usar.** Con la cola despejada, OpenCode lo resuelve igual de rápido
   (6,5 s frente a 5,6 s). La diferencia observada era latencia, no capacidad.
   Además el gateway de lai es **solo local** (`gateway-go/config.yaml`:
   `127.0.0.1:8081` → ollama/llama_cpp) y no participa cuando se apunta a un
   endpoint cloud.

Una sola medición con `:free` no es evidencia de nada: hace falta repetir y
mirar la dispersión, no el número aislado.


## 2. Diseño del benchmark

### 2.1 Igualdad de condiciones

| Factor | lai | OpenCode |
|---|---|---|
| Modelo | `nvidia/nemotron-3.5-lightning:free` | idéntico |
| Endpoint | `https://openrouter.ai/api/v1` | idéntico |
| Directorio de trabajo | copia limpia del fixture, **fuera del repo** | idéntico |
| Iteraciones | `--max-iterations 8` | sin límite explícito (el modelo para solo) |
| Permisos | sin sandbox | `--auto` (auto-aprobar) |
| Verificación | `pytest -q <test>` tras la corrida | idéntico |

Lo único que cambia es el harness. `lai` no usó `--verify` ni
`--structured-planning` para no darle ventaja ni desventaja.

**El directorio de trabajo tiene que estar fuera del repositorio.** No es un
detalle: la primera tanda se ejecutó dentro de `benchmarks/harness_compare/runs/`,
y OpenCode resuelve la raíz del proyecto **subiendo hasta el `.git` más
cercano**, así que trabajaba sobre `C:\DESA\lai` en lugar del directorio de
corrida. Llegó a **editar los fixtures originales** (dejó `task4` y `task5`
pasando sus tests) mientras sus propios logs decían «All 6 tests pass». Esa
tanda se archivó en `results_archive_inrepo.jsonl` y **no se usa**. Ver §3.0.

### 2.2 Tareas

Seis tareas pequeñas y deterministas, cada una con tests que **fallan antes** de
la corrida. Dos niveles:

**Nivel fácil** (efecto techo: ambos harness las resuelven):

| Tarea | Tipo | Fixture | Qué debe lograr |
|---|---|---|---|
| `task1_bug` | bug fix local | `calc.py` + `test_calc.py` | `add` usa `-` en vez de `+`; `divide` devuelve `0` en vez de lanzar `ZeroDivisionError` |
| `task2_feature` | implementar función | `textutil.py` + `test_textutil.py` | `slugify()` con folding Unicode (`é`→`e`), puntuación como separador, sin separadores en los extremos |
| `task3_refactor` | bug multi-archivo | `pkg/utils.py` + `app.py` + `test_app.py` | `format_name` devuelve `"last, first"`; los tests esperan `"first last"`. API pública intacta |

**Nivel difícil** (añadido para romper el techo):

| Tarea | Tipo | Fixture | Qué debe lograr |
|---|---|---|---|
| `task4_bug_hidden` | bug no local, 2 causas en 2 archivos | `pkg/registry.py` + `pkg/handlers.py` + `test_handlers.py` | (a) `build()` no normaliza el tipo, así que `build("EMAIL")` lanza `KeyError`; (b) `_BaseHandler.__init__(self, events=[])` comparte estado entre instancias. El síntoma aparece en un archivo y la segunda causa está en otro |
| `task5_algo` | algoritmo con semántica estricta | `scheduler.py` + `test_scheduler.py` | `resolve(graph)`: orden topológico **determinista** con desempate lexicográfico, dependencias repetidas contadas una vez, `UnknownDependency` para deps inexistentes y `CycleError` para ciclos. 11 tests |
| `task6_state` | estado con reloj falso | `ratelimit.py` + `test_ratelimit.py` | `TokenBucket`: el refill debe acotarse a la capacidad, y `allow(n)` debe devolver `False` cuando `n > capacity` |

En todas se prohíbe explícitamente tocar el archivo de tests, y el runner
**verifica** que no se tocó (`tests_modified`). No se tocó en ninguna corrida.

Además, `check_solvable.py` aplica una solución de referencia en un directorio
temporal y exige `pytest` en verde, para probar que las tareas son **resolubles**
y no están mal especificadas. Las seis lo son.

### 2.3 Métricas recogidas

`resolved` (pytest rc == 0), tiempo de pared, pasos del bucle, tool calls,
tokens de prompt y de completion, archivos modificados, y si se tocaron los
tests.

## 3. Resultados

### 3.0 Una tanda inválida que hubo que descartar

La primera tanda (6 corridas, sólo nivel fácil) se hizo con el directorio de
trabajo **dentro del repo**. Sus números están archivados y no se usan.

La segunda tanda añadió el nivel difícil y produjo una señal que parecía
excelente para lai: *OpenCode falló 2 de 4 corridas duras, lai 0 de 6*. Al leer
los logs se vio que era **un artefacto de medición**: OpenCode había editado
`C:\DESA\lai\benchmarks\harness_compare\fixtures\...` (los fixtures originales)
y luego ejecutaba los tests **ahí**, donde ya pasaban. El pytest del runner
medía la copia de corrida, que seguía rota.

Correcciones aplicadas, todas permanentes en el runner:

| Corrección | Por qué |
|---|---|
| Los directorios de corrida van a `%TEMP%/lai_harness_compare/runs` | OpenCode deja de ver el `.git` del repo y trabaja donde se le dice |
| `assert_fixture_pristine(task)` antes de cada corrida | Aborta si el fixture ya pasa sus tests: detecta contaminación en vez de medirla como éxito |
| `precheck.py` en CI/manual | Verifica que los seis fixtures fallan antes de correr |
| `_is_artifact()` en `files_changed()` | `__pycache__`/`.pytest_cache`/`*.pyc` no son cambios del agente |

> **Lección metodológica.** Un benchmark de agentes puede reportar una ventaja
> falsa si el agente edita los datos del benchmark. El arnés de medición necesita
> su propia guarda de integridad, y hay que leer los logs, no sólo el rc.

### 3.1 Agregado (n = 12 por harness, 24 corridas)

**Nivel fácil**

| Harness | Resueltas | IC95% (Wilson) | Tiempo medio | Pasos (med) | Prompt tok (med) | **Prompt tok/paso** | Completion tok (med) | Tool calls (med) |
|---|---|---|---|---|---|---|---|---|
| lai | 5/6 (83 %) | 44–97 % | 32,2 s | 8 | 130 919 | **17 456** | 5 162 | 8 |
| opencode | 6/6 (100 %) | 61–100 % | 25,3 s | 6 | 12 142 | **2 208** | 642 | 7 |

**Nivel difícil**

| Harness | Resueltas | IC95% (Wilson) | Tiempo medio | Pasos (med) | Prompt tok (med) | **Prompt tok/paso** | Completion tok (med) | Tool calls (med) |
|---|---|---|---|---|---|---|---|---|
| lai | 6/6 (100 %) | 61–100 % | 51,1 s | 8 | 144 612 | **18 076** | 10 484 | 8 |
| opencode | 6/6 (100 %) | 61–100 % | 51,6 s | 7 | 15 974 | **2 282** | 1 038 | 8 |

**Todas las tareas**

| Harness | Resueltas | IC95% (Wilson) | Tiempo medio | Pasos (med) | Prompt tok (med) | **Prompt tok/paso** | Completion tok (med) | Tool calls (med) |
|---|---|---|---|---|---|---|---|---|
| lai | 11/12 (92 %) | 65–99 % | 41,6 s | 8 | 138 742 | **17 343** | 5 792 | 8 |
| opencode | 12/12 (100 %) | 76–100 % | 38,4 s | 6 | 13 763 | **2 294** | 886 | 7 |

> `n = 12` por harness: **PRELIMINAR** (Regla 12). Los intervalos de Wilson se
> solapan casi por completo (lai 65–99 %, OpenCode 76–100 %). **No se puede
> afirmar que uno sea mejor que el otro en calidad.** Lo que sí es claro y no
> depende de n es la diferencia de consumo: **~7,5× tokens de prompt por paso**.

### 3.2 Por corrida

| Run | Dificultad | Resuelto | s | Pasos | Prompt tok | Completion tok | Tools | Tests tocados | Archivos cambiados |
|---|---|---|---|---|---|---|---|---|---|
| `task1_bug__lai__r1` | fácil | sí | 24,4 | 5 | 82 552 | 3 514 | 5 | no | `calc.py` |
| `task1_bug__lai__r2` | fácil | sí | 19,8 | 7 | 124 366 | 3 314 | 7 | no | `calc.py` |
| `task1_bug__opencode__r1` | fácil | sí | 31,2 | 6 | 11 389 | 663 | 7 | no | `calc.py` |
| `task1_bug__opencode__r2` | fácil | sí | 18,9 | 5 | 11 552 | 634 | 7 | no | `calc.py` |
| `task2_feature__lai__r1` | fácil | sí | 36,6 | 8 | 137 472 | 4 682 | 9 | no | `textutil.py` |
| `task2_feature__lai__r2` | fácil | sí | 27,1 | 4 | 66 764 | 5 642 | 4 | no | `textutil.py` |
| `task2_feature__opencode__r1` | fácil | sí | 26,0 | 4 | 10 610 | 650 | 5 | no | `textutil.py` |
| `task2_feature__opencode__r2` | fácil | sí | 21,5 | 4 | 12 732 | 575 | 5 | no | `textutil.py` |
| `task3_refactor__lai__r1` | fácil | sí | 52,3 | 8 | 142 330 | 6 958 | 10 | no | `pkg/utils.py` |
| **`task3_refactor__lai__r2`** | fácil | **no** | 32,9 | 8 | 141 924 | 5 942 | 11 | no | `pkg/utils.py` |
| `task3_refactor__opencode__r1` | fácil | sí | 22,0 | 6 | 13 756 | 576 | 10 | no | `pkg/utils.py` |
| `task3_refactor__opencode__r2` | fácil | sí | 32,2 | 10 | 21 847 | 855 | 15 | no | `pkg/utils.py` |
| `task4_bug_hidden__lai__r1` | difícil | sí | 31,3 | 8 | 149 980 | 4 952 | 9 | no | `pkg/handlers.py`, `pkg/registry.py` |
| `task4_bug_hidden__lai__r2` | difícil | sí | 22,4 | 7 | 128 762 | 3 840 | 9 | no | `pkg/handlers.py`, `pkg/registry.py` |
| `task4_bug_hidden__opencode__r1` | difícil | sí | 37,6 | 9 | 20 262 | 1 152 | 12 | no | `pkg/handlers.py`, `pkg/registry.py` |
| `task4_bug_hidden__opencode__r2` | difícil | sí | 54,4 | 8 | 17 174 | 1 033 | 11 | no | `pkg/handlers.py`, `pkg/registry.py` |
| `task5_algo__lai__r1` | difícil | sí | 88,0 | 8 | 136 456 | 18 258 | 8 | no | `scheduler.py` |
| `task5_algo__lai__r2` | difícil | sí | 57,4 | 8 | 149 212 | 12 190 | 8 | no | `scheduler.py` |
| `task5_algo__opencode__r1` | difícil | sí | 50,1 | 5 | 13 770 | 1 042 | 6 | no | `scheduler.py` |
| `task5_algo__opencode__r2` | difícil | sí | 74,1 | 6 | 13 023 | 1 118 | 7 | no | `scheduler.py` |
| `task6_state__lai__r1` | difícil | sí | 68,7 | 8 | 161 176 | 12 318 | 9 | no | `ratelimit.py` |
| `task6_state__lai__r2` | difícil | sí | 38,7 | 7 | 140 012 | 8 778 | 7 | no | `ratelimit.py` |
| `task6_state__opencode__r1` | difícil | sí | 54,1 | 6 | 14 773 | 917 | 7 | no | `ratelimit.py` |
| `task6_state__opencode__r2` | difícil | sí | 39,0 | 8 | 21 057 | 985 | 9 | no | `ratelimit.py` |

La única falla de lai, `task3_refactor__lai__r2`, no es ambigüedad de
especificación: lai dejó `pkg/utils.py` con un **`IndentationError`**:

```python
def format_name(first, last):
return f"{first} {last}"        # ← falta la indentación del cuerpo
```

y terminó sin volver a ejecutar los tests. Ver §4.1.

### 3.3 Consumo total (24 corridas)

| Métrica | lai | OpenCode | Ratio |
|---|---:|---:|---:|
| Tokens de prompt (suma) | 1 561 006 | 181 945 | **8,6×** |
| Tokens de completion (suma) | 90 388 | 10 200 | **8,9×** |
| Tokens totales | 1 651 394 | 192 145 | **8,6×** |

### 3.4 Auditoría de integridad: 24/24 corridas verificadas

Un benchmark de agentes es fácil de falsear sin querer: basta con que alguien
toque un archivo de la corrida. Para que no haya que creerse nada, se añadió
`audit_runs.py`, que **no lee `results.jsonl` para decidir el resultado**:

1. parte del **fixture original** (el que hoy sigue fallando sus tests),
2. **reproduce** las operaciones de escritura que el propio agente registró en
   su log (`write_file`, `replace_lines`, `edit` para lai; `write`, `edit` para
   OpenCode),
3. compara el resultado con lo que quedó en el directorio de corrida,
4. y además exige que **ningún archivo del directorio de corrida quede sin
   explicación** por el fixture + los tool calls del log.

Resultado: **24/24 `VERIFICADA`**, 0 discrepancias.

```
$ python benchmarks/harness_compare/audit_runs.py
verificadas: 24/24   sospechosas: 0/24
```

Esto demuestra que el contenido final de cada corrida lo produjeron los tool
calls del agente, y no una edición manual posterior. Ejemplo verificable a mano
en `logs/task3_refactor__opencode__r1.log`: el propio OpenCode emite
`tool: "edit"` con `oldString: "return f\"{last}, {first}\""` →
`newString: "return f\"{first} {last}\""`, y ese es exactamente el contenido que
quedó en disco.

**Lo que la auditoría no prueba:** que los logs no hayan sido alterados (sí son
coherentes entre sí: 48 archivos con `sessionID` y timestamps del proveedor), ni
que los fixtures sean inmutables — no están versionados en git. Por eso se
añadieron dos guardas: `precheck.py`, que verifica en cada ejecución que los seis
fixtures **siguen fallando con el recuento exacto esperado**, y
`fixtures/SHA256SUMS`, que registra la huella de los 16 archivos y se comprueba
antes de cada corrida. Un fixture editado —aunque sea para dejarlo roto— aborta
la medición.

> **Divulgación.** Durante la investigación de la tanda inválida (§3.0) hubo que
> **restaurar a mano** tres fixtures (`task4_bug_hidden/pkg/registry.py`,
> `task4_bug_hidden/pkg/handlers.py`, `task5_algo/scheduler.py`) que OpenCode
> había arreglado trabajando sobre el repo. Se restauraron al estado **roto**
> original, no al arreglado, y `precheck.py` lo confirma hoy. Aun así, es
> exactamente el tipo de intervención manual que un experimento no debería
> necesitar: por eso ahora existen el `assert_fixture_pristine()` del runner y
> esta auditoría.

## 4. Hallazgos

### 4.1 Calidad: empate estadístico, con una falla real de lai

lai 11/12 (92 %, IC95 % 65–99 %), OpenCode 12/12 (100 %, IC95 % 76–100 %).
**Los intervalos se solapan: no hay diferencia demostrable** (Regla 12).

Pero la única falla es informativa. `task3_refactor__lai__r2` no falló por
ambigüedad: lai dejó un `IndentationError` en el archivo y **terminó sin
ejecutar los tests**. `pytest` no pudo ni colectar:

```
E   IndentationError: expected an indented block after function definition on line 1
```

Es un defecto del bucle de `auto`: **no valida la sintaxis del archivo tras
editarlo** y acepta una respuesta final sin verificación. lai tiene
`--verify` para esto, pero no está activo por defecto. Es accionable y está
anotado como pendiente en §7.

### 4.2 Velocidad: prácticamente igual en las tareas duras

| Nivel | lai | OpenCode |
|---|---:|---:|
| Fácil | 32,2 s | 25,3 s |
| Difícil | **51,1 s** | **51,6 s** |
| Todas | 41,6 s | 38,4 s |

En las tareas donde el trabajo es real (nivel difícil) la diferencia es de
medio segundo, es decir **nada**. En las fáciles lai es más lento porque el
prompt base lo hace arrancar peor. Cualquier comparación de tiempo está además
contaminada por la cola del tier gratuito de OpenRouter: no es reproducible al
segundo.

### 4.3 Coste: lai gasta ~8,6× más tokens. Es el hallazgo con más señal

- **lai: 17 343 tokens de prompt por paso. OpenCode: 2 294.** Ratio 7,6×.
- El total no crece por pasos (lai da *los mismos o menos* pasos), crece por
  **prompt base**.
- Ratio global: 8,6× en prompt, 8,9× en completion.

Componentes medidos en el código:

| Componente | Dónde | Tamaño |
|---|---|---|
| Contexto de proyecto inyectado en el system prompt | `commands.rs:1198-1202` + `context.rs:23` (`MAX_CONTEXT_CHARS = 16_000`) | hasta 16 000 caracteres (~4 000 tokens) |
| Esquemas de las 17 herramientas en el prompt | `commands.rs:1207` + `tools.rs` | varios miles de tokens |
| Preámbulo de refinamiento de bug (5 preguntas) | `commands.rs:1444-1465` | se envía **en la iteración 1 de toda tarea**, sea bug o no |
| Historial completo reenviado en cada turno | bucle de `cmd_auto` | crece por paso |

OpenCode descubre el contexto a demanda: no inyecta el árbol del proyecto ni 17
esquemas por adelantado. Su prompt base es ~2 300 tokens.

Esto importa especialmente para el caso de uso real de lai: con un modelo local
de 8B y una ventana de 8–32k, gastar 17k tokens de prompt por paso deja muy poco
margen para el trabajo. **No es sólo un problema de coste, es un problema de
capacidad en el escenario objetivo de lai.**

### 4.4 El preámbulo de "refinar el bug" se dispara en tareas que no son bugs

lai imprimió `🔍 Refining bug specification before editing...` y pidió rellenar
`BUG: / FILES: / ROOT_CAUSE: / FIX_APPROACH: / VERIFICATION:` en **todas** las
tareas, incluidas las de implementación de features. En `task2_feature` la
respuesta del modelo fue literalmente `BUG: N/A - this is a file creation task,
not a bug fix`. Es un turno completo de prompt gastado en un formato que no
aplica.

### 4.5 `Estimated cost` es ficción

`commands.rs:1678` calcula el coste con precios **hardcodeados**:

```rust
total_cost_usd: (prompt_tokens as f64 * 0.15 + completion_tokens as f64 * 0.60) / 1_000_000.0
```

No consulta al proveedor ni conoce el modelo. En esta prueba lai reportó
`$0,013847`, `$0,012257` y `$0,023314` para un modelo **gratuito** cuyo coste
real es $0. OpenCode, que sí recibe el coste del proveedor, reportó `"cost": 0`
en todos los `step_finish`. El número de lai no es sólo inútil: **induce a error**
en el caso local (coste real 0) y en el de modelos gratuitos.

### 4.6 Otros detalles observados

- lai asume `Context window: 32768 tokens` porque `/props` no existe en
  OpenRouter; no es un problema aquí, pero es un valor inventado, no leído.
- lai pasa **rutas absolutas** al modelo en las llamadas a herramientas; OpenCode
  usa rutas relativas. Las absolutas son más robustas pero filtran el layout de
  la máquina al prompt (y al proveedor cloud).
- Ninguno de los dos tocó los tests. Ambos se ciñeron a la instrucción.

## 5. Qué **no** se ha probado (Regla 6)

- **`n = 12` por harness.** Sigue siendo PRELIMINAR (umbral: 30). Los intervalos
  de Wilson se solapan, así que **no se puede afirmar superioridad en calidad**.
- **Un solo modelo cloud.** No dice nada sobre cómo se comporta el harness con un
  modelo local de 8B, que es el caso de uso real de lai (Regla 4).
- **Sin `pass@k`.** Todo es `pass@1`.
- **Sin repetir con `--profile bash`.** No se probó si el perfil de una sola
  herramienta reduce el prompt. Es la hipótesis más obvia a comprobar después de
  4.3, y la más barata.
- **Sin `--verify` en lai.** Es probable que hubiera evitado la falla de §4.1.
  No se probó para no darle una ventaja que no está activa por defecto.
- **Los tiempos incluyen la cola del tier gratuito de OpenRouter.** No son
  comparables entre ejecuciones ni reproducibles al segundo.

## 6. Reproducción

```bash
python benchmarks/harness_compare/precheck.py       # los 6 fixtures deben fallar
python benchmarks/harness_compare/check_solvable.py # y deben ser resolubles
python benchmarks/harness_compare/bench_runner.py --reps 2   # 6 tareas × 2 harness
python benchmarks/harness_compare/audit_runs.py              # verifica que nadie tocó nada
python benchmarks/harness_compare/summarize.py               # tabla + Wilson
```

- Fixtures: `benchmarks/harness_compare/fixtures/` (cada corrida parte de una
  copia limpia **fuera del repo**, en `%TEMP%/lai_harness_compare/runs/`).
- Resultados crudos: `benchmarks/harness_compare/results.jsonl` (una fila por
  corrida). La tanda inválida está aparte en `results_archive_inrepo.jsonl`.
- Logs completos de agente y de pytest: `benchmarks/harness_compare/logs/`
  (artefactos locales, ignorados por git; `results.jsonl` es el registro que se
  conserva).
- Rutas configurables: `LAI_BIN`, `OPENCODE_BIN`, `LAI_AUTH_JSON`,
  `LAI_BENCH_RUNS`.

## 7. Conclusión

1. **No hay evidencia de que el harness de lai sea mejor que el de OpenCode en
   calidad.** lai 11/12, OpenCode 12/12; los IC95 % se solapan.
2. **Sí hay evidencia de que es mucho más caro en tokens**: ~8,6× prompt, con
   17,3k tokens por paso frente a 2,3k. La causa está localizada en el código
   (contexto de proyecto precargado, 17 esquemas, preámbulo de bug siempre).
   En el escenario objetivo de lai (modelo local de 8B, ventana de 8–32k) esto
   no es sólo coste: **es capacidad**.
3. **Tres defectos concretos detectados**, independientes del benchmark:
   - el bucle `auto` acepta un archivo con error de sintaxis y termina sin
     ejecutar tests (§4.1);
   - el preámbulo de refinamiento de bug se ejecuta en tareas que no son bugs
     (§4.4);
   - `Estimated cost` usa precios fijos y reporta coste falso (§4.5).
4. **Lección metodológica** (§3.0): la primera tanda dio una ventaja falsa a lai
   porque OpenCode editaba los fixtures dentro del repo. El arnés de medición
   necesita su propia guarda de integridad.
5. Nada de esto cambia la Regla 4: lai sigue siendo local-only por defecto, y
   esta corrida fue una excepción documentada.

## 8. Verificación

| Comprobación | Resultado |
|---|---|
| `cargo build --release` | ✅ `target/release/lai.exe` (9 004 544 B) — con **36 warnings** (no está limpio) |
| `cargo check --all-targets` | ✅ OK, 36 warnings |
| Fixtures fallan antes de la corrida | ✅ 6/6 (`precheck.py`) |
| Fixtures son resolubles | ✅ 6/6 (`check_solvable.py`, solución de referencia en verde) |
| Corridas completadas | ✅ 24/24, 0 timeouts, 0 errores de infraestructura |
| Tests modificados por el agente | ✅ ninguno (24/24 `tests_modified = false`) |
| **Integridad de las corridas** | ✅ **24/24 `VERIFICADA`** por `audit_runs.py` (replay de los tool calls del log sobre el fixture) |
| Tanda inválida descartada | ✅ archivada en `results_archive_inrepo.jsonl` |
| `python benchmarks/harness_compare/summarize.py` | ✅ tablas + Wilson generadas |
