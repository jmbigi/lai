# Cambios 2026-12-02 — Robustez del bucle `auto` para gpt-oss-20b y fixtures multi-lenguaje

Registro según **Regla 10**. Continúa `DOCS/CAMBIOS_2026-12-02_MEJORAS_HARNESS.md`
y corrige el estado descrito en `DOCS/ESTADO_2026-12-02_LAI_VS_OPENCODE.md`.

---

## 0. Objetivo y contexto

`gpt-oss:20b` (MXFP4, ~12–13 GB) **no cabe en los 8 GB de VRAM** de la máquina
de medida (RTX 3070 Laptop, 15 GB RAM). Corre con offloading severo, así que
cualquier comparación contra `qwen3:8b` (que sí cabe) mide la memoria, no la
capacidad del modelo. Aun así, interesa saber si lai puede **usarlo de forma
fiable** cuando el usuario tiene ese modelo instalado y hardware limitado.

Antes de estos cambios, las corridas de gpt-oss:20b en las tareas Python
(task1–task6) terminaban **0/6 resueltas, 0 archivos cambiados**. El análisis
causal encontró cuatro fallos del harness, no solo del modelo:

1. Ollama devuelve **HTTP 500 `error parsing tool call`** cuando el modelo
   serializa mal una llamada Harmony. lai abortaba la sesión entera.
2. gpt-oss inventa nombres de herramientas de su entrenamiento
   (`repo_browser.print_tree`, `assistant.run_command`). lai las trataba como
   desconocidas y perdía el turno.
3. gpt-oss envía `apply_patch` como **comando de shell** con parches
   `*** Begin Patch`; no es un ejecutable y el turno se perdía.
4. El bucle de tests no distinguía «no hay framework» de «tests fallan», corría
   la suite tras cada iteración sin tope y podía terminar sin verificar nada.
   Además, la retroalimentación de sintaxis se insertaba **antes** del mensaje
   `tool`, rompiendo el orden del protocolo de tool calling.

También se detectó que el fixture `task1_bug/calc.py` había quedado modificado
por una corrida antigua de `auto` dentro del repositorio (commits
`lai: auto commit after replace_lines`). Se restauró su estado original.

---

## 1. Cambios en `lai_rust/src/commands.rs`

### 1.1 Reintento ante tool call mal serializada

- Se detecta el error de Ollama (`HTTP 5xx` + `error parsing tool call`).
- En vez de abortar, se envía un mensaje correctivo y se permite reintentar
  hasta 3 veces: una sola llamada, comando en una línea, sin heredocs anidados.
- El contador se reinicia al recibir una respuesta válida.

**Antes:** `Error: HTTP 500 ...` → fin de la corrida.
**Después:** `↻ El servidor no pudo parsear la tool call (1/3)` → el modelo
reintenta y la corrida continúa.

### 1.2 Resolución de nombres de herramientas inventados

`canonical_tool_name()` prueba, en orden:

1. nombre exacto registrado;
2. último segmento tras `.` (`repo_browser.run_command` → `run_command`);
3. alias razonables (`shell`/`exec` → `bash`, `print_tree` → `list_dir`,
   `open_file` → `read_file`, `patch` → `apply_patch`, …).

Si sigue sin existir, el mensaje de error ahora lista las herramientas
disponibles y prohíbe explícitamente espacios de nombres como `repo_browser.*`.

### 1.3 Alias de argumentos y comandos en array

- `edit`/`replace_lines`/`read_file`: `file`/`filename` → `path`;
  `old`/`old_text` → `old_string`; `new`/`new_text` → `new_string`;
  `start`/`end` → `start_line`/`end_line`.
- `bash`/`run_command`: `cmd`/`script` → `command`.
- Si `command` llega como array (`["bash","-lc","cargo test"]`), se convierte a
  la cadena ejecutable (`cargo test`) en vez de fallar con «requiere command».

### 1.4 `apply_patch` a nivel de shell

Si el comando de bash contiene `*** Begin Patch`, lai lo interpreta y aplica
antes de intentar ejecutarlo. El fallback:

