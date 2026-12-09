---
id: REQ-053
titulo: Protocolo QLoRA de 4 bits para equipos de 4-8 GB
estado: Borrador
prioridad: P1
version: 0.1
fecha_creacion: 2026-12-09
responsable: Operador de lai
---

# REQ-053 — Protocolo QLoRA de 4 bits para equipos de 4–8 GB

## Contexto

El pipeline `lai specialist train/pipeline` (REQ-013, REQ-015, REQ-017) delega
en `llama-finetune` y **no** implementa QLoRA NF4 ni controla el batch efectivo.
El roadmap (`DOCS/ROADMAP_GAMA_BAJA_2026-12-09.md` §2.2) fija un protocolo
mínimo para que un adaptador de 1.5B–3B quepa en 8 GB sin provocar el olvido que
Zhang et al. atribuyen a r=8 con batch efectivo 1.

## Requisito

lai debe poder entrenar un adaptador con cuantización base de 4 bits (NF4), rango
16, batch efectivo ≥8 por acumulación de gradientes, contexto 512–768 y
`gradient_checkpointing`, con un presupuesto de tiempo declarado y abortando si
se excede.

## Criterios de aceptación

- [ ] La configuración expone y valida: `quant=4bit-nf4`, `r=16`,
      `grad_accum` tal que `batch × grad_accum ≥ 8`, `ctx ∈ [512, 768]`,
      `gradient_checkpointing=true`.
- [ ] El entrenamiento aborta con error explícito si falta la VRAM/RAM estimada
      o si supera el timeout configurado (por defecto 4 h).
- [ ] Se registra en el resultado: VRAM/RAM pico medida, pasos, tokens, tiempo y
      parámetros efectivos (no estimados).
- [ ] El adaptador producido se somete obligatoriamente a REQ-048 antes de
      registrarse como utilizable.
- [ ] Se documenta qué se midió en este equipo y qué no; ninguna cifra de VRAM se
      copia de un blog como si fuera propia.
- [ ] Test que falla de verdad: una configuración con batch efectivo <8 es
      rechazada por el validador.

## Trazabilidad

- `lai_rust/src/specialist.rs` — `train_specialist`, `full_pipeline`
  (REQ-013/REQ-053, propuesto).
- `lai_rust/src/training.rs` — `LoRAConfig`, `TrainingConfig` (REQ-015).
- `lai_rust/src/training_pipeline.rs` — orquestación (REQ-053, propuesto).
- `DOCS/decisions/ADR-0006-lora-qlora-cpu-training.md` — decisión previa.

## Evidencia

| Fecha | Comando | Resultado |
|---|---|---|
| 2026-12-09 | Lectura de `training.rs`/`specialist.rs` | Solo LoRA/`llama-finetune`; sin NF4, sin batch efectivo, sin timeout de 4 h. |

## Notas

- **Bloqueado por decisión de Regla 0:** si el entrenamiento usa datos o
  infraestructura externa, requiere aprobación explícita y documentada del
  operador.
- **Bloqueado por REQ-048:** sin auditoría de olvido no se despliega.
- Prioridad real: 4a (1.5B–3B) antes que 4b (7B), según el propio roadmap.
- El timeout de 4 h es una decisión de diseño, no una medición.
