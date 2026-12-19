# Medición: pass@k con verificador en canario v2 (2026-12-18)

**Pre-registro:** `DOCS/PREREGISTRO_AGENTIC_PASSK_CANARY2_2026-12-18.md`.
**Reglas:** 12, 14, 17, 18, 21, 22, 24, 26. **REQ-053. Categoría 13.**
**Crudo:** `experiments/agentic_ab/runs/passk-canary2.json`. **PRELIMINAR.**

---

## 1. Pregunta

¿Puede el **muestreo repetido con verificador** (best-of-k con oráculo
perfecto) rescatar tareas que un intento aislado no resuelve?

Base externa verificada por API de arXiv: Large Language Monkeys
(arXiv:2407.21787, 2024-07-31), Self-Consistency (arXiv:2203.11171,
2022-03-21), Scaling Test-Time Compute (arXiv:2408.03314, 2024-08-06).

## 2. Resultado (k=3, 96 ensayos)

| Brazo | pass@3 (tareas) | Wilson 95 % | Estimador insesgado | Mutaciones válidas | s/tarea resuelta |
|---|---:|---|---:|---|---:|
| Base | **0/16** | [0,0 – 19,4] % | 0,000 | 25/92 | — |
| Adaptado v2 | **1/16** | [1,1 – 28,3] % | 0,062 | 46/108 | 1 939,9 |

- McNemar pass@3: `base_only=0`, `adapted_only=1`, **p=1,0**.
- pass@1 (media por tarea): 0,0 y ≈0,021.
- Con 3 intentos y un verificador perfecto, el adaptado pasa de 0/16 a **1/16**;
  la base sigue en 0/16.

## 3. Lectura honesta

1. **H-B1/B2 no se cumplen**: el muestreo repetido **no** rescata al 0,5B. La
   diferencia 0→1 tarea no es significativa y el coste es 3×.
2. Esto indica que los fallos son **sistemáticos** (el modelo no produce el
   contenido correcto, no “a veces sí”): repetir con la misma temperatura no
   cambia el resultado.
3. Contraste con la literatura: los gains de repeated sampling aparecen cuando
   pass@1 ya es apreciable (≥10–20 %). Aquí pass@1 ≈0–2 %, el régimen donde no
   hay nada que muestrear.
4. **No se productiza `--best-of`** para este modelo: sería coste 3× sin
   beneficio medido. El módulo `best_of_n.rs` sigue sin cablear y así se
   declara.

## 4. Consecuencia para la calidad real

La palanca que **sí** está medida es la **selección de modelo**:

| Modelo | Tareas sintéticas (`tasks_v1`) | Canario v1 | Canario v2 (pass@3) |
|---|---:|---:|---:|
| 0,5B | 3/32 | 1/16 | 1/16 |
| **qwen3:1.7b** | **28/32** | **12/16** | (no medido) |
| 7b | 31/32 | 14/16 | — |

Recomendación operativa, medida: **para tareas de agente, usar ≥1.7B**; el 0,5B
solo para trabajos triviales o de coste mínimo. El adaptador sigue siendo útil
por fiabilidad de acción, no por cierre.

## 5. Límites

- Verificador = test oculto del arnés (oráculo perfecto). En producción la
  suite del usuario puede ser incompleta.
- n=16 tareas, k=3; PRELIMINAR.
- Un modelo base y un adaptador.

---

Assisted-by: DeepSeek V4.1 Flash (refuseless) — agente; revisión humana
pendiente. Inferencia 100 % local.
