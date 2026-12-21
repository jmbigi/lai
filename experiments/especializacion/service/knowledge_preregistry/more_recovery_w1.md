# Pre-registro de hipótesis more_recovery_w1

- Ciclo del servicio: 12
- Fecha: 2026-12-21T05:13:29.319642+00:00
- Variable única: proporción de datos de recuperación en el dataset del ciclo
- Cambio: `{"max_recovery": 32, "max_new": 8}`
- Predicción: más recuperación de fallos reales mejora guard_style sin bajar guard_id
- Falsación: cand_style < best_style o cand_id < best_id en el guardián
- Fuente: L-2026-145 (diversidad) + fallo real capturado en recovery_flywheel

Se mide en el guardián congelado del servicio con el criterio de aceptación ya establecido; L1/L2 no se usan.
