# Medición: adaptador v4 con transcripciones (2026-12-19)

**Pre-registro:** `DOCS/PREREGISTRO_ADAPTADOR_V4_2026-12-19.md`.
**Reglas:** 12, 15, 18, 19, 21, 22, 24, 26. **REQ-013/REQ-060. Categoría 13.**
**Crudo:** `experiments/agentic_ab/runs/v4-tasksv1.log` y logs por ensayo.
**Etiqueta:** PRELIMINAR; corrida **abortada por el gate**.

---

## 1. Qué se probó (deep learning sobre 0,5B)

Tras el fallo de v3 (datos de edición sin el contenido del archivo), se generó un
dataset de **transcripciones reales del bucle**:

```
Usuario: <tarea>
Asistente: read_file(X)
Herramienta (read_file): <contenido>
Asistente:  → edit(X, old_string exacto del contenido, new_string)
```

378 transcripciones (5 familias) + 664 de tool-call = 1 042 ejemplos. LoRA
r16/α32, lr 5e-5, 3 épocas, GPU, 653 s, pérdida final 0,043. Convertido a GGUF
y servido en `:18082`.

## 2. Resultado

**La corrida se detuvo en el gate de preflight** (par 4/32):

```
⛔ gate: el brazo adaptado no mutó nada mientras la base sí
```

Log de `a01` (v4):

```
→ read_file src/main.rs  ✗ No such file
→ read_file src/main.rs  ✗ No such file
→ read_file src/main.rs  ✗ No such file
→ edit src/main.rs       ✗ No such file
```

El adaptador **fijó la ruta `src/main.rs`** —la más frecuente en el dataset de
tool-call (664 ejemplos)— y dejó de usar la ruta que pide la tarea. No produjo
ninguna mutación válida en las 4 tareas del gate.

## 3. Contraste con las hipótesis

| Hipótesis | Veredicto |
|---|---|
| H-T1: las transcripciones suben el cierre | **Falsada** (0 mutaciones válidas; gate aborta) |
| No perder formato | **Falsada** (fijación de ruta, 100 % de fallos de ruta) |

## 4. Lectura honesta (ingeniería de datos)

1. **El sesgo del dataset domina al adaptador.** `src/main.rs` está
   sobrerrepresentado en los 664 ejemplos de tool-call; con 378 transcripciones
   nuevas el modelo generaliza a «siempre `src/main.rs`» en vez de «la ruta de
   la tarea».
2. Esto explica también por qué v2 (688 ejemplos, sin transcripciones) era
   mejor: menos peso relativo del sesgo de ruta.
3. **Lección de deep learning aplicada:** antes de otra iteración hay que
   **curar el dataset**: deduplicar rutas, balancear nombres de archivo, y
   filtrar ejemplos con rutas irreales (`src/main.rs`, `foo.py`). Sin eso, más
   datos empeoran el resultado.

## 5. Decisión

- **v4 no se despliega.** No se sube la nota 13 (sigue en **50**).
- Se conserva el generador y el adaptador como evidencia negativa.
- **Siguiente paso con base medida**: curar el dataset (dedup de rutas +
  balanceo + ejemplos con la ruta tomada de la tarea) y reentrenar v5; medir con
  el mismo gate. Es trabajo de datos, no de parámetros — coherente con
  «modelos livianos, deep learning especializado».

## 6. Límites

- Corrida abortada en 4 pares: no hay estimación de cierre para v4 (y no se
  inventa).
- Un modelo base, una receta, 5 familias de transcripción.
- El gate actuó como debía: evitó gastar 32 pares en un brazo roto.

---

Assisted-by: DeepSeek V4.1 Flash (refuseless) — agente; revisión humana
pendiente. Entrenamiento e inferencia 100 % locales.
