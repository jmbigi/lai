# CAMBIOS_2026-12-14_CONVERSION_PARCHE

**Fecha:** 2026-12-14
**Reglas aplicables:** 6, 10, 11, 12, 17, 18 · Tema 10 Roadmap grande
**Estado:** implementado; H1 falsada en conversión (sin falso éxito); pendiente de commit

---

## Antes (medido en logs)

Con `qwen3:1.7b`, 3/5 instancias del piloto terminan `no_patch`:
dos por cierre anticipado en prosa tras editar algo (django, sphinx
con archivo inventado) y una por rutas inventadas en bucle (sympy).
El bucle declaraba «Task completed» con `success:true` en cuanto el
modelo dejaba de llamar herramientas habiendo editado, aunque el gate
final rechazara después.

## Después (ejecutado)

Sin tool calls y sin tests en verde ni verificación de contenido/
contrato/firma, el bucle empuja a actuar hasta agotar nudges e
iteraciones en vez de cerrar como éxito. Re-corrida del piloto:
**0/5 parches nuevos evaluables** — H1 falsada en conversión (la
variabilidad entre corridas del 1.7B es alta: las 2 evaluables previas
no se reprodujeron). La corrección se mantiene por honestidad
(Regla 6), no por conversión: ya no hay cierres exitosos sin evidencia.

## Verificación ejecutada (2026-12-14)

- Binario SWE reconstruido (`4575fae5…`); piloto completo con
  evaluación oficial; fila `piloto-20261214-conversion` 1/35 registrada.
- Logs: sin «Task completed» con éxito sin evidencia en las 5 corridas.
- Suite/clippy/gobernanza en la entrega del commit.

Assisted-by: Muse Spark (cloud) — código propio de lai (Regla 5).
Revisado-por: pendiente (operador).
