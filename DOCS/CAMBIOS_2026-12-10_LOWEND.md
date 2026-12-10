# Cambios 2026-12-10 — portabilidad Windows, fallback de herramientas y LoRA local

Registro antes/después (Regla 10) de la sesión de revisión, reparación,
instalación y entrenamiento en un equipo de gama baja. Todas las cifras son
medidas en este equipo; no se presentan cifras externas como resultados de lai
(Regla 11).

## Entorno medido

| Elemento | Valor |
|---|---|
| Equipo | LAPTOP-VN949MV1, Windows 11 10.0.26100 |
| CPU | Intel Core i7-10510U, 4 núcleos / 8 hilos, 1.8–2.3 GHz |
| RAM | 16 GB |
| GPU | Intel UHD Graphics (sin CUDA) |
| Disco libre | ~196 GB |
| Python de entrenamiento | 3.12.7 en `venv/` (ignorado por git) |
| PyTorch | 2.15.0+cpu |
| Modelo base | `Qwen/Qwen2.5-Coder-0.5B-Instruct`, pesos abiertos |
| Modelo local | `models/qwen2.5-coder-0.5b-instruct` |

## 1. Portabilidad Windows del crate Rust

### Antes

`cargo test --lib` no compilaba en Windows: `libseccomp 0.3.0` importa
`std::os::unix`, y varias dependencias Linux (`landlock`, `seccomp`, `nix`)
estaban en la tabla común de `Cargo.toml`. Además, el motor de cambios fallaba
al hacer rollback en Windows (`os error 32`) porque SQLite mantenía abierto
`.lai/checkpoints.db`, y varios tests y contratos usaban `sh`, `SIGALRM` o
rutas `/tmp`.

### Después

- `Cargo.toml`: `landlock`, `seccomp`, `libseccomp` y `nix` pasan a
  `[target.'cfg(target_os = "linux")'.dependencies]`; `winapi` (feature
  `userenv`) queda para Windows. Las dependencias comunes (`axum`, `http`,
  `tower`, `difference`, …) siguen en la tabla común.
- `lib.rs`: `pub mod landlock;` solo en Linux.
- `sandbox_crossplatform.rs`: `CreateAppContainerProfile` se importa desde
  `winapi::um::userenv`; se elimina la constante inexistente
  `APP_CONTAINER_PROFILE_FLAG_NONE`.
- `change_engine.rs`: el rollback ya no borra `.lai`, `.git` ni el directorio
  de checkpoints.
- `contract.rs`: sin `SIGALRM` usa `sys.settrace` + deadline; `cmd /C` en
  Windows y `sh -c` en Unix; localiza `.venv/Scripts/python.exe` y
  `venv/Scripts/python.exe`.
- `verify_clean.rs`: shell portable y tests con helpers (`shell_true`,
  `shell_exit`, `shell_read_file`, `shell_sleep`); comparación de líneas
  normaliza CRLF.
- Tests Linux-only gateados: RAPL, sandbox bwrap y el test de `current_dir` de
  verificadores externos.

### Evidencia

| Comprobación | Antes | Después |
|---|---|---|
| `cargo check` en Windows | fallaba en `libseccomp` | OK |
| `cargo test --lib` en Windows | no compilaba | **678 passed, 0 failed, 9 ignored** |
| Rollback con SQLite abierto | `os error 32` | OK |

El conteo de 678 es el de Windows; en Linux se mantienen los tests adicionales
que dependen de seccomp/bwrap. No se eliminó ningún test: se gateó por sistema
operativo.

## 2. Fallback de tool calling por texto (opt-in)

### Antes

El commit `6deb0b3` añadió `supports_native_tools` y
`chat_with_text_tools_max_tokens`, pero **nadie los llamaba**: el bucle `auto`
siempre enviaba `tools` nativas. Un modelo como `deepseek-coder-v2:16b` fallaba
con `does not support tools` y el soporte quedaba como código muerto.

### Después

- `lai --no-native-tools …` o `LAI_NATIVE_TOOLS=0` desactivan el envío de
  `tools` y usan el catálogo de texto + parsers existentes
  (`<tool_call>`, JSON, XML).
- Por defecto **no cambia nada**: las tools nativas siguen activas.
- `chat_with_text_tools_max_tokens` no duplica el catálogo si el system prompt
  ya contiene `Available tools:`.
