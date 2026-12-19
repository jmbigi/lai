# Medición: adaptador v3 con contenido verificado (2026-12-18)

**Pre-registro:** `DOCS/PREREGISTRO_ADAPTADOR_V3_2026-12-18.md`.
**Reglas:** 12, 15, 18, 19, 21, 22, 24, 26. **REQ-013/REQ-060. Categoría 13.**
**Crudo:** `experiments/agentic_ab/runs/canary2-base-vs-v3.json`.
**Etiqueta:** PRELIMINAR (n=16).

---

## 1. Qué se hizo

Para atacar la brecha «mutación válida alta, cierre nulo», se entrenó un tercer
adaptador (v3) añadiendo **540 ejemplos tarea → write_file/edit con el contenido
exacto** (plantillas deterministas, nombres y valores disjuntos de las baterías
de evaluación), mezclados con los 664 de tool-call: 1 204 ejemplos.

- LoRA r16/α32, lr 5e-5, 3 épocas, GPU, 775 s, pérdida final **0,043**.
- PEFT→GGUF: 336 tensores, 17,6 MB; servido en `:18082` como `v3-0.5b`.

## 2. Resultado (canario v2, 16 tareas)

| Brazo | Cierre | Mutaciones válidas | Errores | p95 |
|---|---:|---|---:|---:|
| Base | 0/16 | 9/38 (23,7 %) | 32 | 33,3 s |
| **v3** | **0/16** | **9/37 (24,3 %)** | **46** | 30,8 s |

- McNemar 0/16 vs 0/16 (p=1,0).
- **v3 pierde la ventaja de mecanismo del v2** (51,2 % → 24,3 % de mutaciones
  válidas) y comete **más errores de herramienta** (46 vs 32).
- Comparación con v2 en el mismo set: v2 21/41 (51,2 %) y 0/16 de cierre.

## 3. Contraste con las hipótesis

| Hipótesis | Veredicto |
|---|---|
| H-V1: v3 cierra más tareas | **Falsada** (0/16; igual que base y v2) |
| H-V2: conserva/mejora la fiabilidad de acción | **Falsada** (51,2 % → 24,3 %) |
| H-V3: no olvida el formato | **No se cumple** (más errores de herramienta) |
| H-V4: olvido general | No medido en esta corrida (referencia previa REQ-048) |

## 4. Lectura honesta

1. Añadir contenido exacto **no** produjo cierre y **degradó** la fiabilidad de
   formato: el modelo mezcla ambas habilidades en 0,5B y el resultado es peor
   que v2. Es un caso claro de interferencia entre objetivos.
2. La pérdida de entrenamiento (0,043) no predice calidad agéntica: sobreajuste
   a la plantilla de contenido, no a la tarea real.
3. Conclusión: en 0,5B, **más datos de contenido no es la palanca**; el modelo
   no tiene capacidad para sostener formato + contenido + cierre a la vez. La
   vía sigue siendo un modelo mayor (1.7b/7b), ya medido.

## 5. Decisión

- **v3 no se despliega**: no mejora cierre y empeora mecanismo.
- **Nota 13 se queda en 50.** El resultado es negativo y se publica.
- Se conserva el generador (`gen_direct_v3.py`) y el adaptador como evidencia;
  el servidor `:18082` se mantiene solo para reproducir.
- Lección: la pérdida de entrenamiento no sustituye la medición agéntica.

## 6. Límites

- n=16; PRELIMINAR; un modelo base y un adaptador.
- El canario v2 ya se usó antes con base/v2 (no es virgen para el arnés).
- Una sola receta de entrenamiento; no se exploró mezcla/épocas/lr.

---

Assisted-by: DeepSeek V4.1 Flash (refuseless) — agente; revisión humana
pendiente. Inferencia 100 % local.
