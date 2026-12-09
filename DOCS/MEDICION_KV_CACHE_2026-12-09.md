# Medición: KV `f16` vs `q8_0` en este equipo (R8) — 2026-12-09

**Propósito:** R8 del plan pedía medir el ahorro real de `-ctk/-ctv q8_0` en vez
de citar la cifra de terceros («mitad de memoria, perplejidad +0,002–0,05»).
**Reglas:** 11 (una variable a la vez, cifras propias), 12 (denominador y n),
17 (evidencia), 19 (sin presentar cifras de blog como propias).

---

## 1. Condiciones

| Parámetro | Valor |
|---|---|
| Modelo | `qwen2.5:1.5b` (blob GGUF de Ollama, 986 MB) |
| Runtime | `llama-server` del build 12578 |
| Contexto | **8192** en ambos brazos |
| GPU | `-ngl 0` (CPU pura, 8 hilos) |
| Prompt | «Escribe una funcion Python que sume dos numeros.» |
| Generación | 64 tokens, `temperature=0`, `seed=1` |
| Repeticiones | **3 por brazo**, secuenciales (no en paralelo: competirían por CPU) |
| Memoria | `VmRSS` de `/proc/<pid>/status` tras cargar el modelo |
| Fecha | 2026-12-09 |

Una sola variable: solo cambian `-ctk`/`-ctv`.

## 2. Memoria residente

| KV | VmRSS | En MiB |
|---|---:|---:|
| `f16` | 1.872.852 kB | **1.829** |
| `q8_0` | 1.766.560 kB | **1.725** |

**Ahorro: 106.292 kB ≈ 103,8 MiB (5,7 % del RSS total).**

Coincide con el cálculo: Qwen2.5-1.5B tiene 28 capas × 2 cabezas KV × 128 dim;
a 8192 tokens, el KV en f16 ocupa ≈235 MB y en `q8_0` ≈117 MB. El ahorro
esperado era ≈118 MB; medido 104 MB. La diferencia se explica por buffers
internos que no escalan con el tipo de KV.

> **Corrección a la expectativa:** el ahorro es de **~104 MB en 8K de contexto**,
> no del 50 % del proceso. Sobre un modelo de 1,5B en CPU, eso es un 5,7 % del
> RSS: útil para subir contexto, no para «liberar memoria» de forma dramática.

## 3. Velocidad de generación (tok/s)

| Repetición | `f16` | `q8_0` |
|---|---:|---:|
| 1 | 26,59 | 21,38 |
| 2 | 18,10 | 21,22 |
| 3 | 24,91 | 22,79 |
| **Media** | **23,2** | **21,8** |
| Rango | 18,1–26,6 | 21,2–22,8 |

**Conclusión honesta: no se detecta diferencia de velocidad con n=3.** Los
rangos se solapan y la varianza de `f16` (18,1–26,6) es mayor que cualquier
diferencia entre brazos. Afirmar «q8_0 es más rápido» o «es más lento» con estos
datos sería inventar. Se necesitarían ≥20 repeticiones por brazo.

## 4. Salida idéntica

Ambos brazos devolvieron el mismo texto para el mismo seed:

```
'Claro, aquí tienes una función en Python que suma '
```

(48 tokens, `temperature=0`). No es una prueba de calidad —para eso haría falta
perplejidad— pero sí de que no hubo corrupción evidente.

## 5. Precisión sobre la perplejidad

El roadmap citaba «perplejidad +0,002–0,05» de una guía de terceros.
**No se midió aquí**: `llama-perplexity` no está instalado en este equipo.
Queda como **no verificado**, no como resultado propio.

## 6. Aviso sobre la métrica de prompt

`prompt_per_second` **no es comparable entre llamadas** de la misma sesión: a
partir de la segunda, el caché de prompt reduce `prompt_n` y la cifra sube o baja
sin relación con el KV. Los valores 172 / 19,9 / 18,3 son artefacto de eso. Solo
la primera llamada de cada servidor es comparable.

## 7. Recomendación

- **Usar `q8_0` cuando falte contexto**, no por velocidad: ahorra ≈104 MB en 8K
  y no muestra degradación evidente.
- **No prometer ganancia de velocidad** con `q8_0` en CPU: no medida.
- Para cerrar el punto: medir perplejidad con `llama-perplexity` (requiere
  instalar el binario) y ≥20 repeticiones para la velocidad.
