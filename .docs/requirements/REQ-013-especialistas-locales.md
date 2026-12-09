---
id: REQ-013
titulo: Especialistas locales (LoRA/QLoRA, cuantización, validadores)
estado: Aprobado
prioridad: P1
version: 1.0
fecha_creacion: 2026-12-03
responsable: Operador de lai
---

# REQ-013 — Especialistas locales (LoRA/QLoRA, cuantización, validadores)

## Contexto

El proyecto usa modelos pequeños especializados (725M–1B) entrenados en CPU. Se necesita un pipeline de entrenamiento LoRA/QLoRA, cuantización post-entrenamiento y validadores deterministas, todo sin dependencias cloud.

## Requisito

lai debe registrar uso de LLM por tarea, agrupar tareas y evaluar LoRA/QLoRA, cuantizar (AWQ/GPTQ) y validar por clase, con validadores deterministas y fallback. No declarar superioridad sin evaluación pareada.

## Criterios de aceptación

- [x] `lai_rust/src/specialist.rs` implementa `SpecialistRegistry::train_specialist()`, `quantize_specialist()`, `validate_specialist_real()`, `full_pipeline()`.
- [x] `lai_rust/src/training.rs`: `LoRAConfig`, `TrainingConfig`, `TrainingResult`, `LoRATrainer`.
- [x] `lai_rust/src/quantization.rs`: `QuantMethod::AWQ|GPTQ`, `QuantizationConfig`, `Quantizer`.
- [x] Entrenamiento real delegado a `llama-finetune` (llama.cpp) en CPU.
- [x] Cuantización AWQ/GPTQ vía `llama-quantize` subprocess.
- [x] Validación real con `MeasurementEngine` contra servidor llama.cpp con adaptador.
- [x] CLI: `lai specialist list/register/validate/quantize/train/pipeline`.
- [x] Tests: 8 en `training::tests` + 4 en `quantization::tests` + 19 en `specialist::tests`.
- [x] `cargo test` pasa.

## Trazabilidad

- `lai_rust/src/specialist.rs` — `REQ-013, REQ-015, REQ-016, REQ-017`.
- `lai_rust/src/training.rs` — `REQ-015`.
- `lai_rust/src/quantization.rs` — `REQ-016`.
- `DOCS/decisions/ADR-0008-measurement-calibration.md` — REQ-013.
- `DOCS/decisions/ADR-0005-fase3-agregacion-medicion-especialistas.md` — REQ-011, REQ-012, REQ-013, REQ-014.
- `DOCS/CAMBIOS_2026-12-03_FASE3.md` — implementa REQ-013.

## Evidencia

| Fecha | Comando | Resultado |
|---|---|---|
| 2026-12-04 | `cargo test specialist:: training:: quantization::` | 31 tests pasan. |
| 2026-12-06 | `cargo test` | Suite completa OK. |

## Notas

Actualizado 2026-12-09: `llama-finetune` **ya está instalado** (build 12578). El
bloqueo es otro y está verificado en `DOCS/ESTADO_ENTRENAMIENTO_2026-12-09.md`:
el binario aborta con `GGML_ASSERT(*cur_backend_id != -1)` al iniciar el grafo de
entrenamiento, y los GGUF de 725M de `~/models/` no cargan. `lai` falla de forma
explícita, sin simular resultados.
