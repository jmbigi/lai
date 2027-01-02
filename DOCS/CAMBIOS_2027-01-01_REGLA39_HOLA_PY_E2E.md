# CAMBIOS 2027-01-01 — Regla 39: prueba E2E `hola.py` con modelo local entrenado y arnés de LAI

> Regla 10 (antes/después) · Regla 12 (evidencia local con denominador) ·
> Reglas 22/24/38/39 · Checklist `CHECKLIST_ENTREGA.md` §17.

## 1. Antes

- `DOCS/CAMBIOS_2027-01-01_REGLA39_CAPACIDAD_MINIMA_ARCHIVOS.md` §7 declaraba
  literalmente: *«La prueba de extremo a extremo (`hola.py`) queda como trabajo
  futuro»*. No existía ninguna ejecución reproducible de creación+edición de
  `hola.py` con un modelo entrenado por el proyecto.
- Evidencia previa negativa (§4 del mismo documento):
  - `gen_harness_v13`: 10/10 niveles **sin archivos** (media 2,0/100).
  - `adapter-local-20261229`: creó 2 archivos solo en nivel 1.
- Ningún dataset de entrenamiento contenía el caso canónico Regla 39
  (creación de `.py` con `print`):
  - `flywheel_v10_train.jsonl`: 174 muestras, edición pura sobre archivos existentes.
  - `create_transcripts_v6.jsonl`: 200, creación vía `read_file` fallido → `write_file`, 0 con `print` en `.py`.
  - `direct_v3_train.jsonl`: 540, 0 `py_print`.

## 2. Después

### 2.1 Artefactos nuevos (reproducibles)

| Artefacto | Propósito |
|---|---|
| `scripts/serve_local_adapter.py` | Servidor OpenAI-compatible loopback (127.0.0.1, Regla 4) que sirve base HF + adaptador PEFT fusionado con `apply_chat_template` (sin nube, Regla 0). |
| `scripts/check_regla39_hola.py` | Orquestador E2E: levanta servidor, crea workspace vacío, ejecuta `lai auto --no-native-tools` para (a) crear `hola.py` y verificar salida exacta `hola`, (b) editarlo y verificar que la salida cambió; escribe `regla39_result.json` (modelo, adaptador+sha256, arnés, fecha, intentos, veredicto); exit 0 solo si CUMPLE. On-demand (no va en `make check`: coste CPU, Reglas 14/15). |
| `experiments/especializacion/data/gen_flywheel_v11_create.py` | Generador determinista (sin RNG) del dataset de creación+edición. |
| `flywheel_v11_create_train.jsonl` (85) + `flywheel_v11_train.jsonl` (459) | 85 muestras nuevas de creación directa (64), canónica exacta Regla 39 (1), `read_file`→`write_file` (5) y edición post-creación (16); combinado = v10 (174) + create_transcripts_v6 (200) + 85 = 459. |
| `adapter-v14-create/` | Adaptador v14 (continuación desde v13, 1 época, lr 1e-4, warmup 10, seed 42) sobre el corpus mixto 459. |

### 2.2 Fix de robustez del parser (Regla 38)

- **Defecto**: `parse_tool_call_json` (`lai_rust/src/commands.rs`) solo
  aceptaba la clave `arguments`; el corpus propio del proyecto
  (`flywheel_v10_train.jsonl`, 174/174) usa `args`.
- **Fix**: alias `args` aceptado cuando `arguments` no existe
  (`let args_key = if val.get("arguments").is_some() { "arguments" } else { "args" };`).
- **Evidencia falla-antes/pasa-después**: test
  `accepts_args_alias_from_flywheel_corpus` (mod `bare_json_tests`) —
  **fallaba** antes del fix (`left: 0, right: 1`, exit 101) y **pasa** después
  (1 passed). `cargo fmt --check` y `cargo clippy --lib -D warnings` en verde.

### 2.3 Intentos E2E con adaptador v13 (ambos NO_CUMPLE)

