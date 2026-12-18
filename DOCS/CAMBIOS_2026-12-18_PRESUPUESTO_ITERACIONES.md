# CAMBIOS 2026-12-18 — Presupuesto de iteraciones: hipótesis falsada

**Fecha:** 2026-12-18
**Reglas:** 10, 12, 18, 21, 22, 24, 26 · **REQ-060** · Categoría 13
**Estado:** medido; **nota 13 sin cambio (45)**

---

## 1. Hipótesis y porqué

La brecha medida en el A/B n=32 y el canario era: **47–67 % de mutaciones
válidas del adaptado frente a 0–9 % de tareas resueltas**. La explicación más
barata era «faltan turnos para leer el fallo del test y corregir». Se
pre-registró (Regla 18) duplicar `--max-iterations` de 4 a 8 manteniendo todo lo
demás, antes de invertir en asignación adaptativa de cómputo.

## 2. Antes

- Configuración de referencia: `--max-iterations 4`, 32 tareas, base 3/32 y
  adaptado 2/32 (corrida instrumentada `ab-n32-metrics.json`).
- Coste: base 473 s por éxito; adaptado 373 s.
- Errores de herramienta: base 85, adaptado 79.

## 3. Después (8 iteraciones)

| Brazo | Éxito | Mutaciones válidas | Errores | p50 / p95 | s por éxito |
|---|---:|---|---:|---|---:|
| Base | **4/32** | 8/58 (13,8 %) | 100 | 39,4 / 180,1 s | 476,1 |
| v2 | **2/32** | 25/68 (36,8 %) | 96 | 32,1 / 56,3 s | 557,3 |

McNemar p=0,6875; MDE 100 pp (6 discordancias). Base resuelve una tarea más
(`a02`), el adaptado las mismas (`a01`, `b13`).

## 4. Contraste pre-registrado

| Hipótesis | Veredicto |
|---|---|
| H-T1: 8 iteraciones suben la tasa en ≥1 brazo | Parcial (base 3→4); no significativo |
| H-T2: coste por éxito no empeora >2× | Base igual (473→476 s); v2 empeora (373→557 s) |
| H-T3: los errores no crecen proporcionalmente | **Falsada**: 85→100 y 79→96 |

## 5. Interpretación

El presupuesto extra se quema en reintentos, no en correcciones que resuelvan.
El adaptado mantiene su ventaja de mecanismo (36,8 % de mutaciones válidas) y
sigue sin cerrar tareas. **El cuello es la corrección semántica guiada por el
fallo real del test**, no la cantidad de turnos. Se descarta invertir en
asignación adaptativa de cómputo como siguiente paso y se mantiene 4
iteraciones como referencia.

## 6. Decisión

- **Nota 13 permanece en 45.**
- Siguiente mejora: **reparación guiada por verificador** sobre las mutaciones
  válidas (25 en 68 intentos) usando el fallo real del test, con presupuesto 4.
- Resultado negativo publicado (Regla 24): más turnos no ayudan.

## 7. Verificación ejecutada

| Comando | Resultado |
|---|---|
| `python3 scripts/agentic_ab.py --max-iterations 8 --preflight 4` | base 4/32 vs v2 2/32; gate OK |
| `python3 scripts/check_autonomy_scores.py` | OK |
| `python3 scripts/check_docs_index.py` | OK |
| `python3 scripts/check_metarules.py` | OK |

## 8. Límites

- Comparación entre corridas (no pareada): declarada en el pre-registro.
- Un modelo, un set, 32 pares; sin energía.

---

Assisted-by: DeepSeek V4.1 Flash (refuseless) — agente; revisión humana
pendiente. Inferencia 100 % local.
