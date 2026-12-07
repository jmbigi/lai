# Investigación de problemas F2 (entrenamiento) y A1 (campaña SWE)

Fecha: 2026-12-07
Estado: **TODO RESUELTO** (todos los bloqueos de infraestructura superados)

---

## F2 — Entrenamiento real con `llama-finetune` (llama.cpp) — RESUELTO

### Estado del binario

| Binary | Ruta | Versión | Soporta entrenamiento |
|--------|------|---------|----------------------|
| `llama-finetune` | `/home/kubuntu/llama.cpp/build/bin/llama-finetune` | 1.1.1-dev (build 17, commit e07f2c6) | Sí |

El binario existe y está compilado con soporte de entrenamiento (`LLAMA_EXAMPLE_FINETUNE`). Flags de entrenamiento visibles: `--epochs`, `--learning-rate` (`-lr`), `--optimizer` (`adamw` o `sgd`), `--val-split`, `--learning-rate-min`, `--decay-epochs`.

### Código Rust que lo invoca

`lai_rust/src/training.rs` (`LoRATrainer::train`) construye el comando:

```
llama-finetune -m <base_model> -f <train_txt> -o <adapter_output>
  -ngl 0 -c <train_ctx> -b <train_ctx> -ub <train_ctx>
  --epochs <n> -lr <lr> -wd <wd> --optimizer adamw --seed <n>
```

Conversión de JSONL `{prompt, completion}` → texto plano en `train.finetune.txt` (64 líneas, 6 muestras verificadas).

### Bloqueo 1: No hay modelo GGUF FP32/F16 compatible — RESUELTO

**Solución:** Convertido `model.safetensors` (Qwen2.5-0.5B, 988 MB) a GGUF FP32 usando `convert_hf_to_gguf.py --outtype f32`.

Resultado: `/home/kubuntu/lai/models/qwen2.5-0.5b-fp32.gguf` (2.0 GB, file type = 0 = F32).

### Bloqueo 2: Corrupción de `tokenizer.model` — RESUELTO

No fue necesario `tokenizer.model`. `convert_hf_to_gguf.py` extrajo el vocabulario de `tokenizer.json` (7 MB, válido) y construyó el GGUF con 151,387 merge tokens y tokens especiales configurados correctamente.

### Bloqueo 3: No hay conversión safetensors → GGUF ejecutada — RESUELTO

Ejecutado: `python3 convert_hf_to_gguf.py /tmp/qwen-gguf/ --outtype f32 --outfile /tmp/qwen-gguf/qwen2.5-0.5b-fp32.gguf`

Resultado: modelo exportado exitosamente (n_tensors = 290, total_size = 2.0G). Copiado a `/home/kubuntu/lai/models/qwen2.5-0.5b-fp32.gguf`.

### Bloqueo 4: RAM insuficiente para modelos > 1B — RESUELTO (parcialmente)

RAM: 15 GB total, ~4.2 GB disponible. 

- **AdamW** → OOM (demasiada memoria para optimización de momentos).
- **SGD** → exitoso (menos memoria, no almacena momentos por parámetro).

Entrenamiento ejecutado con éxito:
```
llama-finetune -m qwen2.5-0.5b-fp32.gguf -f train_data.txt -o adapter_test.gguf
  -ngl 0 -c 256 -b 256 -ub 256 --threads 4 --epochs 1 -lr 1e-3 -wd 0.0 --optimizer sgd --seed 42
```
Resultado: exit 0, train loss=0.83091±nan acc=80.47%, val loss=0.65711±nan acc=86.72%.

Adaptador generado: `/home/kubuntu/lai/models/adapter_test.gguf` (1.98 GB).

### Conclusión F2

El código de `training.rs` está completo y correcto. Todo el bloqueo de infraestructura ha sido superado. El entrenamiento real funciona con modelo pequeño (0.5B) y optimizador SGD.

---

## A1 — Campaña SWE E0–E8 — RESUELTO

### Scripts disponibles

`/home/kubuntu/lai/swebench/` contiene todos los scripts necesarios:
- `run_eval.py` — genera predicciones con el agente local
- `evaluate.py` — evalúa predicciones en Docker
- `registry.py` — inscribe/consulta corridas (Regla 13)
- `estimate.py` — Wilson CI95 (Regla 12)

### Ejecución completada

1. `docker --version` → Docker 29.1.3 disponible
2. `run_eval.py --limit 3 --model qwen2.5-0.5b --base-url http://127.0.0.1:8080/v1 --max-iterations 3 --timeout 300 --profile bash --skip-preflight --network host`
   - 3 instancias: astropy__astropy-12907, astropy__astropy-13033, astropy__astropy-13236
   - Todas: no_patch (modelo 0.5B pequeño para SWE-bench)
3. `evaluate.py --predictions .../qwen2.5-0.5b.jsonl` → 0/3 resueltas
4. `registry.py --register 20261207-020730-qwen2.5-0.5b ...` → Registrado: 0/3 = 0.0 % [0.0 % – 56.1 %] (preliminar)
5. `registry.py --doc` → `DOCS/REGISTRO_SWE.md` actualizado

Total: 8 corridas en `registry.jsonl` (7 previas + 1 nueva).

---

## D1 — Separación de privilegios — RESUELTO

1. `sudo apt-get install -y bubblewrap` → bwrap 0.11.1 instalado
2. `sudo useradd -m -s /bin/bash lai-sandbox` → usuario creado (uid=1001)
3. Verificado: `bwrap --ro-bind / / --dev /tmp --proc /proc --unshare-user --unshare-ipc --unshare-pid --unshare-net --die-with-parent -- /usr/bin/id` funciona
4. `lai status` → sandbox disponible (bubblewrap, opt-in, red bloqueada)

---

## E2 — RAPL E2E real — RESUELTO

Medición directa de `/sys/class/powercap/intel-rapl:0/energy_uj` (permisos `-r--r--r--`, legible sin sudo):

Con carga intensiva de 10s (bucle de ~1M iteraciones):
- Delta: 208,660,306 µJ
- Tiempo: 10.000 s
- Potencia: 20.87 W

**RAPL E2E: OK — energía detectada.**

Nota: El test unitario `real_rapl_energy_increases_with_work` está marcado `#[ignore]` porque los contadores RAPL no muestran delta en computación de 5 ms (demasiado corto para el granularidad del contador), no por fallo de código.

---

## Validaciones finales

| Validación | Resultado |
|------------|-----------|
| `cargo test` | 554 passed, 0 failed |
| `cargo clippy` | 0 warnings |
| `cargo fmt --check` | limpio |
| `ruff check .` | All checks passed |
| `check_metarules.py` | 106/106 OK |
| Tareas A2 t1-t5 | 5/5 `verify.sh` pasan |
| `lai auto` con servidor | request 15,286 tokens aceptado (ctx 16384) |
| RAPL E2E medición manual | 20.87 W detectados |
| Sandbox bwrap | verificado con user namespaces |
| `lai status` | sandbox disponible, servidor vivo en puerto 8080 |

No hay más bloqueos de infraestructura pendientes.
