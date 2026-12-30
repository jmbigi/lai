# Medición OOD-C en GPU — adaptador vs base (resultado negativo)

**Fecha:** 2026-12-30
**Categoría:** 13 (Especialización con modelos pequeños) — **la nota no sube, sigue 65**.
**Reglas:** 11, 12, 18, 22, 24, 34, 36.

## 1. Protocolo

- **Banco:** `experiments/ai_curriculum/ood_c_tasks.json`, 270 tareas
  (3 familias × 3 semillas × 30), familias `adam_step`, `clip_grad_norm`,
  `cosine_lr_schedule` — disjuntas del currículo de 12 familias.
- **Entrenamiento (enmienda 4, §10):** QLoRA NF4, `Qwen2.5-1.5B-Instruct`,
  LoRA r16/α32, dropout 0,05, lr 2e-5, 3 épocas, `max_seq_len` 512, seed 42,
  grad-accum 8, datos `experiments/ai_advanced/train.jsonl` (480),
  **GPU RTX 3070 8 GB**, `train_runtime_s = 1661,4` (27,7 min),
  `train_loss = 0,0633` (loss de entrenamiento; **no** es evidencia de capacidad,
  Regla 34). Adaptador en `experiments/ai_curriculum/adapter_ood_c_gpu/`.
- **Evaluación:** `experiments/ai_curriculum/eval_curriculum.py`, **ambos brazos
  fp32 en cuda**, mismas 270 tareas, `--max-new-tokens 220`, greedy, mismo
  dispositivo y mismo prompt → pareo preservado. Salidas:
  `results/ood_c_base_gpu_bank2.json`, `results/ood_c_adapter_gpu_bank2.json`.
- **Análisis:** McNemar exacto bilateral por pareja de tareas + Wilson 95 %.

## 2. Resultado

| Brazo | pass@1 | Wilson 95 % |
|---|---:|---|
| Base (`Qwen2.5-1.5B-Instruct`, sin adaptador) | **64/270 = 23,7 %** | [19,0 – 29,1] |
| **Adaptador QLoRA NF4** | **20/270 = 7,4 %** | [4,8 – 11,2] |

**Δ = −16,3 pp** (a favor de la base).

| Pareado | Valor |
|---|---:|
| Ambos OK | 14 |
| Solo base | 50 |
| Solo adaptador | 6 |
| Ninguno | 200 |
| **McNemar exacto bilateral** | **p = 1,01821e-09** (b=50, c=6) |

**Por familia:**

| Familia | Base | Adaptador |
|---|---:|---:|
| `adam_step` | 0/90 | 0/90 |
| `clip_grad_norm` | 64/90 | 20/90 |
| `cosine_lr_schedule` | 0/90 | 0/90 |

## 3. Veredicto frente a los criterios pre-registrados (§4 / §10.4)

| Criterio | Requerido | Obtenido | Status |
|---|---|---|---|
| Δpass@1 ≥ +10 pp | ≥ +10 pp | **−16,3 pp** | ❌ |
| McNemar p < 0,05 a favor del adaptador | p<0,05 | p = 1,0e-09 **en contra** | ❌ |
| IC95 agrupado por familia, límite inferior ≥ +5 pp | ≥ +5 pp | negativo | ❌ |
| 0 regresiones | 0 | 50 tareas pasan solo en la base | ❌ |
| n = 270 | 270 | 270 | ✅ |

**Predicción de la enmienda 4 (Δ ≥ +10 pp): FALSADA.**
**Consecuencia (Reglas 18/24): la categoría 13 permanece en 65/100.** El resultado
negativo se publica íntegro; no se reajusta el criterio ni se repite la corrida
buschando un umbral más bajo.

## 4. Diagnóstico (hipótesis, no conclusions)

1. **Sin transferencia, con degradación**: el adaptador aprendió el currículo
   (`ai_advanced`, 12 familias) pero empeora en familias nuevas; 50 tareas las
   resolvía solo la base y 6 solo el adaptador → efecto neto negativo, no ruido.
2. **Saturación a la baja en 2 de 3 familias**: `adam_step` y
   `cosine_lr_schedule` son 0/90 en **ambos** brazos, así que toda la señal viene
   de `clip_grad_norm`. El banco vigente mide transferencia solo en una familia
   efectiva; conviene auditar la dificultad/detectabilidad de las otras dos
   (¿check demasiado estricto? ¿formato de salida no aprendido?) antes de usarlas
   como oráculo de subida de nota.
3. **`train_loss = 0,063` con mala transferencia** es el patrón clásico de
   sobreajuste al currículo entrenado: la pérdida baja en datos vistos y el
   rendimiento cae fuera de ellos. Coherente con la advertencia ya escrita en el
   pre-registro («la saturación sintética no demuestra capacidad»).

## 5. Siguiente mejora (sin tocar la nota)

- Auditar las familias en 0/90 (dificultad real vs. bug de check) — decisión
  humana si implica cambiar el banco congelado (Reglas 18/23/24).
- Repetir con el banco actual **solo si** se cambia una variable declarada antes
  (semilla, familias o receta), nunca tras ver este resultado para «arreglarlo».
- La vía que el pre-registro exige para mover la nota sigue siendo la
  **transferencia a tareas SWE reales**, no más saturación sintética.

## 6. Límites declarados (Reglas 12/24/35)

- Un solo modelo, una sola semilla, una sola corrida por brazo; sin replicación.
- n=270 cumple el tamaño muestral, pero el efecto observado es negativo y grande
  (p ≈ 1e-09), no un caso de potencia insuficiente.
- El adaptador se entrenó en la receta NF4 de la enmienda 4; este entorno no es el
  de las enmiendas §7–§9 (ver §10.1 del pre-registro).
- **Datos del entorno**: `metrics.json` del entrenamiento incluye el hostname de
  la máquina; **no se versiona** ese archivo (P0.9).

---

Assisted-by: opencode/mimo-v2.6-flash (xiaomi-token-plan-sgp)
Revisado-por: pendiente de revisión humana (P1.15)
