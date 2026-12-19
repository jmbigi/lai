# Medición: data flywheel local con profesor 7b → alumno 0,5B (2026-12-19)

**Pre-registro:** `DOCS/PREREGISTRO_ADAPTADOR_V4_2026-12-19.md` (misma receta;
el flywheel se declara aquí como iteración de datos).
**Reglas:** 12, 15, 18, 19, 21, 22, 24, 26. **REQ-013/REQ-060. Categoría 13.**
**Crudos:** `experiments/agentic_ab/runs/tasksv1-base-vs-v7.json`,
`canary2-base-vs-v7.json`.

---

## 1. Método (rejection sampling con profesor local)

1. **Profesor**: `qwen2.5-coder:7b` (local, Ollama, ctx 16k) resuelve **60
   tareas nuevas** generadas con nombres y valores disjuntos de las baterías.
2. **Verificación**: cada solución se comprueba con un test oculto; solo los
   aciertos entran al dataset.
3. **Alumno**: 0,5B (el modelo desplegado, más liviano) entrenado con:
   - 244 ejemplos de tool-call **curados** (rutas balanceadas, dedup);
   - **58 trayectorias verificadas** del profesor (37 `write_file`, 20 `edit`,
     1 `replace_lines`);
   - 378 transcripciones de edición + 200 de creación.
   Total 880 ejemplos; LoRA r16/α32, lr 5e-5, 3 épocas, GPU, 606 s, loss 0,066.

Tasa de aceptación del profesor: **58/60 (96,7 %)**; 2 rechazadas por test.

## 2. Resultado (pre-registrado)

### `tasks_v1` (32 tareas; familias vistas con valores nuevos)

| Brazo | Cierre | Wilson 95 % | Mutaciones válidas | p95 | s por éxito |
|---|---:|---|---:|---|---:|
| Base 0,5B | 2/32 | [1,7 – 20,1] % | 7/67 (10,4 %) | 180,1 s | 680,0 |
| **Alumno v7** | **11/32** | **[20,4 – 51,7] %** | **38/59 (64,4 %)** | **30,1 s** | **64,1** |

- **McNemar p=0,0039** (`base_only=0`, `adapted_only=9`): mejora significativa.
- +28,1 pp de cierre; **6,4×** más rápido por éxito; 6,2× más mutaciones válidas.
- 0 falsos positivos del gate en ambos brazos.

### `canary_v2` (16 tareas; familias **no** usadas en entrenamiento)

| Brazo | Cierre | Mutaciones |
|---|---:|---:|
| Base | 0/16 | 4/10 (40 %) |
| v7 | 0/16 | 6/14 (43 %) |

- No empeora (McNemar p=1,0) pero **tampoco transfiere** a familias nuevas.

## 3. Interpretación honesta

1. **El flywheel funciona en las familias entrenadas**: el alumno 0,5B pasa de
   2/32 a 11/32 con p<0,05, sin perder formato y con 6× menos latencia.
2. **No hay transferencia a familias no vistas** (canario v2 sigue 0/16). El
   aprendizaje es de *familia*, no de razonamiento general.
3. El mérito no es «más parámetros»: el modelo desplegado sigue siendo 0,5B; el
   profesor solo genera datos verificados (Regla 26).
4. La tasa de mutaciones válidas del alumno (64,4 %) supera a la del v2 (51,2 %)
   y a la base (10,4 %), así que el formato también mejoró.

## 4. Decisión (pre-registrada)

- H-S1 se cumple: **mejora significativa en `tasks_v1` (p=0,0039) y no empeora
  en el canario**.
- **Nota 13 sube de 50 a 55.** No pasa de 60 porque la mejora no transfiere a
  familias nuevas y el techo del 0,5B sigue ahí.
- Se despliega como **opt-in** (`--model v7-0.5b` en `:18082` o el endpoint que
  corresponda), nunca por defecto, y con la compuerta de calidad medida.

## 5. Límites

- n=32 (tareas) y n=16 (canario); el canario es PRELIMINAR.
- Familias de entrenamiento y evaluación comparten **tipo** de tarea (crear,
  corregir, editar) aunque no nombres/valores: es generalización dentro de
  familia, no fuera.
- Una sola receta; no se buscaron hiperparámetros.
- El profesor es local (7b) y su coste no se cuenta en el despliegue.

## 6. Reproducir

```bash
python3 scripts/curate_toolcall_dataset.py \
  --in data/toolcall/train.jsonl \
  --out experiments/especializacion/data/toolcall_curated_v7.jsonl
python3 scripts/data_flywheel.py --n 60 \
  --out experiments/especializacion/data/flywheel_v7.jsonl
python3 experiments/especializacion/train_lora.py \
  --model /home/kubuntu/models/hf/Qwen2.5-0.5B-Instruct \
  --train /tmp/v7_combined.jsonl \
  --out experiments/especializacion/out/toolcall_agentic_v7 \
  --epochs 3 --lr 5e-5 --rank 16 --alpha 32 --device cuda
# convertir con convert_lora_to_gguf.py y servir con --lora; medir con
# scripts/agentic_ab.py (gate incluido).
```

---

Assisted-by: DeepSeek V4.1 Flash (refuseless) — agente; revisión humana
pendiente. Entrenamiento e inferencia 100 % locales.
