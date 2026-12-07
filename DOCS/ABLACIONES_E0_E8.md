# Ablaciones (Fase 6 del plan maestro)

- **Commit:** `e30e1ea43612` · **árbol congelado (SHA-256):** `2de2f436062bbdcd…`
- **Binario:** `sha256:3fc37875c9d9c092…`
- **Modelo:** `qwen3:8b` (Ollama local, Regla 4)
- **Tareas:** 3 · **Variantes:** 5
- **Estado:** PRELIMINAR (n < 30) (Regla 12)
- **Fecha:** 2026-12-07 · **Duración:** ~1 h 40 min · GPU al 99 %
- **Qué NO se puede concluir:** con 3 tareas y 5 variantes, ningún McNemar es
  significativo (todos p=1.0). Este informe **no** demuestra que ninguna
  variable sea prescindible ni imprescindible. Sirve como línea base y como
  comprobación de que el arnés mide (árbol congelado + SHA-256 del binario).

## Lectura de los datos (sin sobreinterpretar)

| Observación | Tamaño del efecto | ¿Significativo? |
|---|---|---|
| `no_autotests` resolvió 1/3 frente a 2/3 de `base` | 1 tarea de diferencia (discordante) | No (p=1.0) |
| `no_rrf` resolvió 1/3 frente a 2/3 de `base` | 1 tarea de diferencia | No (p=1.0) |
| `temp0` empata en éxito pero tarda 450 s de media frente a 285 s | +58 % de latencia | No medido como mejora; **no** hay ganancia de precisión |
| `durable_budget` empata (2/3) con +44 % de latencia | — | No (p=1.0) |

**Conclusión honesta:** ninguna variante mejora a `base`, y dos de ellas
(`no_autotests`, `no_rrf`) muestran una tarea menos resuelta sin alcanzar
significancia. La decisión de mantener los valores por defecto (tests
automáticos activos, RRF activo) queda **sin evidencia en contra**, que es
distinto de «respaldada». Para afirmarlo hacen falta n ≥ 30 por variante.

## Éxito por variante

| Variante | Variables | Éxito | Tiempo medio | Tokens entrada |
|---|---|---|---|---|
| `base` | — | 2/3 | 285s | 65600 |
| `no_autotests` | `LAI_AUTO_TESTS=0` | 1/3 | 446s | 71750 |
| `no_rrf` | `LAI_CONTEXT_RRF_OFF=1` | 1/3 | 385s | 61500 |
| `temp0` | `LAI_TEMPERATURE=0` | 2/3 | 450s | 63550 |
| `durable_budget` | `LAI_DURABLE_BUDGET=1` | 2/3 | 411s | 61500 |

## Comparación pareada contra `base`

| Variante | solo base | solo variante | p (McNemar) |
|---|---|---|---|
| `no_autotests` | 1 | 0 | 1.0 |
| `no_rrf` | 1 | 0 | 1.0 |
| `temp0` | 0 | 0 | 1.0 |
| `durable_budget` | 0 | 0 | 1.0 |

## Limitaciones

- `n` pequeño ⇒ PRELIMINAR: no se declara superioridad con p > 0.05 ni con n < 30.
- Cada variante cambia **una** variable de entorno; el código es el mismo
  (árbol congelado por SHA-256).
- El modelo es local y en CPU: los tiempos no son comparables con GPU.