- aplica hunks por **bloque exacto** (contexto + líneas `-` contra contexto +
  líneas `+`), no emparejando línea por línea;
- soporta reemplazos de 1 línea por N líneas (el caso que rompía la tarea Rust
  de `slugify`);
- soporta `*** Add File` y `*** Delete File`;
- rechaza rutas absolutas o con `..`;
- devuelve un error explicativo si el bloque no coincide.

**Antes:** `apply_patch: command not found` → turno perdido.
**Después:** `apply_patch applied 1 hunk(s) ... (lai shell-level fallback)`.

### 1.5 Verificación de tests rediseñada

- `run_tests()` devuelve `Passed`, `Failed` o `NoFramework`; «no hay tests» ya no
  se confunde con «los tests fallan».
- Se ejecuta la suite como máximo `LAI_AUTO_TEST_MAX_RUNS` veces (4 por defecto),
  solo si hubo ediciones nuevas desde la última ejecución, y al terminar.
- Si pasan, no se repiten; si fallan, se devuelve el fallo al modelo.
- `LAI_AUTO_TESTS=0` desactiva el bucle.
- La retroalimentación de sintaxis se acumula y se envía **después** de todos
  los mensajes `tool`, respetando el protocolo OpenAI/Ollama.

### 1.6 Validación de sintaxis tras comandos bash

El perfil `bash` edita con `sed -i`, redirecciones o `python3 -c`, sin pasar por
`edit`. Se toma una foto de mtimes de archivos fuente antes del comando y se
validan solo los que cambiaron:

- Python: `python3 -m py_compile`
- Rust: `cargo check`
- JS/TS: `node --check`
- Go: `go build`

Si hay error, se devuelve al modelo como `SYNTAX ERROR after your shell command`.
El caso real de task6 (un `sed -i` dejó dos sentencias en la misma línea) motivó
esta validación; la corrida original la detectó por la verificación de tests, y
una prueba controlada con el binario final confirmó que el snapshot ve el
archivo cambiado y que `validate_syntax` devuelve el error.

### 1.6b Normalización de `timeout` en milisegundos

Algunos modelos envían `timeout: 10000` pensando en milisegundos, pero el
esquema lo define en segundos. El valor se recortaba a 3600 s (una hora) y un
comando colgado podía consumir toda la corrida. Ahora, si el valor es > 3600 y
múltiplo de 1000, se interpreta como ms (`10000` → 10 s). Los valores válidos
(1..=3600 s) no se tocan. Aplica a `bash`, `run_command` y `run_python`.

### 1.6c Escalada coherente con el perfil

Los mensajes de escalada («sin cambios tras N iteraciones», «última llamada»,
«no emitiste tool call») pedían `replace_lines`/`edit`/`write_file` incluso con
`--profile bash`, donde esas herramientas no existen. El modelo intentaba
llamarlas, fallaba y seguía explorando.

Ahora `escalation_edit_instructions(bash_only)` genera el texto según el perfil:
en `bash` propone `sed -i` o `apply_patch <<'PATCH'` y prohíbe explícitamente
las herramientas ausentes; en `full` mantiene `replace_lines`/`edit`. Hay un
test unitario que cubre ambos textos.

### 1.6d Timeout de la suite de tests

`run_tests()` usaba `Command::output()` sin límite: en repos grandes (matplotlib,
django) la suite completa puede tardar más que la sesión entera y bloquear el
bucle. Ahora usa `run_with_timeout` (que mata el árbol de procesos) con
`LAI_AUTO_TEST_TIMEOUT` (300 s por defecto, 1–3600). En SWE además se pasa
`LAI_AUTO_TESTS=0` al contenedor: la verificación oficial la hace
`evaluate.py` con el script del dataset, y correr la suite completa dentro del
agente solo gasta el presupuesto.

### 1.7 Pistas de tipo de proyecto

`build_minimal_context()` añade el comando de verificación correcto:

- `Cargo.toml` → «Rust project: verify with `cargo test` (not pytest).»
- `package.json` → `npm test`
- `go.mod` → `go test ./...`
- Python → `python -m pytest -q`