| # | Tarea | Resultado | Modo de fallo |
|---|---|---|---|
| 1 | «Crea hola.py que imprima: hola» (canónica) | **NO_CUMPLE** (exit 1, `regla39_tmp_20270101T183412Z/`) | 4 iteraciones: el modelo emitió siempre `{"tool":"edit","arguments":{"path":"hello.py",…}}` (copió el ejemplo `hello.py` del prompt de sistema) → os error 2 (archivo inexistente) ×4; nunca `write_file`. |
| 2 | «Usa la herramienta write_file para crear un archivo hola.py con el contenido exacto: print('hola')» (guidance explícita) | **NO_CUMPLE** (exit 1, `regla39_tmp_20270102T023033Z/`) | Mismo modo de fallo: `edit` sobre `hello.py` con ruta absoluta alucinada, 4 iteraciones, «repeated call #4, skipping». |

**Diagnóstico (Regla 18 — oportunidad justa dada)**:

- Probes de capacidad contra el servidor v13:
  - sin ejemplo JSON en el prompt → forma equivocada `{"write_file":…,"edit":…}`;
  - **con ejemplo JSON exacto → emitió `{"tool":"write_file","arguments":{"path":"hola.py","content":"print('hola')"}}` correcto.**
- El prompt de `auto` (`build_text_agent_prompt`, Full/Lazy/BashOnly) **ya
  contiene** ejemplo `write_file` + regla «FIRST tool call MUST be write_file».
- Conclusión: el fallo no es del arnés ni del prompt; el corpus v10 solo
  contiene patrones de **edición** sobre archivos existentes, y ese patrón
  memorizado domina la generación. 2 intentos + guidance explícita = régimen
  donde el mecanismo aplica → reentrenamiento con datos de creación (v14).

### 2.4 Entrenamiento y verificación v14 (NO_CUMPLE — creación OK, fallo de terminación)

- Comando: `venv\Scripts\python.exe experiments/especializacion/train_lora.py --model models/qwen2.5-coder-0.5b-instruct --train experiments/especializacion/data/flywheel_v11_train.jsonl --val experiments/especializacion/data/flywheel_v10_val.jsonl --out experiments/especializacion/adapter-v14-create --resume-adapter experiments/especializacion/adapter-v13-flywheel --epochs 1 --lr 1e-4 --warmup-steps 10`
- [x] metrics.json: **58/58 steps, 1 época, train_loss 0.11053** (v13: 0.1645),
  **eval_loss 0.07714**, 459/459 muestras usadas, 0 truncadas, runtime
  2476.6 s (~41 min), pico RSS 2854.4 MB, params entrenables 8,798,208
  (1.75 %), `train_sha256=13d63609…`, `adapter_model.safetensors` 35 237 104
  bytes, exit 0.
- [x] Probe (prompt mínimo, sin ejemplo JSON): servidor v14 en
  `127.0.0.1:8080`, 1 request «Crea hola.py que imprima: hola» →
  `{"tool": "write_file", "args": {"path": "hola.py", "content": "print('hola')"}}`
  → **PROBE OK (emite `write_file`)**. Usa el alias `args` (fix §2.2).
- [x] E2E canónico v14 (`regla39_tmp_20270102T130321Z/`): **NO_CUMPLE** —
  creación correcta (`write_file` `hola.py` = `print('hola')`), pero acto seguido
  el modelo emite `edit` memorizado `print('hola')` → `print('Hola World')`
  (×2 iteraciones) y la salida final queda `Hola World`; nunca emite texto
  final tras el resultado OK de la tool.
- [x] Variante de generalización v14 (`regla39_tmp_20270102T130847Z/`):
  **NO_CUMPLE** — creó `saludo.py` correcto (`print('buenos dias')`), luego
  aplicó `edit` memorizado `buenos dias` → `hola mundo` → salida final
  `hola mundo`. (El registro de ese intento muestra «no existe hola.py»
  porque el script tenía `hola.py` hardcodeado; falso negativo del
  orquestador, corregido en §2.6.)
