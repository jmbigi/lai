# Pendientes — 2026-12-15

**Fuente:** verificado contra el código y los checks ejecutados en la sesión.
**Estado global:** `cargo test --lib localizer` 4/4; resto de la suite y checks
pendientes de re-ejecución final tras el último cambio.

Leyenda: ❌ pendiente · ⚠️ parcial · 🔶 decisión del operador · ✅ hecho.

---

## 1. Hecho en esta sesión

| # | Elemento | Evidencia |
|---|---|---|
| H1 | `lai locate` BM25 determinista + inyección compacta en `auto` | `lai_rust/src/localizer.rs`, `commands.rs`, `main.rs`, `CAMBIOS_2026-12-15_LOCALIZADOR_BM25.md` |
| H2 | EIG exacto dependiente de consulta en `tool_rag` | `CAMBIOS_2026-12-15_INFERENCIA_ACTIVA_MEMORIA.md` |
| H3 | Memoria por tokens y boost de aceptados | `memory_store.rs`, tests de recuperación |
| H4 | Sandbox Docker real en Windows | `sandbox.rs`, 12 tests |
| H5 | Dafny/TLC/Z3/cvc5 instalados y adaptados | `external_verifiers.rs`, casos live |
| H6 | Planificación jerárquica conectada a `auto --structured-planning` | `commands.rs`, `subagent_executor.rs`, tests |
| H7 | Reparación real por LLM local, verificación por lenguaje, telemetría JSONL, ACP real | `CAMBIOS_2026-12-15_AUTO_REPARACION_VERIFICACION_OBSERVABILIDAD.md` |
| H8 | Documentación de estado y pendientes actualizada | este archivo + `ESTADO_2026-12-15.md` |

## 2. Pendientes activos

| # | Pendiente | Estado | Qué falta exactamente |
|---|---|---|---|
| P1 | Campaña SWE e2e con localizador BM25 | ❌ | Pre-registro (Regla 18), ejecutar `run_eval.py`/`evaluate.py` con y sin `LAI_LOCALIZE`, registrar en `swebench/data/registry.jsonl` (Regla 13) con IC Wilson y `PRELIMINAR` si n<30 |
| P2 | Medir mejora de localizador offline (recall@k/MRR de archivos gold) | ❌ | Script de evaluación sobre `instances.jsonl`/5 imágenes listas; no declarar mejora sin números |
| P3 | Campaña controlada de memoria en `auto` | ⚠️ | Recuperación testeada; falta A/B con y sin memoria y medir éxito/tokens |
| P4 | Validación e2e de planificación jerárquica | ⚠️ | Unitarias pasan; smoke CPU con `qwen2.5-coder:3b` agotó timeout y cayó a fallback |
| P5 | Re-ejecutar suite completa y checks finales | ❌ | `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings`, `cargo test --lib`, `python scripts/check_metarules.py`, `check_docs_index.py`, `check_docs_stats.py`, `check_tests.py` |
| P6 | Verificadores formales restantes | ⚠️ | Dafny/TLC/Z3/cvc5 OK; α,β-CROWN, Marabou y ERAN ausentes |
| P7 | Mejorar calidad SWE (cuello semántico) | ❌ | Localizador es primer paso; falta medir nuevas técnicas con modelo local (Agentless/AutoCodeRover/RepoGraph) y campaña registrada |
| P8 | Especialistas locales | ❌ | Adaptador actual sin ganancia heldout (0/36 vs 0/36); requiere datos/entrenamiento real |
| P9 | Cierre de commit/push de la rama `windows` | ❌ | Commit de localizador BM25 + docs actualizada y `git push origin windows` |

## 3. Orden recomendado

1. Ejecutar P5 y corregir cualquier fallo de checks.
2. Hacer P9 (commit + push de la rama `windows`).
3. Diseñar pre-registro y correr P2 (offline, barato) antes de P1.
4. Si P2 muestra recall útil, ejecutar P1 en las 5 imágenes disponibles.
5. Atacar P3/P4 con presupuesto acotado y sin inflar resultados; P7/P8 dependen de cómputo/datos reales.
