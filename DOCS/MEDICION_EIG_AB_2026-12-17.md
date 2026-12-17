# Medición — A/B EIG vs heurística estática (WP3, n=80) — 2026-12-17

**Reglas:** 12, 15, 17, 18, 22. **Requisito:** REQ-054 (categoría 15, nota 78).

## Resultado (comando real)

`cargo test --test active_inference_ab -- --nocapture`:

```
EIG A/B n=80:
  baseline hit=59/80 (0.738) IC95=[0.632,0.821] mean_size=5.00
  treatment hit=47/80 (0.588) IC95=[0.478,0.689] mean_nonessential=0.47
  treatment_nonessential hit=22/80 (0.275) IC95=[0.189,0.381]
  mechanism_active=80/80
test result: ok. 1 passed; 0 failed
```

## Veredicto H1 (pre-registrada)

La predicción `hit@5(tratamiento) >= hit@5(baseline)` fue **FALSADA**:
0,588 < 0,738. El tratamiento EIG actual selecciona muy pocas herramientas
no esenciales (0,47 de media) porque el umbral `eig_threshold=0.3` /
`relevancia>=0.5` descarta las demás; el baseline léxico top-5 elige 5 y
acierta más.

**Decisión:** no se cambia la configuración de inferencia activa ni se sube la
nota de la categoría 15. Se conserva `static_keyword_baseline` y el test como
medición reproducible y mecanismo activo (EIG finito en 80/80). No se ajusta el
umbral sobre la misma muestra (evita sesgo de confirmación, Regla 18).

## Límites

- Prompts sintéticos escritos por el autor; no es tráfico real.
- Evalúa 16 herramientas de `TOOL_LABELS`; no tool calling del LLM (medido
  aparte, n=105).

## Fuentes

Friston et al. 2017 DOI:10.1162/NECO_a_00912; Da Costa et al. 2020
DOI:10.1016/j.jmp.2020.102447; TinyAgent arXiv:2409.00608.
