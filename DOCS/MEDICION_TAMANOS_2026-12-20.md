# Medición: comparación de tamaños 0,5B / 1,5B / 3B (2026-12-20)

**Pre-registro:** `DOCS/PREREGISTRO_TAMANOS_2026-12-20.md` (congelado antes de
medir). **Reglas:** 12, 15, 18, 19, 22, 24, 26, 28. **Categoría 13.**
**Crudos:** `experiments/agentic_ab/runs/L2-base15-vs-v10_15.json` (y el 3B
cuando cierre).

---

## 0. Desviación de infraestructura declarada

El `llama-server` de esta máquina está compilado **sin CUDA** (`--list-devices`
→ none) y recompilarlo falla con CUDA 12.9 por incompatibilidad glibc/nvcc.
En CPU, 96 tareas tardaban ~1 min cada una (>90 min por brazo, inviable para
tres tamaños). Para usar la GPU, los modelos de 1,5B/3B se sirven con **Ollama**
(GGUF q4_k_m + LoRA convertido), y cada tamaño se compara **contra su propia
base en el mismo backend**. La comparación 0,5B de v10 se hizo con
`llama-server`; se declara como diferencia de backend entre filas, no dentro de
una fila.

Los brazos de cada tamaño se ejecutan **en pasadas separadas**
(`--only-arm` + `scripts/merge_ab_arms.py`) porque Ollama en 8 GB expulsa el
modelo al alternar: una carga por brazo evita swaps y mide lo mismo.

## 1. Resultado 1,5B (completo)

La corrida CPU inicial se **abortó** y se conserva marcada
(`L2-15b-CPU-ABORTADO.log`); no entra en ningún cálculo.

| Set | Base 1,5B | v10 1,5B | Δ | McNemar | IC95 bootstrap (familia) |
|---|---:|---:|---:|---:|---|
| `canary_L2` (96) | **22/96 · 22,9 %** | **24/96 · 25,0 %** | **+2,1 pp** | **p=0,86** | [−11,5, +15,6] |

Lectura según la regla pre-registrada, **antes** de ver el resultado:

- Desenlace **5 («no concluyente»)**: p ≥ 0,05 e IC95 incluye 0 y +10 pp.
- La discordancia **no** era baja: 30 de 96 pares (q=31 %), 14 a favor de la base
  y 16 del adaptado. Con 30 discordancias el **MDE es 15,6 pp**, así que un
  efecto de +2 pp es varias veces menor que lo detectable con n=96: falta
  potencia, pero además el efecto observado es pequeño.
- **No** se declara «la especialización no escala»: sería sobreinterpretar un
  test sin potencia. Tampoco se declara que escala.
- La base de 1,5B ya resuelve 22,9 % (frente a 0–2 % de la 0,5B): el margen del
  banco se reduce, coherente con `H1` (rendimientos decrecientes por techo del
  banco, no del modelo). El banco **no** está saturado (22,9 % < 80 %).
- 0 falsos positivos; mutaciones válidas 234/329 (71 %) en el adaptado.

## 1b. Bug corregido en el arnés durante esta medición

`agentic_ab.mde_paired` dividía el desplazamiento entre las **discordancias**
en vez de entre los **pares totales**, inflando el MDE por el factor
`n_pairs/n_discordant` (en 1,5B: 50 pp en vez de 15,6 pp). Corregido; ahora
coincide exactamente con `scripts/paired_power.py` (vía independiente) para
(96,30), (96,15), (192,12) y (32,10), con 2 tests de regresión. Los MDE
publicados antes de esta fecha que salieron de esta función deben leerse con la
corrección; el análisis de v10 usó `paired_power.py`, no esta función, así que
**no** cambia.

## 2. Qué implica para la nota 13

Se mantiene en **60**. El comparativo de tamaños no la sube (no hay Δ grande) ni
la baja (no hay evidencia de que la técnica deje de funcionar; solo falta
potencia a 1,5B con este n).

## 3. Desviación del 3B (QLoRA) — declarada antes de ver su resultado

El 3B en fp16 agotó los 8 GB de VRAM a los 125 pasos de entrenamiento (OOM
real, log `train_v10_3b.log`). Según el pre-registro, se documenta la
desviación: el 3B se entrena con **QLoRA 4-bit NF4** (mismo dataset, mismos
hiperparámetros, misma seed). La comparación de Δ entre 0,5B/1,5B (LoRA fp16) y
3B (QLoRA) queda confundida por la cuantización; se interpretará con esa
limitación y no se usará para declarar un techo de capacidad.

## 4. Resultado 3B (QLoRA 4-bit)

Base 3B servido en Ollama (q4_k_m) y adaptado 3B (QLoRA, mejor checkpoint
epoch 1, eval_loss 0,0739) en el mismo backend, brazos en pasadas separadas.

| Set | Base 3B | Adaptado 3B | Δ | McNemar | IC95 bootstrap (familia) |
|---|---:|---:|---:|---:|---|
| `canary_L2` (96) | **55/96 · 57,3 %** | **62/96 · 64,6 %** | **+7,3 pp** | p=0,34 | [−6,3, +20,8] |

- Desenlace **5 («no concluyente»)** otra vez: p ≥ 0,05 e IC95 incluye 0.
- **0 familias solo-adaptado** (27/32 resueltas por ambos brazos): el 3B base
  ya resuelve la mayoría, sin margen para una diferencia grande.
- 0 falsos positivos; mutaciones válidas 138/152 (91 %) en el adaptado.
- La base sube 57,3 % y el guardián del banco sintético empieza a quedarse sin
  margen (aunque < 80 %, no es «techo del banco» según la regla 3).

## 5. Curva de tamaños (misma receta, mismo test)

| Tamaño | Base | Adaptado | Δ | p | Método |
|---|---:|---:|---:|---:|---|
| 0,5B | 3/192 (L1+L2) · 1,6 % | 24/192 · 12,5 % | **+10,9 pp** | **2,0e-05** | LoRA fp16 |
| 1,5B | 22/96 · 22,9 % | 24/96 · 25,0 % | +2,1 pp | 0,86 | LoRA fp16 |
| 3B | 55/96 · 57,3 % | 62/96 · 64,6 % | +7,3 pp | 0,34 | **QLoRA 4-bit** |

Lectura honesta: la mejora **absoluta** es mayor en 0,5B (donde la base es
débil y hay margen), y en 1,5B/3B **no se puede concluir con n=96** (efecto
menor que el MDE y bases ya altas). No hay evidencia de que la especialización
deje de funcionar; tampoco de que escale. Falta n mayor con más margen
(banco más difícil o subset de tareas que la base falla).
