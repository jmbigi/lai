---
id: REQ-015
titulo: Entrenamiento LoRA/QLoRA en CPU con candle-rs
estado: Aprobado
prioridad: P1
version: 1.0
fecha_creacion: 2026-12-03
---

## Descripción

Implementar entrenamiento LoRA/QLoRA real en CPU usando `candle-rs` (feature `cpu`), sin dependencia de GPU. Entrenamiento experimental para desarrollo/test local.

## Criterios de aceptación

1. **Módulo `training.rs`** con:
   - `LoRATrainer { base_model_path, adapter_output, config, device }`
   - `LoRAConfig { rank, alpha, dropout, target_modules, learning_rate, epochs, batch_size, qlora }`
   - `train(dataset_path: &Path) -> Result<TrainingResult, String>`
   - `TrainingResult { adapter_path, training_loss, validation_metrics, duration_secs }`

2. **Carga de modelo base**:
   - Soporta GGUF (llama.cpp) y safetensors (HuggingFace)
   - Carga via `candle-transformers` + `tokenizers` + `safetensors`
   - Device: CPU (`candle-core` feature `cpu`)

3. **Inyección LoRA/QLoRA**:
   - Identifica módulos target (attention q/k/v/o, MLP gate/up/down)
   - Inyecta adaptadores LoRA (A @ B) con rank configurable
   - QLoRA: cuantiza pesos base a 4-bit NF4, adaptadores en FP16/BF16
   - Solo entrena parámetros LoRA (congelar base)

4. **Entrenamiento**:
   - Dataset JSONL `{prompt, completion}` o chat `messages[]`
   - AdamW + cosine decay + warmup
   - Gradient accumulation + gradient checkpointing
   - Logging de loss por step/epoch

5. **Guardado**:
   - Adaptador LoRA standalone (`.safetensors`) con metadata (rank, alpha, target_modules)
   - Checkpoint por epoch

6. **Subcomando CLI**:
   - `lai specialist train --base <model> --data <jsonl> --output <path> --rank 16 --alpha 32 --epochs 3 --qlora`

7. **Tests unitarios** (mín 10):
   - Configuración LoRA válida/inválida
   - Carga modelo base mock
   - Inyección LoRA en módulos target
   - Entrenamiento 1 epoch en modelo tiny (mock)
   - Guardado adaptador `.safetensors`
   - QLoRA: base cuantizada 4-bit
   - Gradient accumulation funciona
   - Checkpoint por epoch
   - CPU only (sin CUDA)
   - Serialización `TrainingResult`

## Trazabilidad

- **Arquitectura**: `DOCS/ARQUITECTURA_SLM_JERARQUICA.md` (sección Entrenamiento LoRA)
- **Plan**: `DOCS/PLAN_2026-12-03_SLM_JERARQUICO.md` (Fase 4)
- **Cambios**: `DOCS/CAMBIOS_2026-12-03_FASE4.md`
- **ADR**: `DOCS/decisions/ADR-0006-lora-qlora-cpu-training.md`
- **Código**: `lai_rust/src/training.rs`, `lai_rust/src/commands.rs`

## Evidencia de cumplimiento

- [x] Módulo creado y compila
- [x] Tests pasan (`cargo test training::`)
- [x] Subcomando `lai specialist train` funcional (delega a `llama-finetune`, falla explícito si falta)
- [x] `cargo fmt --check` OK
- [x] `cargo clippy --all-targets -- -D warnings` OK
- [x] `python scripts/check_metarules.py` OK