- Test unitario: `native_tools_can_be_disabled_for_text_fallback`.

El fallback es menos fiable que las tools nativas; por eso es opt-in y no se
declara una mejora de calidad sin medirla (Regla 18).

## 3. Entrenamiento LoRA real en CPU

### Antes

El pipeline de `experiments/especializacion/` dependía de `llama-finetune`, que
hace *full fine-tune* y no produce un adaptador LoRA (ADR-0011). En esta
máquina `llama-finetune` ni siquiera estaba en `PATH`, y compilar llama.cpp no
era viable (`cl.exe` ausente). El pendiente R5 (QLoRA 4–8 GB) estaba bloqueado
por esa dependencia.

### Después

Se instaló una pila local y abierta (sin API keys ni cloud):

```powershell
py -3.12 -m venv venv
.\venv\Scripts\python.exe -m pip install --upgrade pip
.\venv\Scripts\python.exe -m pip install `
  --extra-index-url https://download.pytorch.org/whl/cpu `
  -r experiments/especializacion/requirements-train.txt
hf.exe download Qwen/Qwen2.5-Coder-0.5B-Instruct `
  --local-dir models/qwen2.5-coder-0.5b-instruct
```

Entrenamiento real (no simulado):

```powershell
.\venv\Scripts\python.exe experiments/especializacion/train_lora.py `
  --epochs 3 --out experiments/especializacion/adapter-lora-r16
```

| Métrica | Valor medido |
|---|---|
| Dataset | 20 ejemplos, SHA-256 `5d0a802eaa97f47a5e480634500ad53792b270f5d45f2870cca19f724dd6637c` |
| Modelo base | SHA-256 `f9523886352217ded3aeeef552b381af79d568c6d49a4b9e423288cea56b0a44` |
| LoRA | r=16, alpha=32, dropout=0.05, 7 módulos |
| Parámetros entrenables | 8,798,208 / 502,830,976 (1.7497 %) |
| Batch efectivo | 8 (batch 1 × grad accum 8) |
| Contexto | 512 tokens |
| Optimizador | AdamW, cosine, lr 2e-4, warmup 1 |
| Seed / hilos | 42 / 8 |
| Pasos | 9 (3 épocas × 20 ejemplos) |
| Runtime | **523.33 s (8 min 43 s)** |
| Pérdida final | **0.2014** (paso 9: 0.1442) |
| RSS pico | **2,900.1 MB** |
| Salida | `experiments/especializacion/adapter-lora-r16/` |

Artefactos: `adapter_model.safetensors`, `adapter_config.json`, tokenizer y
`metrics.json`. El adaptador es separado del modelo base, como exige ADR-0011.
No se usó QLoRA/4-bit en esta corrida: es LoRA FP32 en CPU. QLoRA queda como
siguiente experimento, no como afirmación de esta sesión.

## 4. Evaluación antes/después

Pre-registro congelado en `DOCS/PREREGISTRO_LORA_2026-12-10.md` (Regla 18):
12 tareas heldout disjuntas del entrenamiento, contrato visible y casos ocultos,
más 100 preguntas de control para olvido. La etiqueta es **PRELIMINAR** por
`n=12`; se publica tasa, IC95 % de Wilson y McNemar exacto, nunca solo el
porcentaje (Regla 12).

### Resultados medidos

| | Base | LoRA r=16 | Δ |
|---|---|---|---|
| **Contrato visible (12 tareas)** | 11/12 (91.7 %) | **9/12 (75.0 %)** | **−2** |
| **Casos ocultos (12 tareas)** | 11/12 (91.7 %) | **10/12 (83.3 %)** | **−1** |
| Wilson 95 % (visible) | [64.6 %, 98.5 %] | [46.8 %, 91.1 %] | — |
| Wilson 95 % (ocultos) | [64.6 %, 98.5 %] | [55.2 %, 95.3 %] | — |
| **Control olvido (100 items)** | 27/100 (27.0 %) | **28/100 (28.0 %)** | +1 pp |
| Wilson 95 % (control) | [20.1 %, 37.5 %] | [20.1 %, 37.5 %] | — |
| McNemar visible (exacto) | — | — | **p = 0.5** |
| McNemar ocultos (exacto) | — | — | **p = 1.0** |
| McNemar control (exacto) | — | — | **p = 1.0** |

**Tareas perdidas por LoRA:**
- `caesar`: contrato visible falla (base pasa)
- `is_anagram`: contrato visible falla (base pasa)
- `title_case`: casos ocultos fallan (base pasa)

**Conclusión (Regla 18 — falsación honesta):** La hipótesis H1 (adaptador > base,
≥ +2 tareas) es **FALSIFICADA**. El adaptador LoRA **no mejora** sobre el modelo
base; hay regresión neta en 2 tareas visibles y 1 oculta. El control de olvido no
muestra diferencia significativa (delta +1 pp, McNemar p=1.0). No hay evidencia
de ventaja. Etiqueta **PRELIMINAR** (n=12). Se publica la tasa, Wilson y
McNemar exacto; no se reporta solo el porcentaje.

Artefactos:
- `experiments/especializacion/heldout/lora-base.json`
- `experiments/especializacion/heldout/lora-r16.json` (incluye `comparison`)
- `experiments/especializacion/results/training-lora-r16.json`

## Cómo reproducir

```powershell
# Tests Rust en Windows
cd lai_rust
cargo test --lib

