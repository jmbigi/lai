# Modelos locales: inventario y estado de medición

Registro según **Regla 13**. Este documento es la vista de **qué modelos hay** y
**cuáles están medidos**. Las cifras viven en `DOCS/REGISTRO_SWE.md` (generado
desde `swebench/data/registry.jsonl`); aquí solo se enlazan.

> Un modelo listado como **no medido** no tiene ninguna corrida SWE registrada.
> Eso no significa que sea peor ni mejor: significa que **no hay dato**.

## Inventario en este equipo

| Modelo | Archivo | Tamaño | Cuantización | Estado SWE | Notas |
|---|---|---:|---|---|---|
| **Qwen3-8B** | `~/models/Qwen3-8B-Q4_K_M.gguf` | 4.7 GiB | Q4_K_M | ✅ **medido** (3 corridas) | Único modelo con corrida SWE real. 8/62 = 12.9 % [6.7 – 23.4] |
| **qwen3:1.7b** | (Ollama) | 1.4 GiB | Q4_K_M | ✅ **medido** (1 corrida, n=30) | **Tier 0**: 1/30 = 3.3 % [0.6 – 16.7] PRELIMINAR. 27/30 sin parche: el límite es el bucle de edición, no la evaluación |
| NCM-Instruct 725M | `~/models/ncm-instruct-725m-Q4_K_M.gguf` | 1.48 GiB | Q4_K_M | ❌ no medido | Demasiado pequeño para tareas SWE; sin corrida |
| NCM-Instruct 725M | `~/models/ncm-instruct-725m-IQ4_XS.gguf` | 1.48 GiB | IQ4_XS | ❌ no medido | Variante de cuantización del anterior |
| NCM-Instruct 725M | `~/models/ncm-instruct-725m-Q4_0.gguf` | 433 MiB | Q4_0 | ❌ no medido | Variante |
| NCM-Instruct 725M | `~/models/ncm-instruct-725m.gguf` | 1.48 GiB | F16/desconocida | ❌ no medido | Variante |
| ~~qwen3-8b-Q4_K_M~~ | `~/models/qwen3-8b-Q4_K_M.gguf` | **0 bytes** | — | — | **Descarga incompleta.** `start-llama.sh` la ignora (<100 MB) |

Servidores (verificado 2026-12-06):

| Servicio | Estado | Uso |
|---|---|---|
| llama.cpp (`:8080`) | ⛔ parado | Inferencia del agente y de SWE-bench cuando se levanta |
| Gateway Go (`:8081`) | ⛔ parado | Proxy opcional; anuncia el `n_ctx` real |
| Ollama (`:11434`) | ✅ activo | 12 modelos; usado para las mediciones de agente de esta fecha |

## Soporte de *tool calling* nativo (medido)

No todos los modelos emiten `tool_calls` en la respuesta, ni siquiera con
`tools` y `tool_choice: auto`. Esto decide si un agente puede actuar o solo
conversar, y **no** se puede suponer.

| Modelo | `tool_calls` en `/v1/chat/completions` | Qué devuelve en su lugar |
|---|---|---|
| `qwen3:8b` | ✅ **sí** | — (lento en CPU: ~15 min por tarea) |
| `qwen3:1.7b` | ✅ **sí** | — (rápido en CPU: el elegido para medir agentes) |
| `qwen2.5-coder:7b` | ❌ no | JSON en el texto: `{"name": ..., "arguments": {...}}` |
| `qwen3-coder:latest` | ❌ no | XML en el texto: `<function=write_file><parameter=path>...` |

Verificado con `curl` contra Ollama (`/v1/chat/completions` y `/api/chat`); el
resultado es el mismo en ambos endpoints para cada modelo.

Consecuencias:

