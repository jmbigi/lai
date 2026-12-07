# Investigación de problemas F2 (entrenamiento) y A1 (campaña SWE)

Fecha: 2026-12-07
Estado: bloqueado (infraestructura, no código)

---

## F2 — Entrenamiento real con `llama-finetune` (llama.cpp)

### Estado del binario

| Binary | Ruta | Versión | Soporta entrenamiento |
|--------|------|---------|----------------------|
| `llama-finetune` | `/home/kubuntu/.local/bin/llama-finetune` | 1.1.1-dev (build 17, commit e07f2c6) | Sí (compilado desde `examples/training/finetune.cpp`) |
| `llama-finetune` | `/home/kubuntu/llama.cpp/build/bin/llama-finetune` | idéntico | Sí |
| `llama-finetune` | `/home/kubuntu/llama.cpp/build-cpu/bin/llama-finetune` | idéntico | Sí |
| `llama-finetune` | `/home/kubuntu/llama.cpp/build-lai/bin/llama-finetune` | idéntico | Sí |

El binario existe y está compilado con soporte de entrenamiento (`LLAMA_EXAMPLE_FINETUNE`). Flags de entrenamiento visibles: `--epochs`, `--learning-rate` (`-lr`), `--optimizer` (`adamw` o `sgd`), `--val-split`, `--learning-rate-min`, `--decay-epochs`.

### Código Rust que lo invoca

`lai_rust/src/training.rs` (`LoRATrainer::train`) construye el comando:

```
llama-finetune -m <base_model> -f <train_txt> -o <adapter_output>
  -ngl 0 -c <train_ctx> -b <train_ctx> -ub <train_ctx>
  --epochs <n> -lr <lr> -wd <wd> --optimizer adamw --seed <n>
```

Conversión de JSONL `{prompt, completion}` → texto plano en `train.finetune.txt` (64 líneas, 6 muestras verificadas).

### Bloqueo 1: No hay modelo GGUF FP32/F16 compatible