- [x] Diagnóstico final v14 (Regla 18/24): la **creación** quedó resuelta
  (canónica y variante, `write_file` correcto; generaliza nombre y mensaje).
  El fallo restante es de **terminación**: tras un resultado de tool OK el
  modelo no emite texto final y continúa con el patrón de edición memorizado
  del corpus. Además el arnés no tenía oráculo para «imprima: X»
  (`verify_exact_content` exige «exactly»), por lo que `has_verification`
  era `false` y el nudge empuja a seguir editando.

### 2.5 Dataset v15: enseñar terminación tras resultado OK de tool

- `experiments/especializacion/data/gen_flywheel_v15_stop.py` (determinista,
  sin RNG): 92 muestras nuevas con esquema `messages` (multi-turno, labels
  solo en turnos assistant): `user` tarea natural → `assistant` tool call JSON
  → `role: tool` con el resultado **exacto** del arnés
  (`Written to X.py (N chars)`, `Edited X.py: 1 reemplazo(s), 1 → 1 líneas`,
  `read_file` numerado) → `assistant` texto final corto en español (no JSON).
  Familias: 68 creación (4 phrasings × 16 nombres + 4 canónicas), 24 edición
  (directa y read→edit, 6 pares × 2 variantes).
- `flywheel_v15_stop_train.jsonl` (92) + `flywheel_v15_train.jsonl`
  (459 v11 + 92 = 551).
- Render verificado con el chat template real de Qwen2.5-coder-0.5b:
  rol `tool` → `<tool_response>\n…\n</tool_response>`; muestra canónica
  111 tokens (< 512).

### 2.6 Oráculo determinista de salida impresa + script generalizado

- `lai_rust/src/commands.rs`:
  - `print_output_expectation(task)` deriva `(archivo.py, salida)` de
    formulaciones inequívocas («que imprima: X», «que imprime: X», «para
    imprimir: X», «que muestre por pantalla: X», «con print del mensaje: X»)
    con un único `.py`; sin formulación o con varios `.py` devuelve `None`
    (nunca inventa).
  - `verify_print_output(cwd, task, edited_files)`: sin ejecutar código,
    exige que todas las llamadas `print(...)` del archivo sean literal de
    cadena simple igual a la salida esperada (al menos una); refuta
    `print('Hola World')` y salidas extra.
  - Integrado en `has_verification` (cierre del bucle sin nudge si la salida
    coincide) y en el gate final (`exact_content_ok` cae a `verify_print_output`
    cuando no hay expectativa exacta; `content_candidates` incluye el `.py`
    esperado si existe).
  - Test nuevo `print_output_gate_accepts_and_refutes_printed_literal`
    (verde: 1 passed). `cargo fmt --check` verde.
- `scripts/check_regla39_hola.py`: deriva archivo y salidas esperadas de
  `--task-create`/`--task-edit` (`derive_task_target`), ya no hardcodea
  `hola.py`/`hola`; registra `archivo` y `archivo_paso_a/b`.
- `lai_rust/src/main.rs`: port del subcomando legacy `lai version` (Tema 1) →
  `lai 0.1.0` (paridad con `version_cmd` de `lai.py`), test
  `parses_version_subcommand_like_the_legacy_cli`, stats docs regeneradas
  (`check_docs_stats.py --fix`: 44 subcomandos) y test
  `documented_counts_match_the_real_binary` verde.

### 2.7 Entrenamiento v15 y verificación final (CUMPLE)

- **Entrenamiento v15** (`adapter-v15-stop`, resume de `adapter-v14-create`,
  551 muestras, 1 época, lr 1e-4, warmup 10, seed 42): 69/69 steps,
  train_loss 0.09449, eval_loss 0.07289, 551/551 muestras usadas, 0 truncadas,
  runtime 3049.8 s (~50:49), `train_sha256=d1aa1627…`.
