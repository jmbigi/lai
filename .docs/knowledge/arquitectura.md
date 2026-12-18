# Arquitectura de lai

## Flujo principal

```text
Usuario
  │
  ▼
lai CLI (Rust, lai_rust/) ──────────────▶ llama.cpp :8080
  │                                         ▲
  └──▶ gateway-go :8081 ────────────────────┘
  │
  └──▶ Ollama :11434 (fallback)
```

Todo el tráfico por defecto es loopback. `llm.rs::is_local_url()` y
`LlmClient::check_endpoint()` bloquean endpoints no locales salvo
`--allow-remote` explícito.

## Componentes Rust

Esta tabla es un **resumen curado**, no un inventario: el listado completo de los
65 módulos de `lib.rs`, agrupado por área, está en
[`AGENTS.md`](../../AGENTS.md) y lo verifica `scripts/check_docs_index.py`.

| Módulo | Responsabilidad |
|---|---|
| `main.rs` | CLI clap y subcomandos. |
| `commands.rs` | Implementación de `chat`, `code`, `auto`, `verify`, `repair`, etc. |
| `llm.rs` | Cliente HTTP local, guarda de la Regla 4. |
| `tools.rs` | Registro de herramientas y esquemas JSON. |
| `context_budget.rs` | Presupuesto de contexto y elisión. |
| `planner.rs` | Planificador DAG y `SPEC.md`. |
| `change_engine.rs` | Cambios controlados, diff/patch, checkpoints y rollback. |
| `patch_refiner.rs` | Refinador determinista de parches: alcance, hunks vacíos/duplicados, rechazo si toca pruebas (REQ-049). |
| `verification_engine.rs` | Verificación multinivel y veredictos acotados. |
| `diagnostic_engine.rs` | Localización de fallos y causa raíz. |
| `repair_engine.rs` | Reparación con validación y rollback. |
| `sandbox.rs` | Bubblewrap opt-in y fail-closed. |
| `landlock_guard.rs` | Confinamiento de escritura del proceso hijo (L3). |
| `memory_store.rs` | Memoria en cuatro niveles con procedencia. |
| `specialist.rs` | Registro de especialistas; `register_trained` exige auditoría de olvido (REQ-048). |
| `forgetting_audit.rs` | McNemar exacto, MDE y n necesario antes de desplegar un adaptador (REQ-048). |
| `training.rs` / `training_metrics.rs` | Entrenamiento LoRA/QLoRA y sus métricas (REQ-015/REQ-050). |
| `tui.rs` | Interfaz de terminal. |
| `mcp_server.rs` | Servidor MCP JSON-RPC 2.0. |

## Capas de confianza

El resultado de `auto` no se acepta por «parecer correcto». Cada capa añade una
comprobación independiente y puede rechazar:

1. `patch_refiner` — el parche es estructuralmente válido y está en alcance.
2. `write_scope` / `landlock_guard` — la escritura no sale del workspace ni toca
   pruebas protegidas.
3. `verification_engine` / `verify_clean` — sintaxis, tests y ejecución en un
   worktree limpio.
4. `acceptance` — evidencia, hashes y manifiesto coinciden. Si la sesión tocó
   artefactos formales (`.dfy`, `.smt2`, `.tla`), se ejecuta Dafny/Z3/TLC y se
   rechaza en fail-closed si fallan o faltan.
5. `forgetting_audit` — un adaptador entrenado no degrada el control.

## Contrato de herramientas

- Toda herramienta recibe un `ToolContext`. Las rutas relativas se resuelven
  contra `ToolContext::working_dir`, **no** contra el cwd del proceso; así el
  ejecutor de planes y los tests pueden fijar un workspace distinto.
  Regresión: `read_tools_resolve_paths_against_context_working_dir`.
- Las herramientas de solo lectura (`read_file`, `list_dir`, `grep`,
  `find_files`) se ejecutan en la medición e2e (`tool_e2e_execution.rs`) para
  comprobar herramienta + argumentos + resultado, no solo la llamada.

## Límites

- Rust es la implementación principal; Python es legado y no tiene paridad.
- El gateway Go es opcional para el agente.
- El sandbox no está activo por defecto; en repositorios no confiables usar
  `--sandbox` o `LAI_REQUIRE_SANDBOX=1`.
- La inferencia local es el camino por defecto; cloud solo con decisión
  explícita y documentada.

## Referencias

- `AGENTS.md` — arquitectura y comandos.
- `DOCS/REVISION_2026.md` — revisión técnica.
- `DOCS/ADR-0001-rama-fase-0-1-harness.md` — decisión histórica.

## Clasificador de herramientas (Tool RAG)

- `tool_classifier` prioriza DeBERTa; si el modelo no existe, `LAI_TOOL_CLASSIFIER=0`
  o la inferencia tarda >3 s/falla, degrada a la heurística por palabras clave
  durante el resto del proceso. Sin esa degradación, cada consulta relanzaba
  `python3`+torch y recargaba 565 MB (2026-12-16).