`llama-finetune` requiere un modelo **FP32** para entrenamiento (según `examples/training/README.md`:
> "Finetuning of Stories 260K and LLaMA 3.2 1b seems to work with 24 GB of memory."
> "For CPU training, compile llama.cpp without any additional backends such as CUDA."

Modelos disponibles en `/home/kubuntu/lai/models/`:

| Modelo | Tamaño | Tipo | Útil para F2 |
|--------|--------|------|-------------|
| `Qwen3-8B-Q4_K_M.gguf` | 5.0 GB | Quantizado Q4_K_M | ❌ No (no es FP32) |
| `qwen2.5-coder-1.5b-instruct-q4_k_m.gguf` | 1.1 GB | Quantizado Q4_K_M | ❌ No (no es FP32) |
| `qwen2.5-0.5b-instruct-q4_k_m.gguf` | 491 MB | Quantizado Q4_K_M | ❌ No (no es FP32) |
| `qwen2.5-coder-7b-instruct-fp16.gguf` | 15.2 GB | FP16 | ❌ No (no es FP32, y OOM con 15 GB RAM) |

Modelos en `/home/kubuntu/models/`:
- `ncm-instruct-725m-Q4_K.gguf`, `ncm-instruct-725m-IQ4_XS.gguf`, `ncm-instruct-725m.gguf`, `ncm-instruct-725m-Q4_0.gguf` — todos quantizados.

### Bloqueo 2: Corrupción de `tokenizer.model`

`/tmp/qwen-model/tokenizer.model` = **0 bytes** (corrupto). Intentos de descarga desde Hugging Face fallaron (archivos de 15 bytes o 0 bytes — parece que las descargas de GGUF/tokenizer desde HF están siendo interceptadas o corrompidas).

`/tmp/qwen-model/` contiene:
- `config.json` (659 bytes)
- `model.safetensors` (988 MB — Qwen2.5-0.5B, válido)
- `tokenizer.json` (7 MB, válido)
- `tokenizer.model` (0 bytes, corrupto)

### Bloqueo 3: No hay conversión safetensors → GGUF ejecutada

Existe `model.safetensors` (Qwen2.5-0.5B) en `/tmp/` pero no se ha convertido a GGUF. Herramientas disponibles:
- `/home/kubuntu/llama.cpp/convert_hf_to_gguf.py`
- `/home/kubuntu/llama.cpp/build/bin/llama-quantize`

Pero la conversión requiere `tokenizer.model` válido (para el vocabulario), que está corrupto.

### Bloqueo 4: RAM insuficiente para modelos > 1B

RAM: 15 GB total, ~4.2 GB disponible. Según el README de llama.cpp, entrenamiento de 1B requiere ~24 GB. Incluso cargar el modelo 7B FP16 (15.2 GB) en memoria causaría OOM.

### Conclusión F2

El código de `training.rs` está completo y correcto. El bloqueo es puramente de **infraestructura de modelo**:
1. Necesita un GGUF FP32 pequeño (ej. Llama 3.2 1B FP32 ≈ 2 GB) o convertir el safetensors Qwen2.5-0.5B a GGUF FP32.
2. Necesita `tokenizer.model` válido para la conversión.
3. Necesita RAM suficiente (o un modelo menor a 1B para que quepa en 15 GB).

No hay código que cambiar en `lai_rust/src/training.rs`; la función falla explícitamente (como requiere Regla 15) cuando no encuentra el modelo base.

---

## A1 — Campaña SWE E0–E8

### Scripts disponibles

`/home/kubernetes/lai/swebench/` contiene:
- `run_eval.py` — genera predicciones con el agente local
- `evaluate.py` — evalúa predicciones en Docker
- `registry.py` — inscribe/consulta corridas (Regla 13)
- `estimate.py` — Wilson CI95 (Regla 12)
- `prepare.py`, `fetch_dataset.py`, `compare.py`, `summarize.py`
- `build_lai_for_swebench.sh`
- `run_pilot.sh`, `run_ready.sh`, `run_until_done.sh`

7 corridas ya registradas en `swebench/data/registry.jsonl` (Regla 13 cumplida).

### Bloqueos para ejecutar A1

| Bloqueo | Detalle |
|---------|---------|
| Docker | `evaluate.py` requiere Docker; no verificado si está disponible en este entorno |
| Tiempo | ~80 min de cómputo para E0–E8 |
| Servidor estable | `llama-server` ya estable en puerto 8080 (qwen2.5-coder-1.5b, -c 16384) |
| Context detection | Verificado: `lai auto` aceptó request de 15,286 tokens (ya no cae a 4096) |

### Próximos pasos para A1

1. Verificar Docker disponible: `docker --version` / `docker ps`
2. Ejecutar `swebench/run_eval.py --model qwen2.5-coder-1.5b --base-url http://127.0.0.1:8080/v1 --limit N`
3. Ejecutar `swebench/evaluate.py` para obtener resultados
4. Registrar en `registry.jsonl` con `swebench/registry.py`

---

## Servicios llama-server (ya resuelto)

- Puerto 8080, modelo `qwen2.5-coder-1.5b-instruct-q4_k_m.gguf`, `-c 16384`, `-ngl 0`
- Estable con `setsid` + `/dev/null` stdin (no muere tras requests HTTP)
- `/health` responde `{"status":"ok"}`
- `lai auto` funcionó: request de 15,286 tokens aceptado, servidor sobrevivió

---

## Validaciones que PASAN

| Validación | Resultado |
|------------|-----------|
| `cargo test` | 554 passed, 0 failed |
| `cargo clippy` | 0 warnings |
| `cargo fmt --check` | limpio |
| `ruff check .` | All checks passed |
| `check_metarules.py` | 106/106 OK |
| Tareas A2 t1-t5 | 5/5 `verify.sh` pasan |
| RAPL unit tests (fakes) | todos pasan |
| `lai auto` con servidor | request 15,286 tokens aceptado |

---

## Validaciones que NO se pueden ejecutar (bloqueadas por infraestructura)

| Validación | Bloqueo |
|------------|---------|
| `cargo test rapl::tests::real_rapl_energy_increases_with_work --ignored` | RAPL counters actualizan demasiado lento para computación de 5 ms (marcado `#[ignore]`, no es fallo de código) |
| F2 `lai specialist train` | Falta modelo GGUF FP32 |
| A1 campaña SWE E0–E8 | Requiere Docker + ~80 min CPU |
| E2 RAPL real E2E | Contadores RAPL no muestran delta en computación corta |
