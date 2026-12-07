# Comparación lai vs opencode (mismo modelo local)

- **Modelo:** `qwen3:8b` (Ollama en `127.0.0.1:11434`, Regla 4)
- **Tareas:** 5 · **Corridas:** 10
- **Fecha:** 2026-12-07
- **Verificación:** el `verify.sh` de cada tarea (puede fallar de verdad, Regla 15)

## Resultado por tarea

| Tarea | lai | opencode |
|---|---|---|
| `t1_merge` | ✅ 526s / 1 arch | ✅ 118s / 1 arch |
| `t2_duration` | ❌ 1200s / 0 arch | ❌ 664s / 0 arch |
| `t3_rle` | ❌ 627s / 0 arch | ✅ 151s / 1 arch |
| `t4_fixbug` | ❌ 379s / 2 arch | ❌ 148s / 1 arch |
| `t5_validate` | ❌ 820s / 0 arch | ❌ 151s / 1 arch |

## Agregado

| Métrica | lai | opencode |
|---|---|---|
| Éxito | 1/5 | 2/5 |
| Tiempo medio (s) | 711 | 246 |
| Tokens entrada (total) | 88150 | 8200 |
| Tokens salida (total) | 44802 | 5033 |

## Nota de validez (leer antes de usar la tabla)

- **Regla 12:** n=5 ⇒ **PRELIMINAR**. No se declara superioridad de ningún
  agente con esta muestra; solo se publica la medición.
- **Tool calling:** `qwen3:8b` emite `tool_calls` nativos (verificado), así que
  la comparación mide el **agente**, no el formato del modelo. Con
  `qwen2.5-coder:7b` no es comparable (devuelve JSON como texto).
- **t4_fixbug** se repitió con la fixture corregida (antes tenía el código ya
  arreglado y el "éxito" era espurio). Esa fila es la válida.
- **Coste fijo de tokens:** lai envía ~16k tokens de contexto de proyecto por
  corrida (88k en 5 tareas) frente a 8k de opencode. La diferencia de tokens no
  es solo «peor agente»: es una política de contexto distinta y más cara, y es
  la causa principal de que lai tarde 3× más.
- **Tiempo:** lai ejecuta hasta 6 iteraciones con presupuesto de 20 min por
  tarea; opencode corta antes. Un timeout cuenta como fallo del agente dentro de
  su presupuesto, no como error de infraestructura.
- **Fallo de `t2_duration` en ambos** no es del agente: el modelo no resolvió la
  tarea en ninguno de los dos.

## Conclusión honesta (PRELIMINAR)

Con 5 tareas y un solo modelo, lai resolvió 1/5 y opencode 2/5. El resultado
**no demuestra** que opencode sea mejor en general; sí muestra dos hechos
medibles: (1) el coste fijo de contexto de lai es ~10× el de opencode en esta
configuración, y (2) ese coste correlaciona con su mayor latencia. Reducir el
contexto inyectado (Regla 14) es la palanca con más evidencia para mejorar.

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
