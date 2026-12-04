# Documento de cambio: Fase 4 — Entrenamiento/cuantización/validación reales

**Fecha:** 2026-12-04
**Autor:** agente lai
**Regla 10:** registro Antes/Después con evidencia.
**Assisted-by:** Nemotron 3 Ultra (NVIDIA)

---

## Resumen

Se eliminan los stubs de la Fase 4 (REQ-015/016/017) y se implementa un pipeline
real sin resultados simulados:

- **Entrenamiento** → delegado a `llama-finetune` de llama.cpp (entrenador CPU
  oficial). Convierte el dataset JSONL a texto plano y solo registra las
  pérdidas que el binario imprime.
- **Cuantización** → `llama-quantize` (AWQ/GPTQ), ya real, ahora sin feature `ml`.
- **Validación** → `MeasurementEngine` contra un `llama-server` con el adaptador
  cargado (`--lora`). Mide éxito/latencia/tokens reales.
- Se elimina la feature `ml` y las dependencias `candle-*`/`rand` que no
  compilaban.

---

## Antes

| Componente | Problema |
|------------|----------|
| `training.rs` | `LoRATrainer::train` hacía `sleep(100ms)` y devolvía `training_loss: [1.0, 0.8, 0.6]` inventado; `adapter_path` sin generar archivo. |
| `specialist.rs` | `validate_specialist_real` devolvía `Err("no implementada")`; `train_specialist`/`quantize_specialist`/`full_pipeline` eran stubs o inexistentes. |
| `cmd_specialist` | `train`/`quantize`/`validate` solo imprimían parámetros; `list` decía "(stub) nenhum". |
| `Cargo.toml` | Feature `ml` con `candle-core/nn/transformers 0.11`; `cargo check --features ml` fallaba por API cambiada y conflicto `rand`. |
| `lib.rs` | `training`/`quantization` ocultos tras `feature = "ml"` inservible. |

---

## Después

| Archivo | Cambio |
|---------|--------|
| `training.rs` | `LoRATrainer::train` ejecuta `llama-finetune` (`-m -f -o -ngl 0 -c -b -ub --epochs -lr0 -wd --optimizer adamw --seed`), convierte JSONL `{prompt,completion}`/`messages[]` a texto, parsea pérdidas reales (`parse_losses`) o deja el vector vacío. Falla explícito si binario/modelo/datos faltan. `LAI_FINETUNE_BIN`/`LAI_FINETUNE_EXTRA_ARGS`. 8 tests. |
| `quantization.rs` | Sin feature `ml`; `Quantizer` AWQ/GPTQ vía `llama-quantize`. 4 tests. |
| `specialist.rs` | `train_specialist`, `quantize_specialist`, `validate_specialist_real` (MeasurementEngine + `llama-server --lora`), `full_pipeline`. CLI `list/register/validate/quantize/train/pipeline`. `SpecialistProfile.lora_config` para procedencia. 19 tests. |
| `Cargo.toml` | Eliminadas deps `candle-core/nn/transformers`, `tokenizers`, `safetensors`, `hf-hub`, `gguf`, `rand`, `rand_distr` y la feature `ml`. |
| `lib.rs` | `training`/`quantization` módulos incondicionales. |
| `ADR-0006` | Enmienda: decisión pasa de candle en proceso a delegación en llama.cpp (con justificación y fuentes). |
| `PLAN`, `REQ-015/016/017` | Entregables y evidencia actualizados. |

---

## Verificación ejecutada

```bash
cd lai_rust
cargo fmt --check                          # OK
cargo clippy --all-targets -- -D warnings  # OK (0 warnings)
cargo test                                 # OK (349 tests)
cd ..
python3 scripts/check_metarules.py         # OK (103 comprobaciones)
```

Prueba de comportamiento real (falla explícita, no simula):

```text
$ lai specialist train /nonexistent/model.gguf /tmp/a.gguf /nonexistent/train.jsonl --specialist-for CodeEdit
Error entrenando: Modelo base no encontrado: /nonexistent/model.gguf

$ lai specialist train ./model.gguf ./adapter.gguf ./train.jsonl --specialist-for CodeEdit
Error entrenando: No se pudo ejecutar 'llama-finetune': No such file or directory ... Instala llama.cpp y define LAI_FINETUNE_BIN si no está en PATH.
```

---

## Evidencia real ejecutada (2026-12-04, tras instalar llama.cpp localmente)

