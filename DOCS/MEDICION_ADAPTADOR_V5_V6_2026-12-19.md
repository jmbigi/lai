# Medición: adaptadores v5 y v6 (datos curados y balanceados) (2026-12-19)

**Pre-registro base:** `DOCS/PREREGISTRO_ADAPTADOR_V4_2026-12-19.md` (misma
receta; v5/v6 son iteraciones de **datos**, declaradas aquí).
**Reglas:** 12, 15, 18, 19, 21, 22, 24, 26. **REQ-013/REQ-060. Categoría 13.**

---

## 1. Qué se cambió (solo datos, modelo y receta idénticos)

| Versión | Datos | Resultado |
|---|---|---|
| v2 | 664 tool-call + 24 trayectorias | mutaciones 51 %, cierre 0–9 % |
| v3 | +540 contenido sin archivo | mutaciones 24 %, cierre 0/16 |
| v4 | +378 transcripciones edit | fijó `src/main.rs`, 0 mutaciones (gate) |
| **v5** | tool-call **curado** (rutas balanceadas, 372) + 378 transcripciones | sesgó a `edit`: 0 mutaciones en el gate |
| **v6** | tool-call **original** (664) + 200 transcripciones de **creación** + 378 de edición | 1/8 en smoke; **1/32 vs 3/32** en el set completo |

## 2. Resultado de v6 (el mejor de los tres)

| Set | Base | v6 | McNemar | Mutaciones | p50 / p95 |
|---|---:|---:|---|---|---|
| smoke (8) | 0/8 | **1/8** | p=1,0 | 40,0 % → **52,9 %** | 17,8 / 145,2 s → 11,0 / **17,8 s** |
| `tasks_v1` (32) | **3/32** | 1/32 | p=0,625 | — | 17,5 / 116,3 s → 15,5 / **18,0 s** |

- **No mejora el cierre** (de hecho baja en el set completo).
- **Sí mejora la latencia**: p95 116 s → 18 s (6,5×) y la tasa de mutaciones
  válidas en el smoke (40 % → 53 %).

## 3. Lectura acumulada (6 adaptadores)

| Intento | Qué aprendió | Cierre |
|---|---|---|
| v2 | formato de tool call | 0–9 % (igual que base) |
| v3 | contenido sin archivo → alucina `old_string` | 0 % |
| v4 | fija la ruta dominante del dataset | 0 % (gate) |
| v5 | fija `edit` por sesgo de datos | 0 % (gate) |
| v6 | formato + creación/edición balanceada | 3 % → 3 % (sin cambio) |

Conclusión honesta y repetida: en 0,5B, **la especialización sintética compra
formato y velocidad, no corrección semántica**. El cuello es capacidad del
modelo base; insistir con más plantillas no lo mueve.

## 4. Decisión

- **Nota 13 se queda en 50.** Ningún adaptador nuevo justifica subir: el cierre
  no mejora y v6 incluso baja.
- Se conservan los generadores y datasets (`gen_direct_v3.py`,
  `gen_edit_transcripts_v4.py`, `curate_toolcall_dataset.py`) y los adaptadores
  como evidencia; no se despliega ninguno.
- Se documenta el **sesgo de datos** como causa principal de los fallos v4/v5:
  el dataset original sobrerrepresenta `src/main.rs` y `edit`.

## 5. Siguiente paso con base medida (sin subir parámetros)

1. **Data flywheel con profesor local**: usar el 7b (ya local) para generar
   trayectorias **verificadas** en tareas nuevas y entrenar al 0,5B solo con las
   que pasan el test (rejection sampling, arXiv:2305.02301). El modelo
   desplegado sigue siendo 0,5B (más liviano).
2. **Curar el dataset de origen**: deduplicar rutas y balancear `write_file` vs
   `edit` (ya hay herramienta: `scripts/curate_toolcall_dataset.py`).
3. Medir con el mismo gate y n=32; subir la nota solo si el cierre mejora con
   p<0,05.

## 6. Límites

- Corridas con n=8 (smoke) y n=32; un modelo base y una receta.
- El smoke y el set completo discrepan (1/8 vs 1/32): más evidencia de que n=8
  no es fiable.
- Los adaptadores están en directorios ignorados por git (tamaño); se
  reproducen con los generadores y `train_lora.py`.

---

Assisted-by: DeepSeek V4.1 Flash (refuseless) — agente; revisión humana
pendiente. Entrenamiento e inferencia 100 % locales.
