# Medición — especialización 3B con parches gold reales (P4, 2026-12-24)

**Reglas:** 12, 13, 15, 17, 18, 22, 24, 26, 28.
**Categoría:** 14 (la nota **no sube** con esta medición).
**Run adaptador:** `especializacion-swe-real-20261224`.
**Control pareado:** `control-block-v10-20261224`.
**Pre-registro:** `DOCS/PREREGISTRO_SWE_REAL_3B_2026-12-24.md` (RP-2026-012).

## 1. Qué se midió

Piloto autorizado por el operador: entrenar un Qwen2.5-3B-Instruct con QLoRA
sobre parches gold reales del split `train` de SWE-bench, usando repositorios
distintos de la muestra de evaluación, y compararlo con el modelo base bajo el
mismo andamiaje Agentless block.

- Datos: **328 train / 82 val**; repos `conan-io/conan`, `celery/celery`,
  `docker/compose`; 283 ejemplos usables a 1536 tokens.
- Entrenamiento: QLoRA NF4 r16/α32, lr 2e-4, **2 épocas**, `max_seq_len` 1536,
  327/328 muestras, `train_loss` **0,0740**, runtime **4582 s** (76,4 min).
- Adaptador convertido a GGUF y servido como `lai-swe-real-3b:latest`.
- Evaluación: 29 tareas S0-válidas, `--agentless --agentless-mode block`,
  `--no-oracle-hints`, sin `FAIL_TO_PASS`/`PASS_TO_PASS` en el prompt, red
  `none`, evaluación oficial.
- **Control pareado**: mismo andamiaje Agentless block con
  `lai-v10-3b-chat:latest` (modelo base). Sin este control, el resultado del
  adaptador estaría confundido con el cambio de `lai auto` a Agentless block.

## 2. Resultado

| Brazo | Intentos | Con parche | Evaluadas | Vacías | Resueltas | Infra |
|---|---:|---:|---:|---:|---:|---:|
| Baseline `lai auto` | 29 | 18 | 18 | 11 | **0** | 0 |
| **Adaptador + block** | 29 | 20 | 20 | 9 | **0** | 0 |
| **Control base + block** | 29 | 18 | 18 | 11 | **0** | 0 |

- **Ganancias del adaptador frente al control: 0.**
- **Regresiones: 0.** McNemar exacto `b=0, c=0`, **p=1,0**.
- 0/29 en los tres brazos; cota superior 95 % por regla del tres ≈3/29 =
  **10,3 %** (Wilson [0–11,7 %]).
- El adaptador generó 2 parches aplicables más que el control (20 vs 18),
  pero **ninguno resolvió**. No se puede atribuir una mejora de capacidad.
- En los parches evaluados, el adaptador rompió `PASS_TO_PASS` en **5/20**;
  el control en **11/18**. El adaptador no mejora la resolución; solo cambia
  el perfil de fallos.

## 3. Lectura honesta

- La especialización con 328 parches reales de repos disjuntos **no transfiere**
  a la muestra SWE de django/sympy/sphinx/matplotlib/scikit-learn en este
  piloto.
- El control demuestra que el 0/29 **no se explica solo por el andamiaje**:
  el modelo base con Agentless block también resuelve 0/29.
- El cuello sigue siendo **capacidad semántica y datos**: formato, localización
  y aplicación de parches ya funcionan; la corrección no.
- No se sube la nota 14. **Sigue en 45/100.**

## 4. Qué NO se puede concluir

- No prueba que un 3B no pueda mejorar con más datos, mejores trayectorias o
  un currículo distinto.
- No prueba que el adaptador sea inútil en su distribución de entrenamiento;
  solo que no transfiere a estas 29 tareas.
- El piloto es pequeño (328 ejemplos, 2 épocas, 3 repos) y de un solo seed.
- La muestra de evaluación es n=29; el resultado es exploratorio y no una
  estimación de capacidad general.

## 5. Siguiente camino (si se continúa)

1. **RAG de correcciones verificadas** del split train, con auditoría de
   contaminación (excluir archivos/funciones de la muestra y tests).
2. **Más datos reales** y currículo por repositorio, con validación separada;
   no reutilizar las 29 tareas.
3. **Trayectorias verificadas** (solo parches que pasan tests) si hay una
   fuente local/abierta; no destilar datos no verdes.
4. **Cribado de otro modelo local ≤3B** con pre-registro; no asumir que
   “Coder” o más parámetros ganan.

No se propone modelo mayor ni cloud: la restricción se mantiene.

## 6. Evidencia

- `swebench/data/evaluation/especializacion-swe-real-20261224/report.{json,md}`
- `swebench/data/evaluation/control-block-v10-20261224/report.{json,md}`
- `swebench/data/predictions/especializacion-swe-real-20261224.{jsonl,meta.json,config.json}`
- `swebench/data/predictions/control-block-v10-20261224.{jsonl,meta.json,config.json}`
- `experiments/swe_specialize_real/adapter/metrics.json`
- `experiments/swe_specialize_real/`
- `swebench/data/registry.jsonl`

Assisted-by: DeepSeek V4.1 Flash (opencode)
Revisado-por: pendiente de revisión humana
