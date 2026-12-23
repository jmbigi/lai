# Pre-registro de hipótesis attn_only_w3

- Ciclo del servicio: 26
- Fecha: 2026-12-23T06:52:11.498553+00:00
- Variable única: módulos lineales que reciben LoRA
- Cambio: `{"target_modules": "q_proj,k_proj,v_proj,o_proj"}`
- Predicción: limitar LoRA a atención reduce el sobreajuste y mantiene guard_id con menos parámetros
- Falsación: cand_id < best_id o cand_style < best_style
- Fuente: Hu et al., LoRA (arXiv:2106.09685) §7: adaptar más módulos ayuda; contraste local

Se mide en el guardián congelado del servicio con el criterio de aceptación ya establecido; L1/L2 no se usan.
