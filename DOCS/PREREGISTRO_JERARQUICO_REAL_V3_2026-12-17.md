# Pre-registro — corrida jerárquica real v3 (presupuesto correcto, 2026-12-17)

**Reglas:** 12, 15, 17, 18. **Requisito:** REQ-008 / REQ-010 / REQ-011 (categoría 16).
**Estado:** escrito antes de ejecutar la v3.

## 1. Por qué hay v3

- v1 (`max_output_tokens=256`, `context_window=4096`) falló al rutar SPEC:
  `No hay modelo capaz ... tokens=2304`.
- v2 (`max_output_tokens=1024`, `context_window=8192`) se detuvo al comprobar
  en `planner.rs` que la petición de SPEC/PLAN pide
  `estimated_completion_tokens: 2048`; 1024 tampoco cumple
  `max_output_tokens >= estimated_completion_tokens`, por lo que habría caído
  al bucle clásico sin activar la jerarquía. Se detuvo temprano y se documenta
  como fallo de configuración del arnés (mecanismo no probado).

## 2. Diseño v3

- Igual que v1/v2: fixture `app.py` + `test_app.py` (`value(1) == 100`), tarea
  `"Corrige app.py para que value(1) devuelva 100"`, `qwen2.5-coder:3b` local,
  `--structured-planning --planner deterministic --profile atomic
  --max-iterations 8`, `LAI_CONTEXT_WINDOW=8192`, `LAI_AUTO_TEST_TIMEOUT=60`,
  timeout 900 s.
- **Corrección de arnés v3:** `max_output_tokens=2048` (satisface el presupuesto
  de 2048 de SPEC/PLAN); `context_window=8192`.
- **Mecanismo activo:** `Ejecutando el árbol jerárquico` y `PLAN_STATUS:`; sin
  `se reintenta con el ejecutor secuencial`.
- **Éxito:** exit 0, `test_app.py` verde (`TESTS_OK`), `PLAN_STATUS:` de éxito,
  sin fallback, dentro de 900 s.

## 3. Predicción

La corrida completa la ruta jerárquica real con éxito en ≤900 s. Si no, se
documenta y la categoría 16 queda en 75.

## 4. Falsación

Timeout, fallback, tests rojos o `PLAN_STATUS:` no exitoso refutan la
predicción.

## 5. Límites

n=1, modelo 3B en CPU, tarea de un archivo; evidencia de mecanismo, no tasa de
éxito ni tareas multiarchivo.

## 6. Fuentes

LLMCompiler arXiv:2312.04511; ReCAP arXiv:2510.23822; ROMA arXiv:2602.01848;
`planner.rs` (SPEC/PLAN `estimated_completion_tokens=2048`), `hierarchy.rs`.
