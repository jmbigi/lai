---
id: REQ-050
titulo: Métricas y validación de entrenamiento
estado: Implementado
prioridad: P1
version: 1.0
fecha_creacion: 2026-12-09
responsable: Operador de lai
---

# REQ-050 — Métricas y validación de entrenamiento

## Contexto

`lai_rust/src/training_metrics.rs` cita `REQ-050` desde su cabecera, pero no
existía ningún fichero de requisito con ese identificador: la trazabilidad
estaba rota en un solo sentido (código → requisito inexistente). Este documento
cierra ese hueco; no introduce código nuevo.

Además, REQ-013 (especialistas) y REQ-017 (pipeline CLI) producen adaptadores,
pero sin un registro homogéneo de pérdida por época, memoria, convergencia y
sobreajuste no se puede comparar una corrida con otra ni auditar una regresión.

## Requisito

lai debe registrar las métricas de cada entrenamiento (pérdida de entrenamiento
y validación por época, tasa de aprendizaje, tiempo, memoria), detectar
convergencia y sobreajuste, comparar corridas entre sí y validar el resultado
contra umbrales o contra una línea base.

## Criterios de aceptación

- [x] `TrainingMetrics` acumula pérdida de entrenamiento/validación, LR, tiempo
      y memoria por época (`record_epoch`) y cierra la corrida (`finalize`).
- [x] `has_converged(patience, min_delta)` e `is_overfitting(window, min_delta)`
      implementan las dos comprobaciones con parámetros explícitos.
- [x] `TrainingComparator::compare` y `find_best` comparan corridas;
      `generate_report` produce un informe legible.
- [x] `TrainingValidator` valida contra umbrales y contra línea base.
- [x] `TrainingResultStore` persiste y recupera corridas por `run_id`
      (`save`, `load`, `list_runs`, `compare_runs`).
- [x] Tests en el propio módulo que pueden fallar (no vacíos, Regla 15).
- [ ] Declarar en la documentación que estas métricas son del entrenador y **no**
      sustituyen a la auditoría de olvido (REQ-048).

## Trazabilidad

- `lai_rust/src/training_metrics.rs` — `TrainingMetrics`, `TrainingTracker`,
  `TrainingComparator`, `TrainingValidator`, `TrainingResultStore` (REQ-050).
- `lai_rust/src/training.rs` — configuración y resultado del entrenador
  (REQ-015).
- `lai_rust/src/specialist.rs` — pipeline que consume las métricas (REQ-013).

## Evidencia

| Fecha | Comando | Resultado |
|---|---|---|
| 2026-12-09 | `wc -l lai_rust/src/training_metrics.rs` | 559 líneas; 4 `#[test]` en el módulo |
| 2026-12-09 | `grep -rn "REQ-050" lai_rust/src` | `training_metrics.rs:6` (única referencia) |

## Notas

- El identificador 050 estaba libre en `.docs/requirements/` pero ya se usaba en
  el código; por eso el protocolo QLoRA de 4–8 GB se renumera a **REQ-053**.
- Las métricas de entrenamiento miden la curva de aprendizaje; **no** detectan
  olvido catastrófico. Para eso está REQ-048, con un conjunto de control
  independiente.
