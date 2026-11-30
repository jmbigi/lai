# lai Benchmarks — resultados honestos

Este documento registra **cómo se mide lai y qué resultados reales obtiene**.
La regla del proyecto es simple: *si una tarea no produce código que compile y
pase tests, no cuenta como éxito*. Nada de "PASS" por compilar una plantilla.

---

## Metodología

### Verificación en tres niveles

Cada tarea se ejecuta en un directorio temporal con un crate Rust mínimo
(`src/lib.rs` con un placeholder y un test trivial). Se toma un hash de
`src/lib.rs` antes de invocar al agente y otro después.

| Resultado | Significado |
|-----------|-------------|
| `PASS`    | El agente modificó archivos **y** al menos 1 test pasa |
| `PARTIAL` | El agente modificó archivos y compila, pero no hay tests |
| `FAIL`    | Sin cambios en archivos, o no compila, o los tests fallan |
| `TIMEOUT` | Superó el límite por tarea |

Esto corrige un fallo de medición anterior: `cargo check` sobre la plantilla
intacta daba falsos positivos.

### Entorno de referencia

| Componente | Valor |
|------------|-------|
| GPU | NVIDIA RTX 3070 Laptop, 7.7 GB VRAM (driver 13.0) |
| Runtime | Ollama 0.32.14, contexto 4096 |
| Backend | `lai auto` → tool calling nativo ([OI] `/v1/chat/completions`) con fallback a bloques JSON |
| Fecha | 2026-11-25 |

> Con 7.7 GB de VRAM, los modelos de 30B se ejecutan con offload parcial a CPU,
> por eso la latencia es alta. En hardware mayor los tiempos bajan.

---

## Scripts

```bash
# Benchmark rápido (3 tareas) o completo (9 tareas)
./run_benchmark.sh qwen3-coder-opt:latest http://127.0.0.1:11434/v1 true

# Competencia entre modelos (mismas 3 tareas)
MODELS_OVERRIDE="qwen3:8b qwen3-coder-opt:latest" TASK_TIMEOUT=600 ./run_competition.sh

# Estrés: 20 tareas, en paralelo
TASKS_LIMIT=20 MAX_ITER=10 ./run_stress.sh qwen3-coder-opt:latest http://127.0.0.1:11434/v1 2
```

Variables de entorno soportadas:

| Variable | Scripts | Uso |
|----------|---------|-----|
| `TASKS_LIMIT` | stress | Ejecutar solo las primeras N tareas |
| `MAX_ITER` | stress | Iteraciones máximas del agente por tarea |
| `TASK_TIMEOUT` | competition | Segundos por tarea antes de `TIMEOUT` |
| `MODELS_OVERRIDE` | competition | Lista de modelos separada por espacios |

---

## Resultados medidos (2026-11-25)

### Competencia: 3 tareas × 2 modelos, `TASK_TIMEOUT=600`

| Modelo | Tamaño | Tool calling | Resultado |
|--------|--------|--------------|-----------|
| `qwen3:8b` | 8.2B denso, Q4_K_M | Sí (nativo) | **2/3** (67%) |
| `qwen3-coder-opt:latest` | 30.5B MoE (3.3B activos), Q4_K_M | Sí (nativo) | **3/3** (100%) |

Tareas: `add_two_numbers`, `factorial`, `fix_off_by_one`.

Detalle del fallo de `qwen3:8b`: en `fix_off_by_one` reescribió el archivo
eliminando el bug, pero también eliminó los tests existentes, por lo que la
verificación no encontró evidencia de corrección (`FAIL`). Es un fallo real de
comportamiento, no de medición.

### Benchmark rápido: 3 tareas × `qwen3:8b`

Tras aplicar el arreglo de tool calling + nudge: **3/3 PASS** con tests
ejecutados. Antes del arreglo el mismo modelo daba **0/3** (respondía en prosa
sin escribir archivos).

### Estrés: 4 tareas × `qwen3:8b`, `MAX_ITER=6`, 2 jobs en paralelo

**1/4 PASS (25%)**. Las tareas de estrés son deliberadamente más amplias
(algoritmos, concurrencia, serialización) y con menos iteraciones.

### `deepseek-r1:8b`

No declara capacidad `tools` en Ollama y depende del protocolo JSON simulado.
Medido: >20 min por tarea, 1 PASS antes de agotar el tiempo. **No es práctico**
para ciclos de agente en este hardware. Queda excluido de la comparativa.

### CPU sin GPU dedicada: 3 tareas × `qwen2.5-coder:3b` (2026-11-26)

Primera medición propia en un equipo **sin GPU dedicada**, hecha con la versión
corregida de `run_benchmark.sh` (`LAI_BIN` en lugar de rutas absolutas).

| Dato | Valor |
|------|-------|
| Hardware | Intel Core i7-10510U (4c/8t, 1.8 GHz), 15.8 GB RAM, Intel UHD Graphics (sin GPU dedicada) |
| Modelo | `qwen2.5-coder:3b` (Q4, ~1.9 GB) |
| Runtime | Ollama en `127.0.0.1:11434`. Contexto cargado **32768** (verificado con `/api/ps`; la etiqueta anterior «4096» era una suposición y estaba mal) |
| Binario | `lai 0.1.0` (Rust, `--release`) |
| Tareas | 3 (modo `quick`: `add_two_numbers`, `factorial`, `fix_off_by_one`), `--max-iterations 10` |

