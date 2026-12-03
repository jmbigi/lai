---
id: REQ-016
titulo: Cuantización AWQ/GPTQ post-entrenamiento
estado: Aprobado
prioridad: P1
version: 1.0
fecha_creacion: 2026-12-03
---

## Descripción

Implementar cuantización AWQ (Activation-aware Weight Quantization) y GPTQ post-entrenamiento para modelos LoRA/QLoRA y base, para despliegue eficiente en CPU/edge.

## Criterios de aceptación

1. **Módulo `quantization.rs`** con:
   - `Quantizer { method: QuantMethod, bits, group_size }`
   - `QuantMethod { AWQ, GPTQ }`
   - `quantize(model_path, calib_data_path, output_path) -> Result<QuantizationResult, String>`
   - `QuantizationResult { quantized_model_path, original_size_mb, quantized_size_mb, compression_ratio, perplexity_delta }`

2. **AWQ (Activation-aware Weight Quantization)**:
   - Calibración: forward pass en dataset representativo (128-512 samples)
   - Búsqueda de escala óptima por grupo (group_size=128 default)
   - Cuantización por canal/grupo con escala óptima
   - Solo pesos (activaciones en FP16 en inferencia)

3. **GPTQ (Gradient-based Post-Training Quantization)**:
   - Compresión Hessian-based layer-wise
   - Orden óptimo de cuantización (basado en sensibilidad)
   - Compensación de error por capa

4. **Formatos de salida**:
   - GGUF (compatible llama.cpp)
   - safetensors (para candle/transformers)
   - Metadata: bits, group_size, method, calibration_stats

5. **Subcomando CLI**:
   - `lai specialist quantize --model <path> --method AWQ --bits 4 --group-size 128 --calib <data.jsonl> --output <path>`

6. **Tests unitarios** (mín 8):
   - AWQ 4-bit compresión ratio ~3.5-4x
   - GPTQ 4-bit compresión ratio ~3.5-4x
   - Perplexity delta < 0.1 vs original
   - Metadata correcta en salida
   - GGUF válido para llama.cpp
   - Safetensors válido para candle
   - Calibración con dataset representativo
   - Error handling modelo incompatible

## Trazabilidad

- **Arquitectura**: `DOCS/ARQUITECTURA_SLM_JERARQUICA.md` (sección Cuantización)
- **Plan**: `DOCS/PLAN_2026-12-03_SLM_JERARQUICO.md` (Fase 4)
- **Cambios**: `DOCS/CAMBIOS_2026-12-03_FASE4.md`
- **ADR**: `DOCS/decisions/ADR-0006-lora-qlora-cpu-training.md`
- **Código**: `lai_rust/src/quantization.rs`, `lai_rust/src/commands.rs`

## Evidencia de cumplimiento

- [ ] Módulo creado y compila
- [ ] Tests pasan (`cargo test quantization::`)
- [ ] Subcomando `lai specialist quantize` funcional
- [ ] `cargo fmt --check` OK
- [ ] `cargo clippy --all-targets -- -D warnings` OK
- [ ] `python scripts/check_metarules.py` OK