# Varianza del arnés (diseño experimental)

- **Modelo:** `qwen3:8b` · **Repeticiones:** 3 · **Tareas:** 5
- **Propósito:** estimar cuánta dispersión hay entre corridas idénticas antes de
  ampliar la muestra. No declara superioridad.

## Contexto de ejecución (Regla 12)

| Campo | Valor |
|---|---|
| Fecha | 2026-12-08 |
| Modelo | `qwen3:8b` (digest `500a1f067a9f…`) |
| Backend | Ollama 0.32.14 · `127.0.0.1:11434/v1` |
| Binario | `lai_rust/target/release/lai` · sha256 `b581b16c49e7…` |
| Commit | `a27dbcf` |
| Temperatura | 0.2 (por defecto, `LAI_TEMPERATURE` sin definir) |
| Iteraciones máx. | 6 |
| Timeout | 900 s por corrida |
| Perfil de tools | `auto → full` (27 tools, 4195 tok, 12,8 % de 32768) |
| Ventana | 32768 |

Variantes: `clasico` (sin variables) y `jerarquico` (`LAI_STRUCTURED_PLANNING=1`).

## Tasa de éxito por repetición

| Variante | r1 | r2 | r3 | media | sd | rango |
|---|---|---|---|---|---:|---|
| `jerarquico` | 0 % | 40 % | 40 % | 26.7 % | 23.1 pp | 0–40 % |
| `clasico` | 60 % | 40 % | 60 % | 53.3 % | 11.5 pp | 40–60 % |

## Repeticiones necesarias

- `jerarquico`: sd = 23.1 pp → **11** repeticiones por variante para detectar 20 pp de diferencia (α=0.05, potencia 0.8).
- `clasico`: sd = 11.5 pp → **3** repeticiones por variante para detectar 20 pp de diferencia (α=0.05, potencia 0.8).

## Runs inválidos (excluidos)

**1** runs no se ejecutaron realmente (el backend no respondía o el binario terminó en < 1 s). Se excluyen de las estadísticas; no se cuentan como fallo del modelo.

- `jerarquico`: 1

> Si la sd entre repeticiones es del mismo orden que la diferencia buscada,
> ninguna corrida corta puede decidir nada. Ese es el dato que este informe aporta.

## Observaciones sobre los datos

- **La varianza domina.** `jerarquico` va de 0 % a 40 % entre repeticiones
  idénticas (sd 23,1 pp); `clasico`, de 40 % a 60 % (sd 11,5 pp). Para detectar
  20 pp con esa dispersión hacen falta **11 repeticiones por variante** en el
  caso jerárquico. Con n = 5 no se puede decidir nada.
- **`t2_duration` falla 5 de 6 veces por timeout** (900 s), aunque en la primera
  medición resolvió en 397 s. El límite de tiempo la está cortando: es un fallo
  de recursos, no de corrección, y conviene separar `TIMEOUT` de `FALLO`.
- **`jerarquico` es ~2× más lento** (785–871 s frente a 122–236 s en las tareas
  que resuelve). El coste es la fase de planificación (SPEC + DAG).
- **`jerarquico r1` = 0/5** frente a 2/5 en r2 y r3: la primera repetición
  ocurrió con Ollama recién reiniciado tras la caída anterior.
- **`t4_fixbug` falla siempre** en ambas variantes; **`t1_merge` y `t3_rle`** son
  las más estables.

## Lectura honesta

Este informe **no** compara variantes: mide cuánto ruido hay. El resultado útil
es que la dispersión (11,5–23,1 pp) es del mismo orden que la diferencia que se
quiere detectar (20 pp), así que cualquier A/B con pocas repeticiones es
incapaz de distinguir señal de ruido. Antes de ampliar la muestra hay que
reducir el ruido (temperatura fija, timeout por variante) o asumir 11+
repeticiones por brazo.

Assisted-by: DeepSeek V4.1 Flash Fast (refuseless)
