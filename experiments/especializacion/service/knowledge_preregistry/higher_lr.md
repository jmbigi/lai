# Pre-registro de hipótesis higher_lr

- Ciclo del servicio: 8
- Fecha: 2026-12-21T00:07:20.174812+00:00
- Variable única: tasa de aprendizaje del candidato
- Cambio: `{"lr": "8e-5"}`
- Predicción: una lr mayor acelera el ajuste y mejora guard_id
- Falsación: cand_id <= best_id o inestabilidad de loss
- Fuente: barrido local; contraste de lower_lr

Se mide en el guardián congelado del servicio con el criterio de aceptación ya establecido; L1/L2 no se usan.
