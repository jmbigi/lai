# Medición — bucle autónomo 20 tareas (WP5) — 2026-12-17

**Reglas:** 12, 15, 17, 18, 22. **Requisito:** REQ-054 (categoría 4, 78→79).

## Implementación y hallazgo real

- Batería `lai_rust/tests/autonomy_loop_battery.rs`: 20 corridas reales de
  `lai auto` contra mock HTTP OpenAI-compatible:
  - 16 resolubles con 1–5 ediciones (4 de 1, 4 de 2, 3 de 3, 3 de 4, 2 de 5);
  - 4 no resolubles con `--max-iterations 4` que deben parar limpias.
- **Bug real encontrado**: `PolicyConfig::max_writes_per_file` por defecto era
  3; las tareas de 4–5 ediciones al mismo archivo quedaban bloqueadas por
  `DuplicateWrite` aunque progresaran. Se elevó el límite por defecto a 10
  (sigue acotado) y se añadió `default_write_limit_permits_five_sequential_edits`.

## Resultado (comando real)

`cargo test --test autonomy_loop_battery -- --ignored --nocapture`:

```
16/16 resolubles en verde; 4/4 no resolubles con parada limpia;
max_requests=10; tiempo=208.7s (< 300s pre-registrado)
test result: ok. 1 passed; 0 failed
```

`cargo test --lib policy::tests`: 10/10 OK.

## Predicción pre-registrada

16/16 aceptación, 4/4 parada limpia dentro de max_iterations, sin cuelgues,
tiempo <300s: **cumple**. Mecanismo activo: las peticiones al mock son ≥ el
número de ediciones y ≤ 2·d+2 por tarea.

## Límites y decisión de nota

- Modelo guionizado: mide el arnés y el control de parada, no la calidad de un
  LLM real. Por el techo honesto, la nota sube 78→79 y no cruza a ≥80 sin una
  campaña con modelo local real (no disponible en este entorno).
- Fixtures pytest pequeños; no cubre shell ni proyectos grandes.

## Fuentes

SWE-bench arXiv:2310.06770; METR time horizon arXiv:2503.14499; ProD
arXiv:2610.19439.
