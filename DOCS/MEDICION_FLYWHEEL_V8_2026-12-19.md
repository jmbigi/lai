# Medición: flywheel amplio v8 y transferencia a canario v3 (2026-12-19)

**Pre-registro:** `DOCS/PREREGISTRO_FLYWHEEL_V8_2026-12-19.md`.
**Reglas:** 12, 15, 18, 19, 21, 22, 24, 26. **REQ-013/REQ-060. Categoría 13.**
**Crudos:** `experiments/agentic_ab/runs/{tasksv1,canary2,canary3}-base-vs-v8.json`.

---

## 1. Proceso completo de especialización (v2 → v8)

| Versión | Datos / cambio | Cierre `tasks_v1` | Canario v2 | Canario v3 |
|---|---|---:|---:|---:|
| base 0,5B | sin adaptador | 2–3/32 | 0–1/16 | 0/16 |
| v2 | 664 tool-call + 24 trayectorias | 2–3/32 | 0–1/16 | — |
| v3 | +540 contenido sin archivo | 0/16 (v2 set) | 0/16 | — |
| v4 | +378 transcripciones edit | gate abortado (fija `src/main.rs`) | — | — |
| v5 | tool-call curado | gate abortado (fija `edit`) | — | — |
| v6 | +200 creación + 378 edición | 1/32 | — | — |
| **v7** | **flywheel 7b verificado (58)** + curado | **11/32** (p=0,0039) | 0/16 (sin transferencia) | — |
| **v8** | **flywheel amplio (107, 20 familias)** + curado | **13/32** (p=0,00098) | **5/16** (p=0,0625) | **2/16** (p=0,5) |

## 2. Resultado de v8 (profesor 7b → alumno 0,5B)

- Profesor: 120 tareas nuevas, 20 familias; **107/120 verificadas** (89,2 %) por
  test oculto → rejection sampling.
- Alumno: 929 ejemplos (244 tool-call curado + 107 flywheel + 578
  transcripciones); LoRA r16/α32, lr 5e-5, 3 épocas, GPU, 651 s, loss 0,069.

| Set | Base | v8 | McNemar | Mutaciones (Fisher) | p95 |
|---|---:|---:|---|---|---|
| `tasks_v1` (32) | 2/32 | **13/32** | **p=0,00098** | 24,7 % → **56,9 %** (p=0,00013) | 153,6 → 41,3 s |
| `canary_v2` (16) | 0/16 | **5/16** | p=0,0625 | 11,4 % → 39,0 % (p=0,0086) | 180,1 → 44,9 s |
| **`canary_v3` (16, familias no vistas)** | **0/16** | **2/16** | **p=0,5** | 36,5 % → 49,0 % (**p=0,235**) | 180,1 → 180,0 s |

## 3. Contraste con las hipótesis

| Hipótesis | Veredicto |
|---|---|
| H-F1: mantiene/mejora v1 y v2 | **Se cumple** (13/32 y 5/16, mejor que v7 11/32 y 0/16) |
| H-F2: transfiere a v3 con p<0,05 | **No se cumple** (cierre p=0,5; mutaciones p=0,235) |
| H-F3: no empeora coste | Se cumple en v1/v2; en v3 igual (p95 180 s) |

## 4. Lectura honesta

1. **v8 es el mejor alumno hasta ahora** en las familias entrenadas: 13/32 con
   p=0,00098 y 6,5× menos coste, y **transfiere parcialmente** a las familias del
   canario v2 (5/16), que ahora estaban representadas en el flywheel amplio.
2. **No hay transferencia significativa a familias totalmente nuevas**
   (canario v3: 2/16, p=0,5; mutaciones p=0,235). La dirección es positiva
   (+12,5 pp, +12,5 pp de mutaciones), pero n=16 no lo resuelve y la regla
   pre-registrada no se cumple.
3. Por tanto: **la nota 13 se queda en 55** (no sube a 60). Subirla exigiría
   replicar con n mayor y, sobre todo, más diversidad de familias en el
   flywheel (el 0,5B generaliza dentro de lo visto, no fuera).

## 5. Decisión

- **Nota 13 = 55** (sin cambio). Se publica el negativo de transferencia con
  intervalos y p-valores.
- **v8 se propone como opt-in** (mejor que v7 en v1 y v2), nunca por defecto; el
  despliegue por defecto sigue bloqueado.
- Siguiente paso: flywheel con más familias y **n≥51** en canario v3 con el
  mismo criterio; si cruza p<0,05, subir a 60.

## 6. Límites

- 0,5B sigue siendo el techo; n=16 en canarios.
- Familias del canario v3 son operaciones simples de Python, no repos reales.
- Una receta; sin búsqueda de hiperparámetros.
- El profesor es local; su coste no se cuenta en despliegue.

## 7. Reproducir

```bash
python3 scripts/data_flywheel.py --n 120 --seed 20261220 \
  --out experiments/especializacion/data/flywheel_v8.jsonl
python3 experiments/especializacion/train_lora.py \
  --model /home/kubuntu/models/hf/Qwen2.5-0.5B-Instruct \
  --train /tmp/v8_combined.jsonl \
  --out experiments/especializacion/out/toolcall_agentic_v8 \
  --epochs 3 --lr 5e-5 --rank 16 --alpha 32 --device cuda
python3 scripts/build_agentic_canary_v3.py
python3 scripts/validate_agentic_ab_tasks.py --canary3
# convertir con convert_lora_to_gguf.py, servir en :18082 y medir con agentic_ab.py
```

---

Assisted-by: DeepSeek V4.1 Flash (refuseless) — agente; revisión humana
pendiente. Entrenamiento e inferencia 100 % locales.
