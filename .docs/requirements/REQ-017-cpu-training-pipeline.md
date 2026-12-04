---
id: REQ-017
titulo: Pipeline CLI completo specialist train/quantize/validate en CPU
estado: Aprobado
prioridad: P1
version: 1.0
fecha_creacion: 2026-12-03
---

## Descripción

Integrar entrenamiento LoRA/QLoRA, cuantización y validación en pipeline CLI cohesivo `lai specialist`, actualizando `SpecialistRegistry` y `ModelProfile` con resultados reales.

## Criterios de aceptación

1. **Extensión `specialist.rs`** (pipeline real):
   - `train_specialist(config: SpecialistTrainConfig) -> Result<SpecialistProfile, String>`
   - `quantize_specialist(config: SpecialistQuantizeConfig) -> Result<QuantizationResult, String>`
   - `validate_specialist(adapter_path, base_model, task_classes) -> Result<ValidationReport, String>` (real, no mock)
   - Integra `LoRATrainer`, `Quantizer`, `MeasurementEngine`, `VerificationEngine`

2. **Configuraciones**:
   - `SpecialistTrainConfig { base_model, data_path, output_path, lora_config, qlora }`
   - `SpecialistQuantizeConfig { model_path, method, bits, group_size, calib_path, output_path }`

3. **Actualización `SpecialistRegistry`**:
   - Registra perfil con `adapter_path`, `base_model`, `quantization`, `specialist_for`, `validation_report` real
   - `validation_report` con métricas reales (accuracy, latency, memory)

4. **Actualización `ModelProfile`** (en `routing.rs`):
   - `specialist_for: Vec<TaskClass>` poblado desde registro
   - `validation_report` con métricas de entrenamiento
   - `measured: true` si validación pasó

4. **Subcomandos CLI** (`commands.rs`):
   - `lai specialist train --base <model> --data <jsonl> --output <path> --rank 16 --alpha 32 --epochs 3 --qlora --class CodeEdit`
   - `lai specialist quantize --model <path> --method AWQ --bits 4 --group-size 128 --calib <jsonl> --output <path>`
   - `lai specialist validate --adapter <path> --base <model> --class CodeEdit --n 10`
   - `lai specialist list --class CodeEdit`

5. **Tests de integración** (mín 8):
   - Pipeline completo: train -> quantize -> validate -> register
   - Registro en `SpecialistRegistry` con métricas reales
   - `ModelProfile` actualizado con `specialist_for` y `validation_report`
   - `lai specialist list` muestra especialistas por clase
   - Validación real usa `MeasurementEngine` + `VerificationEngine`
   - Cuantizado GGUF cargable en llama.cpp
   - Cuantizado safetensors cargable en candle
   - Pipeline reproducible (seed fijo)

## Trazabilidad

- **Arquitectura**: `DOCS/ARQUITECTURA_SLM_JERARQUICA.md` (sección Pipeline CPU)
- **Plan**: `DOCS/PLAN_2026-12-03_SLM_JERARQUICO.md` (Fase 4)
- **Cambios**: `DOCS/CAMBIOS_2026-12-03_FASE4.md`
- **ADR**: `DOCS/decisions/ADR-0006-lora-qlora-cpu-training.md`
- **Código**: `lai_rust/src/specialist.rs`, `lai_rust/src/commands.rs`, `lai_rust/src/training.rs`, `lai_rust/src/quantization.rs`

## Evidencia de cumplimiento

- [x] Pipeline completo funcional
- [x] Tests pasan (`cargo test specialist::`)
- [x] Subcomandos CLI funcionales
- [x] `cargo fmt --check` OK
- [x] `cargo clippy --all-targets -- -D warnings` OK
- [x] `python scripts/check_metarules.py` OK