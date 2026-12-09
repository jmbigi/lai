# Pre-registro: ¿se puede entrenar sin olvidar? (2026-12-09)

**Regla 18:** la predicción y el criterio de falsación se escriben **antes** de
medir. Este documento no se edita después de la corrida; el resultado va a
`DOCS/MEDICION_OLVIDO_LR_BAJO_2026-12-09.md`.

## Contexto medido

El 2026-12-09 se entrenó `qwen2.5:1.5b` (F16) con `llama-finetune`:

| Parámetro | Valor de la corrida 1 |
|---|---|
| Datos | 20 ejemplos (`experiments/especializacion/data/train.jsonl`) |
| Épocas | 1 |
| Optimizador | SGD |
| LR | 2e-4 |
| Rango | 8 |
| Resultado | **−10,00 pp** en el control de 200 ítems, McNemar p=0,0008 |
| Control nulo | −1,00 pp (p=0,84) |
| Veredicto | RECHAZADO |

Detalle en `DOCS/MEDICION_OLVIDO_ADAPTADOR_2026-12-09.md`.

## Hipótesis

**H1:** el daño no viene de entrenar, sino de la **magnitud del paso**. Con
`lr = 1e-5` (20× menor) y el mismo dataset, la pérdida en el control será ≤ 5 pp.

**Predicción operativa:** el veredicto de `lai forgetting-audit` será
`DESPLEGABLE` con umbral efectivo ≤ 5 pp, o `RECHAZADO` con pérdida < 10 pp
(es decir, mejora clara frente a la corrida 1 pero sin pasar aún el umbral).

## Criterio de falsación

- **H1 se rechaza** si la pérdida es **≥ 5 pp**. En ese caso, reducir el LR 20×
  no basta y el problema está en el dataset, el rango o el alcance del
  fine-tune, no en el paso.
- **H1 se confirma** si la pérdida es **≤ 5 pp**.
- **H1 queda inconcluyente** si la corrida falla (OOM, error del entrenador) o si
  el control nulo de este experimento resulta > 5 pp.

## Protocolo (fijado antes de ejecutar)

| Elemento | Valor |
|---|---|
| Modelo base | mismo blob `qwen2.5:1.5b` de-cuantizado a F16 |
| Datos | **los mismos** `train.jsonl` (no se cambia nada más) |
| Épocas | 1 |
| LR | **1e-5** (única variable que cambia) |
| Rango / alpha | 8 / 16 |
| Contexto | 256 (`-c -b -ub`) |
| Auditoría | `lai forgetting-audit` sobre `control-3200.jsonl`, `--limit 200` |
| Control nulo | mismo modelo base en los dos papeles, 200 ítems, **medido en este experimento** |
| Umbral | `max(1 pp, |delta del control nulo|)` |

Con n=200 el MDE es ≈9,9 pp, así que este experimento **solo** puede detectar
olvido severo. Se declara de antemano: no probará ausencia de olvido de 2–3 pp.

## Qué NO se cambia (para que sea una sola variable)

- No se toca el dataset, ni las épocas, ni el rango, ni el contexto.
- No se cambia el conjunto de control ni su submuestra de 200 ítems.
- No se reutiliza el control nulo de la corrida anterior: se vuelve a medir.
