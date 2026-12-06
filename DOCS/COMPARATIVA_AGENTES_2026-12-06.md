# Comparación lai vs opencode (mismo modelo local)

- **Modelo:** `qwen2.5-coder:7b` (Ollama en `127.0.0.1:11434`, Regla 4)
- **Tareas:** 5 · **Corridas:** 10
- **Fecha:** 2026-12-06
- **Verificación:** el `verify.sh` de cada tarea (puede fallar de verdad, Regla 15)

## Resultado por tarea

| Tarea | lai | opencode |
|---|---|---|
| `t1_merge` | ❌ 220s / 1 arch | ❌ 155s / 0 arch |
| `t2_duration` | ❌ 246s / 1 arch | ❌ 108s / 0 arch |
| `t3_rle` | ❌ 102s / 1 arch | ❌ 116s / 0 arch |
| `t4_fixbug` | ❌ 112s / 1 arch | ❌ 84s / 0 arch |
| `t5_validate` | ❌ 638s / 1 arch | ❌ 92s / 0 arch |

## Agregado

| Métrica | lai | opencode |
|---|---|---|
| Éxito | 0/5 | 0/5 |
| Tiempo medio (s) | 264 | 111 |
| Tokens entrada (total) | 82000 | sin datos |
| Tokens salida (total) | 4348 | sin datos |

## Limitaciones (declaradas)

- `n` pequeño: con menos de 30 tareas el resultado es **PRELIMINAR** (Regla 12).
- No mide calidad subjetiva del código, solo si pasa la verificación de la tarea.
- opencode usa su propio prompt de sistema; su coste fijo de tokens no es
  comparable línea a línea con el de lai.
- El modelo es el mismo, pero cada agente elige temperatura y perfil de
  herramientas de forma distinta: la diferencia mide el **agente**, no el modelo.
- Un fallo de red o del runtime se registra con su nota, no se descarta.