Sin esta pista, gpt-oss ejecutaba `pytest` dentro de un crate de Rust y repetía
el comando hasta agotar las iteraciones.

### 1.8 Correcciones de conteo y mensajes

- Un `ToolResponseType::Error` ya no se imprime como `✓ Done` ni cuenta como
  edición.
- `edits_made` solo incrementa cuando la edición fue exitosa.
- `apply_patch` extrae rutas de las cabeceras `+++ b/...` y `*** Update File:`,
  en vez de validar/commitear el directorio actual.
- Se cuentan las tool calls (`tool_calls_made`) para que el perfil bash también
  ejecute la verificación final aunque no use `edit`/`write_file`.
- El prompt del perfil bash ya no enumera `apply_patch` ni las demás
  herramientas prohibidas (el modelo las parroteaba); ahora dice que la única
  función es `bash` y recomienda comandos simples de una línea.

---

## 2. Cambios en el harness (`benchmarks/harness_compare/`)

### 2.1 Fixtures nuevos multi-lenguaje

| Tarea | Lenguaje | Runner | Archivo a tocar | Tests |
|---|---|---|---|---|
| `task7_rust_bug` | Rust | `cargo test` | `src/lib.rs` | `tests/calc.rs` |
| `task8_rust_feature` | Rust | `cargo test` | `src/lib.rs` | `tests/slug.rs` |
| `task9_js_bug` | JavaScript | `node --test` | `calc.js` | `test_calc.js` |
| `task10_go_bug` | Go | `go test ./...` | `calc.go` | `calc_test.go` |

Los cuatro fallan antes de empezar y pasan con una solución de referencia
(`check_solvable.py`).

### 2.2 Runner y precheck generalizados

- `TASKS` incluye `runner`, `test_files` y `test_command()` por lenguaje.
- `precheck.py` valida recuentos por formato (pytest, cargo, node, go) y
  regenera `SHA256SUMS` con 30 archivos.
- `copy_fixture()` y `_is_artifact()` ignoran `target/`, `node_modules/`,
  `.lai/`, `.benchmarks/`, `__pycache__/`, `.pytest_cache/` y `.pyc`.
- `check_solvable.py` aplica parches de referencia para Rust/JS/Go.
- `summarize.py` clasifica las tareas nuevas por dificultad.
- `audit_runs.py` ignora los artefactos nuevos (solo audita perfiles con
  herramientas de edición; las corridas `bash` no son reproducibles por ese
  script).

### 2.3 Fixture `task1_bug` restaurado

`calc.py` había quedado con `add(a,b) = a + b` y sin `multiply`/`divide` por
commits automáticos de una corrida anterior dentro del repositorio. Se restauró
la versión de `17c2425` (2 bugs: `add` usa `-` y `divide` no lanza en `b==0`).
`precheck.py` vuelve a dar 3 failed / 2 passed.

---

## 2.4 Corrección del parche SWE: excluir `.lai/`

Al ejecutar el piloto SWE con gpt-oss se detectó que el parche capturado incluía
solo `.lai/sessions/<uuid>.json`, el estado interno de lai. `run_eval.py` hacía
`git add -A` después del agente y lai guarda sesiones dentro de `<cwd>/.lai`.

- El script del contenedor ahora añade `.lai/` a `.git/info/exclude` antes de
  `git add -A`.
- `extract_patch()` aplica `strip_lai_artifacts()`, que elimina cualquier
  sección `diff --git ... b/.lai/...` aunque el binario sea antiguo o el
  `.git/info/exclude` no se haya aplicado.
- Tests nuevos en `swebench/test_run_eval.py`: quita `.lai` y conserva fuente,
  deja intacto un parche normal, y devuelve vacío si todo era artefacto.

Esto no cambia la capacidad del modelo, pero evita que una corrida sin ediciones
reales parezca «patched» por un archivo de sesión.

También se corrigió `swebench/test_run_eval.py`: la clase
`TestClassifyEmptyReason` no heredaba de `unittest.TestCase`, así que sus 13
tests **nunca se ejecutaban**. Ahora se ejecutan (61 tests en total) y cubren
las nuevas etiquetas `explored_without_edit` y `no_source_change`, que describen
mejor por qué gpt-oss termina sin parche en SWE.