| Tarea | Resultado | Tiempo | Motivo |
|-------|-----------|--------|--------|
| `add_two_numbers` | FAIL | 255.6 s | sin cambios en archivos (`rc=0`) |
| `factorial` | FAIL | 391.6 s | no compila o los tests fallan |
| `fix_off_by_one` | PARTIAL | 223.3 s | compila, sin tests ejecutados |
| **Total** | **0 PASS / 1 PARTIAL / 2 FAIL** | **870.5 s (14.5 min)** | — |

> **Corrección posterior (Regla 6/7).** Esta corrida se hizo con un bug activo en
> el parser de tool calls: `qwen2.5-coder:3b` emitía el bloque ```` ```json ````
> correctamente pero lai respondía `No tool call emitted` porque el `content`
> traía saltos de línea literales y sólo se aceptaba la clave `"tool"`. Es decir,
> el `FAIL` de `add_two_numbers` **no era falta de capacidad del modelo sino un
> bug del agente**. Los números se conservan como registro histórico de la
> medición; la comparación válida es la de la subsección siguiente.

### CPU sin GPU dedicada, con el parser corregido (2026-11-26, repetición)

Misma máquina, mismo modelo, mismas 3 tareas, mismo binario `--release`, pero
con el parser de tool calls arreglado. El agente **sí escribe archivos** ahora.

| Dato | Valor |
|------|-------|
| Hardware | Intel Core i7-10510U (4c/8t, 1.8 GHz), 15.8 GB RAM, Intel UHD Graphics |
| Modelo | `qwen2.5-coder:3b` (Q4_K_M, 3.1B, ~1.9 GB de pesos) |
| Runtime | Ollama `127.0.0.1:11434`, `context_length` cargado **32768** (leído de `/api/ps`) |
| Binario | `lai 0.1.0` (Rust, `--release`, con el parser corregido) |
| Tareas | 3 (`quick`), `--max-iterations 10` |

| Tarea | Resultado | Tiempo | Motivo real (revisado a mano) |
|-------|-----------|--------|-------------------------------|
| `add_two_numbers` | FAIL | 1312.1 s | reescribió `add(i32, i32)` como `add(&str, &str)` y rompió la compilación y el test existente |
| `factorial` | FAIL | 345.5 s | **sobrescribió `Cargo.toml`** con un `...` literal → TOML inválido |
| `fix_off_by_one` | PARTIAL | 198.0 s | cambió `0..=arr.len()` por `0..arr.len() - 1` (sigue mal: underflow con slice vacío); compila, no hay tests |
| **Total** | **0 PASS / 1 PARTIAL / 2 FAIL** | **1855.5 s (30.9 min)** | — |

**Lectura honesta.** El arreglo del parser funcionó: los archivos cambian y el
`FAIL` ya no es «no file changes». Pero el resultado sigue siendo 0 PASS, y la
causa es distinta y más informativa:

1. El modelo **reemplaza código que ya funcionaba** en lugar de extenderlo:
   `add(i32, i32)` pasó a `add(&str, &str)`, lo que rompe el test que existía.
2. El modelo **toca archivos que no debería**: sobrescribió `Cargo.toml` con
   contenido inventado. No hay ninguna guarda en el agente que impida escribir
   manifiestos.
3. El «arreglo» del off-by-one es incorrecto pero compila, así que el
   verificador solo puede dar `PARTIAL`.

Esto es un problema de **diseño de la tarea y del prompt**, no solo del modelo:
los tres enunciados («escribe una función que sume…») son ambiguos cuando el
archivo ya contiene una función que lo hace, y nada le dice al agente que
conserve la API pública ni que no toque `Cargo.toml`. Comparar este 0 PASS con
cifras de modelos frontier no tendría sentido. Con 3 tareas tampoco se puede
afirmar nada sobre la calidad del modelo (Regla 11).

### Efecto de `OLLAMA_CONTEXT_LENGTH` en el throughput (2026-11-26)

Medición controlada, una sola variable (Regla 11): mismo modelo, mismo binario,
mismo prompt (43 tokens de prompt, 128 tokens generados, `temperature: 0`), dos
instancias de Ollama en el mismo equipo. Reproducible con
`scripts/measure_context_throughput.sh`. `tok/s` sale de `eval_count` /
`eval_duration` que devuelve `/api/generate`; el contexto cargado se lee de
`/api/ps`, no se asume.

| Instancia | `context_length` real | Muestras (tok/s) | Media |
|-----------|----------------------|------------------|-------|
| `:11434` (por defecto) | 32768 | 7.56, 7.19, 6.44, 7.26 | **7.11** |
| `:11435` (`OLLAMA_CONTEXT_LENGTH=16384`) | 16384 | 7.15, 7.28, 6.82, 7.04 | **7.07** |

**Conclusión medida:** la diferencia es del 0.6 %, indistinguible del ruido con
4 muestras. En este equipo, con prompts cortos, bajar el contexto de 32768 a
16384 **no acelera la decodificación**. La recomendación de
`OLLAMA_CONTEXT_LENGTH=16384` que figuraba en `swebench/README.md` no está
respaldada por esta medición: puede servir para ahorrar memoria (la caché KV de
32k ocupa más), pero no como mejora de velocidad. Además, `32768` no era una
suposición: es lo que el modelo trae por defecto, así que la etiqueta «contexto
4096» de la tabla anterior era falsa y se corrigió.

Lectura honesta: en CPU pura, 3 tareas consumen ~15 minutos y el modelo de 3B no
completa ninguna con evidencia de tests. Es coherente con lo descrito en
`DOCS/INFERENCIA_LOCAL_BAJA_GAMA.md` (el ancho de banda manda), pero **una sola
corrida de 3 tareas no demuestra nada sobre la calidad del modelo**: puede ser
varianza. Para afirmar algo haría falta repetir con controles intercalados
(Regla 11).

---

## Qué se arregló gracias a estas pruebas

| Bug encontrado | Arreglo |
|----------------|---------|
| Modelos sin capacidad `tools` no escribían archivos | Tool calling nativo + fallback JSON + *nudge* si responde en prosa |
| El modelo emitía ```` ```json ```` correcto pero lai decía «No tool call emitted» | Parser reparado: saltos de línea literales dentro de cadenas, alias `tool`/`name`, `arguments` como string |
| El agente sobrescribe `Cargo.toml` con contenido inventado | **Resuelto 2026-11-28**: `write_file`/`edit` rechazan reemplazar manifiestos enteros salvo `allow_manifest_overwrite: true`; el error recomienda `edit` para un cambio puntual (5 tests). |
| El agente reemplaza una API pública que ya funcionaba | **Resuelto 2026-11-28**: los enunciados de `run_benchmark.sh`, `run_competition.sh`, `run_stress.sh` y `swebench/run_eval.py` prohíben eliminar o reemplazar APIs públicas existentes. |
| `\n` literales (JSON doble-escapado) → archivo en una línea | `unescape_literal_escapes` en `normalize_tool_arguments` |
| Ruta con `:` (`qwen3:8b/`) rompía `cargo test` | Sanear nombre de directorio en los scripts |
| "PASS" falso al no modificarse nada | Hash antes/después + tests obligatorios |
| Tests ausentes contaban como éxito | Nivel `PARTIAL` explícito |
| Modelos lentos bloqueaban la suite | `TASK_TIMEOUT` por tarea |
| Sin paralelismo en estrés | `xargs -P` con jobs configurables |