# Entrenamiento (requiere venv y modelo descargado)
.\venv\Scripts\python.exe experiments/especializacion/train_lora.py `
  --epochs 3 --out experiments/especializacion/adapter-lora-r16

# Evaluación base y adaptador
.\venv\Scripts\python.exe experiments/especializacion/eval_lora.py `
  --label base --out experiments/especializacion/heldout/lora-base.json
.\venv\Scripts\python.exe experiments/especializacion/eval_lora.py `
  --label lora-r16 --adapter experiments/especializacion/adapter-lora-r16 `
  --compare-to experiments/especializacion/heldout/lora-base.json `
  --out experiments/especializacion/heldout/lora-r16.json
```

## Limitaciones

- Los 678 tests son la suite de Windows; Linux conserva sus tests adicionales.
- El dataset tiene 20 ejemplos y la evaluación 12 tareas: cualquier conclusión
  es PRELIMINAR y no se extrapola a SWE-bench ni a capacidad general.
- El entrenamiento es LoRA FP32, no QLoRA 4-bit; el consumo de 2.9 GB de RSS
  entra en 16 GB, pero no demuestra el protocolo QLoRA de REQ-053.
- El fallback de texto no tiene todavía una medición de calidad frente a tools
  nativas; se añadió como compatibilidad opt-in.
- No se declara que el adaptador “mejora” el modelo hasta ver los resultados
  de la sección 4.

## Reglas aplicadas

- **Regla 0**: PyTorch/PEFT y pesos abiertos; sin API keys ni cloud.
- **Regla 10**: este documento antes/después.
- **Regla 11**: hardware y cifras locales, sin presentar cifras externas.
- **Regla 12**: evaluación con denominador, Wilson y McNemar; `n=12` es
  PRELIMINAR.
- **Regla 14**: el fallback no envía tools nativas y evita duplicar el catálogo.
- **Regla 15**: se añadió un test que puede fallar; no se silenció ninguno.
- **Regla 16**: cada cambio responde a un fallo reproducible (compilación,
  rollback, tools no soportadas, entrenador ausente).
- **Regla 17**: LoRA (arXiv:2106.09685), QLoRA (arXiv:2305.14314), PEFT y
  documentación oficial de Ollama.
- **Regla 18**: pre-registro antes de entrenar/evaluar y falsación honesta.

## Archivos

- `lai_rust/Cargo.toml`, `lai_rust/Cargo.lock`
- `lai_rust/src/{lib,llm,main,commands,change_engine,contract,verify_clean}.rs`
- `lai_rust/src/{sandbox,sandbox_crossplatform,external_verifiers}.rs`
- `lai_rust/src/benchmark/rapl.rs`
- `experiments/especializacion/train_lora.py`
- `experiments/especializacion/eval_lora.py`
- `experiments/especializacion/requirements-train.txt`
- `DOCS/PREREGISTRO_LORA_2026-12-10.md`
- `DOCS/CAMBIOS_2026-12-10_LOWEND.md`
