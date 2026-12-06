# Comparación lai vs opencode (mismo modelo local)

- **Modelo:** `qwen2.5-coder:7b` (Ollama en `127.0.0.1:11434`, Regla 4)
- **Tareas:** 5 · **Corridas:** 10
- **Fecha:** 2026-12-06
- **Verificación:** el `verify.sh` de cada tarea (puede fallar de verdad, Regla 15)

## Advertencia: qué mide esta corrida (y qué no)

Este modelo **no emite `tool_calls` nativos**: devuelve el JSON como texto
(verificado con `curl`, ver `DOCS/MODELOS_LOCALES.md`). Consecuencia medida:

| Agente | Archivos creados (5 tareas) |
|---|---|
| lai | 1–2 por tarea (ejecuta las llamadas vía su fallback JSON) |
| opencode | **0** en las 5 tareas (no las ejecuta) |

Por tanto esta tabla **no mide qué agente es mejor**: mide qué agente sobrevive
a un modelo sin tool calling. `qwen3:1.7b` y `qwen3:8b` sí lo soportan; la
comparación con ellos requiere horas de CPU (en este equipo, ~10–15 min por
tarea) y queda pendiente.

## Resultado por tarea

| Tarea | lai | opencode |
|---|---|---|
| `t1_merge` | ❌ 114s / 1 arch | ❌ 110s / 0 arch |
| `t2_duration` | ❌ 164s / 1 arch | ❌ 102s / 0 arch |
| `t3_rle` | ❌ 167s / 1 arch | ❌ 79s / 0 arch |
| `t4_fixbug` | ❌ 80s / 2 arch | ❌ 119s / 0 arch |
| `t5_validate` | ❌ 199s / 1 arch | ❌ 97s / 0 arch |

## Agregado

| Métrica | lai | opencode |
|---|---|---|
| Éxito | 0/5 | 0/5 |
| Tiempo medio (s) | 145 | 101 |
| Tokens entrada (total) | 123000 | sin datos |
| Tokens salida (total) | 4960 | sin datos |

## Limitaciones (declaradas)

- `n` pequeño: con menos de 30 tareas el resultado es **PRELIMINAR** (Regla 12).
- No mide calidad subjetiva del código, solo si pasa la verificación de la tarea.
- opencode usa su propio prompt de sistema; su coste fijo de tokens no es
  comparable línea a línea con el de lai.
- El modelo es el mismo, pero cada agente elige temperatura y perfil de
  herramientas de forma distinta: la diferencia mide el **agente**, no el modelo.
- Un fallo de red o del runtime se registra con su nota, no se descarta.
