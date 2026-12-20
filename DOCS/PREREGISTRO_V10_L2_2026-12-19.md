# Pre-registro L2 + decisión combinada v10 (2026-12-19)

**Regla 18.** **Reglas:** 12, 15, 18, 21, 22, 24, 26, 27, 28. **Categoría 13.**
**Estado:** escrito **antes** de medir L2. L1 ya está medido y se declara.

---

## 1. Por qué L2

L1 (96 tareas, 32 familias, 5 estilos no vistos) dio con v10 (semilla 42):

```
base 3/96 vs v10 9/96; McNemar p=0,1094 (base_only=2, adapted_only=8); +6,2 pp
```

No alcanza α=0,05. La fórmula de Connor (1987) para Δ=6 pp y q≈10 % pide
**~215 pares**; L1 sola no tiene potencia. L2 añade **96 pares nuevos con
familias distintas** (`CANARY2`, 32 operaciones disjuntas de las 50 del flywheel
y de las 32 de `CANARY`) y **5 estilos de enunciado nuevos** (distintos de los 8
del entrenamiento y de los 5 de L1).

Validez L2: `validate_agentic_ab_tasks.py --l2` → 96/96 referencia y 96/96
fallan sin solución. SHA-256 `b4dd7ceb…`.

## 2. Análisis confirmatorio (congelado)

- **Unidad primaria confirmatoria:** L1 + L2 combinadas = **192 tareas de 64
  familias**, todas con estilo no visto y familia no vista. McNemar exacto
  pareado sobre el total de pares discordantes (las tareas son distintas, por lo
  que los pares son independientes entre sí).
- **Secundarios:** L2 sola; L1 sola; bootstrap agrupado por familia; éxito por
  familia; semillas 43 y 44 en L1 (replicación).
- **No se cambia** el protocolo (`atomic`, 4 iteraciones, ctx 8192, temp 0,2,
  `--preflight 4`, timeout 180 s, brazos `:18080` y `:18082`).

## 3. Regla de decisión (congelada)

| Condición en el análisis confirmatorio (L1+L2) | Nota 13 |
|---|---|
| McNemar p<0,05 **y** Δ≥10 pp | 60 |
| McNemar p<0,05 **y** 5 pp≤Δ<10 pp **y** éxitos en ≥4 familias | **55** |
| McNemar p<0,05 pero Δ<5 pp | 50 (se documenta) |
| McNemar p≥0,05 | 50 (se publica el IC y el resultado) |

Razones: 60 exige magnitud práctica grande; 55 exige efecto significativo y
repartido entre familias, no un patrón único; por debajo, 50.

## 4. Límites

- Benchmark sintético de operaciones simples; no es SWE.
- 64 familias ⇒ bootstrap aproximado.
- Semilla 42 es la principal; 43/44 son replicación con el mismo dataset.
- Sin comparación de tamaños de modelo (0,5B vs 1,5B/3B): no se declara techo.
- La latencia solo se reporta si la GPU/CPU no está contaminada por otro proceso;
  si lo está, se marca **no comparable** (ocurrió dos veces: base caído y Ollama
  7B cargado).

## 5. Referencias

Connor (1987) Biometrics 43:207-211; COGS (DOI 10.18653/v1/2020.emnlp-main.731);
LoRA (arXiv:2106.09685). Cifras externas = contexto.

---

Assisted-by: DeepSeek V4.1 Flash (refuseless) — agente; revisión humana pendiente.

## 6. Addendum (2026-12-19, tras lanzar L2 y antes de ver su resultado)

Al revisar `scripts/paired_power.py` se encontró un **bug real**: `reject_threshold`
devolvía el **menor** k en vez del **mayor**, con lo que `power_at` exigía que casi
todas las discordancias fueran a favor. Corregido (con tests de regresión). Con la
versión corregida:

- `n_required(Δ=6 pp, q=10,4 %) = 167 pares` (antes el script habría dicho «no
  alcanzable»; Connor aproxima 216).
- `MDE(n=192 pares, q=10,4 %) = 6,25 pp`.
- `n_required(Δ=10 pp, q=12,5 %) = 51 pares` (no cambia: ese número publicado era
  correcto).

Por tanto el análisis confirmatorio de 192 pares (L1+L2) tiene potencia ~80 % para
el efecto observado (~6 pp). No se cambia ninguna regla de decisión; solo se
documenta el número de potencia correcto.
