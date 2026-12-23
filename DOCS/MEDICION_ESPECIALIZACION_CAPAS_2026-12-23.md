# Medición — Especialización: ablación de capas LoRA (ciclo 21, 2026-12-23)

**Reglas:** 12, 18, 22, 30. **Pre-registro:**
`experiments/especializacion/service/knowledge_preregistry/upper_layers.md`
(SHA-256 `4b3a03e7113d…`). **Hipótesis:** `upper_layers` (LoRA solo en capas
16–23 del transformer, en lugar de todas las lineales).

## 1. Diseño

- Servicio local de especialización (Regla 30): dataset verificado
  1468 → **1493** filas (+25), QLoRA 4-bit NF4, rango 16, 2 épocas,
  `max_seq_len` 256, semilla 21.
- Entrenamiento: 1489 muestras usadas, 4 omitidas por truncado, loss
  **0,18610**.
- Evaluación pareada contra la base **re-medida en la misma corrida** en los
  guardianes congelados (32 tareas por banco), McNemar exacto.
- Predicción pre-registrada: menos capas reducen sobreajuste y mantienen
  `guard_id`. Falsación: `cand_id < best_id` o `cand_style <= best_style`.

## 2. Resultado

| Guardián | Base re-medida | Candidato (capas 16–23) | Δ |
|---|---:|---:|---:|
| id | **13/32** | 3/32 | **−10** |
| style | 0/32 | 0/32 | 0 |
| ood | 0/32 | 0/32 | 0 |
| family | **8/32** | 2/32 | **−6** |
| family_b | (medido) | (medido) | — |

- McNemar id: **p = 0,001953**; style: p = 1,0.
- Decisión del servicio: **RECHAZADO**; hipótesis **en contra**.
- El mejor promovido sigue siendo el ciclo 9 (`id=15`, `family=8`,
  `family_b=10`); el servicio no cambió el adaptador.

## 3. Lectura

- Restringir LoRA a las 8 capas superiores de 24 **degrada claramente** la
  adaptación: id 13→3 y family 8→2. No es ruido del guardián (p=0,002 en el
  banco principal).
- La interpretación más simple es capacidad: menos capas y menos parámetros
  entrenables; el adaptador no alcanza a corregir los fallos que el guardián
  mide. Queda como resultado **negativo publicado** (Regla 18/22), no como
  fallo oculto.
- Cuantificado: el ciclo 21 entrenó **2 932 736** parámetros frente a
  **8 798 208** del mejor (33 %), con train_loss 0,186 vs 0,090. El preflight
  de capacidad (cambio 2026-12-23) mide esto en CPU antes de gastar GPU y
  omite la hipótesis si baja del 50 %; el ciclo 22 omitió `attn_only`
  (2 162 688) y continuó con la configuración completa.
- Consecuencia práctica: el default **todas las lineales** se mantiene. Las
  hipótesis `upper_layers_w3` (12–23) y `attn_only` siguen pre-registradas;
  no se re-ordenan por el resultado (evitar cherry-picking), pero 12–23 es un
  superconjunto de 16–23 y la expectativa honesta es que solo recupere parte
  del daño.

## 4. Nota de trazabilidad: dos “best”

El informe del ciclo mostraba `best id=13` mientras el estado guardaba
`id=15`. No es un bug de adopción: el servicio compara contra la **base
re-medida en la misma corrida** (necesario para el pareado), y el guardián de
32 tareas tiene ruido (2 tareas = 6,25 pp). Desde este cambio el registro
incluye `best_stored` y `baseline_remeasured`, y el informe distingue “mejor
promovido” de “base re-medida”.

## 5. Límites

- Un solo ciclo, modelo 0.5B, QLoRA 4-bit, guardián de 32 tareas por banco;
  no generaliza a otros tamaños ni a LoRA fp16.
- `family_b` no se incluye en la tabla porque el informe no lo imprime; el
  registro JSON sí lo conserva.
- No se afirma que “menos capas siempre empeora”; se afirma que en este
  régimen y con esta hipótesis empeoró, con su p-valor.

## 6. Estado del servicio

Ciclos: 2 aceptados / 15 rechazados, 11 estancados. Si el siguiente ciclo se
rechaza, el servicio pasa a `collect_only` hasta revisión humana (diseño
existente, no se fuerza un reinicio del contador).

Assisted-by: DeepSeek V4.1 Flash (opencode)
Revisado-por: pendiente de revisión humana
