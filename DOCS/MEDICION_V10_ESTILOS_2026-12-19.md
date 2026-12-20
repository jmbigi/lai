# Medición v10: diversidad de estilos — de 50 a 60 (2026-12-19)

**Pre-registros:** `DOCS/PREREGISTRO_V10_ESTILOS_2026-12-19.md` y
`DOCS/PREREGISTRO_V10_L2_2026-12-19.md` (ambos escritos antes de evaluar).
**Reglas:** 12, 15, 18, 19, 21, 22, 24, 26, 27, 28. **REQ-013/REQ-060. Categoría 13.**
**Crudos:** `experiments/agentic_ab/runs/L1-base-vs-v10-seed42b.json`,
`experiments/agentic_ab/runs/L2-base-vs-v10-seed42.json`.

---

## 1. Qué se cambió (una sola variable)

El control L1 demostró que la aparente transferencia de v9 era **adaptación al
estilo del enunciado** (7/96 con el estilo entrenado, 4/96 vs 3/96 con estilos
nuevos). El alumno había visto **un** estilo en el flywheel.

Cambio: `scripts/data_flywheel.py` genera los enunciados con **8 estilos**,
**disjuntos** de los 5 de `canary_L1` (verificado por assert con subcadenas
distintivas). Nada más cambia: misma arquitectura (LoRA r16), mismos
hiperparámetros, mismo profesor local 7B, mismo arnés.

| Flywheel v10 | Valor |
|---|---|
| Trayectorias | **194/200 verificadas** (97 %) |
| Familias | 49 |
| Estilos | 8 (16–34 usos cada uno) |
| Dataset combinado | 996 ejemplos |
| Validación | 5 familias fuera del entrenamiento (20 filas) |
| Entrenamiento | 4 épocas, 438 s, loss 0,105 |

## 2. Bancos OOD (familias **y** estilos no vistos)

| Set | Tareas | Familias | Estilos | SHA-256 |
|---|---:|---:|---|---|
| `canary_L1` | 96 | 32 (de `CANARY`) | 5 nuevos | `e672a049…` |
| `canary_L2` | 96 | **32 nuevos** (`CANARY2`) | **5 nuevos** | `b4dd7ceb…` |

Ambos validados: 96/96 la solución de referencia pasa y 96/96 fallan sin ella.
Las 64 familias son disjuntas de las 50 del flywheel (asserts en
`agentic_family_bank.py`).

## 3. Resultado confirmatorio (pre-registrado)

Análisis primario: **L1 + L2 = 192 tareas de 64 familias**, todas con familia y
estilo no vistos.

| Conjunto | Base | v10 | Diferencia | McNemar |
|---|---:|---:|---:|---|
| L1 (96) | 3/96 · 3,1 % | 9/96 · 9,4 % | +6,2 pp | p=0,109 |
| L2 (96) | 0/96 · 0,0 % | 15/96 · 15,6 % | +15,6 pp | p=6,1e-05 |
| **Combinado (192)** | **3/192 · 1,6 %** | **24/192 · 12,5 %** | **+10,9 pp** | **p=2,0e-05** |

- **Wilson 95 %**: base [0,5 – 4,5] %; v10 [8,6 – 17,9] %.
- **Bootstrap agrupado por familia** (64 conglomerados, 10 000 remuestreos):
  **+10,9 pp, IC95 [+5,7, +16,7]** — excluye 0.
- **18 de 64 familias** tienen al menos un éxito con v10; **16 son solo-v10**
  (la base no resuelve ninguna tarea de esas familias). No es un patrón único.
- **Potencia**: con el bug de `paired_power.py` corregido, MDE(192, q=10,4 %) =
  **6,25 pp**, así que 192 pares tienen ~80 % de potencia para el efecto
  observado.

## 4. Mecanismo (indicador secundario)

| Set | Mutaciones válidas base | v10 |
|---|---|---|
| L1 | 57/207 · **27,5 %** | 113/249 · **45,4 %** |
| L2 | 50/238 · **21,0 %** | 131/260 · **50,4 %** |

El alumno no solo acierta más: **edita con más frecuencia de forma válida** en
tareas que nunca vio. 0 falsos positivos del gate en ambos brazos.

Latencia: L1 base p50/p95 61,9/132,7 s vs v10 66,4/147,6 s (sin mejora, se
declara); L2 base 47,2/122,4 s vs v10 **40,7/78,2 s**.

## 5. Aplicación de la regla congelada

| Condición | Resultado |
|---|---|
| McNemar p<0,05 en L1+L2 | **Sí** (p=2,0e-05) |
| Δ ≥ 10 pp | **Sí** (+10,9 pp; IC95 [+5,7, +16,7]) |
| Éxitos en ≥4 familias | **Sí** (18 familias, 16 solo-v10) |

→ **Nota 13: 50 → 60.** Es la primera vez que se cumple el criterio completo, y
se cumple con el umbral que se fijó **antes** de ver el resultado, no ajustándolo
después.

## 6. Qué NO se puede afirmar (Reglas 24 y 27)

- **No** es generalización a SWE: son operaciones simples de un fichero.
- **No** hay comparación de tamaños (0,5B vs 1,5B/3B): no se declara techo ni
  ausencia de techo.
- Una semilla principal (42). La replicación con 43/44 está en curso y se
  publicará aparte, con o sin acuerdo.
- La ablación de recuperación sigue sin hacerse porque el profesor local no
  produjo errores reales que capturar; **no se inventaron**.
- Los dos fallos de infraestructura (base caído; Ollama 7B ocupando GPU) se
  detectaron, se marcaron **inválidos** y no entran en ningún cálculo. El arnés
  ahora falla rápido en ambos casos (`check_endpoint`, `--max-timeout-rate`).

