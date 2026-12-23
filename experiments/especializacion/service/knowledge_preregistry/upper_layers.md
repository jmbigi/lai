# Pre-registro de hipótesis upper_layers

- Ciclo del servicio: 21
- Fecha: 2026-12-23T01:19:04.833331+00:00
- Variable única: capas transformer que reciben LoRA
- Cambio: `{"layers_to_transform": "16-23"}`
- Predicción: aplicar LoRA solo a las capas superiores reduce el sobreajuste al estilo y mantiene guard_id
- Falsación: cand_id < best_id o cand_style <= best_style
- Fuente: Hu et al., LoRA (arXiv:2106.09685); ablación local de capas (Regla 30)

Se mide en el guardián congelado del servicio con el criterio de aceptación ya establecido; L1/L2 no se usan.
