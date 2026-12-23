# Pre-registro de hipótesis attn_only

- Ciclo del servicio: 22
- Fecha: 2026-12-23T02:14:13.237504+00:00
- Variable única: módulos lineales que reciben LoRA
- Cambio: `{"target_modules": "q_proj,k_proj,v_proj,o_proj"}`
- Predicción: limitar LoRA a atención reduce el sobreajuste y mantiene guard_id con menos parámetros
- Falsación: cand_id < best_id o cand_style < best_style
- Fuente: Hu et al., LoRA (arXiv:2106.09685) §7: adaptar más módulos ayuda; contraste local

Se mide en el guardián congelado del servicio con el criterio de aceptación ya establecido; L1/L2 no se usan.
