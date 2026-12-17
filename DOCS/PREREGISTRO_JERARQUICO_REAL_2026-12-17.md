# Pre-registro — corrida jerárquica real con modelo local (2026-12-17)

**Reglas:** 12, 15, 17, 18. **Requisito:** REQ-008 / REQ-010 / REQ-011 (categoría 16, nota 75).
**Estado:** escrito antes de ejecutar la corrida.

## 1. Pregunta

¿Completa `lai auto --structured-planning --planner deterministic` la ruta
jerárquica real (subagentes por hoja, sin fallback al plan secuencial) con un
modelo local real y tests verdes?

## 2. Diseño

- n=1 corrida (prueba de mecanismo real; condición del tablero: "corrida real
  con modelo rápido y registrar n/tiempo").
- Modelo local Ollama: `qwen2.5-coder:3b` (CPU), `LAI_CONTEXT_WINDOW=4096`,
  `max_output_tokens=256`, `--profile atomic`, `--max-iterations 8`.
- Fixture temporal `app.py` (`def value(n): return 0`) + `test_app.py` que
  exige `value(1) == 100`; tarea:
  `"Corrige app.py para que value(1) devuelva 100"`.
- Flags: `--structured-planning --planner deterministic`.
- **Mecanismo activo:** la salida contiene
  `Ejecutando el árbol jerárquico` y `PLAN_STATUS:`; ausencia de
  `se reintenta con el ejecutor secuencial` (fallback).
- **Éxito:** exit 0, `test_app.py` pasa (`TESTS_OK`), `PLAN_STATUS:` de éxito y
  sin fallback. Se registran peticiones/tiempo/salida.
- Script: `scripts/hierarchy_real_run.py`.

## 3. Predicción

La corrida completa la ruta jerárquica real con éxito (tests verdes, sin
fallback) dentro de 600 s. Si falla o agota timeout, se documenta y la nota 16
no sube.

## 4. Falsación

Cualquier resultado distinto (timeout, fallback, tests rojos, PLAN_STATUS no
exitoso) refuta la predicción y no cambia el tablero.

## 5. Límites

- n=1 con modelo 3B en CPU; evidencia de mecanismo, no tasa de éxito.
- Tarea de un archivo; no mide descomposición semántica de tareas grandes ni
  modelos mayores.

## 6. Fuentes

LLMCompiler arXiv:2312.04511; ReCAP arXiv:2510.23822; ROMA arXiv:2602.01848;
`hierarchy.rs`, `subagent_executor.rs`, `aggregation.rs`.
