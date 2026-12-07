# Ablaciones (Fase 6 del plan maestro)

- **Commit:** `d4e702d5ad81` · **árbol congelado (SHA-256):** `01526f4ac6101045…`
- **Binario:** `sha256:3fc37875c9d9c092…`
- **Modelo:** `qwen3:8b` (Ollama local, Regla 4)
- **Tareas:** 5 · **Variantes:** 2
- **Estado:** PRELIMINAR (n < 30) (Regla 12)
- **Pregunta:** ¿merece `atomic` (5 herramientas, sin shell) ser el perfil
  automático para ventanas pequeñas en lugar de `bash` (1 herramienta)?
- **Respuesta medida:** **No con esta evidencia.** Mismo éxito (2/5 vs 2/5),
  McNemar p=1.0 (0 pares discordantes), y `atomic` consume **+48 %** de tokens
  de entrada (122 534 vs 82 848) sin mejorar la resolución. Se mantiene `bash`
  como default y `atomic` como opción explícita (`--profile atomic`).
- **Evidencia en fuente:** el diseño bash-only se inspira en mini-SWE-agent
  (Yang et al., SWE-agent, NeurIPS 2024, arXiv:2405.15793). Su cifra >74 % en
  SWE-bench Verified es del leaderboard del proyecto y **no está reproducida por
  LAI**; la decisión se basa en la medición local de esta tabla (Regla 17).

## Éxito por variante

| Variante | Variables | Éxito | Tiempo medio | Tokens entrada |
|---|---|---|---|---|
| `bash` | `LAI_TOOL_PROFILE=bash` | 2/5 | 430s | 82848 |
| `atomic` | `LAI_TOOL_PROFILE=atomic` | 2/5 | 421s | 122534 |

## Comparación pareada contra `bash`

| Variante | solo base | solo variante | p (McNemar) |
|---|---|---|---|
| `atomic` | 0 | 0 | 1.0 |

## Limitaciones

- `n` pequeño ⇒ PRELIMINAR: no se declara superioridad con p > 0.05 ni con n < 30.
- Cada variante cambia **una** variable de entorno; el código es el mismo
  (árbol congelado por SHA-256).
- El modelo es local y en CPU: los tiempos no son comparables con GPU.
