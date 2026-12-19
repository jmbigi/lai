# Medición: transferencia OOD v9 — 96 tareas de 32 familias no vistas (2026-12-19)

**Pre-registro:** `DOCS/PREREGISTRO_V9_OOD_2026-12-19.md`.
**Reglas:** 12, 15, 18, 19, 21, 22, 24, 26, 27, 28. **REQ-013/REQ-060.**
**Crudo:** `experiments/agentic_ab/runs/canary3-base-vs-v9.json`.

---

## 1. Diseño (correcciones de la revisión aplicadas)

| Punto corregido | Cómo |
|---|---|
| Unidad experimental | Separación por **familia**: 32 familias × 3 variantes = **96 tareas**; las 32 familias son disjuntas de las 50 del flywheel (`agentic_family_bank.py` lo comprueba) |
| Potencia | Fórmula de Connor (1987) en `paired_power.py`: a Δ=10 pp, 76 pares con q=10 %, 155 con q=20 %; 96 tareas cubre hasta q≈13 % |
| Análisis | McNemar exacto pareado + **bootstrap agrupado por familia** (10 000 remuestreos) — no Fisher como sustituto |
| Validación | 5 familias del flywheel fuera del entrenamiento y usadas para early stopping |
| Loss | Auditada: solo tokens de respuesta (`labels=-100` en el prompt) |

## 2. Resultado

| Brazo | Éxito OOD | Wilson 95 % | Mutaciones válidas | p50 / p95 |
|---|---:|---|---:|---|
| Base 0,5B | **0/96** | [0,0 – 3,8] % | 58/233 (24,9 %) | 54,7 / 180,2 s |
| **Alumno v9** | **7/96** | **[3,6 – 14,3] %** | **120/342 (35,1 %)** | 50,5 / **93,3 s** |

- **McNemar exacto: p=0,0156** (`base_only=0`, `adapted_only=7`).
- **Bootstrap por familia: +7,3 pp, IC95 [3,1 – 12,5] pp** (32 familias).
- Éxitos en **7 familias distintas** de 32 (c05, c07, c08, c14, c24, c25, c29):
  no es una sola familia la que explica el resultado.
- 0 falsos positivos del gate en ambos brazos; p95 mejora (180 → 93 s).

## 3. Aplicación de la regla de decisión pre-registrada

| Criterio | Resultado |
|---|---|
| McNemar p<0,05 | **Sí** (p=0,0156) |
| Diferencia ≥10 pp | **No** (7,3 pp; IC95 3,1–12,5) |
| Estabilidad entre familias | Parcial: 7/32 familias con al menos un éxito |

→ Cae en el **caso 2**: significativo pero por debajo del umbral práctico de
10 pp. Por la regla congelada, **la nota 13 se mantiene en 55** (no sube a 60).
Subirla exigiría una diferencia ≥10 pp sostenida, que aquí no se alcanza.

## 4. Lectura honesta (y lo que NO se puede afirmar)

**Lo que sí se puede afirmar, con estos datos:**

1. El alumno 0,5B **transfiere** algo a familias que no vio: pasa de 0/96 a 7/96
   (McNemar p=0,0156; bootstrap por familia excluye 0 en el IC95).
2. La mejora aparece en **7 familias distintas**, así que no es un artefacto de
   un único patrón.
3. Mejora el mecanismo (mutaciones válidas 24,9 % → 35,1 %) y la latencia p95.

**Lo que NO se puede afirmar (Reglas 24 y 27):**

- No se puede decir «generalización semántica demostrada» en sentido amplio:
  la magnitud es 7,3 pp y el IC incluye valores por debajo de 10 pp.
- No se puede comparar con 1,5B/3B **porque no se ejecutó** (E5 del plan v10 no
  se hizo): **no se declara ningún límite de capacidad del 0,5B**.
- No hay ablación de recuperación (R0/R10/R20): el profesor local no produjo
  errores reales que capturar, y **no se inventaron**.
- Una sola semilla de entrenamiento; la varianza entre semillas no se midió.

## 5. Comparación con el histórico

| Set | Base | Mejor alumno | Familia vista |
|---|---:|---:|---|
| `tasks_v1` (32) | 2/32 | 13/32 (v8, p=0,00098) | sí |
| `canary_v2` (16) | 0/16 | 5/16 (v8, p=0,0625) | sí (en v8) |
| **`canary_v3` (96)** | **0/96** | **7/96 (v9, p=0,0156)** | **no** |

La curva es coherente: mejora grande dentro de familia, mejora menor pero
significativa fuera. Eso es exactamente «transferencia parcial», no
«memorización» ni «generalización general».

## 6. Siguiente paso (con criterio, no con más volumen)

1. **n mayor en OOD** para decidir entre 7,3 pp y ≥10 pp (con q≈13 %, Connor
   pide ~155 pares para Δ=10 pp). Sin eso, el umbral práctico no se resuelve.
2. **≥3 semillas** de entrenamiento para medir varianza (el plan v10 lo pide).
3. **Ablación de recuperación** solo si se capturan errores reales del profesor
   (p. ej. forzando familias difíciles hasta que falle, sin inventar el error).

## 7. Límites

- Benchmark sintético de operaciones simples; no es SWE.
- 32 familias ⇒ bootstrap aproximado.
- Una semilla; sin comparación de tamaños.

---

Assisted-by: DeepSeek V4.1 Flash (refuseless) — agente; revisión humana
pendiente. Entrenamiento e inferencia 100 % locales.