---

## Limitaciones declaradas

- **No es SWE-bench Verified.** Son tareas propias, reproducibles, no el
  benchmark académico de 500 issues. La comparación con cifras publicadas de
  modelos frontier **no es directa** y aquí no se hace.
- **No determinismo.** Los modelos locales varían entre ejecuciones; los
  números son una muestra, no una garantía.
- **Muestra pequeña.** 3–20 tareas por corrida. Sirven para detectar
  regresiones, no para ranking fino.
- **Dos entornos.** La comparativa de 2026-11-25 se midió con GPU (RTX 3070
  Laptop, 7.7 GB VRAM); la corrida de CPU de 2026-11-26, con una iGPU y 15.8 GB
  de RAM. **No son comparables entre sí**: son filas distintas de hardware.
- **Sin sandbox en las mediciones.** Todas las corridas de esta página se
  hicieron sin `--sandbox` (ejecución directa). El sandbox bubblewrap, el
  entorno limpio y la red bloqueada por defecto se añadieron después y **no se
  midieron con modelos reales**. No hay dato de cuántos parches fallarían por
  falta de red ni de cuánto cambia la tasa de resolución; no se presenta ninguna
  cifra al respecto (Regla 6).

---

## llama.cpp local: configuración y mediciones (2026-11-28)

Medido en este equipo (Linux, RTX 3070 Laptop **8 GB**, Rust estable) con
`Qwen3-8B-Q4_K_M.gguf` (4.7 GiB) y llama.cpp build **12567** (`bed8ec2f8`).
Cada fila es un arranque limpio y una generación de 200 tokens con
`temperature=0.2`, `cache_prompt=false`. **Una variable a la vez** (Regla 11).

| Config | Contexto | Generación | Prompt | VRAM | Resultado |
|---|---:|---:|---:|---:|---|
| `-ngl 99` | 32768 | — | — | — | **OOM** al crear el KV cache |
| `-ngl 50` | 24576 | — | — | — | **OOM** |
| `-ngl 45` | 32768 | — | — | — | **OOM** |
| `-ngl 99` | 16384 | **72.0 t/s** | **642 t/s** | 7071 MiB | ✅ elegida (GPU 97 %) |
| `-ngl 50` | 18432 | 72.4 t/s | 539 t/s | 7361 MiB | ✅ |
| `-ngl auto` | 18432 | 37.1 t/s | 225 t/s | 6803 MiB | ✅ |
| `-ngl auto` | 32768 | 15.5 t/s | 102 t/s | 6825 MiB | ✅ pero 4.6x más lento |

