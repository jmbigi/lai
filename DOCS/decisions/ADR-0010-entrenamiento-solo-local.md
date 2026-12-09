# ADR-0010: entrenamiento solo local para RECAP y destilación

- **Estado:** Aceptado
- **Fecha:** 2026-12-09
- **Sustituye a:** —
- **Requisitos:** REQ-053, REQ-048, REQ-013

## Contexto

El roadmap de gama baja (`DOCS/ROADMAP_GAMA_BAJA_2026-12-09.md` §8) dejó abierta
una contradicción: el documento original asumía (a) entrenar el refinador de
RECAP «en infraestructura externa» y (b) servir al profesor de destilación «desde
una API». Ambas cosas introducen dependencia de cloud para producir artefactos
que después usa `lai`, lo que choca con la Regla 0.

El operador pidió desbloquear la decisión sin romper las reglas.

## Opciones consideradas

| Opción | Ventaja | Coste / riesgo |
|---|---|---|
| A. Entrenar todo en local | Cumple Regla 0 sin excepciones; artefacto auditable con REQ-048 | Lento en CPU; requiere un modelo base FP32 cargable y `llama-finetune` operativo |
| B. Aceptar un adaptador de terceros (RECAP) con procedencia y licencia documentadas | Rápido; reproduce el resultado del paper | El artefacto no se puede auditar por dentro; introduce una dependencia de la que no controlamos la cadena |
| C. Renunciar a RECAP/destilación | Cero riesgo | Pierde la palanca con mejor relación impacto/coste del roadmap |

## Decisión

**Opción A: entrenamiento solo local.**

- RECAP y cualquier destilación se entrenan con `lai specialist train` sobre
  datos generados y verificados en esta máquina (`specialist_data`).
- **No** se usarán adaptadores entrenados en infraestructura externa.
- **No** se servirá un profesor desde una API externa: si se destila, el profesor
  se ejecuta localmente y cuantizado.
- Si en el futuro se quiere evaluar la opción B, requiere un ADR nuevo, la
  aprobación explícita y documentada del operador y el registro de procedencia
  (hash, licencia, autor) del artefacto.

## Consecuencias

- **Positivas:** la Regla 0 no tiene excepciones abiertas; todo artefacto que
  entra en el pipeline puede pasar por la auditoría de olvido (REQ-048).
- **Negativas:** el entrenamiento es más lento (CPU) y el éxito depende de que
  `llama-finetune` funcione en este equipo. Estado verificado el 2026-12-09 en
  `DOCS/ESTADO_ENTRENAMIENTO_2026-12-09.md`: el binario está, el bloqueo es que
  los GGUF cuantizados no se pueden entrenar (el upstream exige modelos FP32).
- **Neutras:** el refinador **determinista** (REQ-049) sigue siendo el primer
  paso y no depende de esta decisión.