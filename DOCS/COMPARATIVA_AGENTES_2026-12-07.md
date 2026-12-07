# Comparación lai vs opencode (mismo modelo local)

- **Modelo:** `qwen2.5-coder:7b` (Ollama en `127.0.0.1:11434`, Regla 4)
- **Tareas:** 5 · **Corridas:** 10
- **Fecha:** 2026-12-07
- **Verificación:** el `verify.sh` de cada tarea (puede fallar de verdad, Regla 15)

## Resultado por tarea

| Tarea | lai | opencode |
|---|---|---|
| `t1_merge` | ❌ 62s / 0 arch | ❌ 5s / 0 arch |
| `t2_duration` | ❌ 20s / 0 arch | ❌ 3s / 0 arch |
| `t3_rle` | ❌ 8s / 0 arch | ❌ 6s / 0 arch |
| `t4_fixbug` | ❌ 15s / 0 arch | ❌ 7s / 0 arch |
| `t5_validate` | ❌ 22s / 0 arch | ❌ 6s / 0 arch |

## Agregado

| Métrica | lai | opencode |
|---|---|---|
| Éxito | 0/5 | 0/5 |
| Tiempo medio (s) | 25 | 5 |
| Tokens entrada (total) | 123000 | sin datos |
| Tokens salida (total) | 5360 | sin datos |

## Limitaciones (declaradas)

- `n` pequeño: con menos de 30 tareas el resultado es **PRELIMINAR** (Regla 12).
- No mide calidad subjetiva del código, solo si pasa la verificación de la tarea.
- opencode usa su propio prompt de sistema; su coste fijo de tokens no es
  comparable línea a línea con el de lai.
- El modelo es el mismo, pero cada agente elige temperatura y perfil de
  herramientas de forma distinta: la diferencia mide el **agente**, no el modelo.
- Un fallo de red o del runtime se registra con su nota, no se descarta.
- **Tool calling nativo:** no todos los modelos lo soportan por igual.
  `qwen2.5-coder:7b` devuelve el JSON como texto (ni lai ni opencode lo
  ejecutan); `qwen3:8b` sí emite `tool_calls` nativos. Comparar agentes
  con un modelo sin tool calling mide el modelo, no el agente.
