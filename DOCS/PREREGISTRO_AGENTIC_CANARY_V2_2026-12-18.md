# Pre-registro: canario v2 de generalización, base vs adaptado (2026-12-18)

**Regla 18.** **Reglas:** 0, 10, 12, 15, 18, 19, 21, 22, 24, 26.
**REQ-060. Categoría:** 13.
**Autor:** agente. **Revisión humana:** pendiente (operador).
**Estado:** escrito antes de ejecutar.

---

## 1. Por qué

La nota 13 subió de 45 a 50 con evidencia de que el adaptador mejora la
**fiabilidad de acción** (mutaciones válidas 47–67 % vs 14–21 %, p<0,01 en tres
corridas) sin mejorar el cierre. Para subir más hace falta **evidencia nueva**,
no re-etiquetar la existente.

Este experimento crea un **tercer conjunto de tareas** (`canary_v2.json`), con
familias que no aparecen ni en `tasks_v1` ni en `canary_v1`, generado **después**
del entrenamiento del adaptador. Sirve para comprobar si la ventaja de mecanismo
**se replica fuera de los sets ya usados**.

## 2. Hipótesis

- **H-M1 (principal):** el adaptador logra **más mutaciones válidas** que la
  base en v2 (Fisher exacto, α=0,05). Es la hipótesis que, si se confirma,
  justificaría la siguiente subida (50→55) por replicación independiente.
- **H-M2:** no empeora el éxito de tarea (McNemar; se espera empate).
- **H-M3:** no empeora el coste (p50/p95 y s/éxito).

Predicción: H-M1 plausible (se replicó en v1 y canario v1); H-M2 empate;
H-M3 igual o mejor (el adaptado tenía p95 5× menor).

## 3. Diseño congelado

| Elemento | Valor |
|---|---|
| Batería | `experiments/agentic_ab/canary_v2.json` (16 tareas, SHA-256 `8a40ccb0…`) |
| Familias | renombrar función, docstring, tipo de retorno, f-string, list comprehension, try/except, regex, sort con clave, merge de dict, potencia, strip, contar palabras, lógica booleana, CSV, JSON anidado |
| Validez | `validate_agentic_ab_tasks.py --canary2` (referencia pasa, estado inicial falla) |
| Brazos | base `:18080` vs adaptado v2 `:18081`, mismo binario/config del A/B principal |
| Config | `atomic`, 4 iteraciones, ctx 8192, temp 0,2, `--preflight 4`, pares en paralelo |
| n | 16 pares (PRELIMINAR) |
| Primaria | mutaciones válidas por brazo (Fisher) |
| Secundarias | éxito de tarea (McNemar), p50/p95, s/éxito, placeholders |

## 4. Regla de decisión (congelada)

1. Si H-M1 se confirma (p<0,05, misma dirección) **y** H-M2 no empeora
   (adapted_only ≤ base_only) → subir nota 13 de **50 a 55**, documentando que
   la mejora es de fiabilidad de acción y que el **cierre sigue bloqueado**
   (no se pasa de 60).
2. Si H-M1 se confirma pero el **éxito empeora** de forma significativa → no
   subir; publicar el conflicto.
3. Si H-M1 no se confirma (p≥0,05) → **no subir**; la nota 13 se queda en 50 y
   se publica el negativo con el intervalo.
4. n=16 ⇒ PRELIMINAR; ninguna conclusión se extrapola a otros modelos.

## 5. Límites

- Set sintético de un archivo por tarea; no es SWE.
- Un modelo base (0,5B) y un adaptador.
- Las mutaciones se infieren de la salida de `auto`; un fallo silencioso de
  herramienta no se detectaría (declarado).
- Fisher sobre llamadas agrupadas por tarea: el p es orientativo (no hay
  independencia estricta); se reporta junto al efecto y los IC.

## 6. Referencias

Toolformer (arXiv:2302.04761), Qwen2.5 (arXiv:2412.15115), Mingbird
(arXiv:2610.02001). Cifras externas = contexto.

---

Assisted-by: DeepSeek V4.1 Flash (refuseless) — agente; revisión humana
pendiente. Inferencia 100 % local.
