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

**Opción C (revisada 2026-12-04)**: delegar el entrenamiento real en CPU a `llama-finetune` de llama.cpp y la cuantización a `llama-quantize`. La validación usa `MeasurementEngine` contra un `llama-server` con el adaptador cargado (`--lora`).

> **Enmienda 2026-12-04.** La decisión original (Opción B+D, `candle-rs` en proceso)
> se descartó tras verificar que `candle-core`/`candle-nn` 0.11 no exponen una API
> estable de inyección/entrenamiento LoRA reutilizable sin reimplementar por modelo
> (la inyección de capas es específica de cada arquitectura y el `registry()` de
> módulos ya no existe). Reimplementar eso en lai sería frágil y no verificable sin
> modelos reales. `llama-finetune` es el entrenador CPU soportado oficialmente por
> llama.cpp (`examples/training/README.md`), ya comparte toolchain con
> `llama-quantize`/`llama-server`, y evita dependencias ML pesadas y el conflicto de
> versiones de `rand` que rompía la compilación con `candle`. Se mantiene el
> principio de "sin resultados simulados": si el binario o el modelo faltan, se
> falla de forma explícita.

### Detalles de implementación

| Componente | Tecnología | Detalles |
|------------|------------|----------|
| **Entrenamiento** | `llama-finetune` (subprocess) | Convierte JSONL a texto plano; args `-m -f -o -ngl 0 -c -b -ub --epochs -lr0 -wd`; override con `LAI_FINETUNE_BIN`/`LAI_FINETUNE_EXTRA_ARGS` |
| **Pérdidas** | Salida de `llama-finetune` | Solo se registran valores impresos por el binario; si no imprime, el vector queda vacío |
| **Cuantización** | `llama-quantize` (subprocess) | AWQ/GPTQ; GGUF de salida |
| **Validación** | `MeasurementEngine` + `llama-server --lora` | Mide éxito/latencia/tokens reales por clase |
| **Dataset** | JSONL `{prompt, completion}` o `messages[]` | Conversión a texto plano para finetune |
| **Dependencias** | Ninguna librería ML enlazada | Feature `ml` y deps de candle eliminadas |

### Pipeline CLI `lai specialist`

| Subcomando | Función |
|------------|---------|
| `train` | Entrenamiento CPU vía `llama-finetune`, genera modelo GGUF finetuneado |
| `quantize` | AWQ/GPTQ via `llama-quantize`, exporta GGUF |
| `validate` | Benchmark real con `MeasurementEngine` contra `llama-server --lora` |
| `pipeline` | train → quantize → validate → register |
| `list` | Especialistas registrados por clase |

---

## Consecuencias

### Positivas
- **Sin dependencias ML pesadas**: no enlaza candle/PyTorch; compila rápido y sin conflictos de `rand`.
- **Toolchain único**: entrenamiento, cuantización e inferencia usan los mismos binarios de llama.cpp.
- **Datos honestos**: falla explícito si falta el binario/modelo; no simula pérdidas ni métricas.
- **CPU only**: funciona en cualquier máquina; el coste lo impone llama.cpp.

### Negativas / Costes
- **Requiere llama.cpp instalado**: `llama-finetune`/`llama-quantize`/`llama-server` deben estar en PATH o configurarse por entorno.
- **Interfaz de finetune versionada**: los flags de `llama-finetune` cambian entre versiones; se documentan los actuales y se permite override.
- **Validación requiere servidor**: medir un adaptador exige arrancar `llama-server` con `--lora`.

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