- `lai` tiene tres fallbacks de parseo (vallas ```` ```json ````, XML y JSON
  desnudo), así que ejecuta las llamadas en los tres casos.
- **opencode no las ejecuta** con `qwen2.5-coder:7b`: crea 0 archivos.
- Para medir **agentes**, usar un modelo con tool calling nativo (`qwen3:8b`);
  con los otros se mide la capacidad del modelo para emitir el formato, no el
  agente.

## Modelos citados en benchmarks propios (no SWE-bench)

Estos aparecen en `BENCHMARKS.md` con tareas del proyecto, **no** con SWE-bench.
No son comparables con las tasas de arriba.

| Modelo | Prueba | Resultado | Fecha |
|---|---|---|---|
| `qwen3-coder-opt:latest` (30.5B MoE) | competencia, 3 tareas | 3/3 | 2026-11-25 |
| `qwen3:8b` | competencia, 3 tareas | 2/3 | 2026-11-25 |
| `qwen3:8b` | benchmark rápido, 3 tareas | 3/3 | 2026-11-25 |
| `qwen3:8b` | estrés, 4 tareas | 1/4 | 2026-11-25 |
| `qwen2.5-coder:3b` | CPU, tareas propias | 0 PASS | 2026-11-26 |

## Cómo medir un modelo nuevo

```bash
# 1. Descargar el GGUF y dejarlo en ~/models (o en LAI_MODELS_DIR)
# 2. Arrancar el servidor con ese modelo
LAI_MODEL_PATH=~/models/otro-modelo.gguf ./scripts/start-llama.sh --restart

# 3. Correr las MISMAS 62 instancias (Regla 12: mismo n y harness)
./swebench/run_until_done.sh swebench/data/sample62.txt \
  --model otro-modelo --base-url http://127.0.0.1:8080/v1 \
  --max-iterations 30 --context-window 16384 --timeout 1800 --network host

# 4. Evaluar
python3 swebench/evaluate.py \
  --predictions swebench/data/predictions/otro-modelo.jsonl \
  --run-id otro-modelo-n62 --force --keep-going

# 5. Registrar (Regla 13)
python3 swebench/registry.py --register otro-modelo-n62 \
  --context 16384 --ngl 99 --hardware "RTX 3070 Laptop 8GB" \
  --llama-build b12567 --profile full --max-iterations 30 \
  --quantization Q4_K_M --sample swebench/data/sample62.txt
python3 swebench/registry.py --doc > DOCS/REGISTRO_SWE.md
```

## Qué falta para tener una tabla de modelos (plural)

1. **Descargar un segundo modelo de código** (~5 GB) que quepa en 8 GB de VRAM.
   Candidatos razonables por tamaño: un 7B/8B alternativo en Q4.
2. **Repetir las mismas 62 instancias** con ese modelo (mismo harness).
3. **Comparar** con `python swebench/compare.py --a <run> --b <run>`, que exige
   muestras idénticas y harness idéntico.

Mientras eso no ocurra, la tabla de modelos tiene **una sola fila medida** y así
debe presentarse (Regla 6 y Regla 12).

## Adaptadores LoRA locales y prueba mínima Regla 39 (2027-01-02)

Base: `models/qwen2.5-coder-0.5b-instruct` + adaptadores PEFT locales (Rank 16,
alpha 32, CPU, sin nube). La prueba mínima de creación/edición de archivos
(Regla 39) se ejecuta con `scripts/check_regla39_hola.py` sobre
`scripts/serve_local_adapter.py` (loopback 127.0.0.1, Regla 4):

```bash
venv\Scripts\python.exe scripts/check_regla39_hola.py --adapter experiments/especializacion/adapter-v15-stop --max-iterations 4
# o: make regla39-check
```

| Adaptador | Prueba E2E Regla 39 | Evidencia |
|---|---|---|
| `adapter-v13-flywheel` | NO_CUMPLE | emitía `edit` sobre `hello.py` inexistente; `regla39_tmp_20270101T183412Z` y `...20270102T023033Z` |
| `adapter-v14-create` | NO_CUMPLE | `write_file` correcto seguido de `edit` memorizado a `Hola World`; `regla39_tmp_20270102T130321Z` |
| `adapter-v15-stop` | **CUMPLE** (canónico + variante) | `regla39_tmp_20270102T161820Z` (`hola.py`: `hola` → `hola desde lai`) y `regla39_tmp_20270102T162046Z` (`saludo.py`: `buenos dias` → `buenas tardes`); sha256 `1d693a34…` |

Límites honestos: evidencia local **n=2 PRELIMINAR** (Reglas 12/24), un host
CPU con shim Python fp32 (~6 tok/s), directorios `regla39_tmp_*` gitignored; el
check es on-demand (minutos CPU) y no va en `make check` (Reglas 14/15). No
sube notas del tablero por sí solo (Regla 21). El detalle del antes/después y
las fuentes está en `DOCS/CAMBIOS_2027-01-01_REGLA39_HOLA_PY_E2E.md`.

### Suite held-out de generalización (2027-01-02)

Preregistro `DOCS/PREREGISTRO_REGLA39_GENERALIZACION_2027-01-02.md`: 4 pares /
8 pasos con nombres (`suma.py`, `despedida.py`, `mi_saludo.py`, `balance.py`)
y mensajes ausentes del texto crudo de v11 y v15. Suite en
`experiments/especializacion/regla39_suite_generalizacion.json`; ejecutable
`scripts/check_regla39_suite.py`:

```bash
venv\Scripts\python.exe scripts/check_regla39_suite.py --adapter experiments/especializacion/adapter-v15-stop --max-iterations 4
# o: make regla39-suite-check
```

Resultado `20270102T185231Z`: **NO_CUMPLE** — **3/4 pares** (Wilson 95 %
[0.3006, 0.9544]) y **7/8 pasos** ([0.5291, 0.9776]), PRELIMINAR (n<30).
Fallo en `suma` edit: el `edit` emitió `print('3 + 3')` y perdió ` = 6`
(esperado `3 + 3 = 6`); creación y terminación funcionaron. Evidencia
versionada: `experiments/especializacion/results/regla39-generalizacion-v15.json`;
no se oculta el negativo.

**Fix de arnés (2027-01-02, Regla 38)**: en `suma` edit el fallback difuso de
`edit` aceptó `print('2 + 2')` sobre `print('2 + 2 = 4')` (JW 0.9556) y perdió
` = 4`/` = 6`. `FUZZY_EDIT_THRESHOLD` pasó de 0.92 a 0.97 en
`lai_rust/src/tools.rs` (near-miss legítimo JW≈0.986 se conserva), con test
`edit_rejects_truncated_literal_fuzzy_match_regression_suma` demostrado
falla-antes (0.92→FAILED) / pasa-después (0.97→passed). Reevaluación de la
suite v15 con el arnés corregido (`20270102T195241Z`): **NO_CUMPLE** — 3/4
pares y 7/8 pasos (mismos Wilson 95 %, PRELIMINAR); `suma` edit ya no corrompe
el archivo, pero el modelo repite 4 veces el mismo `edit` inválido y no se
recupera de la pista. Evidencia:
`experiments/especializacion/results/regla39-generalizacion-v15-postfix.json`;
el negativo original se conserva.