- **Causa raíz v14 y fix de arnés**: `verify_print_output` solo se evaluaba en
  la rama sin tool calls; tras un `write_file` correcto el modelo encadenaba un
  `edit` memorizado y rompía la salida. El arnés ahora comprueba
  `print_oracle_satisfied(&cwd, task, &session_edited)` tras el lote de tool
  calls (`commands.rs` ~4311) y cierra temprano con `TaskComplete` de éxito; el
  gate final sigue validando sintaxis y oráculo.
- **E2E canónico** (`regla39_tmp_20270102T161820Z/regla39_result.json`):
  adaptador sha256 `1d693a34…`; paso A «Crea hola.py que imprima: hola» →
  `hola` (46.5 s), paso B «Edita hola.py para que imprima: hola desde lai» →
  `hola desde lai` (48.8 s); **CUMPLE**, exit 0.
- **Variante de generalización** (`regla39_tmp_20270102T162046Z/regla39_result.json`):
  «Crea saludo.py que imprima: buenos dias» → `buenos dias`;
  «Edita saludo.py para que imprima: buenas tardes» → `buenas tardes`;
  **CUMPLE**, exit 0.
- **Límites**: n=2 (canónico + 1 variante), PRELIMINAR (Reglas 12/24); el
  script sigue on-demand (no en `make check`, coste CPU).

### 2.8 Suite held-out de generalización (NO_CUMPLE — 3/4 pares, 7/8 pasos)

- Preregistro: `DOCS/PREREGISTRO_REGLA39_GENERALIZACION_2027-01-02.md`
  (4 pares/8 pasos; nombres y mensajes ausentes del texto crudo de v11 y v15).
- Suite: `experiments/especializacion/regla39_suite_generalizacion.json`
  (`suma`, `despedida`, `mi_saludo`, `balance`); ejecutable
  `scripts/check_regla39_suite.py`; comando:
  `venv\Scripts\python.exe scripts/check_regla39_suite.py --adapter experiments/especializacion/adapter-v15-stop --max-iterations 4 --result-out experiments/especializacion/results/regla39-generalizacion-v15.json`.
- Resultado `20270102T185231Z` (exit 1): **NO_CUMPLE** — pares **3/4**
  (Wilson 95 % [0.3006, 0.9544]), pasos **7/8** ([0.5291, 0.9776]), `n<30`
  PRELIMINAR. Pasan `suma` create, los dos pasos de `despedida`, `mi_saludo`
  y `balance`; falla `suma` edit: `edit` recortó ` = 6` y dejó
  `print('3 + 3')` frente a la salida esperada `3 + 3 = 6`; el texto final
  afirmó la salida correcta y el gate determinista lo rechazó.
- Diagnóstico: fallo de generación del `new_string` al editar literales con
  `=`/espacios, no de creación ni de terminación. Resultado versionado:
  `experiments/especializacion/results/regla39-generalizacion-v15.json`;
  logs/workspaces en `regla39_tmp_20270102T185231Z/` (gitignored).

### 2.9 Defecto de arnés en el fallback difuso de `edit` (corregido, Regla 38)

- **Síntoma**: en `suma` edit (§2.8) el modelo emitió
  `old_string: print('2 + 2')` contra `print('2 + 2 = 4')`;
  `edit_file_tool_in` no encontró coincidencia literal ni por indentación y
  cayó a `fuzzy_span(..., 0.92)`, que aceptó la línea completa con Jaro-Winkler
  **0.9556** y sustituyó toda la línea por `print('3 + 3')`, perdiendo
  ` = 4` y ` = 6`, con respuesta `✓ Done`.
- **Fix**: `lai_rust/src/tools.rs` define `FUZZY_EDIT_THRESHOLD = 0.97` y lo usa
  en `edit_file_tool_in`; el near-miss legítimo de espacio (`valor  + 1` vs
  `valor + 1`, JW ≈ 0.986) sigue aceptándose; el recorte de literal (0.9556)
  se rechaza con error y pista `más parecido`/`líneas`, sin escribir.
