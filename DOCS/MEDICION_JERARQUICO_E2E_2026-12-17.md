# Medición — e2e jerárquico guionizado n=10 (WP7) — 2026-12-17

**Reglas:** 12, 15, 17, 18, 22. **Requisito:** REQ-009/010 / REQ-054 (categoría 16, 70→75).

## Implementación

- Batería `lai_rust/tests/hierarchy_e2e_battery.rs`: 10 corridas de
  `lai auto --structured-planning --planner deterministic` contra mock HTTP
  dinámico, con registro temporal `LAI_MODEL_REGISTRY` apuntando al mock
  (evita que el router cargue qwen3:8b de `lai_models.json`).
- Verifica que la salida contiene `Ejecutando el árbol jerárquico` y
  `Plan estructurado completado`, que NO aparece el fallback
  `se reintenta con el ejecutor secuencial`, y que el test del proyecto pasa.
- Caso de hoja fallida: `execute_tree` con una hoja CodeEdit y un mock que
  siempre responde prosa; tras los nudges la hoja falla, el resultado es
  `success=false`, `failed_step=Some("step-1")` y el archivo queda intacto.

## Resultado (comando real)

`cargo test --test hierarchy_e2e_battery -- --ignored --nocapture`:

```
jerárquico n=10: 10/10 completados sin fallback;
hoja fallida: success=false failed_step=Some("step-1");
requests=83; tiempo=30.9s
test result: ok. 1 passed; 0 failed
```

## Predicción pre-registrada

10/10 ruta jerárquica real con tests verdes, 0/10 fallback silencioso, 1 caso
de hoja fallida sin éxito falso ni corrupción: **cumple**.

## Límites y decisión de nota

- Modelo guionizado; no mide calidad de un LLM real ni descomposición
  semántica de tareas largas. Por el techo honesto, la nota sube 70→75 y no
  cruza a ≥80 sin corrida real con modelo local (no disponible).
- Fixtures pequeños (1 archivo); no cubre presupuestos de nodos complejos.

## Fuentes

ReCAP arXiv:2510.23822; LLMCompiler arXiv:2312.04511; ROMA arXiv:2602.01848.
