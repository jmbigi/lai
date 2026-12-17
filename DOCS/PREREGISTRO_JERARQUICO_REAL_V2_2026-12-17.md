# Pre-registro — corrida jerárquica real v2 (corrección de arnés, 2026-12-17)

**Reglas:** 12, 15, 17, 18. **Requisito:** REQ-008 / REQ-010 / REQ-011 (categoría 16).
**Estado:** escrito antes de ejecutar la v2.

## 1. Por qué hay v2 (fallo de la v1)

La v1 (`PREREGISTRO_JERARQUICO_REAL_2026-12-17.md`) terminó por timeout a
540 s sin activar la jerarquía. La salida mostró que el registro del arnés
declaraba `max_output_tokens=256` mientras `auto` pedía una respuesta de 1024
tokens: `Routing de SPEC fallo: No hay modelo capaz ... tokens=2304`. Es decir,
**el mecanismo jerárquico no llegó a probarse** por un error de configuración
del arnés, no por el mecanismo. Se documenta la v1 como fallo de arnés y se
repite con la configuración corregida.

## 2. Diseño v2

- Igual que v1: fixture `app.py` (`def value(n): return 0`) + `test_app.py`
  (`value(1) == 100`), tarea
  `"Corrige app.py para que value(1) devuelva 100"`, modelo local
  `qwen2.5-coder:3b`, `--structured-planning --planner deterministic`,
  `--profile atomic`, `--max-iterations 8`, `LAI_AUTO_TEST_TIMEOUT=60`.
- **Cambios de arnés:** `max_output_tokens=1024`, `context_window=8192`
  (suficiente para el presupuesto de respuesta de 1024), timeout 900 s.
- **Mecanismo activo:** salida con `Ejecutando el árbol jerárquico` y
  `PLAN_STATUS:`; sin `se reintenta con el ejecutor secuencial`.
- **Éxito:** exit 0, `test_app.py` verde (`TESTS_OK`), `PLAN_STATUS:` de éxito,
  sin fallback. Se registran tiempo y salida.
- Script: `scripts/hierarchy_real_run.py`.

## 3. Predicción

La corrida completa la ruta jerárquica real con éxito dentro de 900 s. Si falla
(timeout, fallback, tests rojos o PLAN_STATUS no exitoso) se documenta y la nota
16 **no** sube (queda en 75).

## 4. Falsación

Cualquier resultado distinto de éxito completo con mecanismo activo refuta la
predicción.

## 5. Límites

- n=1 con modelo 3B en CPU; evidencia de mecanismo, no tasa de éxito.
- Tarea de un archivo; no mide descomposición semántica de tareas grandes.

## 6. Fuentes

LLMCompiler arXiv:2312.04511; ReCAP arXiv:2510.23822; ROMA arXiv:2602.01848;
`hierarchy.rs`, `subagent_executor.rs`, `aggregation.rs`.
