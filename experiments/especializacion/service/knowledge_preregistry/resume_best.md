# Pre-registro de hipótesis resume_best

- Ciclo del servicio: 16
- Fecha: 2026-12-21T11:46:50.404802+00:00
- Variable única: inicialización: continuar desde el mejor adaptador vs partir del base
- Cambio: `{"resume_best": true}`
- Predicción: continuar desde el mejor adaptador conserva lo aprendido y mejora id/family_b con menos épocas
- Falsación: cand_id < best_id o cand_family_b < best_family_b
- Fuente: entrenamiento incremental (continual learning, L-2026-148; Kirkpatrick PNAS 2017)

Se mide en el guardián congelado del servicio con el criterio de aceptación ya establecido; L1/L2 no se usan.
