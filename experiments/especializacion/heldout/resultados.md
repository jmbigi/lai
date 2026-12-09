# Especialización vs tamaño — resultados

- **Tareas:** 12 · **Modelos:** `qwen3:8b`, `qwen2.5:0.5b`, `especialista`
- **Corridas por modelo:** 36
- **Métrica:** el contrato de aceptación pasa (no hay juicio subjetivo).
- **Estado:** PRELIMINAR si n < 30 (Regla 12).

| Modelo | Resueltas | Tasa (sin timeouts) | IC 95 % (Wilson) | Mediana | IQR | Timeouts |
|---|---:|---:|---|---:|---:|---:|
| `qwen3:8b` | 26/26 | 100.0 % | [87.1 % – 100.0 %] | 139s | 46s | 10 |
| `qwen2.5:0.5b` | 0/36 | 0.0 % | [0.0 % – 9.6 %] | 0s | 0s | 0 |
| `especialista` | 0/36 | 0.0 % | [0.0 % – 9.6 %] | 2s | 1s | 0 |

## Casos ocultos (sobre la solución ya generada)

| Modelo | Ocultos superados | Tasa | IC 95 % (Wilson) |
|---|---:|---:|---|
| `qwen3:8b` | 26/26 | 100.0 % | [87.1 % – 100.0 %] |
| `qwen2.5:0.5b` | 0/36 | 0.0 % | [0.0 % – 9.6 %] |
| `especialista` | 0/36 | 0.0 % | [0.0 % – 9.6 %] |

## Por tarea

| Tarea | `qwen3:8b` | `qwen2.5:0.5b` | `especialista` |
|---|---|---|---|
| `binary_search` | 3/3 | 0/3 | 0/3 |
| `caesar` | 3/3 | 0/3 | 0/3 |
| `count_vowels` | 2/2 (+1⏱) | 0/3 | 0/3 |
| `fib` | 1/1 (+2⏱) | 0/3 | 0/3 |
| `gcd` | 1/1 (+2⏱) | 0/3 | 0/3 |
| `is_anagram` | 3/3 | 0/3 | 0/3 |
| `rotate` | 3/3 | 0/3 | 0/3 |
| `safe_div` | 3/3 | 0/3 | 0/3 |
| `sum_even` | 1/1 (+2⏱) | 0/3 | 0/3 |
| `title_case` | 1/1 (+2⏱) | 0/3 | 0/3 |
| `transpose` | 2/2 (+1⏱) | 0/3 | 0/3 |
| `unique_sorted` | 3/3 | 0/3 | 0/3 |

## Comparación pareada (McNemar exacto)

| A vs B | b (A✓ B✗) | c (A✗ B✓) | n discordante | p exacto |
|---|---:|---:|---:|---:|
| `qwen3:8b` vs `qwen2.5:0.5b` | 26 | 0 | 26 | 0.0000 |
| `qwen3:8b` vs `especialista` | 26 | 0 | 26 | 0.0000 |
| `qwen2.5:0.5b` vs `especialista` | 0 | 0 | 0 | 1.0000 |

Los pares con timeout en cualquiera de los brazos se excluyen: es un límite de recursos, no una diferencia de corrección.