Además, el prompt de la tarea SWE ahora depende del perfil: con `--profile bash`
indica explícitamente que la única herramienta es `bash` y que edite con
`sed -i`, heredoc de Python o `apply_patch`; antes pedía `edit`/`write_file`,
herramientas que no existen en ese perfil. También advierte buscar solo dentro
del repositorio (`.`) y no con `..`, porque `grep -R ..` escanea todo el
contenedor y se cuelga hasta el timeout. Tests nuevos en
`swebench/test_run_eval.py` cubren ambos textos.

---

## 3. Medición (Regla 11 y Regla 12)

### 3.1 Condiciones

- Hardware: RTX 3070 Laptop 8 GB VRAM, 15 GB RAM, Linux.
- Modelo: `gpt-oss:20b` vía Ollama (`http://localhost:11434/v1`), MXFP4.
- Perfil: `bash`; `--max-iterations 8`; contexto 32768.
- `LAI_AUTO_TESTS=1`, sin repeticiones (`n=1` por tarea).
- Evidencia: filas de `benchmarks/harness_compare/results.jsonl` con
  `model = "gpt-oss:20b"` y timestamp 2026-12-02T19:42–20:30 UTC.
- El modelo **no cabe** en VRAM: la medición incluye offloading. No es una
  comparación justa contra modelos que caben; mide fiabilidad bajo esa
  restricción.

### 3.2 Antes / después

| Tanda | Antes | Después | IC95 % Wilson | Tiempo medio |
|---|---|---|---|---|
| Python task1–6 | 0/6, 0 archivos cambiados; abortos por HTTP 500 | **2/6 (33 %)** | 10–70 % | 191 s |
| Rust/JS/Go task7–10 | no existían | **4/4 (100 %)** | 51–100 % | 72 s |
| **Total** | — | **6/10 (60 %)** | **31–83 %** | **143 s** |

Para el 0/6 inicial se aplica la Regla 12: se publica como cota superior
≈ 3/6 = 50 %, nunca como 0 %.

Detalle por tarea (después):

| Tarea | Resultado | s | Observación |
|---|---|---|---|
| `task1_bug` | ✅ | 110 | arregló los 2 bugs |
| `task2_feature` | ✅ | 140 | implementó `slugify` |
| `task3_refactor` | ❌ | 58 | exploró y no editó |
| `task4_bug_hidden` | ❌ | 323 | exploró y no editó |
| `task5_algo` | ❌ | 248 | exploró y no editó |
| `task6_state` | ❌ | 267 | no editó en el reintento; el intento previo con `sed` inválido fue detectado por la verificación de tests (la validación post-bash se añadió después) |
| `task7_rust_bug` | ✅ | 47 | `sed -i` correcto |
| `task8_rust_feature` | ✅ | 76 | `apply_patch` multi-línea aplicado por el fallback |
| `task9_js_bug` | ✅ | 89 | arregló `add` y `divide` |
| `task10_go_bug` | ✅ | 77 | arregló `Add` |

**PRELIMINAR (Regla 12):** n=10, una corrida por tarea. Los intervalos Wilson
son anchos y no permiten afirmar superioridad sobre otro harness. Lo que sí se
puede afirmar es que el harness pasó de **perder todos los turnos** por errores
de protocolo a **resolver 6/10** con el mismo modelo y hardware. Las 4 fallas
restantes son de planificación/edición del modelo (no edita tras explorar), no
de parseo o de protocolo.

### 3.3 Comparación con qwen3:8b

No se presenta como comparación de capacidad: `qwen3:8b` (Q4_K_M, ~5 GB) cabe
100 % en VRAM y gpt-oss:20b no. El baseline previo de qwen3:8b en task1_bug es
~208 s; el de gpt-oss es 110 s, pero con offloading y una sola repetición. La
única conclusión válida es que gpt-oss:20b ya es **usable** en lai en este
hardware, no que sea mejor modelo.

### 3.4 Piloto SWE-bench Verified (Regla 12 y 13)

