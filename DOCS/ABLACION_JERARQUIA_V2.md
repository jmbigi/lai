# Ablaciones (Fase 6 del plan maestro)

- **Commit:** `e7b619356c04` · **árbol congelado (SHA-256):** `ee6f926f1fdac336…`
- **Binario:** `sha256:c4fcb49b0c1638f5…`
- **Modelo:** `qwen3:8b` (Ollama local, Regla 4)
- **Tareas:** 5 · **Variantes:** 2
- **Estado:** PRELIMINAR (n < 30) (Regla 12)

## Éxito por variante

| Variante | Variables | Éxito | Tiempo medio | Tokens entrada |
|---|---|---|---|---|
| `clasico` | — | 2/5 | 543s | 378066 |
| `jerarquico` | `LAI_STRUCTURED_PLANNING=1` | 3/5 | 749s | 328996 |

## Comparación pareada contra `clasico`

| Variante | solo base | solo variante | p (McNemar) |
|---|---|---|---|
| `jerarquico` | 0 | 1 | 1.0 |

## Resultado pareado (mismo árbol congelado, misma muestra)

| Tarea | clásico | jerárquico | Nota |
|---|---|---|---|
| `t1_merge` | ✅ 92 s | ✅ 838 s | ambos resuelven; jerárquico 9× más lento |
| `t2_duration` | ❌ 1395 s (timeout) | ✅ 1028 s | **única discordante**: solo el jerárquico resuelve |
| `t3_rle` | ✅ 314 s | ✅ 705 s | ambos resuelven |
| `t4_fixbug` | ❌ 433 s | ❌ 579 s | ambos fallan |
| `t5_validate` | ❌ 483 s | ❌ 593 s | ambos fallan |

McNemar exacto: 0 pares a favor del clásico, **1 a favor del jerárquico**,
p = 1.0. **No significativo.**

## Comparación con la medición anterior (mismo A/B, mismo modelo)

| Corrida | clásico | jerárquico | McNemar |
|---|---:|---:|---|
| Antes del ciclo de reparación | **4/5** | 2/5 | p = 0.5 |
| Con el ciclo de reparación | **2/5** | **3/5** | p = 1.0 |

**Esto es lo más importante del informe:** el modo clásico pasó de 4/5 a 2/5
entre dos corridas del **mismo binario, misma muestra y mismo modelo**. La
variabilidad del modelo (temperatura 0.2, tareas abiertas) es mayor que la
diferencia entre variantes. Con n=5 **ninguna de las dos conclusiones es
sostenible**, ni a favor ni en contra.

## Coste

| Métrica | clásico | jerárquico | Diferencia |
|---|---:|---:|---|
| Tiempo medio | 543 s | 749 s | **+38 %** |
| Tokens de entrada | 378 066 | 328 996 | **−13 %** |
| Éxito | 2/5 | 3/5 | +1 tarea |

El jerárquico usa algo menos de tokens (el plan es más compacto que el bucle
clásico completo) pero tarda más por la fase de plan y la reparación.

## Qué haría falta para decidir

- **n ≥ 30 tareas** por variante, o repetir las 5 tareas con **varias semillas**
  y usar la varianza entre repeticiones para estimar el tamaño de muestra
  necesario.
- Fijar el resultado con `LAI_TEMPERATURE=0` para reducir una fuente de varianza
  (medido antes: no cambia el éxito pero sí la latencia).

## Limitaciones

- `n` pequeño ⇒ PRELIMINAR: no se declara superioridad con p > 0.05 ni con n < 30.
- Cada variante cambia **una** variable de entorno; el código es el mismo
  (árbol congelado por SHA-256).
- El modelo es local y en CPU: los tiempos no son comparables con GPU.
