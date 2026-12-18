# Medición — DAG plano vs jerárquico n=30 (WP7b) — 2026-12-17

**Reglas:** 12, 15, 17, 18, 22. **Requisito:** REQ-008 / REQ-054 (categoría 3, 70→75).

## Protocolo

`lai_rust/tests/planning_ab_battery.rs`, n=30 tareas de un archivo con valores
objetivo distintos, `--max-iterations 8` fijo, modelo guionizado en ambos
brazos: `lai auto` plano vs `lai auto --structured-planning --planner
deterministic`. Mock HTTP dinámico con registro temporal
`LAI_MODEL_REGISTRY`.

## Resultado (comando real)

`cargo test --test planning_ab_battery -- --ignored --nocapture`:

```
planificación n=30:
  plano 30/30 (requests=60, 3531.3 ms/tarea)
  jerárquico 30/30 (requests=240, 3141.1 ms/tarea)
  total 206.8 s
test result: ok. 1 passed; 0 failed
```

- Mecanismo activo: el brazo jerárquico muestra `Ejecutando el árbol
  jerárquico` + `Plan estructurado completado`; 0/30 fallbacks al ejecutor
  plano; 0 falsos éxitos (tests verdes verificados en ambos brazos).
- El jerárquico consume 4× más peticiones LLM (hojas de análisis/verificación)
  con el mismo éxito en tareas de un archivo; el tiempo por tarea es similar.

## Predicción pre-registrada

30/30 en ambos brazos; jerárquico con ≥ peticiones que plano; sin fallback ni
falsos éxitos: **cumple**. Nota 70→75 (techo guionizado; no cruza a ≥80 sin
desempeño medido con modelo real).

## Límites

- Modelo guionizado y tareas de un archivo: mide el arnés de planificación, no
  descomposición semántica con LLM real.
- El smoke real con `qwen2.5-coder:1.5b` fue lento y falló una tarea simple
  (ver metodología §2); no se usó como evidencia de calidad.

## Fuentes

ReCAP arXiv:2510.23822; LLMCompiler arXiv:2312.04511; ROMA arXiv:2602.01848;
SWE-bench arXiv:2310.06770.
