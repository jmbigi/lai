# Medición — calidad del recorte de thinking a n=30 (2026-12-09)

**Pre-registro:** `DOCS/PREREGISTRO_THINKING_CALIDAD_3_2026-12-09.md`
**Regla 12:** n = 30 por brazo ⇒ **fuera de PRELIMINAR**, IC de Wilson 95 %.
**Regla 18:** predicción y falsación fijadas antes de medir.

---

## Resultado

| Brazo | Acierto | IC95 % Wilson | Mediana tiempo | completion_tokens |
|---|---|---|---|---|
| thinking ON | **29/30 (96.7 %)** | [83.3 %, 99.4 %] | **69.5 s** | 1348–3264 |
| thinking OFF (`LAI_AUTO_THINK=0`) | **29/30 (96.7 %)** | [83.3 %, 99.4 %] | **83.6 s** | 1406–3520 |

**Diferencia de acierto:** 0 tareas (0 pp).  
**Diferencia de velocidad:** OFF fue más lento en `auto` (14.1 s más en mediana).

---

## Veredicto (según el pre-registro 3)

**Criterio de éxito H2:** OFF ≥ 27/30 **y** OFF ≥ ON − 3 tareas.

| Criterio | OFF | Umbral | ¿Cumple? |
|---|---|---|---|
| Acierto mínimo | 29/30 (96.7 %) | ≥ 27/30 (90 %) | ✅ |
| No peor que ON | 29 vs 29 (0 pp) | ≤ 3 tareas (10 pp) | ✅ |

**H2 se cumple en calidad** (no hay degradación a n=30).

**Pero** OFF fue **más lento** en `auto` (mediana 83.6 s vs 69.5 s), y los `completion_tokens` quedaron mezclados (no hay ventaja clara de tokens). La ganancia de 4–5× medida antes era solo de `chat` con una pregunta trivial; **no se reproduce** en el bucle de agente.

---

## Decisión final (Regla 16)

**El recorte de thinking se queda opt-in.** El comportamiento por defecto (thinking ON) **no cambia**.

Justificación:
1. La calidad no se degrada (29/30 vs 29/30) a n=30, pero no hay evidencia de mejora.
2. El recorte no reduce el tiempo en `auto` (es más lento).
3. La única ganancia medida (4–5×) aplica solo a `chat` trivial, no al agente.

---

## Límites (Regla 12/18)

- n = 30 por brazo, IC [83.3 %, 99.4 %]: no permite afirmar equivalencia fuerte, pero rechaza degradación grave.
- 6 tareas de un solo archivo, modelo qwen3:8b Q4_K_M, una máquina (RTX 3070 Laptop 8 GB).
- Para activar por defecto haría falta n ≥ 100 con tareas multifichero y medir también la tasa de verificación (no solo acierto de tarea).

---

## Artefactos reproducibles

- Pre-registro: `DOCS/PREREGISTRO_THINKING_CALIDAD_3_2026-12-09.md`
- Runner: `experiments/thinking/runner3_n30.py`
- Resultados: `/tmp/user/1000/think_results3.jsonl` (60 corridas, 29/30 por brazo)
- Log: `/tmp/user/1000/think3.log`
