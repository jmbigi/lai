# Pre-registro de hipótesis more_epochs_w1

- Ciclo del servicio: 15
- Fecha: 2026-12-21T09:32:15.732263+00:00
- Variable única: épocas de entrenamiento
- Cambio: `{"epochs": 4.0}`
- Predicción: una época más con early stopping reduce eval_loss y mejora guard_id
- Falsación: cand_id <= best_id o early stop en la misma época
- Fuente: Hoffmann et al. (arXiv:2203.15556): rendimientos decrecientes

Se mide en el guardián congelado del servicio con el criterio de aceptación ya establecido; L1/L2 no se usan.
