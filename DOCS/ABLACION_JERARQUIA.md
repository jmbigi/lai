# Ablaciones (Fase 6 del plan maestro)

- **Commit:** `1958733c982a` · **árbol congelado (SHA-256):** `aff929151a10cbef…`
- **Binario:** `sha256:8d1b16a00005d6a8…`
- **Modelo:** `qwen3:8b` (Ollama local, Regla 4)
- **Tareas:** 5 · **Variantes:** 2
- **Estado:** PRELIMINAR (n < 30) (Regla 12)

## Éxito por variante

| Variante | Variables | Éxito | Tiempo medio | Tokens entrada |
|---|---|---|---|---|
| `clasico` | — | 4/5 | 352s | 326407 |
| `jerarquico` | `LAI_STRUCTURED_PLANNING=1` | 2/5 | 345s | 42226 (incompleto: 1/5 corridas) |

## Comparación pareada contra `clasico`

| Variante | solo base | solo variante | p (McNemar) |
|---|---|---|---|
| `jerarquico` | 2 | 0 | 0.5 |

## Análisis honesto del resultado

| Observación | Dato | Interpretación |
|---|---|---|
| Éxito | clásico 4/5 · jerárquico 2/5 | El jerárquico resolvió **menos** tareas en esta muestra |
| McNemar | 2 pares discordantes a favor de clásico, 0 a favor del jerárquico, p = 0.5 | **No significativo** con n=5; no se puede afirmar superioridad de ninguno |
| Tiempo medio | 352 s vs 345 s | Prácticamente igual |
| Tokens | clásico 326 407 (5/5 reportados) · jerárquico **sin dato completo** (1/5) | La ruta estructurada no imprime la línea de consumo estándar: **no se puede comparar el coste** |

### Por qué falló el jerárquico (causa medida, no supuesta)

| Tarea | Modo | Síntoma |
|---|---|---|
| `t2_duration` | jerárquico | `ModuleNotFoundError: No module named 'parse_duration'` — el plan creó el módulo con otro nombre o en otro directorio |
| `t4_fixbug` | jerárquico | `1 failed, 3 passed` — el plan no leyó los tests que fallaban |
| `t5_validate` | jerárquico | `AssertionError` — el contrato no se cumplió |

El patrón es el mismo en los tres: **el plan se genera sin leer el estado real del
repositorio**. El modo clásico itera leyendo el error y corrigiendo; el
planificador decide los pasos «a ciegas» con la descripción de la tarea y luego
ejecuta en orden, sin realimentación entre pasos.

### Conclusión (PRELIMINAR)

Esta corrida **no respalda** que la planificación por pasos, tal como está
implementada hoy, mejore la tasa de resolución. Sí revela el mecanismo que
falta: **verificación y realimentación entre pasos** (que un paso fallido
replantee el siguiente), que es justo lo que la literatura describe como
necesario (plan-and-solve + ejecución con observación, no plan a ciegas).

No se cambia el valor por defecto: `--structured-planning` sigue siendo opt-in.

## Limitaciones

- `n` pequeño ⇒ PRELIMINAR: no se declara superioridad con p > 0.05 ni con n < 30.
- Cada variante cambia **una** variable de entorno; el código es el mismo
  (árbol congelado por SHA-256).
- El modelo es local y en CPU: los tiempos no son comparables con GPU.
