# Pre-registro — especialización 3B con parches gold reales del split train (2026-12-24)

**Reglas:** 0, 12, 15, 17, 18, 21, 22, 24, 26, 28.
**Categoría:** 14 (solo sube si se supera la puerta pareada completa).
**Estado:** congelado antes de entrenar y antes de ver la evaluación del adaptador.
**Run de evaluación previsto:** `especializacion-swe-real-20261224`.

## 1. Pregunta e hipótesis

**Pregunta:** ¿un Qwen2.5-3B-Instruct con QLoRA entrenado con **parches gold
reales** de tareas del split `train` de SWE-bench (repositorios distintos de la
muestra de evaluación) resuelve más tareas SWE que el baseline local
`lai-v10-3b-chat`?

**Hipótesis H1:** el adaptador mejora la resolución pareada en la muestra de 29
tareas S0-válidas. **Puerta de la categoría 14:** ≥6 ganancias netas y 0
regresiones (McNemar exacto bilateral p<0,05 a n=29; `b=6,c=0` da p=0,03125).

**Falsación:** <6 ganancias netas, o cualquier regresión, o fallo de
integridad/contaminación/entrenamiento. En ese caso se publica el negativo y
**14 sigue en 45**.

## 2. Datos y separación

- Fuente: `princeton-nlp/SWE-bench`, split **train** (19 008 filas).
- Repositorios de entrenamiento: **conan-io/conan, celery/celery,
  docker/compose**. Son disjuntos de los cinco repositorios de la muestra de
  evaluación (django, sympy, sphinx, matplotlib, scikit-learn).
- Se excluyen todos los `instance_id` de `swebench/data/instances.jsonl`
  (500 de SWE-bench Verified) y no se usa ningún `test_patch`, test oculto ni
  gold de la muestra de evaluación.
- Filtros: parche no vacío, un solo archivo `.py` no-test, un solo hunk,
  `base_commit` disponible, líneas del hunk coincidentes, bloque corregido que
  compila; tamaño de archivo ≤120 KB y ≤1500 líneas.
- Construcción: bloque de ±60 líneas alrededor del hunk; prompt con issue,
  archivo y bloque actual; completion con el bloque corregido entre
  `BLOCK_START`/`BLOCK_END`.
- Split determinista 80/20 con seed 42: **328 train / 82 val**.
- Hashes congelados:
  - `raw_train.jsonl`: `579aceeac3f41d851341477e58ef7ec953b78f735222c9989e20b82842cdb08b`
  - `train.jsonl`: `570d66e9da6473a8a67b81a221c507e0b2bef4b5e03f417825531cffbcca9595`
  - `val.jsonl`: `316209194980f3a1b7a4bff6f52c40d5c97dc8467e061e44dc19cb5edffe5204`
- El issue se recorta a 2000 caracteres y el bloque usa ±20 líneas para
  acotar el contexto; no se recorta el hunk. En 1536 tokens caben 283/328
  ejemplos de train y 72/82 de val; los demás se omiten y se registran.
- Si el hash no coincide al entrenar, **se aborta**; no se reemplaza el
  dataset a mitad del experimento.

## 3. Entrenamiento congelado

- Base: `/home/kubuntu/models/hf/Qwen2.5-3B-Instruct` (≤3B, local).
- QLoRA NF4, r16/α32, dropout 0,05, todas las lineales, lr 2e-4, 2 épocas,
  `max_seq_len` 1536, batch 1, grad-accum 8, seed 42, GPU local.
- Fallback ya probado: 2048 produce OOM en 8 GB; se baja a 1536 y, si también
  falla, a 1280, documentando el cambio. No se cambian datos ni criterio.
- Validación: `val.jsonl` solo para early stopping; no se evalúa con el test
  SWE durante el entrenamiento.
- Salida: `experiments/swe_specialize_real/adapter/` y métricas con parámetros
  entrenables, pérdida, runtime y huellas del modelo/datos.
