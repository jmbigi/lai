# Pre-registro de hipótesis lower_lr

- Ciclo del servicio: 7
- Fecha: 2026-12-20T23:25:13.536572+00:00
- Variable única: tasa de aprendizaje del candidato
- Cambio: `{"lr": "3e-5"}`
- Predicción: una lr menor reduce el sobreajuste al estilo y mejora guard_style
- Falsación: cand_style <= best_style con mismo guard_id
- Fuente: Biderman, LoRA Learns Less and Forgets Less (arXiv:2405.09673)

Se mide en el guardián congelado del servicio con el criterio de aceptación ya establecido; L1/L2 no se usan.
