# Cambio 2026-12-23 — Estrategia de capacidad: preflight antes de entrenar

**Reglas:** 10, 15, 17, 18, 22, 30. **Requisito:** REQ-013.
**Estado:** implementado, validado en CPU y **activo en el ciclo 22** (omitió
`attn_only` por capacidad).

## 1. Problema (causa raíz del ciclo 21)

El ciclo 21 (`upper_layers`: LoRA solo capas 16–23) fue **RECHAZADO** con id
3/32 vs base 13/32 y family 2/32 vs 8/32 (McNemar p=0,001953). La comparación
de artefactos muestra la causa:

| Ciclo | Configuración | Params entrenables | train_loss | eval_loss | Resultado |
|---|---|---:|---:|---:|---|
| 9 | rank 16, todas las lineales | **8 798 208** | 0,0904 | 0,0499 | aceptado (mejor) |
| 18 | rank 32, todas | 17 596 416 | 0,0902 | 0,0491 | rechazado por guardián |
| 19–20 | rank 8, todas | 4 399 104 | ~0,17 | ~0,056 | rechazados |
| **21** | **rank 16, capas 16–23** | **2 932 736** | **0,1861** | 0,0644 | **rechazado, id 13→3** |

El adaptador del ciclo 21 conserva solo el **33 %** de los parámetros
entrenables del mejor y su loss es el doble. No fue ruido: fue falta de
capacidad para corregir los fallos del guardián.

## 2. Antes

- El servicio aceptaba cualquier hipótesis de la cola y gastaba un ciclo
  completo (~40 min de GPU) aunque redujera la capacidad a un tercio.
- No había una comprobación barata antes de entrenar.

## 3. Decisión

1. `train_lora.py --trainable-only`: construye el modelo + LoRA con los knobs
   de la hipótesis y emite `{trainable_params, total_params}` **sin entrenar**.
2. `training_service.py` mide ese preflight (CPU) para hipótesis que tocan
   `rank`, `target_modules` o `layers_to_transform`.
3. **Suelo de capacidad** `MIN_TRAINABLE_RATIO = 0.5` respecto al mejor
   promovido. Si no llega, la hipótesis se registra como
   `omitida_capacidad`, no consume entrenamiento, y el ciclo continúa con la
   configuración completa (default) para no perder el ciclo.
4. El registro de promoción guarda `trainable_params` para que el baseline sea
   reproducible; si falta, se lee `candidates/cycle_XXXX/metrics.json`.

El suelo es una **estragia de eficiencia**, no una afirmación de calidad: no
dice que el 50 % sea óptimo, solo que por debajo de ese régimen ya se midió un
fallo claro.

## 4. Investigación externa (Regla 17)

- Hu et al. (2021), *LoRA: Low-Rank Adaptation of Large Language Models*,
  arXiv:2106.09685 — §7: aplicar LoRA a más módulos (incluidas MLP) mejora el
  ajuste; restringir capas/módulos reduce la capacidad efectiva.
- Dettmers et al. (2023), *QLoRA*, arXiv:2305.18403 — el régimen del servicio
  (4-bit NF4, todas las lineales) asume esa cobertura; recortarla es una
  intervención que debe medirse, no asumirse.
- Biderman et al. (2024), *LoRA Learns Less and Forgets Less*,
  arXiv:2405.09673 — el rango/capacidad modula lo que el adaptador aprende y
  olvida; refuerza la necesidad de un suelo antes de gastar el ciclo.
- PEFT, `LoraConfig` (`layers_to_transform`, `target_modules`):
  <https://huggingface.co/docs/peft/package_reference/lora>.

## 5. Después (validación real)

Preflight en CPU sobre el modelo 0.5B y el dataset real:

```text
capas 16-23, rank 16 → {"trainable_params": 2932736, "total_params": 496965504}
todas,       rank 16 → {"trainable_params": 8798208, "total_params": 502830976}
solo atención (24 capas) → 2162688
```

Ciclo 22 (2026-12-23), activo:

```text
recursos disponibles: gpu_libre=7826 MB
ciclo 22: hipótesis attn_only (pre-registro bc1d9754936a)
ciclo 22: hipótesis attn_only omitida por capacidad (2162688 < 50% de 8798208)
```

El ciclo 22 sigue en `collect` con la configuración completa y GPU activa
(96 % util). No se gastó un entrenamiento en una hipótesis condenada por
capacidad.

## 6. Verificación

| Comando | Resultado |
|---|---|
| `py_compile` (trainer + servicio) | OK |
| `pytest tests/test_training_service.py tests/test_train_lora_layers.py` | 24 passed (incluye `capacity_ok` y baseline) |
| Preflight real CPU (16–23 y todas) | 2 932 736 / 8 798 208 (coincide con los adaptadores) |
| Ciclo 22 | `attn_only` omitida por capacidad (2 162 688 < 4 399 104); GPU 96 % |
| `make check` | EXIT 0 (Rust + Python + docs + metarreglas + autonomía + vulnerabilidades + progreso CUMPLE) |

## 7. Riesgos y límites

- El 50 % es un suelo heurístico basado en un fallo medido; no es un óptimo.
  Un adaptador con menos parámetros podría mejorar en otro régimen (más datos,
  más épocas); el suelo evita repetir el fallo actual, no cierra la pregunta.
- El preflight no mide calidad, solo capacidad; una hipótesis con capacidad
  suficiente puede seguir fallando (y se publica).
- El preflight carga el modelo en CPU (~15 s); coste aceptable frente a 40 min
  de GPU.
- `resume_best` no se preflight porque `PeftModel.from_pretrained` ignora
  `LoraConfig`; sus knobs de capas no aplican.
- No se ha medido todavía un ciclo completo con la configuración default
  posterior a la omisión; el ciclo 22 está en curso.

## 8. Coste de reversión

Bajo: quitar el preflight y el flag `--trainable-only` restaura el
comportamiento anterior; no hay migraciones ni datos. El coste de no revertir
es seguir gastando ciclos en hipótesis de capacidad insuficiente.

## 9. Autoría y uso de IA

Assisted-by: DeepSeek V4.1 Flash (opencode)
Revisado-por: pendiente de revisión humana
