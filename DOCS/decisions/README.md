# Decisiones de arquitectura (ADR)

Este directorio contiene los registros de decisión de arquitectura de lai.
Cada ADR documenta el contexto, las opciones consideradas, la decisión y sus
consecuencias. El formato sigue la práctica de better-project y el ADR de
referencia [`../ADR-0001-rama-fase-0-1-harness.md`](../ADR-0001-rama-fase-0-1-harness.md).

## Índice

| ADR | Título | Estado | Fecha |
|---|---|---|---|
| [ADR-0002](ADR-0002-adopcion-metarreglas.md) | Adopción operativa de thinker, better-ai y better-project | Aceptado | 2026-12-03 |
| [ADR-0003](ADR-0003-routing-jerarquico.md) | Routing de modelos y planificación jerárquica determinista | Aceptado | 2026-12-03 |
| [ADR-0004](ADR-0004-descomposicion-subagentes.md) | Descomposición semántica y subagentes por nodo (Fase 2) | Aceptado | 2026-12-03 |
| [ADR-0005](ADR-0005-fase3-agregacion-medicion-especialistas.md) | Agregación semántica, medición real y especialistas locales (Fase 3) | Aceptado | 2026-12-03 |
| [ADR-0006](ADR-0006-lora-qlora-cpu-training.md) | Entrenamiento LoRA/QLoRA y cuantización en CPU (Fase 4) | Aceptado | 2026-12-03 |
| [ADR-0008](ADR-0008-measurement-calibration.md) | Medición real y calibración de parámetros (Fase 3) | Aceptado | 2026-12-03 |
| [ADR-0009](ADR-0009-adaptive-routing.md) | Routing adaptativo basado en fallos observados (Fase 5) | Aceptado | 2026-12-03 |
| [ADR-0010](ADR-0010-entrenamiento-solo-local.md) | Entrenamiento solo local para RECAP y destilación (sin cloud) | Aceptado | 2026-12-09 |
| [ADR-0011](ADR-0011-finetune-completo-no-lora.md) | `llama-finetune` hace fine-tune completo, no LoRA: no se promete QLoRA con este backend | Aceptado | 2026-12-09 |

> `ADR-0001` se conserva en `DOCS/` por compatibilidad histórica. Los ADR nuevos
> se crean en `DOCS/decisions/`.

## Convenciones

- Nombre: `ADR-NNNN-titulo-corto.md`.
- Secciones mínimas: contexto, opciones consideradas, decisión y consecuencias.
- Un ADR aceptado no se reescribe: si cambia la decisión, se crea otro ADR que
  lo sustituya y se actualiza el estado del anterior.
- Toda decisión que afecte requisitos debe enlazar el `REQ-XXX` correspondiente.
