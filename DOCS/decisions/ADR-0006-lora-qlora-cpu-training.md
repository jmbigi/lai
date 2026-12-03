# ADR-0006: Entrenamiento LoRA/QLoRA y cuantización en CPU (Fase 4)

**Estado:** Aceptado
**Fecha:** 2026-12-03
**Relacionado:** REQ-015, REQ-016, REQ-017, ADR-0005

---

## Contexto

La Fase 3 implementó registro de especialistas con validador mock. Para producción real se necesita:

1. **Entrenamiento LoRA/QLoRA real** en CPU (experimental, sin GPU)
2. **Cuantización AWQ/GPTQ** post-entrenamiento
3. **Pipeline CLI** completo `lai specialist train/quantize/validate`
4. **Validador real** usando `MeasurementEngine` + `VerificationEngine`

---

## Opciones consideradas

### Opción A: Entrenamiento con PyTorch + `python` subprocess
- **Ventaja**: Ecosistema maduro, LoRA/QLoRA probados, cuantización AWQ/GPTQ disponibles
- **Desventaja**: Requiere Python + PyTorch + CUDA (o CPU muy lento); rompe "solo Rust"; dependencia pesada

### Opción B: `candle-rs` (Rust nativo, CPU only)
- **Ventaja**: Pure Rust, sin dependencias Python, integra con `lai` nativamente, `candle-transformers` soporta LoRA/QLoRA
- **Desventaja**: Menos maduro que PyTorch; CPU only = 10-100x más lento; menos modelos soportados

### Opción C: `llama.cpp` LoRA training (reciente, experimental)
- **Ventaja**: Integrado con llama.cpp, GGUF nativo, CPU optimizado
- **Desventaja**: Muy reciente, API inestable, solo LoRA (no QLoRA nativo aún)

### Opción D: Híbrido - `candle-rs` para entrenamiento + `llama.cpp` para cuantización/inferencia
- **Ventaja**: Lo mejor de ambos; entrenamiento en candle, cuantización GGUF via llama.cpp
- **Desventaja**: Complejidad de integración; dos toolchains

---

## Decisión

**Opción B + D híbrida**: `candle-rs` (feature `cpu`) para entrenamiento LoRA/QLoRA + exportación a safetensors/GGUF + `llama.cpp` para cuantización AWQ/GPTQ e inferencia.

### Detalles de implementación

| Componente | Tecnología | Detalles |
|------------|------------|----------|
| **Entrenamiento** | `candle-rs` (feature `cpu`) | `candle-core`, `candle-nn`, `candle-transformers`, `tokenizers`, `safetensors`, `hf-hub` |
| **LoRA/QLoRA** | Inyección manual en `candle-nn` | Rank configurable, target_modules (attn q/k/v/o, MLP), alpha, dropout |
| **QLoRA** | Base 4-bit NF4 + adaptadores FP16 | `candle-nn` quantization utils + LoRA injection |
| **Dataset** | JSONL `{prompt, completion}` o chat | `tokenizers` para encoding, padding, truncation |
| **Optimizador** | AdamW + cosine decay + warmup | Gradient accumulation, gradient checkpointing |
| **Exportación** | Adaptador `.safetensors` + metadata | Solo pesos LoRA (A, B matrices) |
| **Cuantización** | `llama.cpp` (AWQ/GPTQ) + `candle` export | GGUF 4-bit/8-bit para llama.cpp; safetensors para candle |
| **Validación** | `MeasurementEngine` + `VerificationEngine` | Accuracy, latency, memory, perplexity |

### Pipeline CLI `lai specialist`

| Subcomando | Función |
|------------|---------|
| `train` | LoRA/QLoRA en CPU, guarda adapter `.safetensors` |
| `quantize` | AWQ/GPTQ via llama.cpp, exporta GGUF/safetensors |
| `validate` | Benchmark real con `MeasurementEngine` + `VerificationEngine` |
| `list` | Especialistas registrados por clase |

---

## Consecuencias

### Positivas
- **Pure Rust**: Sin Python/PyTorch/CUDA; integra nativamente en `lai`
- **CPU only**: Funciona en cualquier máquina (incluso sin GPU)
- **Integración nativa**: `SpecialistRegistry`, `ModelProfile`, `MeasurementEngine` usan resultados reales
- **Estándares abiertos**: safetensors, GGUF, GGML compatibles
- **Experimental honesto**: Documentado como CPU-only, 10-100x más lento que GPU

### Negativas / Costes
- **Rendimiento**: 10-100x más lento que GPU; solo viable para modelos ≤ 7B en CPU
- **Madurez**: `candle-rs` LoRA/QLoRA menos probado que PyTorch; bugs posibles
- **Memoria**: Gradient checkpointing + accumulation necesarios para > 3B en 16GB RAM
- **Modelos soportados**: Limitados a arquitecturas en `candle-transformers` (Llama, Qwen, Mistral, etc.)

### Riesgos
- **OOM en CPU**: Modelos > 7B pueden fallar; mitigación: gradient checkpointing + batch_size=1
- **Convergencia**: Learning rate/rank mal elegidos → divergencia; mitigación: defaults conservadores, logging
- **Compatibilidad GGUF**: `llama.cpp` cuantización puede cambiar; fijar versión llama.cpp

---

## Referencias

- REQ-015: `.docs/requirements/REQ-015-lora-qlora-training.md`
- REQ-016: `.docs/requirements/REQ-016-quantization.md`
- REQ-017: `.docs/requirements/REQ-017-cpu-training-pipeline.md`
- Fase 4: `DOCS/CAMBIOS_2026-12-03_FASE4.md`
- ADR-0005: `DOCS/decisions/ADR-0005-fase3-agregacion-medicion-especialistas.md`
- candle-rs: https://github.com/huggingface/candle
- LoRA paper: https://arxiv.org/abs/2106.09685
- QLoRA paper: https://arxiv.org/abs/2305.14314
- AWQ paper: https://arxiv.org/abs/2306.00978
- GPTQ paper: https://arxiv.org/abs/2210.17323
- llama.cpp: https://github.com/ggerganov/llama.cpp