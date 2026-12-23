# Pre-registro — Especialización con mejores parámetros (2026-12-23)

**Reglas:** 12, 15, 18, 22, 24, 30. **Requisitos:** REQ-013, REQ-062.
**Estado:** receta y métricas fijadas antes de medir.

## Hipótesis

Un **1.5B especializado con una receta ajustada** (datos IA+LAI verificados,
validación, lr bajo, rank 16, early stop) es **más correcto y enfocado** (menos
errores) que el 1.5B base, y **no peor** que un 3B base no especializado, en
tests retenidos.

- **H1:** adaptado 1.5B > base 1.5B en el combinado (14 preguntas/tareas).
- **H2:** adaptado 1.5B ≥ base 3B en el combinado, o al menos en LAI.
- **H0:** sin diferencia.

## Datos

- Train: 9 tareas de IA (código) + 20 Q&A de LAI; se reservan 2+3 para
  validación/early stopping (24 train / 5 val).
- Test retenido (no usado en train): 6 tareas de IA + 8 preguntas LAI = **14**.
- El test no se usa para elegir hiperparámetros ni checkpoint.

## Receta (congelada)

- Modelo: Qwen2.5-1.5B-Instruct; QLoRA 4-bit NF4, rank 16, alpha 32,
  dropout 0,05, lr **2e-5**, 10 épocas, grad-accum 1, `max_seq_len` 384,
  seed 42, early stopping (patience 1) sobre validación.
- Serving/eval: chat template, greedy, 220 tokens (código) / 80 (Q&A), GPU.

## Métricas

- **Principal:** pass@1 combinado (14).
- Secundarias: pass@1 IA (6), pass@1 LAI (8), errores por tipo
  (código inválido, alucinación factual, rechazo), longitud.
- n=14 <30 ⇒ **PRELIMINAR**; Wilson 95 % solo descriptivo.

## Falsación

- Se rechaza H1 si adaptado ≤ base 1.5B en el combinado con McNemar p≥0,05.
- Se rechaza H2 si adaptado < base 3B en el combinado.
- Si el adaptado empeora, se publica el negativo; no se reajusta mirando test.

## Fuentes

LoRA (arXiv:2106.09685), QLoRA (arXiv:2305.18403), LIMA (arXiv:2305.11206),
Qwen2.5 (arXiv:2412.15115); Reglas 18/22/24.

Assisted-by: DeepSeek V4.1 Flash (opencode)
Revisado-por: pendiente de revisión humana
