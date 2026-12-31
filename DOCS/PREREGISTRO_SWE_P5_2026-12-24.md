# Pre-registro P5 — especialización 3B con datos reales a mayor escala (2026-12-24)

**Reglas:** 0, 12, 15, 17, 18, 22, 24, 26, 28.
**Categoría:** 14. **La nota no sube sin superar la puerta.**
**Estado:** congelado antes de construir el dataset y antes de entrenar.
**Motivación:** P4 usó solo 328 parches de 3 repos y dio **0/29**; el control
base+block también 0/29. Este es el **esfuerzo grande** solicitado: aumentar la
escala y diversidad de datos reales, manteniendo ≤3B, local y sin tests ocultos.

## 1. Hipótesis

Un Qwen2.5-3B-Instruct con QLoRA entrenado con **≈1.000 parches gold reales**
de 8 repositorios (disjuntos de la evaluación) generaliza mejor que el piloto
P4 (328 parches) y supera la puerta pareada en las 29 tareas S0-válidas.

**Puerta:** ≥6 ganancias netas y 0 regresiones (McNemar exacto bilateral
p<0,05 a n=29). **Falsación:** <6 ganancias, cualquier regresión, o fallo de
integridad/entrenamiento. En ese caso: negativo, 14 sigue 45.

## 2. Datos (una sola variable: escala/diversidad)

- Fuente: `princeton-nlp/SWE-bench` split `train` (19.008 filas).
- Corpus base: `experiments/swe_rag/corpus.jsonl` (2.500 parches, 15 repos,
  SHA-256 `3b9f99b1…`), sin repos ni IDs de evaluación y sin tests.
- Repos previstos: conan, celery, compose, conda, prefect, dagster, GitPython,
  spaCy. Clones locales en `experiments/swe_specialize_real/repos/`.
- Filtros: un archivo `.py` no-test, un hunk, parche aplicable, bloque
  corregido que compila; tamaño acotado; sin `test_patch`.
- Objetivo: **≈1.000 ejemplos**; split determinista 80/20 (seed 42), hashes
  congelados. Si no se alcanzan 800, se documenta y se decide antes de entrenar.
- **Contaminación:** repos de entrenamiento disjuntos de django/sympy/sphinx/
  matplotlib/scikit-learn; IDs de `SWE-bench Verified` excluidos; tests y
  `test_patch` fuera; no se usa la muestra de evaluación.

## 3. Entrenamiento

- Base: `/home/kubuntu/models/hf/Qwen2.5-3B-Instruct` (≤3B).
- QLoRA NF4 r16/α32, lr 2e-4, `max_seq_len` 1536, batch 1, grad-accum 8,
  seed 42, GPU local.
- **Épocas:** 2 si el tiempo lo permite; si el dataset supera 900 ejemplos y el
  entrenamiento excede 4 h, se permite **1 época** documentada como “P5-1ep”
  para acotar el coste. No se cambia el resto de la receta.
- Validación solo para early stopping; nunca con el test SWE.
- Salida: `experiments/swe_specialize_real/adapter_p5/`, métricas con hashes y
  parámetros entrenables.

## 4. Evaluación

- Muestra primaria: **29 tareas S0-válidas** (excluida
  `django__django-10097`).
- Control ya medido: `lai-v10-3b-chat` + Agentless block **0/29**.
- Adaptador: convertir a GGUF y servir como `lai-swe-p5-3b:latest`.
- Arnés: `--agentless --agentless-mode block`, `--no-oracle-hints`,
  `--timeout 600`, red `none`, script oficial.
- Comparación pareada; ganancias/pérdidas; McNemar; Wilson; parches vacíos e
  infra separados.

## 5. Criterio de parada

- Si el dataset no llega a 800 ejemplos válidos: no entrenar; documentar.
- Si el entrenamiento falla/OOM: aplicar fallback de contexto ya probado
  (1536→1280) y documentar; no ocultar.
- Si el adaptador produce 0 parches aplicables o 0 ganancias: publicar negativo
  y no repetir el mismo experimento.
- Si hay 1–5 ganancias: no concluyente; no sube la nota.
- **No** se ajusta contra las 29 tareas ni se usan tests ocultos como pistas.

## 6. Tiempo y límites

- Construcción de datos: 1–2 h (clones + checkouts + filtros).
- Entrenamiento: 2–4 h según 1/2 épocas y temperatura.
- Evaluación: 20–40 min. **Total: 4–6 h.**
- P4 ya mostró que 328 ejemplos no transfieren; este experimento prueba si la
  **escala/diversidad** cambia el resultado. La probabilidad sigue siendo
  incierta y se declara.

## 7. Artefactos

- `experiments/swe_specialize_real/corpus.jsonl` (o `p5_corpus.jsonl`)
- `experiments/swe_specialize_real/p5_{train,val}.jsonl`
- `experiments/swe_specialize_real/adapter_p5/`
- `swebench/data/predictions/p5-3b-*`
- `DOCS/MEDICION_P5_3B_2026-12-24.md`

## 8. Enmienda P5-716 (2026-12-24, antes de entrenar)

El dataset construido alcanzó **716 ejemplos válidos** (572 train / 144 val),
por debajo del objetivo de 800. Decisión registrada antes de entrenar:

- Se conserva la formulación y los 8 repositorios; no se añaden repos de
  evaluación.
- Se ejecuta como **P5-716**, un piloto de escala **2,18× P4** (716 vs 328),
  porque es el máximo construido con los clones disponibles y el tiempo
  acordado. No se cambia el modelo, el prompt ni la puerta.
- Hashes: train `de11fb4e75f795a9f93a4f7145f441e41a6ef531b7623907937df611ec940656`;
  val `3d36916a86d6c22081eeb2ff554ef8791b5cff38c044148ea5316c9aa9288720`.
- Se mantiene **2 épocas** si el tiempo lo permite; si el entrenamiento excede
  4 h, se documenta el corte y se evalúa el checkpoint disponible. La puerta
  sigue siendo ≥6 ganancias netas y 0 regresiones.
## 9. Enmienda P5-G — validación gradual (2026-12-24, antes de reiniciar)

Por petición del operador, la validación deja de ser una sola pasada de 144
ejemplos al final de cada época:

- `--eval-steps 16 --save-steps 16 --eval-max-samples 8 --early-stopping-patience 2`.
- Cada 16 pasos se evalúan **8 ejemplos fijos** de validación y se guarda un
  checkpoint; el `eval_loss` aparece en el log de forma gradual.
- El subconjunto de 8 se usa solo para early stopping; **la evaluación final de
  capacidad sigue siendo SWE n=29** con el oráculo oculto.
- Se mantienen modelo, datos, prompt, 2 épocas y puerta. El cambio es de
  **frecuencia de validación/checkpoint**, no del criterio.
- Si el entrenamiento se corta, se puede evaluar el último checkpoint; no se
  declara capacidad con `eval_loss`.

Assisted-by: DeepSeek V4.1 Flash (opencode)
Revisado-por: pendiente de revisión humana
