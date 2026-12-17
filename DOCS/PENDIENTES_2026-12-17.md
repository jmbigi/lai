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
| H8 | Reglas 23 y 24 de gobernanza añadidas ahora (numeración 1–24; checklist, verificador y resumen) | `DOCUMENTACION_REGLAS.md`, `DOCS/CAMBIOS_2026-12-17_REGLAS_23_24.md`, `check_metarules.py` 125 OK |
| H9 | Routing real n=30 por clase (0.5b vs 3b): H1 y H2 refutadas; nota 12 sin cambio (65) | `DOCS/MEDICION_ROUTING_REAL_2026-12-17.md` |
| H10 | Piloto A/B memoria `auto` (0.5b/1.5b): mecanismo activo, bloqueado por `replace_lines` sin `path`; nota 11 sin cambio (65) | `DOCS/MEDICION_MEMORIA_AUTO_PILOTO_2026-12-17.md` |
| H11 | Corrida jerárquica real 3b: árbol 10 nodos/5 hojas activado, sin completar en 285,86 s; nota 16 sin cambio (75) | `DOCS/MEDICION_JERARQUICO_REAL_2026-12-17.md` |
| H12 | OTLP/HTTP JSON de `gen_ai.*` (feature `otel`) y streaming SSE real en `auto --streaming` con `LlmCall`; observabilidad 80→84 | `tests/otlp_export.rs`, `tests/streaming_telemetry.rs`, `tests/streaming_auto_test.rs`, `DOCS/CAMBIOS_2026-12-17_OTLP_STREAMING.md` |
| H13 | Routing H3 (1.5b vs 3b extracción disjunta n=30): paridad 30/30, latencia 0,554× > 0,5× umbral; refutada; nota 12 sin cambio (65) | `DOCS/PREREGISTRO_ROUTING_H3_2026-12-17.md`, `DOCS/MEDICION_ROUTING_REAL_2026-12-17.md` |
| H14 | Routing H4 (muestra nueva n=30, umbral 0,65×): 29/30 vs 30/30 y 0,433× latencia confirmada; compuerta `min_measured_success_rate` implementada; nota 12 65→70 | `DOCS/PREREGISTRO_ROUTING_H4_2026-12-17.md`, `routing.rs`, `commands.rs`, `DOCS/CAMBIOS_2026-12-17_ROUTING_CALIDAD_MEDIDA.md` |
| H15 | Regla 25 (fuentes globales) y catálogo verificado; sin cambio de notas | `DOCUMENTACION_REGLAS.md`, `DOCS/FUENTES_GLOBALES_2026-12-17.md`, `DOCS/CAMBIOS_2026-12-17_FUENTES_GLOBALES_REGLA25.md` |
| H16 | Reparación de argumentos de tools, guía de Args y comillas Windows `cmd /S /C`; A/B memoria v2 n=30 ON 30/30 vs OFF 0/30; categoría 11 65→75 | `DOCS/CAMBIOS_2026-12-17_TOOLCALL_WINDOWS.md`, `DOCS/MEDICION_MEMORIA_AUTO_V2_2026-12-17.md`, `scripts/memory_auto_ab.py` |

## 2. Pendientes activos

| # | Pendiente | Estado | Qué falta exactamente |
|---|---|---|---|
| P1 | Campaña SWE e2e con localizador BM25 | ❌ | Pre-registro y corrida `run_eval.py`/`evaluate.py` con y sin `LAI_LOCALIZE` sobre imágenes listas; registrar en `swebench/data/registry.jsonl` (Regla 13) con IC Wilson y `PRELIMINAR` si n<30 |
| P2 | Evaluación offline con n≥30 | ⚠️ | Solo 5 imágenes ready locales; extraer repos de más instancias (más imágenes) y repetir `scripts/evaluate_localizer.py` |
| P3 | Campaña controlada de memoria en `auto` | ✅ v2 n=30 | A/B v2 con `answer.txt`, 0.5b, temp 0, max_iter 2: ON 30/30 vs OFF 0/30, McNemar p=1,86e-9; categoría 11 65→75. Pendiente: multiarchivo/modelo mayor y memoria semántica compleja |
| P4 | Validación e2e de planificación jerárquica | ⚠️ | v3 real 3b activó SPEC/PLAN y árbol 10 nodos/5 hojas; detenida a 285,86 s sin completar (CPU ~40 s/iteración; placeholder); falta corrida real exitosa con GPU/modelo mayor o tarea reducida |
| P5 | Verificadores formales restantes | ⚠️ | Dafny/TLC/Z3/cvc5 OK; α,β-CROWN, Marabou y ERAN ausentes |
| P6 | Streaming real en `auto`/ACP y cobertura `LlmCall` en streaming | ⚠️ | `auto --streaming` usa SSE real con `LlmCall` y tests e2e; falta streaming SSE en ACP |
| P7 | Exportación OTLP de `gen_ai.*` | ✅ | `otel.rs` con `SpanExporter` OTLP/HTTP JSON (`--features otel`), span `chat <modelo>` con `gen_ai.*`, `OTEL_EXPORTER_OTLP_ENDPOINT`; test contra colector mock |
| P8 | Calidad SWE (cuello semántico) | ❌ | Medir técnicas con modelo local (Agentless/AutoCodeRover/RepoGraph) y registrar campaña |
| P9 | Especialistas locales | ❌ | Adaptador actual sin ganancia heldout (0/36 vs 0/36) |
| P10 | Commit y push de la rama `windows` | ✅/pendiente de ejecución | Se ejecuta al cerrar esta sesión |

