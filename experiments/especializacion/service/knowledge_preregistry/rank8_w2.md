# Pre-registro de hipótesis rank8_w2

- Ciclo del servicio: 19
- Fecha: 2026-12-21T19:15:18.555536+00:00
- Variable única: rango LoRA
- Cambio: `{"rank": 8, "lr": "3e-5"}`
- Predicción: menos rango reduce sobreajuste y mantiene guard_id
- Falsación: cand_id < best_id
- Fuente: Hu et al., LoRA (arXiv:2106.09685); ablación de rango

Se mide en el guardián congelado del servicio con el criterio de aceptación ya establecido; L1/L2 no se usan.