## 7. Comparación de la curva completa

| Alumno | Test | ID/OOD | Base | Alumno | p |
|---|---|---|---:|---:|---|
| v7 | `tasks_v1` | ID | 2/32 | 11/32 | 0,0039 |
| v8 | `canary_v2` | semi | 0/16 | 5/16 | 0,0625 |
| v8 | `canary_v3` | OOD familia | 0/96 | 7/96 | 0,0156 |
| v9 | `canary_L1` | OOD familia+estilo | 3/96 | 4/96 | 1,0 |
| **v10** | **L1+L2** | **OOD familia+estilo** | **3/192** | **24/192** | **2,0e-05** |

v9 sirvió para descubrir el confundidor; v10 lo corrige y supera el umbral. Esa
es la secuencia honesta: refutar primero, arreglar después.

## 8. Por qué 60 y no más

La nota 60 refleja: mecanismo neuronal propio (LoRA), datos generados por
profesor local, efecto grande y significativo en OOD real, repartido entre
familias, con potencia declarada. No refleja capacidad SWE (categoría 14, 45) ni
comparación de escalas.

---

Assisted-by: DeepSeek V4.1 Flash (refuseless) — agente; revisión humana pendiente.
Entrenamiento e inferencia 100 % locales. Uso cloud: ninguno.

## 9. Replicación con semilla 43 (publicada el 2026-12-20)

El pre-registro v10 fijó 3 semillas (42, 43, 44). La 43 se entrenó con
exactamente el mismo dataset y hiperparámetros, cambiando **solo** `--seed`.

| Set | Base | v10 semilla 43 | Diferencia | McNemar |
|---|---:|---:|---:|---|
| L2 (96) | 2/96 · 2,1 % | 17/96 · 17,7 % | +15,6 pp | **p=0,00027** |

- **Bootstrap por familia** (32 conglomerados): IC95 excluye 0.
- 4 timeouts base / 1 adaptado (<35 %), **0 falsos positivos** en ambos brazos.
- Mutaciones válidas: base 62/198 (31,3 %) → v10 141/228 (61,8 %).
- Latencia p50/p95: base 25,2/157,3 s → v10 **20,2/36,4 s**.
- Choose el mismo efecto y la misma significación que la semilla 42 en L2:
  la mejora **no depende de la semilla de entrenamiento**.

Los tres ficheros crudos (`L2-base-vs-v10-seed4{2,3,4}.json`) alimentan
`scripts/seed_variance.py`, que reporta la varianza entre semillas y un
McNemar estratificado, sin mezclar pares de semillas distintas.

## 10. Semilla 44 y resumen de 3 semillas (2026-12-20)

La semilla 44, con el mismo dataset e hiperparámetros, también se evaluó en L2:

| Set | Base | v10 semilla 44 | Diferencia | McNemar |
|---|---:|---:|---:|---:|
| L2 (96) | 2/96 · 2,1 % | 12/96 · 12,5 % | +10,4 pp | **p=0,0129** |

- **Bootstrap por familia** (32 conglomerados): IC95 [+3,1, +18,8], excluye 0.
- 4 timeouts base / 0 adaptado, **0 falsos positivos** en ambos brazos.
- Mutaciones válidas: base 57/202 (28,2 %) → v10 163/264 (61,7 %).

**Resumen de las 3 semillas pre-registradas en L2** (`scripts/seed_variance.py`):

| Semilla | Base | v10 | Diferencia | McNemar | Familias |
|---|---:|---:|---:|---:|---:|
| 42 | 0/96 | 15/96 | +15,6 pp | 6,1e-05 | 10/32 |
| 43 | 2/96 | 17/96 | +15,6 pp | 2,7e-04 | 11/32 |
| 44 | 2/96 | 12/96 | +10,4 pp | 1,3e-02 | 10/32 |
| **Media** | — | — | **+13,9 pp** | 3/3 significativas | sd 3,0 pp |

El McNemar estratificado (discordancias sumadas entre semillas) da
base_only=3, adapted_only=43, p≈0. La mejora es estable y no depende de la
semilla de entrenamiento: las tres superan el umbral de significación y todas
tienen 0 falsos positivos. Esto **completa el plan de 3 semillas** del
pre-registro y refuerza la nota 60, que no se sube más sin un experimento nuevo
pre-registrado (transferencia a SWE o comparación de tamaños).

## 11. Control ID: la diversidad de estilos no degrada el dominio visto

Para descartar que los 8 estilos de entrenamiento hubieran sacrificado el ajuste
in-distribution, se evaluó `tasks_v1` (32 tareas, familias vistas) con el
adaptador primario (semilla 42):

| Set | Base | v10 | Diferencia | McNemar |
|---|---:|---:|---:|---:|
| `tasks_v1` (32, ID) | 3/32 · 9,4 % | **11/32 · 34,4 %** | +25,0 pp | **p=0,0078** |

- 0 timeouts, **0 falsos positivos**; 8 tareas solo-v10, 0 solo-base.
- Iguala el mejor resultado ID previo del proyecto (v7: 11/32) **y además**
  transfiere OOD (secciones 3–10). No hay intercambio ID↔OOD: ambos mejoran.

Con esto la secuencia queda cerrada: el mismo alumno mejora en familias
entrenadas (ID) y en familias **y** estilos no vistos (OOD), con 3 semillas y sin
falsos positivos. La nota 13 se mantiene en 60; superarla exige un experimento
nuevo pre-registrado (transferencia a SWE o comparación de tamaños).
