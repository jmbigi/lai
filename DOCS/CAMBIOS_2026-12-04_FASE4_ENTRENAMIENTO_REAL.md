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
cargo test                                 # OK (346 tests)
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

## Riesgos / límites declarados

- **Requiere llama.cpp instalado** (`llama-finetune`, `llama-quantize`, `llama-server`).
  En este entorno no están instalados, por lo que el entrenamiento/validación
  reales no se ejecutaron aquí; el código falla de forma explícita y honesta.
- **Interfaz de `llama-finetune` versionada**: se usan los flags documentados en
  el manpage actual; se permite override por entorno.
- **Memoria en validación**: `memory_mb` usa un valor conservador; la medición
  energética real requeriría RAPL y está fuera de alcance.

---

## Fuentes consultadas (base de investigación, no memoria)

- `llama.cpp` `examples/training/README.md` (entrenamiento CPU, FP32, `llama-finetune`).
- `llama-finetune(1)` manpage (Debian, llama.cpp-examples 1.1.0): flags `-m`, `-f`,
  `-o`, `-c`, `-b`, `-ub`, `--epochs`, `-lr0`, `-wd`, `--optimizer`, `-ngl`.
- `llama.cpp/examples/training/finetune.cpp` (uso de `params.out_file`, `params.prompt`).