**Lectura:** en 8 GB de VRAM el límite es el KV cache, no el modelo. `-ngl 99`
con 16k de contexto deja todas las capas en GPU y es la configuración más rápida;
`auto` arranca siempre pero reparte pocas capas y pierde 4–5x velocidad.

Por eso `scripts/start-llama.sh` prueba `99:32768 → 99:16384 → 50:18432 →
auto:16384 → auto:8192 → 0:4096` y usa la primera que arranca. Si el operador
define `LAI_NGL` o `LAI_CONTEXT`, se respeta esa configuración exacta.

### Efecto de `cache_prompt` (medido)

Tarea real con `lai auto` (crear un archivo, 2 llamadas al modelo), servidor con
`--jinja --cache-reuse 256` y `LAI_DEBUG_TIMINGS=1`:

| Turno | `prompt_n` (procesados) | `cache_n` (reutilizados) |
|---|---:|---:|
| 1 | 5214 | 1 |
| 2 | **64** | **5211** |

El segundo turno reutiliza el 98.8 % del prompt (sistema + 16 esquemas de
herramientas + historial) desde el KV cache. Sin `cache_prompt` se reprocesarían
5211 tokens por turno. En la corrida completa de 5 iteraciones:
`prompt 29005 tokens, 22775 reutilizados (78.5 %)`.

### Extremo a extremo con el modelo real

Proyecto Rust con un test que falla (`factorial` con `1..n` en lugar de `1..=n`):

```
lai --sandbox auto "El test factorial_of_five falla…" --max-iterations 8 --verify
```

- El modelo aplicó **una** edición (`for i in 1..n` → `for i in 1..=n`); `git diff`
  muestra 1 línea cambiada.
- `--verify` ejecutó sintaxis y tests: **2/2 passed**, código de salida 0.
- Todo el agente corrió con `--sandbox` (bubblewrap) y `cargo test` funcionó
  dentro del aislamiento.

**Qué demuestra y qué no.** Demuestra que la cadena completa funciona con el
modelo local: tool calling nativo, sandbox, `edit` mínima, verificación y caché
de prompt. **No** demuestra capacidad general: es una tarea de una línea en un
proyecto de 20 líneas. Sigue pendiente el piloto SWE-bench de 10–20 instancias
con esta configuración.

---

## Estimación SWE de modelos locales (Regla 12)

La Regla 12 exige que toda cifra SWE sea una estimación medida, con denominador,
intervalo de confianza y tamaño de muestra. Herramienta canónica:

```bash
python swebench/estimate.py --run-id qwen3-8b-final
python swebench/estimate.py --model qwen3-8b --md
python swebench/estimate.py --run-id qwen3-8b-final --extrapolate
lai swe-estimate swebench/data/evaluation/qwen3-8b-final/report.json
```

### Corrida medida: `qwen3-8b-final` (2026-11-27)

Contexto de la corrida (sin estos datos la cifra no es reproducible):

| Dato | Valor |
|---|---|
| Modelo | Qwen3-8B-Q4_K_M.gguf (4.7 GiB) |
| Runtime | llama.cpp build 12567, `-ngl 50 -c 18432` |
| Hardware | RTX 3070 Laptop 8 GB + 16 hilos CPU |
| Red | `none` (contenedor) |
| Timeout | 1800 s por instancia |
| Agente | `lai auto --profile full`, temp 0.2, 30 iteraciones |

**Estimación:**

| Métrica | Valor | IC 95 % (Wilson) |
|---|---:|---|
| Instancias intentadas | 10 | — |
| Parches evaluables | 8 | — |
| Parches vacíos | 2 | — |
| Resueltas | 2 | — |
| **Tasa extremo a extremo** | **20.0 %** | **5.7 % – 51.0 %** |
| Tasa sobre evaluables | 25.0 % | 7.1 % – 59.1 % |
| Errores de infraestructura | 0 | — |

> ⚠ **PRELIMINAR.** n=10 < 30. El intervalo (5.7 %–51.0 %) es tan ancho que
> **no distingue este modelo de otro con 5 % o 40 %**. No es una tasa
> representativa y no debe usarse para comparar modelos ni para publicidad.

Por repositorio: pytest-dev 1/2, matplotlib 1/1, astropy 0/3, psf 0/1,
pylint-dev 0/1, sphinx-doc 0/1, pydata 0/1.

**Muestra necesaria** para afirmar una tasa con este modelo:

| Margen | Suponiendo p≈20 % | Suponiendo p≈50 % |
|---|---:|---:|
| ±10 pp | n ≥ 62 | n ≥ 97 |
| ±5 pp | n ≥ 246 | n ≥ 385 |

**Extrapolación (declarada, no medición):** 20 % de 500 ≈ **100 resueltas**
[28 – 255]. El supuesto —que 10 instancias representan las 500— no se sostiene;
la cifra sirve solo para dimensionar, no para afirmar.

