# Pre-registro: flywheel v8 amplio y transferencia a canario v3 (2026-12-19)

**Regla 18.** **Reglas:** 0, 10, 12, 14, 15, 18, 19, 21, 22, 24, 26.
**REQ-013 / REQ-060. Categoría:** 13.
**Autor:** agente. **Revisión humana:** pendiente (operador).
**Estado:** escrito antes de entrenar/medir.

---

## 1. Punto de partida (medido)

El flywheel v7 (profesor 7b, 58 trayectorias verificadas) subió el cierre de
0,5B en `tasks_v1` de 2/32 a **11/32** (McNemar p=0,0039) y la nota 13 a 55,
pero **no transfirió** al canario v2 (0/16): el alumno aprendió las familias
entrenadas, no una habilidad general.

## 2. Hipótesis

- **H-F1:** un flywheel **amplio** (20 familias, 120 tareas nuevas) mantiene o
  mejora el cierre en `tasks_v1` y en el canario v2 (familias ahora vistas).
- **H-F2 (clave para subir de 55):** el alumno v8 **transfiere** a un canario
  **v3** con familias que **no** aparecen ni en el flywheel ni en v1/v2
  (unir listas, deduplicar, clamp, slice, parse int, palíndromo, flatten…).
  Criterio: al menos 1 tarea resuelta y McNemar p<0,05 frente a la base, o
  mejora significativa de mutaciones válidas con cierre ≥1.
- **H-F3:** no empeora el coste (p95, s/éxito).

Predicción honesta: H-F1 probable; H-F2 incierta (0,5B tiene poco margen para
generalizar operaciones nuevas, aunque sean simples).

## 3. Diseño congelado

| Elemento | Valor |
|---|---|
| Profesor | `qwen2.5-coder:7b` local, ctx 16k |
| Tareas del profesor | 120, 20 familias (crear, corregir, docstring, f-string, list-comp, try/except, regex, sort, dict, strip, count, bool, CSV, JSON, rename, clase, …) |
| Verificación | test oculto por tarea; solo aciertos al dataset |
| Alumno | 0,5B; datos = 244 tool-call curados + flywheel v8 + 578 transcripciones |
| Entrenamiento | LoRA r16/α32, lr 5e-5, 3 épocas, GPU, semilla 42 |
| Evaluación | `tasks_v1` (32), `canary_v2` (16), **`canary_v3` (16, nuevo, familias no vistas)** |
| Config arnés | `atomic`, 4 iteraciones, ctx 8192, temp 0,2, `--preflight 4` |
| Comparación | pareada por tarea; McNemar exacto; Wilson 95 % |

## 4. Regla de decisión (congelada)

1. Si H-F2 se cumple (transferencia con p<0,05 y ≥1 tarea en v3) → **subir nota
   13 de 55 a 60**, documentando n y límites.
2. Si v8 mejora v1/v2 pero **no** transfiere a v3 → mantener **55**; publicar el
   negativo de transferencia y proponer más diversidad de familias/datos.
3. Si v8 **empeora** v1/v2 → publicar negativo y no desplegar (se conserva v7).
4. n=16 en v3 ⇒ PRELIMINAR; no se extrapola.

## 5. Límites

- 0,5B sigue siendo el techo; el canario v3 es pequeño (n=16).
- Familias del canario v3 son operaciones simples de Python, no repos reales.
- El profesor es local y su coste no se cuenta en despliegue.
- Una receta; sin búsqueda de hiperparámetros.

## 6. Referencias

Distilling Step-by-Step (arXiv:2305.02301), Large Language Monkeys
(arXiv:2407.21787), Qwen2.5 (arXiv:2412.15115). Cifras externas = contexto.

---

Assisted-by: DeepSeek V4.1 Flash (refuseless) — agente; revisión humana
pendiente. Entrenamiento e inferencia 100 % locales.
