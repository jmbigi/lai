# CAMBIOS 2026-12-18 — Arnés causal: indicadores leading, gate de preflight y canario

**Fecha:** 2026-12-18
**Reglas:** 10, 12, 15, 18, 21, 22, 24, 26 · **REQ-060** · Categoría 13
**Estado:** implementado y medido; **nota 13 sin cambio (45)**

---

## 1. Problema (de la revisión del plan)

Los A/B anteriores tenían tres defectos de diseño que la crítica señaló y que
se podían corregir sin más cómputo de modelo:

1. **Sin indicadores leading ni gate**: se gastaban 64 ensayos antes de saber
   si el arnés o el endpoint permitían actuar. Una corrida murió entera por
   contexto (64/64) y otra se lanzó con un piloto de 6 tareas que daba 0/12.
2. **Sin contabilidad de coste/latencia**: solo había media de tiempo; no
   p50/p95 ni coste por tarea resuelta.
3. **Un único set congelado**: el resultado podía ser un artefacto del set con
   el que se ajustó el arnés.

## 2. Antes

- `scripts/agentic_ab.py`: éxito, tiempo medio, tool calls. Sin mutaciones
  válidas, sin gate, sin percentiles, sin coste por éxito.
- Un solo `experiments/agentic_ab/tasks_v1.json` (32 tareas, 5 familias muy
  repetidas, ya usadas en un piloto).
- Sin tests del gate porque no existía.

## 3. Después

### Indicadores leading y coste

`run_trial` cuenta mutaciones (`write_file`/`edit`/`replace_lines`/`apply_patch`)
y mutaciones fallidas (línea `✗ Error` tras la llamada). `summarize` publica por
brazo: `mutation_ok`, `mutation_ok_rate`, `tool_errors`, `latency_p50_s`,
`latency_p95_s` y `seconds_per_success`.

### Gate de preflight

`--preflight N` evalúa el resumen tras N pares y aborta con código 3 si:

- ningún brazo logró una mutación válida (arnés/endpoint roto), o
- el adaptado no mutó nada mientras la base sí (mecanismo muerto).

El JSON se escribe igualmente al abortar (`write_report`), así que un aborto
deja evidencia en vez de perderse. Tests: `tests/test_agentic_ab_gate.py` (6
casos que pueden fallar).

### Canario de generalización

`scripts/build_agentic_canary.py` genera `canary_v1.json` con **16 tareas de
familias que no aparecen en `tasks_v1.json`**: añadir/quitar línea, añadir
función a un módulo existente, corregir operador/off-by-one/método/acceso a
dict, cambiar un default, clase con método, dos funciones, línea CSV y
recursión con caso base. Creado después del entrenamiento del adaptador.

`validate_agentic_ab_tasks.py --canary` verifica que cada test pueda fallar:
16/16 con referencia, 16/16 sin solución.

## 4. Resultados (ejecutados)

### Repetición instrumentada del set congelado (`ab-n32-metrics.json`)

| Brazo | Éxito | Mutaciones válidas | Errores | p50 / p95 | s por éxito |
|---|---:|---|---:|---|---:|
| Base | 3/32 | 16/76 (21,1 %) | 85 | 25,6 / 144,5 s | 473,4 |
| v2 | 2/32 | **24/51 (47,1 %)** | 79 | 24,6 / **28,8 s** | 373,2 |

McNemar p=1,0 (5 discordancias). Gate: `✅ 4/16 vs 5/6`.

### Canario (`canary-n16.json`, PRELIMINAR)

| Brazo | Éxito | Mutaciones válidas | Errores | p50 / p95 |
|---|---:|---|---:|---|
| Base | 0/16 | 5/29 (17,2 %) | 28 | 27,5 / 170,7 s |
| v2 | 1/16 | **18/27 (66,7 %)** | 20 | 27,8 / 180,2 s |

McNemar p=1,0 (1 discordancia). Gate: `✅ 3/6 vs 6/6` (no abortó).

## 5. Interpretación

- El **techo no es del set congelado**: en familias nuevas el éxito es igual o
  peor (0/16 vs 1/16). Se descarta que el 3/32 fuera un artefacto del set.
- El adaptador **mejora el mecanismo** de forma consistente (47–67 % de
  mutaciones válidas frente a 17–21 %) y es más estable (p95 5× menor en el set
  congelado), pero **no cierra más tareas**.
- La brecha medida está entre «mutación válida» y «tarea resuelta». Eso orienta
  la siguiente mejora: reparación/verificación guiada, no más LoRA.

## 6. Decisión y nota

- **Categoría 13 permanece en 45.** La causa raíz queda afinada y medida; no
  hay mejora de capacidad que justifique subir.
- Se conserva el despliegue opt-in con compuerta; no se activa por defecto.

## 7. Verificación ejecutada

| Comando | Resultado |
|---|---|
| `python3 scripts/build_agentic_canary.py` | 16 tareas, SHA-256 `b937c112…` |
| `python3 scripts/validate_agentic_ab_tasks.py [--canary]` | 32/32 y 16/16 válidos (referencia pasa, sin solución falla) |
| `python3 scripts/agentic_ab.py --preflight 4` (n=32) | 3/32 vs 2/32; gate OK 4/16 vs 5/6 |
| `python3 scripts/agentic_ab.py --tasks canary --preflight 3` | 0/16 vs 1/16; gate OK 3/6 vs 6/6 |
| `python3 -m pytest tests/test_agentic_ab_gate.py tests/test_paired_power.py -q` | 11 passed |
| `python3 scripts/check_autonomy_scores.py` | OK |
| `python3 scripts/check_docs_index.py` | OK |
| `python3 scripts/check_metarules.py` | OK |
| `ruff check .` | All checks passed |

## 8. Límites

- Canario PRELIMINAR (n=16, 1 discordancia): sin potencia; no se usa para
  cambiar la nota.
- Un solo modelo (0,5B) y un solo tipo de tarea.
- Sin split dev/test formal: el canario es familias distintas, no un holdout
  estadístico.
- Las mutaciones válidas se infieren de la salida de texto de `auto`; un fallo
  silencioso de herramienta no se detectaría (se declara).

---

Assisted-by: DeepSeek V4.1 Flash (refuseless) — agente; revisión humana
pendiente. Inferencia 100 % local.
