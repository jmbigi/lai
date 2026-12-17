# Pendientes — 2026-12-17

**Fuente:** verificado contra el código y los checks ejecutados en la sesión.
**Estado global:** integración main→windows completada; checks y tests verdes.

Leyenda: ❌ pendiente · ⚠️ parcial · 🔶 decisión del operador · ✅ hecho.

---

## 1. Hecho en esta sesión

| # | Elemento | Evidencia |
|---|---|---|
| H1 | Integración `origin/main` + `origin/master` en `windows` | merge limpio salvo `DOCS/README.md`; `DOCS/CAMBIOS_2026-12-17_INTEGRACION_WINDOWS.md` |
| H2 | Shell Windows con `raw_arg` (4 módulos) | `tools::shell_command`; test `scoped_test_command_reports_failure` |
| H3 | Evaluador offline localizador + tests 8/8 | `scripts/evaluate_localizer.py`, `tests/test_evaluate_localizer.py` |
| H4 | Prior de ruta H2 (tests 0.5) pre-registrado y medido n=5 PRELIMINAR | MRR 0,367→0,507; hit@5 0,6→0,8 |
| H5 | Cap determinista `max_files` en localizador | test `file_cap_is_deterministic_by_sorted_name` |
| H6 | REQ-055, estado, pendientes, medición, lecciones, arquitectura, changelog | este archivo y docs enlazados |
| H7 | Arneses Python portables en Windows (`resolve_bash`, `lai.exe`, stubs `.cmd`) | 6 tests que fallaban ahora pasan; pytest 168 passed |

## 2. Pendientes activos

| # | Pendiente | Estado | Qué falta exactamente |
|---|---|---|---|
| P1 | Campaña SWE e2e con localizador BM25 | ❌ | Pre-registro y corrida `run_eval.py`/`evaluate.py` con y sin `LAI_LOCALIZE` sobre imágenes listas; registrar en `swebench/data/registry.jsonl` (Regla 13) con IC Wilson y `PRELIMINAR` si n<30 |
| P2 | Evaluación offline con n≥30 | ⚠️ | Solo 5 imágenes ready locales; extraer repos de más instancias (más imágenes) y repetir `scripts/evaluate_localizer.py` |
| P3 | Campaña controlada de memoria en `auto` | ⚠️ | Recuperación testeada; falta A/B con/sin memoria y medir éxito/tokens |
| P4 | Validación e2e de planificación jerárquica | ⚠️ | Unitarias pasan; smoke CPU agotó timeout y cayó a fallback |
| P5 | Verificadores formales restantes | ⚠️ | Dafny/TLC/Z3/cvc5 OK; α,β-CROWN, Marabou y ERAN ausentes |
| P6 | Streaming real en `auto`/ACP y cobertura `LlmCall` en streaming | ❌ | El camino de streaming de `auto` cae a no-streaming; `chat_with_native_tools_stream` no emite telemetría |
| P7 | Exportación OTLP de `gen_ai.*` | ❌ | `otel.rs` no tiene exporter; feature-gated |
| P8 | Calidad SWE (cuello semántico) | ❌ | Medir técnicas con modelo local (Agentless/AutoCodeRover/RepoGraph) y registrar campaña |
| P9 | Especialistas locales | ❌ | Adaptador actual sin ganancia heldout (0/36 vs 0/36) |
| P10 | Commit y push de la rama `windows` | ✅/pendiente de ejecución | Se ejecuta al cerrar esta sesión |

## 3. Orden recomendado

1. Repetir `scripts/evaluate_localizer.py` con más repos/imágenes hasta n≥30 si
   hay cómputo; registrar como PRELIMINAR mientras n<30.
2. A/B de localizador en `auto` con `LAI_LOCALIZE=1` vs `0` (mismo modelo y
   tareas) antes de declarar mejora de tasa.
3. Atacar P6 (streaming/telemetría) como mejora de observabilidad.
4. P3/P4 con presupuesto acotado; P8/P9 dependen de cómputo/datos reales.
