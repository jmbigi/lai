# Medición: canario v2 base vs adaptado (2026-12-18)

**Pre-registro:** `DOCS/PREREGISTRO_AGENTIC_CANARY_V2_2026-12-18.md`.
**Reglas:** 12, 15, 18, 21, 22, 24, 26. **REQ-060. Categoría 13.**
**Crudo:** `experiments/agentic_ab/runs/canary2-base-vs-v2.json`.
**Etiqueta:** PRELIMINAR (n=16).

---

## 1. Diseño

Tercer conjunto independiente (`canary_v2.json`, 16 tareas, SHA-256
`8a40ccb0…`), familias que no aparecen en `tasks_v1` ni en `canary_v1`, creado
**después** del entrenamiento. Base `:18080` vs adaptado v2 `:18081`, mismo
binario y configuración, `--preflight 4`.

Validez de la batería: `validate_agentic_ab_tasks.py --canary2` → 16/16 pasan
con la referencia y 16/16 fallan sin solución (incluye dos tareas que exigen el
constructo en el fuente para no ser vacuas).

## 2. Resultado

| Brazo | Éxito | Mutaciones válidas | Fisher | Errores | p50 / p95 |
|---|---:|---|---:|---:|---|
| Base | **0/16** | 12/40 (30,0 %) | — | 31 | 23,6 / 145,1 s |
| Adaptado v2 | **0/16** | **21/41 (51,2 %)** | **p=0,071** | 28 | 22,5 / **34,4 s** |

- Éxito de tarea: 0/16 vs 0/16 (McNemar p=1,0).
- **H-M1 NO se cumple**: Fisher p=0,071 > 0,05, aunque la dirección es la
  esperada (+21,2 pp).
- Análisis pareado por tarea (exploratorio, no pre-registrado): adaptado mejor en
  **9**, base mejor en **2**, empates 5; **sign test p=0,065**; diferencia media
  de tasa **+0,324**. Tampoco cruza α=0,05.
- p95: 145,1 s → 34,4 s (consistente con las corridas anteriores).

## 3. Regla de decisión aplicada

El criterio congelado decía: subir 50→55 **solo si** H-M1 se confirmaba con
p<0,05. **No se confirmó** (p=0,071; sign test exploratorio p=0,065), así que:

- **La nota 13 se queda en 50.** Subirla sería inflar la nota contra la regla
  pre-registrada y contra las Reglas 21/22/24.
- Se publica el resultado **negativo en significación** con su intervalo y su
  dirección, sin presentarlo como mejora demostrada.

## 4. Lectura acumulada (honesta)

| Set | Mutaciones válidas (adaptado vs base) | p |
|---|---|---|
| `tasks_v1` (repetición instrumentada) | 47,1 % vs 21,1 % | 0,0032 |
| `tasks_v1` (reparación guiada) | 57,1 % vs 14,1 % | 9,2e-07 |
| `tasks_v1` (8 iteraciones) | 36,8 % vs 13,8 % | 0,0043 |
| `canary_v1` | 66,7 % vs 17,2 % | 3,1e-04 |
| **`canary_v2`** | **51,2 % vs 30,0 %** | **0,071** |

La dirección es consistente en los cinco sets; la significación cae justo por
encima de 0,05 en el más nuevo. **No se combinan los p-valores para tomar la
decisión**: el criterio era por experimento y el análisis combinado sería
post-hoc.

## 5. Qué haría falta para 55

- Replicación con **n≥51** (el análisis de `paired_power.py` ya mostró que n=32
  no resuelve 10 pp) o una tarea con más señal por par (varias mutaciones
  válidas por tarea), y el mismo criterio pre-registrado p<0,05.
- Mientras tanto, 50 refleja lo demostrado: fiabilidad de acción replicada en
  dirección y significativa en 3 de 5 sets, sin mejora de cierre.

## 6. Límites

- n=16 PRELIMINAR; Fisher sobre llamadas agrupadas por tarea (no independientes
  estrictamente); el sign test por tarea se reporta como exploratorio.
- Un modelo base y un adaptador; tareas sintéticas de un archivo.

---

Assisted-by: DeepSeek V4.1 Flash (refuseless) — agente; revisión humana
pendiente. Inferencia 100 % local.
