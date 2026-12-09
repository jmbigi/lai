# Medición — calidad con/sin recorte de thinking (2026-12-09)

**Pre-registros:** `DOCS/PREREGISTRO_THINKING_CALIDAD_2026-12-09.md` (corrida 1)
y `DOCS/PREREGISTRO_THINKING_CALIDAD_2_2026-12-09.md` (corrida 2, corregida).
**Regla 12:** `n = 6` por brazo ⇒ **PRELIMINAR**. **Regla 18:** criterio fijado
antes de medir.

## Corrida 1 — INCONCLUYENTE

| Brazo | Acierto | IC95% Wilson |
|---|---|---|
| thinking ON | 2/6 (33.3 %) | [9.7 %, 70.0 %] |
| thinking OFF | 0/6 (0.0 %) | cota superior 50 % (regla de 3) |

**No se usa como evidencia de diferencia.** Falló por dos defectos de medición:
`--max-seconds 90` es presupuesto duro (casi todas las corridas acabaron con
`rc=3`, sin editar) y la tarea 2 se evaluaba con igualdad de línea (`True\nFalse`
se contaba como fallo). Ambos brazos < 3/6 ⇒ el propio pre-registro marca
**inconcluyente**.

## Corrida 2 — protocolo corregido (perfil bash, 240 s, chequeo por tokens)

| Brazo | Acierto | IC95% Wilson | Mediana tiempo | completion_tokens |
|---|---|---|---|---|
| thinking ON | **6/6 (100 %)** | [61.0 %, 100 %] | **85.9 s** | 2342, 1824, 1348, 2576, 2868, 2202 |
| thinking OFF (`LAI_AUTO_THINK=0`) | **6/6 (100 %)** | [61.0 %, 100 %] | **110.6 s** | 1532, 1406, 1502, 3264, 2802, 3520 |

`qwen3:8b` Q4_K_M, Ollama 0.32.14, RTX 3070 Laptop 8 GB. Tareas: `suma`,
`es_par`, `invertir`, `factorial`, `contar_vocales`, `maximo`. Artefactos:
`experiments/thinking/`.

## Veredicto (según el pre-registro)

- **Calidad:** cumple la calidad mínima. OFF = ON = 6/6; no se observa
  degradación a `n=6` (PRELIMINAR: el IC llega hasta 61 %).
- **Velocidad:** **no** se confirma la ventaja. En `auto`, OFF fue **más lento**
  en mediana (110.6 s vs 85.9 s) y los `completion_tokens` quedaron mezclados.
- **Decisión:** el recorte **se queda opt-in**. **No** se cambia el
  comportamiento por defecto. La ganancia de 4–5× medida antes era solo en
  `chat` con una pregunta trivial; **no generaliza** al bucle de agente.

## Corrección explícita

La afirmación previa ("4–5× más rápido") aplica **solo** a `chat` con una
pregunta trivial. En `auto` **no** se reproduce; no debe presentarse como una
mejora del agente. La única conclusión defendible hoy: a `n=6`, el recorte no
degrada la calidad en tareas pequeñas.

## Límites (Regla 12/18)

- `n=6` por brazo ⇒ PRELIMINAR; no permite afirmar equivalencia fuerte.
- Tareas pequeñas y de un archivo; no cubre tareas complejas/multifichero.
- Un solo modelo y una sola máquina.
- Para proponerlo por defecto haría falta un `n ≥ 30` con tareas representativas
  y el mismo chequeo objetivo, comparando también tasa de verificación.
