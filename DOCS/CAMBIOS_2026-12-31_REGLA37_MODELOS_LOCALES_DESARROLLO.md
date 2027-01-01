# Cambios 2026-12-31 — Regla 37: modelos locales y entrenados de LAI para mejorar el desarrollo de LAI

**Reglas:** 10, 12, 16, 17, 19, 21, 22, 26, 30, 32, 33, 35 y la nueva Regla 37.

## Problema

El proyecto puede entrenar y publicar modelos locales (LoRA/QLoRA, GGUF,
clasificador DeBERTa, embeddings) que luego **no se usan en su propio
desarrollo**, o puede caer en el uso rutinario de modelos de nube para
desarrollar LAI (violando la Regla 0 salvo la excepción acotada de la
Regla 29). Sin una regla explícita, no existe obligación de procesos que
garanticen dicho uso.

## Propuesta (decisión explícita del operador, 2026-12-31)

Añadir la **Regla 37**: los modelos locales y entrenados de LAI **deben
utilizarse para mejorar el desarrollo de LAI** y **deben existir procesos
que garanticen esta funcionalidad**.

## Antes / Después

| Artefacto | Antes | Después |
|---|---|---|
| `DOCUMENTACION_REGLAS.md` | Numeración 1–36; sin norma sobre uso propio de modelos locales/entrenados | Numeración **1–37**; sección `## Regla 37` con principio, problema, 4 obligaciones y criterio de cumplimiento |
| `AGENTS.md` | Reglas listadas hasta el ítem 31 (Regla 36) | Ítem **32 (Regla 37)** con los procesos que garantizan el uso |
| `README.md` | Key Rules hasta el ítem 16 (Regla 36) | Ítem **17 (Regla 37)** |
| `CHANGELOG.md` | Entradas desde Regla 36 | Entrada **Regla 37** en `[Unreleased] / Added` |
| `.docs/knowledge/reglas.md` | Secciones hasta `## Regla 36 (2026-12-30)` | Sección **`## Regla 37 (2026-12-31)`** |
| `CHECKLIST_ENTREGA.md` | 14 secciones (hasta «14. Apertura a insumos externos») | **15 secciones**: «15. Modelos locales y entrenados en el desarrollo de LAI (Regla 37)» |
| `scripts/check_metarules.py` | `CHECKLIST_ITEMS = 14`; needles hasta «Regla 36» | `CHECKLIST_ITEMS = 15`; needle **«Regla 37»** en los 6 artefactos |
| `DOCS/AVANCES.md` | Última fila 2026-12-30 | Fila **2026-12-31** (sin cambio de nota: tablero intacto) |
| `DOCS/README.md` | Índice hasta `CAMBIOS_2026-12-30_REGLA36_…` | Fila del presente documento |
| `DOCS/CAMBIOS_2026-12-31_REGLA37_MODELOS_LOCALES_DESARROLLO.md` | No existía | Este documento (Regla 10) |

## Qué obliga la regla (resumen)

1. **Uso por defecto** de modelos locales/entrenados en la ingeniería propia
   (revisión, reparación, planificación, generación, tests, herramientas);
   nube solo por la excepción acotada de la Regla 29 (Reglas 0/4 intactas).
2. **Procesos verificables que lo garanticen**: servicio de especialización
   con KPIs (Regla 30), evaluación en tareas reales antes de adopción
   (Reglas 19/26/35), registro en routing medido, herramientas neuronales
   integradas (DeBERTa, embeddings/RAG, inferencia activa) y revisión de
   progreso (Regla 32).
3. **Evidencia y trazabilidad**: antes/después local (Reglas 10/16/22),
   trazabilidad de campañas/commits (Regla 33), denominador y contexto
   (Regla 12); sin medición no se afirma mejora (Reglas 21/24).
4. **Límites**: no relaja Reglas 0/4/29/34/35.

## Declaración de fuentes (Regla 17)

Decisión normativa explícita del operador (2026-12-31), alineada con las
Reglas 0, 4, 19, 26, 29, 30, 32 y 33 ya vigentes. **Sin literatura externa
nueva consultada para esta norma** (declarado, Regla 17); no es una
afirmación de capacidad ni cambia notas del tablero (Reglas 21/22). Sin
cloud ni API keys (Regla 0).

## Verificación

- `python3 scripts/check_metarules.py` → OK (needles «Regla 37» en 6
  artefactos, checklist 15 secciones, numeración 1–37).
- `python3 scripts/check_docs_index.py` / `check_docs_stats.py` → OK.
- `python3 scripts/check_autonomy_scores.py` → OK (20 categorías intactas).

## Rollback

Revertir el commit de la Regla 37 (documentación pura; sin cambios de
código, datos ni notas). La numeración vuelve a 1–36 de forma coherente
en los mismos 6 documentos y el checker.