- **Test anti-regresión (Regla 38)**:
  `edit_rejects_truncated_literal_fuzzy_match_regression_suma` (en
  `tools.rs`): archivo `print('2 + 2 = 4')`, old `print('2 + 2')` → error y
  archivo intacto; archivo `print('3 + 3 = 6')`, old `print('3 + 3')` → error
  e intacto. Demostración falla-antes/pasa-después ejecutada: con umbral
  temporal 0.92 el test **FAILED** (`unwrap_err() on Ok("Edited ...")`);
  restaurado 0.97 → **1 passed**. Tests relacionados
  (`edit_uses_fuzzy_fallback_for_a_near_miss`, `fuzzy_span_rejects_low_similarity`,
  `edit_failure_includes_the_closest_region`, `jaro_winkler_matches_known_values`)
  verdes; `cargo fmt --check` y `cargo clippy --lib -- -D warnings` verdes.
- **Reevaluación de la suite v15 con el arnés corregido** (`20270102T195241Z`,
  mismo suite sha256 `313bfd9d…`, adaptador `1d693a34…`, binario compilado con
  umbral 0.97 y `--lai` temporal): **NO_CUMPLE** — **3/4 pares** (Wilson 95 %
  [0.3006, 0.9544]) y **7/8 pasos** ([0.5291, 0.9776]), PRELIMINAR. El score no
  sube, pero cambia el modo de fallo: `suma` edit ya no corrompe el archivo
  (`print('3 + 3')`); el `edit` inválido (`old_string: print('2 + 2')`,
  `new_string: print('3 + 3')`) se rechaza 4 veces con pista de similitud 96 %
  y línea exacta, el archivo queda intacto con `'2 + 2 = 4'`, y `auto` sale con
  exit 1 («no se realizó ninguna edición»). El modelo repite el mismo `edit` y
  no se recupera del error; evidencia
  `experiments/especializacion/results/regla39-generalizacion-v15-postfix.json`
  y `regla39_tmp_20270102T195241Z/logs/suma_edit.log`. El negativo original se
  conserva. Siguiente palanca: dataset v16 de edición de literales exactos y
  recuperación tras error de `edit`, sin contaminar la suite held-out.

### 2.10 Plan v16: dataset de literales exactos (preregistrado, sin entrenar)

- Generador determinista `experiments/especializacion/data/gen_flywheel_v16_literals.py`:
  96 muestras `literal_edit_read` con `read_file → edit` de línea completa
  `print('expr')` (12 nombres × 8 pares aritméticos); salidas
  `flywheel_v16_literals_train.jsonl` (96, sha256 `DB4FF14B…`) y
  `flywheel_v16_train.jsonl` (647 = 551 base v15 + 96, sha256 `8F343077…`).
- Auditoría mecánica contra `regla39_suite_generalizacion.json` (sha256
  `313bfd9d…`): nuevas sin nombres/archivos `.py`/mensajes held-out; base y
  combinado sin archivos `.py` ni mensajes held-out (matiz: la base v15 contiene
  la palabra genérica «suma» en prompts legacy, no `suma.py`).
- Preregistro `DOCS/PREREGISTRO_REGLA39_V16_LITERALES_2027-01-02.md`
  (predicción 4/4 pares y 8/8 pasos; falsación cualquier fallo; evaluación
  fijada en la suite v15 + E2E sin olvido; una sola variable de datos, lr 1e-4,
  1 época, resume de `adapter-v15-stop`). Aún sin entrenamiento ni evaluación
  v16 al escribir esta nota.

## 3. Fuentes (Reglas 17/25)

| Fuente | Región | Tipo | Uso |
|---|---|---|---|
| DOI 10.1145/3843282.3844442 (EURECOM) | Francia | Peer-review | Evaluación de herramientas/edición de código por LLM |
| arXiv:2611.21407, arXiv:2612.30224 | Internacional | Preprint | Capacidades de generación/edición local |
| arXiv:2604.10842 | Ghana | Preprint | Contexto global (Regla 25) |
| arXiv:2611.10224 | EAU | Preprint | Contexto global (Regla 25) |
| DOI 10.1145/3832783.3834531 | Japón | Peer-review | Contexto global (Regla 25) |
| DOI 10.1007/s11265-026-02000-0 | Brasil | Peer-review | Contexto global (Regla 25) |
| hdl 10554/75060 (Javeriana) | Colombia | Repositorio académico | Contexto global (Regla 25) |
| arXiv:2612.41927 | India | Preprint | Contexto global (Regla 25) |