Entorno: Ubuntu 26.04, 16 CPU, RTX 3070 (8 GB), llama.cpp build 12578
(`llama-finetune` compilado desde fuente con `-DGGML_CUDA=OFF`), `llama-quantize`
y `llama-server` build 12567. Modelo: `Qwen2.5-0.5B-Instruct` (fp16 → F32 GGUF).

| Paso | Comando | Resultado real medido |
|------|---------|-----------------------|
| Entrenamiento CPU | `lai specialist train qwen05-f32.gguf qwen05-ft.gguf train.jsonl --epochs 1 --rank 8 --max-seq-length 512` (200 muestras) | ✅ generó `qwen05-ft.gguf` (2.53 GB); `llama-finetune` completó 1 epoch |
| Cuantización | `lai specialist quantize qwen05-ft.gguf qwen05-ft-q4.gguf awq --quant-type Q4_K_M` | ✅ `Q4_K_M`, ratio **5.14x** (2410 MB → 469 MB) en 6 s |
| Servidor | `llama-server -m qwen05-ft-q4.gguf --port 8080 -ngl 99 -c 4096` | ✅ `/health` = ok |
| Validación | `lai specialist validate abc qwen05-ft.gguf qwen05-f32.gguf --task-classes CodeEdit,General --n-runs 1` | ✅ accuracy 1.00, latencia real ~1202 ms/1203 ms, `samples=1` |
| Medición | `lai measure qwen3-8b CodeEdit --n-runs 1` | ✅ 18 prompt / 494 completion tokens, 1173 ms, éxito 100 %, perfil actualizado |
| **Pipeline completo** | `lai specialist pipeline qwen05-f32.gguf train.jsonl qwen05-pipe2.gguf qwen05-pipe2-q4.gguf --epochs 1 --rank 8 --max-seq-length 512 --quant-type Q4_K_M --specialist-for CodeEdit` | ✅ train → quantize (5.14x) → **auto-arranca `llama-server`** → validate `passed=true, acc=1.00, latency≈1246 ms, samples=3` → servidor detenido; registro persistido en `specialist_registry.json` |

Bugs reales encontrados y corregidos al ejecutar de verdad:

1. `llama-finetune` usa `-lr` (no `-lr0`). Corregido en `training.rs`.
2. `llama-finetune` exige `-c == -b == -ub` (si no, `GGML_ASSERT` en el grafo).
   Se añadió `--max-seq-length` y se igualan los tres; por defecto 512.
3. `llama-quantize` usa tipo GGUF posicional (`Q4_K_M`), no `--awq/--gptq`.
   `quantization.rs` reescrito; nuevo `--quant-type`.
4. Registro rechazaba la etiqueta `LoRA` (solo aceptaba `QLoRA`). Añadido.
5. `validate_specialist_real` hacía `ModelRegistry::new(vec![]).unwrap()` → panic.
   Ahora construye el registro con el perfil del especialista y propaga error.
6. `ModelProfile` sintético usaba id `synthetic-default`, por lo que
   `lai measure <model>` no encontraba el perfil. Ahora usa el nombre pedido.

---

## Riesgos / límites declarados

- **Requiere llama.cpp instalado** (`llama-finetune`, `llama-quantize`, `llama-server`).
  En este entorno se compiló `llama-finetune` desde fuente y se usaron los binarios
  precompilados para quantize/server; las rutas se configuran con
  `LAI_FINETUNE_BIN`, `LAI_QUANTIZE_BIN`, `LAI_IMATRIX_BIN`, `LAI_LLAMA_ENDPOINT`.
- **Entrenamiento CPU limitado**: FP32 y modelos pequeños; `llama-finetune` está
  marcado como WIP por upstream. El resultado se reporta como generado, no como
  "mejora de calidad" (no se afirma superioridad sin evaluación pareada).
- **Interfaz de `llama-finetune` versionada**: se usan los flags del build actual;
  se permite override por entorno.
- **Memoria en validación**: `memory_mb` se reporta como 0 (no medido), no como un
  valor inventado; la medición energética real requeriría RAPL y está fuera de alcance.

---

## Fuentes consultadas (base de investigación, no memoria)

- `llama.cpp` `examples/training/README.md` (entrenamiento CPU, FP32, `llama-finetune`).
- `llama-finetune(1)` manpage (Debian, llama.cpp-examples 1.1.0): flags `-m`, `-f`,
  `-o`, `-c`, `-b`, `-ub`, `--epochs`, `-lr0`, `-wd`, `--optimizer`, `-ngl`.
- `llama.cpp/examples/training/finetune.cpp` (uso de `params.out_file`, `params.prompt`).