## 3. Orden recomendado

1. A/B de localizador en `auto` con `LAI_LOCALIZE=1` vs `0` (mismo modelo y
   tareas) antes de declarar mejora de tasa; requiere endpoint local.
2. Atacar P6 (streaming/telemetría) como mejora de observabilidad.
3. Campañas con modelo local real (9, 11 A/B, 12, 16, 13, 14) cuando exista
   endpoint Ollama/llama.cpp; los harnesses y pre-registros quedan listos.
4. P8/P9 dependen de cómputo/datos reales.

## 4. Ronda de mejora de calificaciones (2026-12-17)

| # | Elemento | Evidencia |
|---|---|---|
| C1 | WP1 lint de requisitos (cat. 2: 75→80) | n=32: recall 16/16, FP 0/16; `MEDICION_REQUISITOS_AMBIGUEDAD_2026-12-17.md` |
| C2 | WP2 multiarchivo + rollback (cat. 6: 78→80) | n=30: 30/30 en 15,17 s; `MEDICION_MULTIARCHIVO_ROLLBACK_2026-12-17.md` |
| C3 | WP3 A/B EIG (cat. 15: sin cambio) | H1 falsada: 47/80 vs 59/80; `MEDICION_EIG_AB_2026-12-17.md` |
| C4 | WP4 localizador n=30 (cat. 1: 78→80) | hit@5 0,733, MRR 0,433, complete 30/30; `MEDICION_LOCALIZADOR_N30_2026-12-17.md` |
| C5 | WP5 bucle autónomo (cat. 4: 78→79) + fix `max_writes_per_file` 3→10 | n=20: 16/16 y 4/4, 208,7 s; `MEDICION_BUCLE_AUTONOMO_2026-12-17.md` |
| C6 | WP6 memoria (cat. 11: 60→65) + fix SQL | Recall@3 0/32→32/32, MRR 1,000; `MEDICION_MEMORIA_RETRIEVAL_2026-12-17.md` |
| C7 | WP7 jerárquico e2e (cat. 16: 70→75) | n=10 sin fallback; hoja fallida sin falso éxito; `MEDICION_JERARQUICO_E2E_2026-12-17.md` |
| C8 | Fase B bloqueada (sin modelo local) | gate en `METODOLOGIA_INVESTIGACION_AGENTES_2026-12-17.md` |
| C9 | P2 offline n≥30 completado (30 snapshots) | `scripts/fetch_localizer_corpus.py`; `MEDICION_LOCALIZADOR_N30_2026-12-17.md` |
| C10 | P4 jerárquico: e2e guionizado OK; falta corrida real | `MEDICION_JERARQUICO_E2E_2026-12-17.md` (75, no 80) |
| C11 | WP7b A/B plano vs jerárquico n=30 (cat. 3: 70→75) | `MEDICION_PLANIFICACION_AB_2026-12-17.md`: 30/30 ambos; 60 vs 240 peticiones |
| C12 | H2 EIG top-5 utilidad holdout n=80 (cat. 15: 78→80) | `MEDICION_EIG_H2_2026-12-17.md`: 75/80 vs 73/80; tamaño 8,43 vs 8,75 |
| C13 | Fase B real: Ollama local iniciado, smoke 1.5b lento/fallido | `METODOLOGIA §2`; sin campaña n≥30 real; notas de 9/11/12/13/14/16-real sin cambio |
