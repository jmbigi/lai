# Medición — reparación guiada por tests con 3B local, sin modelos mayores (2026-12-24)

**Reglas:** 12, 15, 17, 18, 21, 22, 24, 26, 28. **Categoría:** 14 (componente;
**la nota no cambia**). **Pre-registro:** `DOCS/PREREGISTRO_SWE_BUSQUEDA_2026-12-24.md`.

## 1. Diseño ejecutado

- Modelo: `Qwen2.5-3B-Instruct`, 4-bit NF4, `max_new_tokens` 400, sin adaptador.
- Tareas: las **20 held-out** de S6 (`test_tasks.jsonl`, módulos `bestof_metrics`
  y `locate_hint`), nunca usadas para entrenar.
- Brazo A (`single`): 1 propuesta greedy, edición de **solo la función
  objetivo** con `ast`, sin feedback.
- Brazo B (`search`): 4 candidatos por ronda (T=0,8), 2 rondas, el mejor
  candidato parcial inicia la ronda siguiente con la salida de tests.
- Control ya medido: diff de una sola pasada sobre las mismas 20 tareas
  (`results/base_test.json`).
- Oráculo: `pytest -q <test_file>` real; éxito = returncode 0.

## 2. Validez del arnés (G0)

Sustituir la función de referencia (`correct`) en el archivo con bug:
**20/20 pasan**; el archivo con bug falla. El camino determinista (parseo,
localización por `ast`, reemplazo, ejecución) es correcto; lo que se mide es la
propuesta del modelo. Tests: `swebench/test_scoped_repair.py` (8) y
`experiments/swe_train_s6/test_repair_search.py` (3).

## 3. Resultados

### 3.1 n=20 — control vs edición AST de una propuesta

| Brazo | Resueltas | Edición aplicable |
|---|---:|---:|
| Diff de una pasada (control) | **0/20** | 11/20 (9 con `Hunk #1 FAILED`) |
| Edición AST, 1 propuesta | **3/20** (15 %) | **19/20** (1 propuesta sin parsear) |

- Wilson 95 % para 3/20: **[0,052; 0,360]** — PRELIMINAR.
- McNemar exacto vs 0/20: 3 discordancias, **p=0,25** → **no significativo**.
- 16/20 quedan a **≤3 tests** de pasar; 19/20 producen una edición sintácticamente
  válida.
- Por familia: `bestof_metrics` 1/10, `locate_hint` 2/10.

### 3.2 n=10 — búsqueda con feedback de tests (`search`)

| Brazo | Resueltas | Generaciones |
|---|---:|---:|
| Edición AST, 1 propuesta | 1/10 | 10 |
| Búsqueda 4×2 + feedback | **1/10** | 26 (2,6×) |

- Misma tarea resuelta (`locate_hint-001`); McNemar p=1,0.
- El feedback **sí** mejoró el progreso parcial en 1 tarea
  (`bestof_metrics-001`: 3 → 1 test fallando), pero **no cruzó a resuelta**.

### 3.3 Exploratorio — 2 rondas greedy sobre el complemento (n=10)

`results/scoped_single2r_s6c.json`: **2/10**, idéntico al brazo de 1 ronda
(2/10). La segunda ronda no convirtió ninguna tarea.

## 4. Lectura

1. **El arnés es el cambio grande y reproducible:** la aplicabilidad pasa de
   11/20 a 19/20 y desaparece el fallo "hunk no aplica". Es una propiedad del
   procedimiento, no una casualidad estadística.
2. **La corrección semántica no mejora con más muestreo ni con feedback de
   tests** en este 3B: 3/20 vs 0/20 no es significativo (p=0,25) y la búsqueda
   con 2,6× más generaciones no añade ninguna resolución.
3. **Sesgo declarado:** el feedback usa la misma suite pública del repositorio
   (lo que ve un desarrollador), no los tests ocultos de SWE-bench. Este
   experimento mide reparación repo-level con suite pública; **no** es pass@1
   SWE-bench ni sube la nota 14.
4. **Bug de arnés detectado y corregido:** el CLI aplicaba `--rounds 2` también
   al brazo `single`, convirtiéndolo en "2 rondas greedy con feedback". Se fijó
   a 1 ronda; la corrida afectada quedó como exploratoria
   (`scoped_single2r_s6c.json`) y el brazo limpio se reejecutó
   (`scoped_single_s6c.json`). Los resultados de n=10 publicados usaron el
   código correcto (1 ronda).

## 5. Qué NO se concluye

- No hay capacidad SWE demostrada: 3/20 en módulos pequeños, suite pública.
- No se sube la nota 14: faltan SWE real n≥30, Δ≥10 pp, McNemar p<0,05 y
  oráculo íntegro.
- No se atribuye la mejora al modelo: el modelo es el mismo; la variable es el
  arnés.
- No se repite el error de presentar componentes sintéticos como SWE.

## 6. Siguiente paso (sin modelos mayores)

1. Mantener el arnés AST como camino por defecto del experimento SWE.
2. Cambiar **una** variable: datos/entrenamiento con la **misma granularidad**
   (función completa con contexto de archivo), generados desde módulos reales
   con mutaciones y verificación por tests.
3. Solo si hay Δ≥10 pp con n≥30 y McNemar p<0,05 se plantea tocar la nota.

## 7. Artefactos y reproducción

```bash
# validez del arnés (20/20) y tests
python3 -m pytest swebench/test_scoped_repair.py experiments/swe_train_s6/test_repair_search.py -q

# brazo A, n=20 (dos mitades held-out)
python3 experiments/swe_train_s6/repair_search.py --mode single --load-in-4bit \
  --tasks experiments/swe_train_s6/heldout_s6b.jsonl --json-out experiments/swe_train_s6/results/scoped_single.json
python3 experiments/swe_train_s6/repair_search.py --mode single --load-in-4bit \
  --tasks experiments/swe_train_s6/heldout_s6c.jsonl --json-out experiments/swe_train_s6/results/scoped_single_s6c.json

# brazo B, n=10
python3 experiments/swe_train_s6/repair_search.py --mode search --samples 4 --rounds 2 --load-in-4bit \
  --tasks experiments/swe_train_s6/heldout_s6b.jsonl --json-out experiments/swe_train_s6/results/scoped_search.json
```

Resultados: `experiments/swe_train_s6/results/scoped_{single,single_s6c,single2r_s6c,search}.json`.

Assisted-by: DeepSeek V4.1 Flash (opencode)
Revisado-por: pendiente de revisión humana
