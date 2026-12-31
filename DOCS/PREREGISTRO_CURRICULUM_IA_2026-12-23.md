# Pre-registro — Currículo sintético verificado para crear capacidad (2026-12-23)

**Reglas:** 12, 15, 18, 22, 24. **Requisito:** REQ-062.
**Estado:** receta y métricas fijadas antes de entrenar/medir.

## Hipótesis

Entrenar un 1.5B con **muchas instancias de una misma familia de funciones**
(160 ejemplos de 4 familias) mejora su pass@1 en **instancias retenidas**
(40 tareas, 10 por familia) frente a la base, a diferencia de los 24 ejemplos
mezclados que empataron.

- **H1:** adaptado > base en pass@1 (n=40).
- **H0:** sin diferencia.
- **No se afirma generalización a funciones nuevas**: el test usa las mismas
  familias con datos ocultos distintos del ejemplo del prompt. Es capacidad de
  implementar la función, no invención de arquitecturas.

## Datos

- 4 familias: `linear_forward`, `relu_backward`, `sgd_step`, `mlp_forward`.
- **160 train** (40 por familia) con prompt (especificación + un ejemplo) y
  completion con la implementación de referencia.
- **40 test** retenidas (10 por familia), con 3 casos ocultos por tarea
  distintos del ejemplo; no se usan para entrenar ni elegir checkpoint.
- Python estándar; sin numpy/torch.

## Receta

- Qwen2.5-1.5B-Instruct, QLoRA NF4 r16/α32, dropout 0,05, lr 2e-5,
  3 épocas, `max_seq_len` 384, grad-accum 1, seed 42, GPU.
- Evaluación: chat template, greedy, 220 tokens.

## Métricas y falsación

- Principal: pass@1 en 40 retenidas; secundarias: por familia y errores.
- **Falsación:** si adaptado ≤ base (McNemar p≥0,05), se rechaza H1 y se
  publica el negativo. No se reajusta la receta mirando el test.

## Fuentes

LoRA (arXiv:2106.09685), QLoRA (arXiv:2305.18403), LIMA (arXiv:2305.11206),
Distilling Step-by-Step (arXiv:2305.02301); Reglas 18/22/24.

Assisted-by: DeepSeek V4.1 Flash (opencode)
Revisado-por: pendiente de revisión humana
