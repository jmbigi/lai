# Medición — Especialización con receta ajustada (2026-12-23)

**Reglas:** 12, 18, 22, 24. **Pre-registro:**
`DOCS/PREREGISTRO_ESPECIALIZACION_RECETA_2026-12-23.md`.
**Estado:** terminado; **resultado negativo** (sin mejora).

## 1. Qué se entrenó

- Datos: 24 train + 5 validación (9 tareas de IA + 20 Q&A de LAI, split
  determinista).
- Receta: Qwen2.5-1.5B-Instruct, QLoRA NF4 r16/α32, dropout 0,05, lr 2e-5,
  10 épocas con early stopping, grad-accum 1, `max_seq_len` 384, seed 42.
- Resultado del entrenamiento: early stop en **época 6 / 144 pasos**,
  train_loss 2,506.
- Adaptadores enfocados adicionales: código (7 train/2 val) y conocimiento
  (17 train/3 val), misma receta.

## 2. Evaluación (casos ampliados)

Test retenido: **9 tareas de IA** + **12 preguntas LAI** = **21** (no usado en
train ni para elegir checkpoint).

| Brazo | IA | LAI | Combinado |
|---|---:|---:|---:|
| Base 1.5B | 3/9 | 1/12 | **4/21** |
| Especializado combinado 1.5B | 3/9 | 1/12 | **4/21** |
| Adaptadores enfocados (código/knowledge) | 3/9 | 1/12 | **4/21** |
| Base 3B (sin especializar) | 3/9 | 1/12 | **4/21** |

- **0 discordancias** por ítem entre los cuatro brazos.
- El banco **no está saturado** (4/21), así que el empate no es techo del test:
  los modelos fallan las mismas tareas de razonamiento/código y conocimiento.
- El 3B no mejora al 1.5B en esta muestra: el tamaño no fue la palanca.

## 3. Lectura

- La especialización con **24 ejemplos** y esta receta **no produce mejora
  medible**: ni en código de IA ni en conocimiento LAI. Tampoco empeora (a
  diferencia del adaptador agresivo previo, que olvidó).
- “Mejores parámetros” (lr bajo, rank 16, validación, early stop) evitaron el
  daño, pero no añadieron capacidad. El cuello es **datos/estrategia**, no el
  ajuste fino de hiperparámetros con 24 ejemplos.
- El siguiente paso no es re-tuning sobre el mismo test: es **más datos
  verificados** y **RAG con citas** para conocimiento, con n≥30 y pre-registro.

## 4. Límites

n=21 (<30, PRELIMINAR); un modelo por tamaño; tareas de un archivo; scorer de
LAI por palabras clave; adaptadores entrenados solo con 24 ejemplos. No
generaliza a otros regímenes.

## 5. Artefactos

`experiments/specialization_ab/{build.py,build_focused.py,adapter*,results/}`,
`experiments/ai_challenges/` (18 tareas), `experiments/lai_knowledge/`
(20 train/12 test).

Assisted-by: DeepSeek V4.1 Flash (opencode)
Revisado-por: pendiente de revisión humana
