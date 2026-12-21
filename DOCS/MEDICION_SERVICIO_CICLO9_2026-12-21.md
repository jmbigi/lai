# Servicio de especialización — ciclo 9 y confirmación externa (2026-12-21)

**Reglas:** 12, 18, 22, 24, 30. **Categoría 13.**
**Pre-registros:** `PREREGISTRO_SERVICIO_ESPECIALIZACION_2026-12-20.md` (v3),
`PREREGISTRO_CONFIRMACION_SERVICIO_L1_2026-12-20.md`,
`PREREGISTRO_L3B_2026-12-20.md`.
**Crudos:** `experiments/especializacion/service/eval_cycle9_*.json`,
`experiments/agentic_ab/runs/L1-v10-vs-svc9.json`,
`experiments/agentic_ab/runs/L3b-v10-vs-svc9.json`.

---

## 1. Ciclo 9 (hipótesis `more_epochs`)

- Datos: 1.166 filas usadas (2 omitidas por truncado); recuperación real +
  flywheel + ciclos previos.
- Entrenamiento: LoRA r16, QLoRA 4-bit (GPU libre baja), loss 0,090.
- Guardianes (misma corrida, base = mejor anterior v10):

| Guardián | Base | Candidato | Δ | McNemar |
|---|---:|---:|---:|---:|
| `id` (FLYWHEEL, estilo entrenamiento) | 8/32 | 15/32 | +7 | **p=0,0156** |
| `family_b` (CANARY5, familias nuevas) | 4/32 | 10/32 | +6 | **p=0,0312** |
| `family` (CANARY3, familias nuevas) | 6/32 | 8/32 | +2 | p=0,73 |
| `style` / `ood` | 0/32 | 0/32 | 0 | p=1,0 |

- **Aceptado por v3**: no-regresión en los 5 guardianes y evidencia
  (p<0,05) en **dos bancos distintos** (`id` y `family_b`). Es el primer
  candidato aceptado con la política multi-banco.

## 2. Confirmación externa (v10 seed42 vs candidato ciclo 9)

| Test | v10 | Candidato | Δ | McNemar | IC95 bootstrap (familia) |
|---|---:|---:|---:|---:|---|
| **L1** (CANARY + estilos L1) | 9/96 | 15/96 | **+6,2 pp** | p=0,18 | [−2,1, +13,5] |
| **L3b** (CANARY4 + estilos vistos) | 13/96 | **23/96** | **+10,4 pp** | **p=0,0129** | [+5,2, +16,7] |
| **L1+L3b (combinado, exploratorio)** | 22/192 | **38/192** | **+8,3 pp** | **p=0,0037** | [+3,3, +13,2] |

- L3b: 10/16 familias con éxito (3 solo-candidato), 0 falsos positivos.
- L1: 10/32 familias (5 solo-candidato); dirección positiva, **no significativa**.
- El criterio pre-registrado para el ciclo 9 era **L1** (p<0,05 y Δ≥+5):
  **no se cumple** (p=0,18). L3b, test independiente pre-registrado (para el
  ciclo 2), **sí cumple** su criterio (p=0,0129, Δ=+10,4). El combinado
  L1+L3b es post-hoc y se publica como exploratorio, no como confirmación
  principal.

## 3. Lectura honesta

- **Sí**: el candidato del ciclo 9 supera a v10 de forma significativa en un
  test independiente (L3b, familias CANARY4 nunca usadas por el servicio), con
  dirección consistente en L1 y combinado significativo. La política v3
  multi-banco predijo una mejora que se sostiene fuera de sus guardianes.
- **No**: no se cumple la confirmación primaria pre-registrada para este ciclo
  (L1). No es una confirmación “limpia” de libro; es confirmación en L3b +
  consistencia en L1.
- **Nota 13 se mantiene en 60**: la regla congelada que llevó a 60 exigía
  Δ≥10 pp en 192 pares; el combinado L1+L3b da +8,3 pp (p=0,0037), por debajo
  del umbral de Δ. Subir a 65 exige pre-registrar el nuevo criterio antes de
  medir (p. ej. confirmación en ≥2 tests independientes o Δ≥8 en 192 con
  p<0,05) y repetirlo con un candidato nuevo; no se aplica post-hoc.
- Categoría 14 (SWE) sigue 45.

## 4. Próximo paso

- Pre-registrar la regla de nota 65 (si el operador lo aprueba) y/o una
  confirmación L4 independiente (familias CANARY6) para el siguiente candidato.
- El servicio mantiene el ciclo 9 como mejor actual (mejor en L3b); seguirá
  ciclos con v3 y confirmación externa.

---

Assisted-by: DeepSeek V4.1 Flash (refuseless) — agente; revisión humana operador (2026-12-20).
