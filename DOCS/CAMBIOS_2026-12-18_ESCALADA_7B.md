# CAMBIOS 2026-12-18 — Escalada local medida: el techo era el modelo

**Fecha:** 2026-12-18
**Reglas:** 0, 10, 12, 18, 21, 22, 24, 26 · **REQ-060** · Categorías 12/13
**Estado:** medido; **notas sin cambio** (13=45, 12=70)

---

## 1. Problema

Tres palancas de arnés se midieron y no cerraron tareas con `qwen2.5-0.5b`:

| Palanca | Resultado |
|---|---|
| Presupuesto 4→8 iteraciones | 4/32 y 2/32; más errores |
| Salida real del test en reparación | pareado: 3/32 vs 3/32 (ruido) |
| Guarda «herramienta como ruta» | pareado: 3/32 vs 2/32 |

Sin una referencia de capacidad, no se podía saber si el cuello era el arnés o
el modelo. La revisión del plan insistía en que el arnés es la palanca; la
evidencia externa (Mingbird, arXiv:2610.02001; Three Roles, arXiv:2604.11465)
lo respalda **para modelos pequeños capaces**, no para cualquier 0,5B.

## 2. Qué se hizo

Se ejecutó el **mismo arnés, batería y configuración** con un modelo local
mayor: `qwen2.5-coder:7b` (Ollama, GPU RTX 3070). Escalada local explícita y
medida (Regla 26); sin nube (Regla 0). Un brazo, sin adaptador.

## 3. Resultado

| Set | 0,5B (v2) | 7b |
|---|---:|---:|
| `tasks_v1` (32) | 2–3/32 | **31/32** [84–99,5] % |
| `canary_v1` (16) | 0–1/16 | **14/16** [64–96,5] % |
| Mutaciones válidas | 47–67 % | **100 % / 90,5 %** |
| Segundos por éxito | 182–373 | **4,1 / 7,5** |

Fallos del 7b en el canario: solo `k05`/`k06` (añadir función a un módulo
existente conservando la anterior).

## 4. Interpretación

- **El arnés no era el cuello a 0,5B; el modelo sí.** Con 7b el mismo arnés
  cierra 31/32.
- Las tres palancas de arnés no rescataban al 0,5B porque este no produce el
  contenido correcto; ninguna de ellas cambia eso.
- La escalada local es **10× más eficaz y 40–90× más barata por éxito** en
  estas tareas.
- Regla 26 sigue vigente como preferencia (pequeño por defecto), pero la
  escalada debe estar **disponible y medida** (routing con compuerta), no
  prohibida por dogma. Con 0,5B en estas tareas el producto no cierra.

## 5. Consecuencias

- **Categoría 13 (45):** el adaptador no demuestra mejora; el diagnóstico
  cambia → especializar (LoRA) sobre una base que **ya cierra** tareas (7b),
  no sobre 0,5B.
- **Categoría 12 (70):** evidencia local fuerte para `min_measured_success_rate`
  (0,5B 3/32 vs 7b 31/32). La nota no sube con una sola medición.
- **Categoría 14 (45):** confirma que la vía es un modelo local mayor; el
  refinador no era el cuello.

## 6. Cambio de arnés incluido

`preflight_verdict` ya no aborta en ablaciones de un solo brazo
(`--only-arm`): antes una corrida válida de 7b se detuvo en el par 4. Ahora el
gate exige que el brazo presente logre al menos una mutación válida. Tests
actualizados (7 en `tests/test_agentic_ab_gate.py`).

## 7. Verificación ejecutada

| Comando | Resultado |
|---|---|
| `agentic_ab.py --only-arm base` con 7b (32 tareas) | 31/32; 33/33 mutaciones válidas; 4,1 s por éxito |
| `agentic_ab.py --tasks canary_v1.json --only-arm base` con 7b | 14/16; 19/21 mutaciones válidas |
| `pytest tests/test_agentic_ab_gate.py` | 7 passed |
| `check_autonomy_scores.py` | OK |
| `check_docs_index.py` | OK |
| `check_metarules.py` | OK |

## 8. Límites

- Un modelo mayor y dos sets sintéticos; no se extrapola a SWE-bench.
- Comparación entre modelos, no pareada; el efecto (3→31) hace implausible el
  ruido, pero se declara.
- 7b corre en GPU/Ollama y 0,5B en CPU/llama.cpp: la latencia no es una
  comparación limpia de eficiencia; la tasa de éxito sí es comparable.
- No existe adaptador LoRA sobre 7b todavía: el siguiente paso es propuesta,
  no resultado.

---

Assisted-by: DeepSeek V4.1 Flash (refuseless) — agente; revisión humana
pendiente. Inferencia 100 % local.
