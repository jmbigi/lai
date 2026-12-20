# Pre-registro de hipótesis more_recovery

- Ciclo del servicio: 1
- Fecha: 2026-12-20T18:30:27.331915+00:00
- Variable única: proporción de datos de recuperación en el dataset del ciclo
- Cambio: `{"max_recovery": 24, "max_new": 16}`
- Predicción: más recuperación de fallos reales mejora guard_style sin bajar guard_id
- Falsación: cand_style < best_style o cand_id < best_id en el guardián
- Fuente: L-2026-145 (diversidad) + fallo real capturado en recovery_flywheel

Se mide en el guardián congelado del servicio con el criterio de aceptación ya establecido; L1/L2 no se usan.
