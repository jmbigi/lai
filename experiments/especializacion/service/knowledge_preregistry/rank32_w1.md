# Pre-registro de hipótesis rank32_w1

- Ciclo del servicio: 17
- Fecha: 2026-12-21T13:20:48.527818+00:00
- Variable única: rango LoRA
- Cambio: `{"rank": 32, "lr": "4e-5"}`
- Predicción: más rango captura mejor la recuperación y mejora guard_style
- Falsación: cand_style <= best_style sin ganancia en guard_id
- Fuente: Hu et al., LoRA (arXiv:2106.09685)

Se mide en el guardián congelado del servicio con el criterio de aceptación ya establecido; L1/L2 no se usan.