- Si hay OOM: se reduce `max_seq_len` a 768 **antes** de cambiar datos o
  hiperparámetros, y se documenta; no se silencia el fallo.

## 4. Evaluación pareada

- Muestra primaria: las **29 instancias S0-válidas** (se excluye
  `django__django-10097`); misma muestra para baseline y adaptador.
- Baseline ya medido: `lai-v10-3b-chat` **0/29** con oráculo oculto.
- Adaptador: servir como `lai-swe-real-3b:latest` en Ollama local.
- Arnés: `swebench/run_eval.py --agentless --agentless-mode block
  --no-oracle-hints --timeout 600 --run-name especializacion-swe-real-20261224`.
  Sin `FAIL_TO_PASS`/`PASS_TO_PASS` en prompt ni `LAI_TEST_CMD`.
- Evaluación: script oficial, red `none`, 29 instancias.
- Comparación: resueltas pareadas, ganancias/pérdidas, McNemar exacto, Wilson
  por brazo. Los parches vacíos y errores de infraestructura se reportan
  separados; no se convierten en 0 de capacidad.

## 5. Criterio de parada y publicación

- **No** se ajusta el adaptador contra las 29 tareas de evaluación ni se
  reintenta con hiperparámetros tras ver el resultado.
- Si el adaptador produce 0 parches aplicables o 0 ganancias, se publica el
  negativo y se detiene la línea.
- Si hay ganancias pero <6, se publica como **no concluyente** (poca potencia)
  y no se sube la nota.
- Solo ≥6 ganancias netas y 0 regresiones habilita una revisión de la nota 14;
  la decisión final sigue las Reglas 12/21/22.
- Tiempo máximo asignado: **4 horas** de preparación/entrenamiento/evaluación;
  si se excede sin resultado, se registra el estado real y se para.

## 6. Riesgos declarados

- Entrenamiento con repositorios distintos puede no transferir a
  django/sympy/sphinx/matplotlib/scikit-learn; ese es precisamente el test.
- 328 ejemplos es un piloto, no una receta de producción; `n<1000` puede dar
  un adaptador débil.
- El prompt de bloque ±60 no cubre cambios multiarchivo ni hunks múltiples; se
  excluyen por diseño.
- La muestra de evaluación es pequeña (n=29); el resultado se publica con
  intervalo y no como capacidad general.
- SWE-bench puede tener memorización paramétrica; no se usa como prueba de
  razonamiento general.

## 7. Referencias

- SWE-bench, arXiv:2310.06770; dataset `princeton-nlp/SWE-bench` (split train).
- Agentless, arXiv:2407.01489 (localización → reparación → validación).
- QLoRA, arXiv:2305.14314; LoRA, arXiv:2106.09685.
- Negativo S6b: `DOCS/MEDICION_SWE_S6B_2026-12-24.md`.
- Baseline P3: `DOCS/MEDICION_SWE_BASELINE_N30_2026-12-24.md`.

## 8. Resultado (2026-12-24)

Piloto completado. Entrenamiento: 327/328 muestras, 2 épocas, `train_loss`
0,0740, 76,4 min. Evaluación pareada:

| Brazo | Parches | Evaluadas | Resueltas |
|---|---:|---:|---:|
| Adaptador + Agentless block | 20 | 20 | **0** |
| Control base + Agentless block | 18 | 18 | **0** |
| Baseline `lai auto` | 18 | 18 | **0** |

**0 ganancias, 0 regresiones**; McNemar p=1,0. El adaptador generó 2 parches
más que el control, pero ninguno resolvió. La especialización con 328 parches
reales de repos disjuntos **no transfiere** a estas 29 tareas en este piloto.
**Categoría 14: 45/100; la puerta no se supera.** Detalle:
`DOCS/MEDICION_SWE_REAL_3B_2026-12-24.md`.

Assisted-by: DeepSeek V4.1 Flash (opencode)
Revisado-por: pendiente de revisión humana
