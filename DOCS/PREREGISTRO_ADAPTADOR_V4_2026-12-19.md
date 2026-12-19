# Pre-registro: adaptador v4 con transcripciones de edición (2026-12-19)

**Regla 18.** **Reglas:** 0, 10, 12, 14, 15, 18, 19, 21, 22, 24, 26.
**REQ-013 / REQ-060. Categoría:** 13.
**Autor:** agente. **Revisión humana:** pendiente (operador).
**Estado:** escrito antes de medir.

---

## 1. Por qué v4 (diagnóstico del fallo de v3)

- v2: aprendió el **formato** de la tool call (mutaciones válidas 51,2 %), no el
  contenido → cierre 0–9 %.
- v3: añadió 540 ejemplos tarea → edit **sin el contenido del archivo**. El
  modelo no podía conocer el `old_string` y aprendió a alucinarlo: mutaciones
  válidas **bajaron** a 24,3 % y el cierre siguió en 0/16.
- Conclusión: el problema no era «faltan datos de contenido», sino **datos
  imposibles de aprender**: la edición depende del archivo y el prompt no lo
  tenía.

## 2. Hipótesis y cambio (una variable sobre v2)

**Hipótesis H-T1:** si el entrenamiento incluye la **transcripción real** del
bucle (tarea → `read_file` → contenido del archivo → `edit` con el fragmento
exacto copiado del contenido), el adaptador aprenderá a editar **sobre el
archivo leído** y subirá el cierre de tarea sin perder el formato.

Datos (v4): 664 ejemplos de tool-call + **378 transcripciones** generadas por
plantilla (`gen_edit_transcripts_v4.py`), con nombres/valores disjuntos de las
baterías. Cada transcripción incluye el contenido del archivo y la edición
exacta esperada (5 familias: corregir retorno, cambiar número, cambiar palabra,
renombrar función, corregir operador).

Entrenamiento idéntico a v2: LoRA r16/α32, lr 5e-5, 3 épocas, GPU, semilla 42.

## 3. Diseño congelado

| Elemento | Valor |
|---|---|
| Base | Qwen2.5-0.5B-Instruct (local) |
| Adaptador | v4 (transcripciones), servido en `:18082` |
| Baterías | `canary_v2` (16) y `tasks_v1` (32) |
| Brazos | base `:18080` vs v4 `:18082` (mismo GGUF base) |
| Config | `atomic`, 4 iteraciones, ctx 8192, temp 0,2, `--preflight 4` |
| Criterio primario | cierre de tarea (aceptación + artefacto + verificador) |
| Secundarias | mutaciones válidas (Fisher), p50/p95, s/éxito |
| Comparaciones | v4 vs base y v4 vs v2 (mismos sets) |

## 4. Regla de decisión

1. Si v4 **cierra más** que base con McNemar p<0,05 en `tasks_v1` y no empeora
   en `canary_v2` → subir nota 13 de 50 a **55** (mejora de capacidad medida en
   un modelo ≤3B, con n y límites).
2. Si mejora solo direccionalmente → mantener 50, publicar indicio, planificar
   n mayor.
3. Si no mejora o empeora el formato → publicar negativo y no desplegar.
4. n<30 ⇒ PRELIMINAR.

## 5. Límites

- Una receta; no se busca hiperparámetros.
- Datos de plantilla (5 familias); no cubre repos reales.
- 0,5B sigue siendo el techo de capacidad; se declara.

## 6. Referencias

Distilling Step-by-Step (arXiv:2305.02301), Toolformer (arXiv:2302.04761),
Self-Consistency (arXiv:2203.11171). Cifras externas = contexto.

---

Assisted-by: DeepSeek V4.1 Flash (refuseless) — agente; revisión humana
pendiente. Entrenamiento e inferencia 100 % locales.
