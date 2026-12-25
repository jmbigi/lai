# T1a: el profesor local no genera trayectorias (2026-12-25)

**Reglas:** 0, 12, 15, 18, 22, 24, 26, 34, 35.
**Resultado:** **negativo**. 14 sigue en **45/100**.

## 1. Qué se ejecutó

| Pieza | Valor |
|---|---|
| Profesor | `qwen3:8b` local (Ollama), `think:false`, API nativa |
| Tareas | 64 mutaciones de funciones del repo, con test público que las detecta |
| Turnos por tarea | hasta 4 (`assistant` propone `{old,new}`, `tool` devuelve el test) |
| Filtro | solo se guarda la trayectoria si el test queda **verde** |
| Entrenamiento | `multiturn_labels()` con pérdida **solo en `assistant`** (5 tests) |
| Presupuesto | 8 h autorizadas; el barrido terminó en ~40 min |

## 2. Resultado

| Métrica | Valor |
|---|---:|
| Sitios procesados | **64** |
| Trayectorias con test verde | **0** |
| Adaptador entrenado | **no** (se exige ≥10 para no sobreajustar) |

**Diagnóstico cualitativo (sondeos con el pipeline real):**

- El JSON del profesor **parsea** y la edición **se aplica y compila** → el
  arnés funciona.
- El test **sigue fallando**: las ediciones son semánticamente incorrectas.
- Ejemplos reales: cambia el **texto de un mensaje** en vez de la condición;
  reescribe `if ... not in ... or ...` por otra condición igualmente errónea.

## 3. Causa raíz medida

1. Con `/v1` y `max_tokens=500` el **razonamiento consumía la respuesta**
   (6.416 tokens de thinking) y llegaba vacía. Corregido con la API nativa y
   `think:false`.
2. Con `think:false` responde en ~1 s pero **sin razonar**, y su precisión cae.
3. Con `think:true` (mejor calidad) cada turno cuesta ~10 min a 10 tok/s →
   inviable para 64 sitios en el presupuesto.

## 4. Hipótesis falsada (Regla 18)

> "Un profesor local de 8B puede generar trayectorias de reparación verificadas
> para entrenar a un 3B."

**Falsada** con 64 sitios y 0 éxitos, en el régimen donde el 3B sí acierta el
56 % de las mutaciones de un solo defecto (banco L1). El profesor no supera al
alumno en la tarea que debe enseñar.

## 5. Qué queda descartado y por qué

| Vía | Bloqueo |
|---|---|
| Profesor local 8B | 0/64 (esta medición), ~10 tok/s con thinking |
| Profesor local 14B | 9 GB en 8 GB VRAM → offload, más lento aún |
| Profesor cloud (Regla 29) | excepción acotada; requiere aprobación explícita y **no** puede recibir código del proyecto; las imágenes de los repos de entrenamiento no están descargadas (horas) |
| Trayectorias del ancla en las 29 | **contaminación** del conjunto de evaluación: prohibido |

## 6. Conclusión

- **No hay fuente local de trayectorias verificadas** con los modelos ≤8B
  disponibles.
- Sin trayectorias no hay entrenamiento `assistant-only`, y sin él no hay
  candidato nuevo.
- **14 se queda en 45** por falta de evidencia positiva, no por falta de
  intentos: 3 campañas de parches, 1 de edición mínima, 1 de trayectorias y 6
  modelos locales probados en el arnés del proyecto.

## 7. Recomendación (una sola)

Si se quiere seguir, la única vía con probabilidad real es **ampliar el techo
del profesor** (local ≥14B con GPU mayor, o excepción Regla 29 documentada con
cuota y verificación local). Cualquier otra cosa repite lo ya medido.

## 8. Actualización: fase cloud acotada (misma fecha)

La excepción Regla 29 fue aprobada por el operador y ejecutada después de esta
medición local. El profesor `qwen/qwen4-35b-a3b` produjo **22 trayectorias
verificadas** (30 llamadas registradas; 14 train / 8 val) y se entrenó el LoRA
`assistant-only` T1a-E8. El guardián de capacidad se superó (L1 5/9, retenidos
3/8), pero Dev6 dio **0/6 resueltas y 4/6 parches**: Gate C falló, no se corrió
n=29 y **14 sigue en 45**. Detalle y límites en
`DOCS/MEDICION_T1A_E8_2026-12-25.md`.

Assisted-by: DeepSeek V4.1 Flash (opencode)
Revisado-por: pendiente de revisión humana
