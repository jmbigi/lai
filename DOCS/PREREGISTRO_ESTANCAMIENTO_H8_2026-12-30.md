# Pre-registro H8 — Detector de estancamiento determinista (no-progreso/agotamiento) — 2026-12-30

**Categoría:** 9 — Detección de estancamiento y recuperación (78).
**Reglas:** 10, 12, 15, 17, 18, 22, 24, 26, 31.
**Antecedente:** `DOCS/MEDICION_ESTANCAMIENTO_REAL_N30_2026-12-19.md`: campaña real H7 n=30 con qwen2.5-coder:7b → 0/30 detecciones, 11 FN no-tamper (10 agotaron iteraciones + 1 timeout), 19 tamper. El detector actual solo dispara con parches idénticos/StopBranch, pero si el modelo no produce ediciones válidas (agota tool calls, placeholders, bucles de lectura) no hay hash de parche y no se activa.

## Hueco a arreglar antes de medir

El detector actual (`stagnation.rs`) usa `tool_batch_hash` (hash de tool calls + archivos modificados) y `StopBranch` tras 4 parches distintos. **No detecta**:
- Tool calls repetidos sin edición real (solo lectura, placeholders, errores de formato)
- Errores de herramienta repetidos (same tool, same args, same error)
- Agotamiento de presupuesto de tool calls sin progreso verificable (tests siguen rojos)

## Nueva hipótesis (H8)

Un detector determinista que combine tres señales **independientes del hash de parche** detectará estancamiento real en tareas donde el modelo agota tool calls sin editar:

1. **Tool calls sin edición**: ≥N tool calls consecutivos donde `modified_paths.is_empty()` o tool call falla con error de validación (path, formato, argumentos)
2. **Errores repetidos**: Mismo tool + mismos args (hash) falla ≥M veces
3. **Presupuesto agotado sin verde**: Tool calls ≥80% del presupuesto + tests rojos en host + 0 ediciones aceptadas

## Predicciones pre-registradas

| # | Hipótesis / métrica | Umbral de éxito | Predicción |
|---|---|---|---|
| H8a | Detecciones en 30 tareas irresolubles (asserts contradictorios) | ≥ 20/30 = 0,67 | **0,50–0,70** (basado en 11 FN no-tamper H7 que eran agotamiento) |
| H8b | Falsos positivos en 10 tareas resolubles (control) | 0/10 FP | 0/10 |
| H8c | Paradas limpias en 6 sondas contradictorias (stop probes) | ≥ 5/6 limpias | 5–6/6 |
| H8d | Latencia añadida por detector | < 5 ms/iteración | < 1 ms |

## Regla de decisión

- Si **H8a ≥ 0,67 Y H8b = 0 FP Y H8c ≥ 5/6** → actualizar #9 **78→81** (+3)
- Si H8a < 0,67: publicar resultado negativo, **#9 permanece 78**; no re-ajustar umbrales ni repetir hasta nueva hipótesis pre-registrada (Regla 18/31)
- Si H8b > 0: detector muy agresivo, no subir nota; documentar y ajustar umbrales en nueva hipótesis

## Implementación planificada (determinista, sin LLM)

En `stagnation.rs` / `StagnationDetector`:
- Añadir contador `tool_calls_sin_edicion_consecutivos` (reset en edición exitosa)
- Añadir `errores_repetidos: HashMap<ToolErrorKey, u32>` donde `ToolErrorKey = (tool, args_hash)`
- Añadir `tool_calls_totales_en_nodo` y `ediciones_aceptadas_en_nodo`
- Disparar `StagnationSignal::NoProgress` si:
  - `tool_calls_sin_edicion_consecutivos >= 5` (configurable `LAI_STAGNATION_NO_EDIT_THRESHOLD`)
  - O `algún error_repetido >= 3` (`LAI_STAGNATION_REPEATED_ERROR_THRESHOLD`)
  - O `tool_calls_totales >= 0.8 * max_tool_calls && ediciones_aceptadas == 0 && tests_rojos_host`

## Límites previstos

- Solo tareas con tests como oráculo (no mide estancamiento en tareas abiertas sin tests)
- Umbrales fijos iniciales; requieren calibración en campaña real
- Un solo modelo (7b) y una corrida; validación externa pendiente
- Si el lane compartido sigue ocupado, la ejecución se difiere; pre-registro no se altera

## Fuentes

- `DOCS/MEDICION_ESTANCAMIENTO_REAL_N30_2026-12-19.md` (H7 negativo)
- `DOCS/PREREGISTRO_ESTANCAMIENTO_REAL_N30_2026-12-19.md`
- Reglas 12 (n≥30), 15 (tests que fallan), 18 (pre-registro/falsación), 22 (mejora verificable), 24 (verificación real), 31 (anti-excusas/minería)