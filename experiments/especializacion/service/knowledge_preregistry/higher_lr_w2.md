# Pre-registro de hipótesis higher_lr_w2

- Ciclo del servicio: 23
- Fecha: 2026-12-23T03:28:22.077432+00:00
- Variable única: tasa de aprendizaje del candidato
- Cambio: `{"lr": "1e-4"}`
- Predicción: una lr mayor acelera el ajuste y mejora guard_id
- Falsación: cand_id <= best_id o inestabilidad de loss
- Fuente: barrido local; contraste de lower_lr

Se mide en el guardián congelado del servicio con el criterio de aceptación ya establecido; L1/L2 no se usan.