### Segunda corrida: contexto 16384 (2026-11-28, llama.cpp local)

Mismo modelo y mismo harness, **una variable distinta**: la ventana de contexto
(`16384` en lugar de `18432`), con el servidor local ya configurado en
`-ngl 99 -c 16384`.

| Métrica | 2026-11-27 (`-c 18432`) | 2026-11-28 (`-c 16384`) |
|---|---:|---:|
| Intentadas | 10 | 10 |
| Parches evaluables | 8 | **5** |
| Parches vacíos | 2 | **5** |
| Resueltas | 2 | 1 |
| Tasa extremo a extremo | 20.0 % [5.7 – 51.0] | 10.0 % [1.8 – 40.4] |
| Errores de infraestructura | 0 | 0 |

**Lectura honesta:** los intervalos se solapan casi por completo, así que **no se
puede afirmar que una configuración sea mejor**. Lo que sí se observa en los
logs es un mecanismo: con 16384 tokens el agente condensó el contexto 3 veces en
`astropy-13033` y gastó las 30 iteraciones sin llegar a un parche válido
(`5 vacíos` frente a `2`). Es una hipótesis plausible, **no** una conclusión
medida con esta n.

**Consecuencia práctica:** para SWE-bench, la ventana de contexto pesa más que
los tokens/s. `-ngl 99 -c 16384` es la configuración más rápida (72 t/s) pero
puede ser demasiado estrecha; `-ngl 50 -c 18432` deja más margen. La elección
depende de la tarea, y por eso `start-llama.sh` permite fijar ambas.

### Corrida con muestra aleatoria de 62 instancias (2026-11-28)

Primera corrida que cumple el umbral de la Regla 12 (`n ≥ 30`) y con **muestra
aleatoria reproducible** (`swebench/data/sample62.txt`, semilla `20261128`), en
lugar de 10 instancias elegidas a mano.

Contexto: Qwen3-8B-Q4_K_M, llama.cpp build 12567, `-ngl 99 -c 16384`, red
`none`, timeout 1800 s, `lai auto --profile full`, 30 iteraciones.

| Métrica | Valor | IC 95 % |
|---|---:|---|
| Instancias intentadas | 62 | — |
| Parches evaluables | 35 | — |
| Parches vacíos | 27 | — |
| Resueltas | 8 | — |
| **Tasa extremo a extremo** | **12.9 %** | **6.7 % – 23.4 %** (Wilson) |
| Tasa sobre evaluables | 22.9 % | 12.1 % – 39.0 % |
| Errores de infraestructura | 0 | — |
| ICC intra-repositorio | 0.000 | — |
| Efecto de diseño | 1.00 | — |
| IC 95 % por bootstrap de clusters | — | **4.2 % – 17.5 %** |

> ✔ **n=62 ≥ 30: tasa reportable** (no preliminar). El intervalo de clusters
> (4.2 %–17.5 %) es el que debe citarse: es más conservador que Wilson.

Por repositorio: django 5/33, pydata 1/3, scikit-learn 1/3, sympy 1/10,
astropy 0/2, matplotlib 0/3, pylint-dev 0/3, pytest-dev 0/2, sphinx-doc 0/3.

**Extrapolación declarada** a las 500 de Verified: ≈ **65 resueltas** [33 – 117].
No es una medición: asume que la muestra representa el dataset.

**Qué cambia respecto a las corridas de n=10.** El valor central (12.9 %) cae
dentro de los intervalos anteriores (5.7–51.0 y 1.8–40.4), pero ahora el
intervalo es **la mitad de ancho**. Eso es exactamente lo que se buscaba: no un
número nuevo, sino un número con el que se puede discutir.

**Comparación con corridas anteriores:** `swebench/compare.py` **se niega** a
compararlas (muestras distintas), que es el comportamiento correcto según la
Regla 12. Para comparar dos modelos hace falta repetir estas **mismas 62**
instancias con el otro modelo.

### Efecto de los arreglos del harness (2026-11-29) — corrida limpia

Corrida **limpia** de las 62 instancias con el binario final
(`qwen3-8b-n62-clean`), frente a la corrida previa al análisis de los parches
vacíos (`qwen3-8b-n62-ctx16384`).

| Métrica | Antes | Después (limpia) |
|---|---:|---:|
| Parches vacíos | **27 (43.5 %)** | **17 (27.4 %)** |
| Parches producidos | 35 | **45** |
| Resueltas | 8 | **7** |
| Tasa extremo a extremo | 12.9 % [6.7 – 23.4] | **11.3 % [5.6 – 21.5]** |
| Tasa sobre evaluables | 22.9 % | **15.6 %** |
| `compare.py` (A − B) | — | **−1.6 pp, p = 0.688** |

**Conclusión honesta: los arreglos del harness aumentaron la producción de
parches (+29 %) pero NO mejoraron la resolución (−1.6 pp, no significativo).**
El agente ahora edita más, pero con la misma probabilidad de acertar. Más
parches no es mejor: es más ruido para el evaluador y ninguna ganancia real.

**Motivos de los 17 vacíos restantes** (clasificación automática):

