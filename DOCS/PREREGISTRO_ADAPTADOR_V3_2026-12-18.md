# Pre-registro: adaptador v3 (contenido verificado) vs v2 vs base (2026-12-18)

**Regla 18.** **Reglas:** 0, 10, 12, 14, 18, 19, 21, 22, 24, 26.
**REQ-013 / REQ-060. Categoría:** 13.
**Autor:** agente. **Revisión humana:** pendiente (operador).
**Estado:** escrito antes de ejecutar.

---

## 1. Problema medido (lo que v3 intenta corregir)

| Evidencia | Resultado |
|---|---|
| Adaptador v2: mutaciones válidas | 47–67 % (vs 14–30 % base) |
| Adaptador v2: tareas cerradas | 0–9 % (igual que base) |
| `pass@3` con verificador perfecto | 1/16 vs 0/16 (p=1,0) |

Diagnóstico: v2 aprendió el **formato** de la tool call, no el **contenido
correcto**. La literatura sobre destilación con racionales y datos verificados
(Distilling Step-by-Step, arXiv:2305.02301) indica que ejemplos con la respuesta
correcta y su justificación mejoran la capacidad, no solo el formato.

## 2. Cambio (una variable respecto de v2)

**Datos**: se añaden 540 ejemplos **tarea → write_file/edit con el contenido
exacto** (`gen_direct_v3.py`), generados por plantillas deterministas, con
nombres y valores **disjuntos** de `tasks_v1`, `canary_v1` y `canary_v2`.

- 1 204 ejemplos totales (664 de tool-call + 540 de contenido).
- LoRA r16/α32, lr 5e-5, 3 épocas, GPU (775 s), pérdida final 0,043.
- Convertido PEFT→GGUF (336 tensores, 17,6 MB) y servido en `:18082` como
  `v3-0.5b`.

Todo lo demás (modelo base, arnés, configuración, baterías) es idéntico.

## 3. Hipótesis

- **H-V1 (principal):** v3 cierra **más tareas** que v2 y que base en
  `canary_v2` (cierre, no solo mutaciones).
- **H-V2:** v3 conserva o mejora la fiabilidad de acción (mutaciones válidas).
- **H-V3:** v3 no olvida el formato de tool-call del dataset original
  (`data/toolcall/test.jsonl`, EM/F1).
- **H-V4:** no hay olvido severo en conocimiento general (auditoría REQ-048 ya
  existente como referencia, no se repite).

Predicción honesta: H-V2 plausible; H-V1 incierta (el cierre a 0,5B está en 0–9 %
y las tareas piden contenido exacto, que ahora se entrena de forma directa).

## 4. Diseño congelado

| Elemento | Valor |
|---|---|
| Baterías | `canary_v2` (16, no usada en entrenamiento) y `tasks_v1` (32) |
| Brazos | base `:18080`, v2 `:18081`, **v3 `:18082`** (mismo GGUF base, solo cambia `--lora`) |
| Config | `atomic`, 4 iteraciones, ctx 8192, temp 0,2, `--preflight 4` |
| Comparación | pareada por tarea; McNemar exacto base-vs-v3 y v2-vs-v3 |
| Criterio primario | éxito de tarea (aceptación + artefacto + verificador oculto) |
| Secundarias | mutaciones válidas (Fisher), p50/p95, s/éxito |
| Formato | `data/toolcall/test.jsonl` con `eval_toolcall_lora.py` si es viable; si no, se declara |
| n | 16 y 32 pares (PRELIMINAR en el canario) |

## 5. Regla de decisión

1. Si v3 **cierra más tareas** que v2 con McNemar p<0,05 en `tasks_v1` **y** no
   empeora en `canary_v2` → subir nota 13 de 50 a **55** (la evidencia sería de
   capacidad, no solo de mecanismo), documentando n y límites.
2. Si v3 mejora mutaciones y cierre de forma direccional pero sin p<0,05 →
   mantener 50 y publicar el indicio; planificar n mayor.
3. Si v3 **empeora** el formato o el cierre → publicar negativo, no desplegar.
4. Cualquier resultado con n<30 se etiqueta PRELIMINAR.

## 6. Límites

- 0,5B es el modelo; el techo puede seguir siendo capacidad.
- Datos de plantilla: el contenido es exacto pero acotado a 5 familias.
- El canario v2 ya se usó en dos corridas previas (base/v2); v3 es nuevo, pero
  el set no es virgen para el arnés.
- La conversión PEFT→GGUF ya estaba validada (2026-12-17).

## 7. Referencias

Distilling Step-by-Step (arXiv:2305.02301), Large Language Monkeys
(arXiv:2407.21787), Qwen2.5 (arXiv:2412.15115), MiniCPM (arXiv:2404.06395).
Cifras externas = contexto.

---

Assisted-by: DeepSeek V4.1 Flash (refuseless) — agente; revisión humana
pendiente. Inferencia 100 % local.
