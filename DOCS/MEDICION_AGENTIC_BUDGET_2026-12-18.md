# Medición: presupuesto de iteraciones 4 vs 8 (2026-12-18)

**Pre-registro:** `DOCS/PREREGISTRO_AGENTIC_BUDGET_2026-12-18.md`.
**Reglas:** 12, 18, 21, 22, 24, 26. **REQ-060. Categoría 13.**
**Crudo:** `experiments/agentic_ab/runs/ab-n32-it8.json` (tratamiento) y
`experiments/agentic_ab/runs/ab-n32-metrics.json` (referencia 4 iteraciones).

---

## 1. Resultado

| Brazo | Éxito (4 it.) | Éxito (8 it.) | Mutaciones válidas (8 it.) | Errores (8 it.) | p50 / p95 (8 it.) | s por éxito |
|---|---:|---:|---|---:|---|---:|
| Base | 3/32 | **4/32** | 8/58 (13,8 %) | 100 | 39,4 / 180,1 s | 476,1 |
| v2 | 2/32 | **2/32** | 25/68 (36,8 %) | 96 | 32,1 / 56,3 s | 557,3 |

- McNemar de la corrida de 8 iteraciones: `base_only=4`, `adapted_only=2`,
  **p=0,6875**. La comparación contra 4 iteraciones es **entre corridas** (no
  pareada por ensayo), declarada en el pre-registro.
- Base resuelve `a02, d24, d25, d26` (una más que con 4 iteraciones); v2
  resuelve `a01, b13` (las mismas).
- MDE de esta corrida: **100 pp** (6 discordancias): solo se detectaría un
  reparto 6-0. Sin potencia para diferencias reales.

## 2. Contraste con las hipótesis

| Hipótesis | Resultado |
|---|---|
| H-T1: 8 iteraciones suben la tasa en ≥1 brazo | **Parcial**: base +1 tarea (3→4), v2 igual. No significativo. |
| H-T2: coste por éxito no empeora >2× | **Se cumple en base** (473→476 s), **empeora en v2** (373→557 s). |
| H-T3: errores no crecen proporcionalmente | **Se falsa**: base 85→100 y v2 79→96; el presupuesto extra se quema en reintentos. |

## 3. Lectura honesta

- **Duplicar los turnos no convierte mutaciones válidas en tareas resueltas.**
  El adaptado mantiene 25 mutaciones válidas con 8 iteraciones (36,8 % de 68
  intentos) pero sigue en 2/32. El cuello es **corrección**, no presupuesto:
  el modelo edita mucho y bien de forma sintáctica, y no acierta el contenido
  final ni interpreta el fallo del test.
- La base gana una tarea con más turnos, pero también comete más errores
  (100 vs 85) y su p95 sube a 180 s. No hay una mejora de eficiencia.
- Con 6 discordancias y MDE 100 pp, **ninguna conclusión de superioridad es
  posible**; se publica el resultado como negativo/descriptivo.

## 4. Decisión

- **H-T1 se falsa en lo esencial**: la palanca de test-time compute no rescata
  a este modelo en estas tareas. No se invierte en asignación adaptativa de
  cómputo como siguiente paso.
- **Nota 13 permanece en 45.** El siguiente paso sigue siendo reparación
  guiada por verificador (usar el fallo real del test para dirigir la
  corrección), no más turnos ni más LoRA.
- Se conserva `--max-iterations 4` como configuración de referencia del arnés.

## 5. Límites

- Comparación entre corridas, no pareada; misma batería/binario/servidores.
- Un modelo, un set, 32 pares; sin energía.
- La inferencia es local; el coste se mide en wall-clock, no en USD.

---

Assisted-by: DeepSeek V4.1 Flash (refuseless) — agente; revisión humana
pendiente. Inferencia 100 % local.