| Motivo | Casos |
|---|---:|
| `tool_edit_not_found` | 6 |
| `tool_repeat_identical` | 5 |
| `tool_already_applied` | 4 |
| `truncated_output` | 1 |
| `finished_without_edit` | 1 |

Solo **1 de 17** es «el modelo terminó sin editar». Los otros 16 son el modelo
**formulando mal el `edit`** (`old_string` que no existe o idéntico a
`new_string`). Eso ya no es un fallo del harness: es la capacidad del modelo
para copiar texto exacto y expresar un cambio. Es el cuello de botella real de
un 8B en SWE-bench.

### Protocolo de edición determinista (2026-11-30) — el cuello cambia de sitio

Cambio aplicado: `read_file` con `numbered: true` y nueva herramienta
`replace_lines` (reemplazo por rango de líneas, sin copiar texto existente).
Caché KV `q8_0` con 32 768 de contexto (antes f16 con 16 384).

| Métrica | `-clean` (antes) | `-editproto` (después) |
|---|---:|---:|
| Parches vacíos | 17 (27.4 %) | **10 (16.1 %)** |
| Parches producidos | 45 | **52** |
| Errores de edición (`tool_*`) | 16 | **3** |
| Resueltas | 7 | **7** |
| Tasa e2e | 11.3 % [5.6 – 21.5] | **11.3 % [5.6 – 21.5]** |
| McNemar | — | **p = 1.000** (solo A 3, solo B 3, ambas 4) |

**Lo que demuestra:** el protocolo de edición **eliminó el fallo de herramienta**
—de 16 errores de `edit` a 3— y subió los parches un 16 %. Los parches vacíos
restantes ya no son de formato: 2 rutas inexistentes, 2 «terminó sin editar»,
1 truncado, 1 patch rechazado, 1 bucle y solo 3 de edición.

**Lo que NO demuestra:** que eso resuelva más problemas. La tasa no se movió y
McNemar lo confirma con los pares: 3 instancias que gana, 3 que pierde, 4 que
ambos resuelven. Es un intercambio, no una mejora.

**Conclusión medida:** el cuello de botella **ya no es la interacción con las
herramientas**; ahora es la **corrección semántica del parche**. El modelo edita
donde toca, pero con la lógica equivocada. Es exactamente el punto donde una
arquitectura mejor deja de ayudar y hace falta capacidad del modelo.

### Cómo leer esto honestamente### Cómo leer esto honestamente

1. **El harness está validado** (5/5 con parche oracle) y **no hubo errores de
   infraestructura** en esta corrida: el 2/10 mide al agente + modelo, no al
   evaluador.
2. **El intervalo manda.** 20 % [5.7 – 51.0] significa que el siguiente paso no
   es discutir el número, sino **ampliar la muestra**.
3. **Comparaciones entre modelos requieren el mismo n y el mismo harness.**
   Distinto timeout, contexto o red invalida la comparación.
4. **Cero no es 0 %.** Si una corrida no resuelve ninguna, se publica la cota
   superior (≈ 3/n), nunca «0 %».

## Próximos pasos de medición

1. Corrida completa del estrés (20 tareas) por modelo y publicar la tabla.
2. Comparar `lai auto` contra el mismo modelo con tool calling nativo puro
   (sin fallback) para aislar el efecto del *nudge*.
3. Añadir tareas multi-archivo (refactor con tests existentes) para medir
   comprensión de repositorio, no solo generación de un archivo.

---

## SWE-bench Verified

Hay un harness incremental en [`swebench/`](swebench/README.md) para ejecutar el
benchmark oficial por etapas (descargar → preparar → ejecutar → evaluar).

Estado: **harness completo (etapas 1–4) y validado de punta a punta**. La
evaluación (`swebench/evaluate.py`) aplica el parche del modelo, ejecuta el
`eval_script` oficial de cada instancia, parsea los logs con el parser oficial y
calcula `FAIL_TO_PASS`/`PASS_TO_PASS` y *resolved* con la semántica oficial.

**Validación del evaluador (2026-11-26):** se generaron predicciones con el
`patch` oficial del dataset (`swebench/make_oracle_predictions.py`) para cinco
instancias, una por cada parser oficial, y se evaluaron. Resultado: **5/5
resueltas, 0 errores de infraestructura**. Esto demuestra que el evaluador no
devuelve «no resuelto» por defecto; **no es un resultado del agente**, porque el
parche lo escribió una persona.

| Instancia | Parser | Tiempo de evaluación |
|-----------|--------|---------------------:|
| django__django-12209 | `parse_log_django` | 174.6 s |
| pytest-dev__pytest-5809 | `parse_log_pytest` | 49.6 s |
| scikit-learn__scikit-learn-14141 | `parse_log_pytest_v2` | 88.7 s |
| sphinx-doc__sphinx-8595 | `parse_log_pytest_v2` | 57.3 s |
| sympy__sympy-20916 | `parse_log_sympy` | 50.5 s |

Las corridas de agente anteriores (`astropy__astropy-12907` con `qwen3:8b`, 615 s)
se hicieron con un binario que no podía llegar a Ollama desde el contenedor, así
que **sus parches no están evaluados y no cuentan**.