(Estas fuentes ya estaban citadas en
`CAMBIOS_2027-01-01_REGLA39_CAPACIDAD_MINIMA_ARCHIVOS.md`; aquí se conservan
para trazabilidad de la prueba E2E.)

## 4. Comandos de verificación (salidas reales)

```text
> cargo test --lib accepts_args_alias_from_flywheel_corpus   # ANTES del fix: FAILED (left: 0, right: 1)
> cargo test --lib accepts_args_alias_from_flywheel_corpus   # DESPUÉS: test result: ok. 1 passed
> cargo fmt --check                                          # exit 0
> cargo clippy --lib -- -D warnings                          # No issues found, exit 0
> venv\Scripts\python.exe scripts/check_regla39_hola.py --max-iterations 4
                                                             # v13 intento 1: veredicto NO_CUMPLE (exit 1)
> venv\Scripts\python.exe scripts/check_regla39_hola.py --task-create "Usa la herramienta write_file …" …
                                                             # v13 intento 2: veredicto NO_CUMPLE (exit 1)
> cargo test --lib print_oracle_early_close_regression_v14   # 1 passed
> cargo build --bin lai                                      # binario con cierre temprano
> venv\Scripts\python.exe scripts/check_regla39_hola.py --adapter experiments/especializacion/adapter-v15-stop --max-iterations 4
                                                             # v15 canónico: veredicto CUMPLE (exit 0)
> venv\Scripts\python.exe scripts/check_regla39_hola.py --adapter experiments/especializacion/adapter-v15-stop --max-iterations 4 --task-create 'Crea saludo.py que imprima: buenos dias' --task-edit 'Edita saludo.py para que imprima: buenas tardes'
                                                             # v15 variante: veredicto CUMPLE (exit 0)
```

## 5. Límites honestos (Reglas 12/24)

- Los intentos con v13 y v14 son **negativos** y se publican como tales: v13
  emitía `edit` sobre `hello.py` inexistente; v14 hacía `write_file` correcto
  y luego un `edit` memorizado a `Hola World`; v15 corrige con datos de
  terminación y cierre temprano determinista del arnés.
- La prueba canónica exacta (`print('hola')` → `hola`) está incluida como 1
  de 85 muestras de creación; la generalización se midió con la variante
  `saludo.py`/`buenos dias` → `buenas tardes`: **n=2 PRELIMINAR**
  (Reglas 12/24), no demuestra generalización abierta.
- Servidor local: shim Python + CPU fp32 (~6 tok/s); no hay GGUF/llama.cpp en
  el host (sin `convert_hf_to_gguf.py`); ninguna nube involucrada (Regla 0/4).
- El check E2E **no** va en `make check` (coste minutos CPU; Reglas 14/15):
  invocación on-demand vía `make regla39-check`.

## 6. Verificación anti-regresión (Regla 38)

- Test permanente `accepts_args_alias_from_flywheel_corpus` en el suite
  `cargo test --lib` (verificado falla-antes/pasa-después).
- El orquestador E2E queda como script reproducible documentado en el registro
  del modelo (criterio Regla 39: «prueba local reproducible documentada en el
  registro del modelo»).
- Test permanente `print_oracle_early_close_regression_v14`: acepta
  `print('hola')`, refuta `print('Hola World')` (regresión v14) y un archivo
  fuera de `session_edited`.
- El cierre temprano determinista de `cmd_auto` (`print_oracle_satisfied`) y el
  E2E canónico+variante quedan como verificación permanente
  (`scripts/check_regla39_hola.py`, `DOCS/MODELOS_LOCALES.md`).
