# S6 — reparación en repositorios reales (categoría 14)

Siguiente ciclo tras S4/S5a: los especialistas sintéticos aprendieron formato,
pero no la semántica real. S6 entrena con **código real + tests ejecutables**.

## Plan

1. **S6.1 Datos:** repos/módulos Python locales con tests; inyección AST de
   bugs; solo tareas donde el test falla y la referencia pasa; split por
   módulo/repositorio.
2. **S6.2 Rejection sampling:** profesor local `qwen2.5-coder:7b` propone
   parches; se aplican y ejecutan tests; solo trayectorias verdes entran.
3. **S6.3 Entrenamiento:** Qwen2.5-Coder-3B (o fallback Qwen2.5-3B), QLoRA
   NF4 r16/α32, 2 épocas, contexto 1024, batch 1, seed 42.
4. **S6.4 Evaluación:** held-out real; después SWE real n=30 con baseline
   pareado, McNemar y oráculo íntegro.
5. **S6.5 Iteración:** máx. 3 ciclos; cada fallo se documenta y se cambia una
   variable; no se ajusta sobre el test.

## Criterio

- Componente: Δ≥10 pp y McNemar p<0,05 en 60 held-out.
- Categoría 14: solo sube con SWE real n=30, Δ≥10 pp, p<0,05 y oráculo íntegro.
- Un éxito sintético no cambia la nota.

## Pre-registro

`DOCS/PREREGISTRO_SWE_S6_2026-12-23.md`; plan completo en
`DOCS/PLAN_ENTRENAMIENTO_SWE_2026-12-23.md`.

Assisted-by: DeepSeek V4.1 Flash (opencode)