### Corrida real 2026-11-27 (llama.cpp + GPU, 10 instancias)

Primera corrida completa con **llama.cpp en GPU** en este equipo (las anteriores
fueron CPU con Ollama) y con el binario que incluye las correcciones de
`apply_patch`, `edit`, timeouts y presupuesto de contexto.

| Dato | Valor |
|------|-------|
| Modelo | `qwen3-8b` = Qwen3-8B-Q4_K_M.gguf (4.7 GiB) |
| Runtime | llama.cpp build **12567** (`bed8ec2f8`), `--host 127.0.0.1 --port 8080` |
| Contexto | **18432** tokens (`-c 18432`, `n_ctx_slot` del log) |
| GPU | RTX 3070 Laptop 8 GB, `-ngl 50` + 49 capas en CPU; **7399/8192 MiB** de VRAM en uso |
| CPU | 16 hilos, `--batch-size 2048 --ubatch-size 512`, flash-attn on |
| Extras | `--spec-type ngram-simple` (n-12/m-48), `--reasoning-format deepseek` |
| Throughput medido (486 peticiones del log) | prompt eval **p50 1109 t/s** (min 80, max 2283); generación **p50 65 t/s** (min 12, max 615) |
| Agente | `lai auto --profile full`, temperatura 0.2, 30 iteraciones máximas |
| Evaluador | `swebench/evaluate.py`, `eval_script` oficial por instancia |
| Fecha | 2026-11-27 |

**Resultado: 2/10 resueltas de extremo a extremo (20 %); 8/10 produjeron un
parche evaluable y 2/10 quedaron vacías. 0 errores de infraestructura.**

| Instancia | Repo | Parche | Evaluación | F2P | P2P | Agente |
|---|---|---|:---:|---|---|---:|
| `pytest-dev__pytest-5809` | pytest | ✅ | **resuelta** | 1/1 | 3/3 | 35.4 s |
| `matplotlib__matplotlib-13989` | matplotlib | ✅ | **resuelta** | 1/1 | 411/411 | 174.0 s |
| `astropy__astropy-13236` | astropy | ✅ | no resuelta | 0/2 | 644/644 | 36.0 s |
| `sphinx-doc__sphinx-8595` | sphinx | ✅ | no resuelta | 0/1 | 0/0 | 96.6 s |
| `pylint-dev__pylint-4970` | pylint | ✅ | no resuelta | 0/1 | 17/17 | 56.1 s |
| `astropy__astropy-13033` | astropy | ✅ | no resuelta | 0/1 | 0/20 | 36.5 s |
| `psf__requests-1142` | requests | ✅ | no resuelta | 0/1 | 5/5 | 116.8 s |
| `pytest-dev__pytest-10081` | pytest | ✅ | no resuelta | 0/1 | 63/63 | 113.7 s |
| `astropy__astropy-12907` | astropy | ❌ vacío | no puntuable | — | — | 34.4 s |
| `pydata__xarray-4075` | xarray | ❌ vacío | no puntuable | — | — | 219.0 s |

**Qué demuestra y qué no.**

- Demuestra que la cadena completa funciona: agente → `git diff` → evaluación
  oficial → `resolved`, con **cero errores de infraestructura**. Dos parches
  reales, escritos por un modelo local, pasan los tests oficiales del benchmark.
- **No** demuestra capacidad general: 10 instancias es una muestra pequeña
  (1 de cada 12 repos del dataset) y el intervalo de confianza es enorme.
- La tasa de 20 % es de **extremo a extremo** (resueltas / intentadas). El
  informe automático calcula además «sobre puntuadas» (25 %), que excluye las
  dos predicciones vacías; ambas cifras aparecen ahora en `report.md`.
- Las 8 instancias no resueltas no son un fallo del harness: el parche se aplicó
  y los tests oficiales dictaminaron. En varios casos el modelo cambió el
  archivo correcto con la lógica equivocada.

**Dos fallos reales que esta corrida destapó y ya están corregidos:**

1. **`extract_patch` corrompía diffs** que terminaban con una línea de contexto
   vacía (`" "`): `.strip()` borraba ese espacio y `git apply` respondía
   `corrupt patch at line 12`. Se vio en `astropy__astropy-13236`, que pasó de
   `apply_failed` a evaluable.
2. **`edit` podía destruir un archivo**: en `pytest-5809` el modelo reemplazó
   `src/_pytest/pastebin.py` (71 líneas) por 5 líneas con un solo `edit`. Ahora
   `edit` aplica la misma guarda anti-destrucción que `write_file`.

### Primera corrida real del agente (2026-11-26)

| Dato | Valor |
|------|-------|
| Instancia | `django__django-12209` (`parse_log_django`, `pass_and_fail`) |
| Modelo | `qwen2.5-coder:7b` (Q4_K_M, 7.6B, 6.9 GB) |
| Runtime | Ollama `host.docker.internal:11434`, **100 % CPU** (`size_vram: 0`) |
| Contexto cargado | **32768** tokens (leído de `/api/ps`) |
| Hardware | i7-10510U (4c/8t), 15.8 GB RAM, sin GPU dedicada |
| Agente | 1048.7 s (17.5 min), 10 iteraciones, `rc=0` |
| Parche | 81 236 B, **1 archivo** |
| Evaluación oficial | **no resuelta** (6.5 s) |

