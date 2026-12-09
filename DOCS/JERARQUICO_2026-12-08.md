# A/B clásico vs jerárquico — análisis estadístico

- **Modelo:** `qwen3:8b` · **Tareas:** 5 · **Repeticiones:** 2 · **Runs:** 9
- **Temperatura:** 0.2 · **Timeout:** 2400 s · **Iteraciones máx.:** 50
- **Binario sha256:** `25be826df2c1a8bc…` · **Commit:** `e166020`
- **Estado:** PRELIMINAR si la muestra es pequeña (Regla 12). No declara
  superioridad salvo que el test pareado lo respalde.

## 1. Tasa de éxito global (IC 95 % de Wilson)

| Variante | Resueltas | Runs válidos | Tasa | IC 95 % |
|---|---:|---:|---:|---|
| `jerarquico` | 4 | 9 | 44.4 % | [18.9 – 73.3 %] |

## 2. Desglose por estado

| Variante | ok | fail | timeout | inválido |
|---|---:|---:|---:|---:|
| `jerarquico` | 4 | 0 | 0 | 0 |

### Tasa entre corridas completadas (timeouts excluidos)

| Variante | Resueltas | Completadas | Tasa | IC 95 % |
|---|---:|---:|---:|---|
| `jerarquico` | 4 | 9 | 44.4 % | [18.9 – 73.3 %] |

## 3. Dispersión entre repeticiones

| Variante | r1 | r2 | media | sd | rango |
|---|---|---|---|---:|---|
| `jerarquico` | 40 % | 50 % | 45.0 % | 7.1 pp | 40–50 % |

### Repeticiones necesarias

- `jerarquico`: sd = 7.1 pp → **2** repeticiones por variante para detectar 20 pp (α=0.05, potencia 0.8).

## 4. Comparación pareada (McNemar exacto)

## 5. Resultado por tarea (todas las repeticiones)

| Tarea | jerarquico |
|---|---|
| `t1_merge` | 2/2 |
| `t2_duration` | 0/2 |
| `t3_rle` | 2/2 |
| `t4_fixbug` | 0/2 |
| `t5_validate` | 0/1 |

## 6. Duración media por tarea (s)

| Variante | t1_merge | t2_duration | t3_rle | t4_fixbug | t5_validate |
|---|---|---|---|---|---|
| `jerarquico` | 730 | 1485 | 578 | 1364 | 1017 |

## 7. Límite honesto

Los resultados son de **un hardware de gama baja** (una sola GPU, modelo
8B cuantizado) y de **una muestra finita**. El intervalo de Wilson y el
test de McNemar acotan la incertidumbre, pero no convierten una diferencia
en universal. Cualquier cifra que se cite fuera de este informe debe
arrastrar su n y su IC (Regla 12).

Assisted-by: DeepSeek V4.1 Flash Fast (refuseless)
