# Pre-registro: conversión a parche evaluable (2026-12-14)

**Regla 18.** Antes de ejecutar. **Reglas:** 6, 11, 12, 17, 18.

**Autor:** agente (Muse Spark). **Revisión humana:** pendiente.
**Resultado:** H1 falsada en conversión; corrección mantenida por honestidad.

---

## 1. Diagnóstico (logs del piloto nativo, medidos)

Tres `no_patch` con causas distintas y ninguna de infraestructura:

| Instancia | Causa en el log |
|---|---|
| django-12209 | El modelo deja de emitir tools tras actuar y declara «Task completed» con prosa (pide instalar pytest en vez de editar). El bucle solo empujaba «actúa ya» si `edits_made==0`; habiendo editado, aceptaba el cierre. |
| sphinx-8595 | Edita un `example.py` **inventado** y cierra con resumen falso de éxito. Mismo hueco: edición ≠ edición correcta. |
| sympy-20916 | Rutas inventadas (`src/pprint.py` inexistente) en bucle hasta agotar iteraciones, sin localizar nunca el archivo real. |

Causa común corregible en el arnés: **el cierre anticipado con éxito
declara `TaskComplete{success:true}` y rompe el bucle en cuanto el
modelo deja de llamar herramientas**, aunque queden iteraciones y el
gate final vaya a rechazar. En SWE, además, `LAI_AUTO_TESTS=0` desactiva
el chequeo que habría reanudado el bucle (decisión documentada para no
quemar timeout en suites completas: se mantiene).

## 2. Hipótesis y predicciones

**H1:** si el cierre sin tool calls deja de ser terminal cuando la
evidencia es insuficiente (sin tests en verde ni ediciones
verificables), y en su lugar empuja a actuar hasta agotar nudges/
iteraciones, la conversión a parche evaluable en el piloto de 5 sube
de 2/5 a ≥3/5 sin errores de infraestructura nuevos.

| Métrica (piloto 5, qwen3:1.7b) | Predicción | Falsación |
|---|---|---|
| Parches evaluables (no vacíos) | ≥3/5 | ≤2/5 (sin cambio) |
| Cierres «exitosos» con parche vacío | 0 | ≥1 (el bug persiste) |
| Infraestructura | 0 errores nuevos | ≥1 atribuible al cambio |

n=5: exploratorio. La corrección es de honestidad del bucle (Regla 6)
aunque H1 se falsifique en conversión.

## 3. Corrección propuesta (mínima, una variable)

En la rama «sin tool calls» de `cmd_auto`: si no hay tests en verde
aprobados **y** (no editó, o quedan nudges/iteraciones con evidencia
insuficiente), no declarar éxito: empujar con el recordatorio existente
y continuar. Solo cerrar como completado cuando haya tests en verde,
contrato/contenido verificado, o se agoten nudges+iteraciones (el gate
final decide entonces, como hoy). Sin cambios de prompt ni herramientas.

## 4. Referencias

- SWE-agent (arXiv:2405.15793): la interfaz y el control de parada
  cambian el comportamiento tanto como el modelo.
- Logs locales del piloto (arriba): evidencia primaria de este repo.
- SWE-Gate (arXiv:2609.04167): éxito superficial ≠ especificación cumplida.

## 5. Resultado (añadido tras ejecutar, 2026-12-14)

**H1 FALSADA en conversión.** Re-corrida con el binario corregido
(sha `4575fae5…`): 0/5 parches nuevos evaluables (las 2 evaluables
previas, pytest/scikit, no se reprodujeron: variabilidad alta del
1.7B entre corridas). La corrida acumulada registró 1/35 (la resuelta
histórica se conserva en el predictions file).

La corrección del bucle se mantiene por honestidad (Regla 6), no por
conversión: los logs muestran que ya no hay «Task completed» con éxito
sin evidencia — el cierre sin verificación agota iteraciones y el gate
final rechaza. Empujar más no convirtió: el cuello restante es la
capacidad de localización/edición del modelo pequeño, no el bucle.