**Qué pasó, sin adornos.** El agente no editó el código: reemplazó
`django/db/models/base.py` completo. El diff es `@@ -1,1911 +1,18 @@` — las 1911
líneas del core de Django sustituidas por las 18 líneas del ejemplo del issue
(`from uuid import uuid4`, `class Sample(models.Model)`). El ejemplo ilustraba el
bug; el modelo lo tomó como la solución.

Consecuencia: `AttributeError: module 'django.db.models' has no attribute
'Model'` y los tests fallan. El evaluador lo puntúa como **no resuelta**, que es
lo correcto: un parche que rompe la importación del paquete no arregla nada.

**Tres bugs del harness que esta corrida destapó y que ya están corregidos:**

1. El evaluador marcaba el caso como `no_test_results` (no puntuable) porque el
   parser no encontraba líneas de test. Descartar un fallo de importación
   **inflaría** la tasa de resolución. Ahora, si el wrapper capturó un código de
   salida de tests, la instancia se puntúa y los `FAIL_TO_PASS` fallan.
2. `summarize.py` y `run_eval.py` calculaban slugs distintos para el mismo
   modelo, así que el resumen no encontraba los metadatos.
3. `write_file` no tenía ninguna protección: aceptaba sustituir 1911 líneas por
   18. Ahora rechaza reducir un archivo de 40+ líneas a menos del 25 % salvo que
   se pase `allow_shrink: true`.

> **No hay resultados representativos del agente.** La corrida piloto cubre 5
> instancias, una por cada parser oficial. Sirve para validar el harness de punta
> a punta, no para juzgar al modelo.

| Instancia | Parser | Agente | Parche | Evaluación | Resultado |
|-----------|--------|-------:|-------:|------------|-----------|
| `django__django-12209` | `parse_log_django` | 1048.7 s | 81 236 B | 8.9 s | no resuelta (rompió el paquete) |
| `sphinx-doc__sphinx-8595` | `pytest_v2` | 1505.5 s | 0 B | 0 s | sin parche (timeout) |
| `sympy__sympy-20916` | `parse_log_sympy` | 1501.8 s | 0 B | 0 s | sin parche (timeout) |
| `scikit-learn__scikit-learn-14141` | `pytest_v2` | 1500.9 s | 0 B | 0 s | sin parche (timeout) |
| `pytest-dev__pytest-5809` | `parse_log_pytest` | 1500.7 s | 0 B | 0 s | sin parche (timeout) |

Contexto real de Ollama en todas las corridas: **32768** tokens (leído de
`/api/ps` después de cada corrida, no asumido). Hardware: i7-10510U, 15.8 GB,
sin GPU dedicada, `size_vram: 0` (100 % CPU).

**Resumen final del piloto (5/5):**

| Métrica | Valor |
|---------|-------|
| Instancias evaluables | 1/5 (django) |
| Resueltas | 0/1 (0 %) |
| Tiempo total agente | 7057.6 s (1 h 57 min) |
| Tiempo medio por instancia | 1411.5 s |
| Errores de infraestructura | 0 |

**Lo que esta tabla sí demuestra:** el harness funciona de punta a punta con
los cinco parsers oficiales y separa correctamente el fallo del modelo
(`django`, parche que rompe la importación) de los fallos por tiempo
(`sphinx`, `sympy`, `scikit-learn`, `pytest`, sin parche).

**Lo que no demuestra:** nada sobre la calidad de `qwen2.5-coder:7b`. Cuatro de
cinco instancias no llegaron a producir un parche evaluable, y el único parche
producido destruyó un archivo de 1911 líneas. Con esta muestra no se puede
estimar una tasa de resolución.

**Hallazgo operativo medido:** con 7B en CPU y contexto de 32768, 1500 s no
alcanzan para repos grandes. `django` hizo 10 iteraciones en 1048 s, pero
`sphinx`, `sympy`, `scikit-learn` y `pytest` consumieron los 1500 s en 4, 2, 1
y 1 iteraciones respectivamente. El coste por iteración depende de cuánto
contexto se lee, no del número de iteraciones.

**Limitación crítica:** los 4 timeouts fueron causados por un bug ya corregido
(commit `56d49c2`): `apply_patch` devolvía `Ok("Patch failed...")` en vez de
`Err`, así que el bucle imprimía `✓ Done` y el modelo repetía la misma llamada
idéntica hasta agotar el tiempo. El binario del piloto **no incluía** esa
corrección ni la detección de bucles ni la guarda de `write_file`. Para medir
el modelo real hay que repetir el piloto tras recompilar.

Metodología prevista (Regla 11): una variable a la vez, `OLLAMA_CONTEXT_LENGTH`
fijado y documentado, lectura por `grep` + rangos, y separación explícita entre
fallos del modelo y fallos de infraestructura.