Corrida `gptoss-20b-pilot10`, registrada en `swebench/data/registry.jsonl` y en
`DOCS/REGISTRO_SWE.md`:

| Dato | Valor |
|---|---|
| Modelo | `gpt-oss:20b` (MXFP4, 13 GB, offloading en 8 GB) |
| Harness | `lai auto`, perfil `bash`, `--max-iterations 10` |
| Contexto | 32768 (instancia Ollama dedicada en 127.0.0.1:11435) |
| Muestra | 10 instancias ready (requests, pylint, sympy, django, astropy, pytest, sphinx, xarray, matplotlib, scikit-learn) |
| Parches | 2 reales, 8 vacíos, 0 errores de infraestructura |
| Resueltas | **1/10 = 10.0 %** (Wilson 95 %: 1.8–40.4 %) — **PRELIMINAR** |

La única resuelta fue `pydata__xarray-4075` (pesos booleanos en `weighted`);
`scikit-learn__scikit-learn-12973` produjo parche pero no pasó los tests
oficiales. Los 8 vacíos son del agente: explora y no edita
(`explored_without_edit`), no fallos de parseo ni de infraestructura.

**Lectura correcta:** n=10, una corrida por instancia, modelo que no cabe en
VRAM. El 10 % no es comparable con el 11–13 % de qwen3-8b (que cabe entero):
son muestras distintas y gpt-oss corre con offloading. Lo que sí muestra es que
el harness ya captura parches reales en SWE y que el cuello actual es la
planificación del modelo, no el protocolo. El registro permite comparar en el
futuro con la misma muestra (`swebench/compare.py`).

Durante el piloto se corrigieron tres defectos del harness SWE que inflaban o
anulaban resultados: `.lai/` viajaba en el parche, el prompt pedía herramientas
ausentes en el perfil `bash`, y la suite completa del repo podía colgar el
agente (ver 2.4 y 1.6d).

---

## 4. Verificación

| Comprobación | Resultado |
|---|---|
| `cargo fmt --check` | OK |
| `cargo test` | 238 lib + 7 + 13 + 2 tests, 0 fallos |
| `cargo clippy --all-targets` | 0 errores; quedan avisos de imports sin usar preexistentes |
| `python3 benchmarks/harness_compare/precheck.py` | 10/10 fixtures fallan como se espera; 30/30 huellas |
| `python3 benchmarks/harness_compare/check_solvable.py` | 7/7 soluciones de referencia pasan |
| Bench local gpt-oss:20b | 6/10 (PRELIMINAR) |
| `python3 -m unittest swebench.test_*` | 118 tests, 0 fallos |
| Piloto SWE gpt-oss:20b | 1/10 (PRELIMINAR), registrado |

## 5. Limitaciones y siguientes pasos

- n=1 por tarea; repetir al menos 3 veces las tareas nuevas antes de sacar
  conclusiones (Regla 12: n<30 sigue siendo PRELIMINAR).
- gpt-oss:20b no cabe en 8 GB; para una comparación de capacidad hace falta
  hardware de 16 GB+ o un modelo que quepa.
- `audit_runs.py` no reproduce comandos bash; las corridas del perfil bash se
  validan por la traza del log y los tests, no por replay.
- Las 4 tareas fallidas sugieren que el siguiente cuello de botella es la
  **planificación** (el modelo explora y no edita), no el parseo. Una línea
  futura es un modo «edición obligatoria tras N lecturas» o plan estructurado
  para modelos con offloading.

## 6. Archivos tocados

- `lai_rust/src/commands.rs`
- `benchmarks/harness_compare/{bench_runner,precheck,check_solvable,summarize,audit_runs}.py`
- `benchmarks/harness_compare/README.md`
- `benchmarks/harness_compare/fixtures/SHA256SUMS`
- `benchmarks/harness_compare/fixtures/task1_bug/calc.py` (restaurado)
- `benchmarks/harness_compare/fixtures/task{7,8,9,10}_*` (nuevos)
- `benchmarks/harness_compare/results.jsonl` (evidencia)
- `DOCS/CAMBIOS_2026-12-02_GPTOSS_ROBUSTEZ.md` (este documento)