- `tool_rag` es opt-in; la selección del LLM sigue siendo el camino por defecto.

## Capa de datos de entrenamiento

- `dataset_pipeline` aplica filtros de calidad y deduplicado exacto + SimHash
  (shingles de 3 palabras, umbral `fuzzy_threshold`). Los flags deben probarse
  por su efecto, no por su presencia.
- `specialist_data` genera muestras verificadas por contrato; el manifiesto
  (`experiments/especializacion/data/manifest.json`) registra aceptados,
  duplicados y descartes.
- Ningún adaptador se despliega sin auditoría de olvido (REQ-048).

## Capas de verificación (10 niveles)

1. Sintaxis · 2. Lint · 3. Tipos · 4. Tests unitarios · 5. Integración ·
6. Regresión · 7. Seguridad · 8. Rendimiento · 9. Validación semántica ·
10. **Formal** (Dafny/Z3/TLC sobre `.dfy`/`.smt2`/`.tla`, fail-closed).

La cascada corta en el primer fallo crítico (`cascade_fail_fast`). El nivel 10
es opt-in en el scope y pasa sin artefactos.

## Árbol jerárquico (PLAN_TREE.json)

- Se construye con `Hierarchy::from_plan` (DAG validado, olas topológicas).
- `load` revalida invariantes: ids únicos, `node_count` y `max_depth_reached`
  reales. Un artefacto editado a mano se rechaza.

## Entrenamiento especializado

- `LoRATrainer` escribe `training_manifest.json` junto al adaptador con SHA-256
  del dataset y de la configuracion (seed, epochs, qlora, rank).
- El manifiesto acredita procedencia; no sustituye la auditoria de olvido
  (REQ-048) ni la validacion en held-out.

## Memoria episódica y personalización

- `MemoryStore::search` trunca a `limit` y registra `access_count`/`last_accessed`
  de lo devuelto; la relevancia usa confianza, coincidencia y recencia.
- `search_semantic` delega hoy en la búsqueda léxica; no hay embeddings.

## Localizador BM25 (REQ-055)

- `localizer.rs` indexa archivos fuente en memoria (sin red ni modelo); el tope
  `max_files` aplica tras ordenar entradas por nombre (determinista).
- `path_prior` multiplica por 0.5 las rutas de test (`tests/`, `test/`,
  `testing/`, `test_*`, `*_test.py`, `conftest.py`) sin excluirlas. Piloto
  offline n=5 PRELIMINAR: MRR 0,367→0,507; hit@5 0,6→0,8
  (`DOCS/MEDICION_LOCALIZADOR_OFFLINE_2026-12-17.md`).
- `scripts/evaluate_localizer.py` mide hit@1/3/5, MRR e IC95 Wilson contra el
  parche gold de instancias SWE-bench con repos locales.

## Shell nativo y portabilidad Windows

- `tools::shell_command` centraliza `sh -c` (Unix) y `cmd /C` con
  `CommandExt::raw_arg` (Windows): evita el escape `\"` de Rust que rompía
  `python -c "..."`, `LAI_TEST_CMD`, `contract` y `verify_clean`.
- `scripts/compare_agents.py` y `scripts/ablate.py` resuelven bash con
  `resolve_bash()` (Git Bash en Windows, override `LAI_BASH`) y usan `lai.exe`
  en Windows.

## Requisitos, memoria y gobernanza de cambios (2026-12-17)

- `planner.rs::analyze_requirement_text` marca requisitos vagos/placeholder/
  sin objetivo/sin criterio; `Spec::requirement_warnings` los muestra en
  `SPEC.md` y en `create_plan_from_task`.
- `MemoryStore::search` recupera todos los candidatos por token, puntúa en
  Rust y trunca a `limit` al final (sin corte previo por confianza).
- `PolicyConfig::max_writes_per_file` es 10 por defecto (antes 3 bloqueaba
  tareas de 4–5 ediciones al mismo archivo).
- Baterías deterministas de medición: `requirements_ambiguity_battery`,
  `multi_file_patch_battery`, `active_inference_ab`,
  `autonomy_loop_battery`, `memory_retrieval_battery`,
  `hierarchy_e2e_battery`; pre-registros y mediciones en `DOCS/*_2026-12-17.md`.
- Sin endpoint local de modelos (Ollama/llama.cpp), la Fase B con LLM real
  queda bloqueada y no se alteran notas dependientes de modelo.
- `ToolRAGService::select_tools` (rama Active Inference) usa H2: top-5 por
  `relevancia + 0,25·EIG` (λ fijo pre-registrado), confirmado en holdout n=80
  (75/80 vs 73/80 baseline). El umbral anterior quedó falsado (H1).
- A/B DAG plano vs jerárquico n=30: ambos 30/30; jerárquico 4× peticiones en
  tareas de un archivo (`tests/planning_ab_battery.rs`).
- Fase B real: Ollama local iniciado en 127.0.0.1:11434; smoke con
  `qwen2.5-coder:1.5b` lento/fallido (89,2 s, test rojo), sin campaña n≥30.
