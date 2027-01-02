# Top 10 Mejoras Prioritarias para LAI — Con Plan y Justificación

> **Criterio de priorización**: Impacto × Factibilidad × Alineación Reglas (Regla 0, 4, 12, 16, 17, 18)
> Basado en evidencia medida en lai (no cifras de terceros) y bloqueos identificados en tabla roadmap.
>
> **Nota de estado (2027-01-02):** plan histórico priorizado. El backend LoRA CPU ya se ejecutó en `experiments/especializacion/` (`adapter-v15-stop`, E2E Regla 39 CUMPLE canónico+variante, n=2 PRELIMINAR); ver `DOCS/AVANCES.md`, `DOCS/MODELOS_LOCALES.md` y `DOCS/CAMBIOS_2027-01-01_REGLA39_HOLA_PY_E2E.md`.

---

## 1. Backend LoRA Real (PEFT/Unsloth en CPU) — **Desbloquea Temas 5, 6, 8, 21, 22**

**Problema**: `llama-finetune` (llama.cpp) hace fine-tune **completo** → reescribe todos los pesos → pierde 10–11.5 pp capacidad general (ADR-0011, medido en lai). Dos adaptadores 1.5B fallaron auditoría olvido: −10 pp, p=0.0008 (McNemar).

**Plan**:
| Paso | Acción | Entregable | Tiempo |
|------|--------|------------|--------|
| 1.1 | Evaluar `unsloth` + `peft` + `torch` en CPU (sin CUDA) — `pip install unsloth peft torch --index-url https://download.pytorch.org/whl/cpu` | Script `train_lora_cpu.py` funcional | 2 días |
| 1.2 | Integrar en `lai_rust/src/training.rs` como backend alternativo a `llama-finetune` (feature flag `lora-backend = "peft"`) | `LoRATrainer::train_peft()` | 3 días |
| 1.3 | Validar: qwen2.5-0.5b → LoRA r=16, batch efectivo 8, 4-bit NF4 → auditoría olvido (REQ-048) | Reporte: adaptador pasa auditoría (Δcontrol ≤1 pp) | 2 días |
| 1.4 | Documentar en `DOCS/ADR-0012-lora-backend-peft.md` + actualizar `DOCS/MODELOS_LOCALES.md` | ADR + registro modelos | 0.5 día |

**Justificación (Regla 17)**: Dikici & Bilgin (2026, DOI 10.1111/exsy.70331) — revisión 68 estudios: LoRA retiene 95–99% precisión con ~90% menos params entrenables. Unsloth documenta QLoRA 4-bit 7B en 5 GB VRAM (TERCEROS). **Evidencia lai**: fine-tune completo falla; LoRA real es requisito previo para cualquier especialización viable en 4–8 GB.

**Regla 16**: Mejora real medible — adaptador que pasa auditoría vs. adaptador que falla. Costo reversión: feature flag, sin breaking changes.

---

## 2. Ampliar Control Olvido a ≈3.136 Ítems — **Hecho (2026-12-11) para MMLU/C-Eval; queda lo agéntico**

**Estado**: **RESUELTO parcialmente** — `experiments/forgetting/control_combined.jsonl` = **5.224 ítems de conocimiento real** (MMLU+C-Eval, commit `a9e1395`), SHA-256 `86be8e88…`, **MDE 1,94 pp ≤ 2,5** (≥ ≈3.136), verificado con `lai forgetting-baseline --write-manifest` (2026-12-31) y usado en 2 auditorías Deployable (`peft-toolcall` +5,34 pp, `peft-agentic-v2` +4,54 pp; `DOCS/MEDICION_OLVIDO_PEFT_TOOLCALL_2026-12-14.md`).

**Pendiente**: dominios aún no curados (GPQA, HumanEval, MBPP, BigCodeBench, LiveCodeBench, SWE-bench subset, código propio lai) y la **suite agéntica de olvido**; `cmmlu_control.jsonl` vacío; paso 2.2 (`lai forgetting-curate`) sin implementar.

**Problema original (contexto)**: 400 ítems → MDE ≈4 pp (80% potencia). Zhang et al. (2026) necesitaron 1.359 para detectar −2.4 pp. Juez LLM 144 ítems = 61:61, **no fiable** (rechaza modelo Pareto-superior).

**Plan**:
| Paso | Acción | Entregable | Tiempo |
|------|--------|------------|--------|
| 2.1 | Curar ítems de: MMLU (57 tasks), CMMLU, C-Eval, GPQA, HumanEval, MBPP, BigCodeBench, LiveCodeBench, SWE-bench Verified (subset), código propio lai (tests, specs, contratos) | `forgetting_control_items.jsonl` (SHA-256 c/ítem) | 5 días |
| 2.2 | Implementar `lai forgetting-curate` para mezclar, desduplicar, balancear dominios, generar manifiesto SHA-256 | CLI + manifiesto | 2 días |
| 2.3 | Ejecutar baseline `lai forgetting-baseline` con modelo base (sin adaptador) → medir ruido intrínseco (target: ≤1 pp) | `forgetting_baseline.json` | 1 día |
| 2.4 | Registrar en `swebench/data/registry.jsonl` (Regla 13) + actualizar `DOCS/MEDICION_OLVIDO_*.md` | Trazabilidad completa | 0.5 día |

**Justificación (Regla 17/18)**: Zhang et al. (2026) — **fuente primaria verificada** — demuestra MDE ≈13 pp con 144 ítems; 1.359 ítems para ~2.5 pp. Pre-registro: predicción = "con 3.136 ítems detectaremos Δ≥2.5 pp con 80% potencia"; criterio falsación = "si MDE real >4 pp, revisar curación". Equidad: mismo conjunto control para todos los adaptadores (base y especializados).

**Regla 12**: MDE declarado explícitamente en reporte, no asumido.

---

## 3. Medir KV `f16` vs `q8_0` + Especulación en Hardware Real — **Valida Roadmap Gama Baja Tema 8**

**Problema**: `LAI_KV_CACHE_TYPE`/`--kv-cache-type` implementados; `--draft` existe. **Cero mediciones comparativas** en lai. Roadmap gama baja asume KV `q8_0` duplica contexto ~mismo velocidad, y especulación acelera — pero blog citado (Intelligibberish 2026) **no contiene** "aceptación ~0.15 en código" ni "n_max=2 más lento que n_max=1 en CPU" (NO VERIFICADO).

**Plan**:
| Paso | Acción | Entregable | Tiempo |
|------|--------|------------|--------|
| 3.1 | Diseñar benchmark: mismo modelo (qwen3:8b), mismas 20 tareas coding, medir: latencia p50/p95, tokens/s, VRAM/RAM peak, perplejidad, pass@1 | `inference_optimization_benchmark.py` | 1 día |
| 3.2 | Ejecutar 4 configuraciones × 20 repeticiones: (f16, sin draft), (q8_0, sin draft), (f16, draft n=1), (q8_0, draft n=1) | Datos crudos JSONL | 4 horas GPU |
| 3.3 | Análisis estadístico: Wilson IC 95% para pass@1, t-test pareado latencia, efecto tamaño Cohen's d | `inference_optimization_report.md` | 1 día |
| 3.4 | Decisión: si q8_0 + draft no degrada pass@1 >2 pp y reduce memoria/latencia → hacerlo default en `services.rs` para <8 GB | Config por defecto + doc | 0.5 día |

**Justificación (Regla 11/12/17)**: Medición **propia en hardware operador**, no cifras de terceros. llama.cpp documenta `-ctk q8_0` pero delta perplejidad no publicado. Especulación: EAGLE-3/draft n-gram requiere medir acceptance rate en **código** (no chat). Regla 11: "medir una variable a la vez".

---

## 4. Decisión Explícita Regla 0: RECAP y Destilación — **Desbloquea Temas 7, 8, 22**

**Problema**: Roadmap asume (a) entrenar adaptador RECAP "en infraestructura externa", (b) servir profesor destilación "desde API". **Ambas violan Regla 0** (dependencia cloud obligatoria para producir artefactos que usa lai).

**Plan**:
| Paso | Acción | Entregable | Tiempo |
|------|--------|------------|--------|
| 4.1 | Documentar 3 opciones en `DOCS/DECISION_REGLA0_RECAP_DESTILACION.md`: (A) Entrenar local con `lai specialist` (requiere Mejora 1); (B) Aceptar artefacto tercero (LoRA RECAP entrenado por comunidad) documentando procedencia/licencia/SHA-256; (C) Renunciar a RECAP/destilación, usar solo refinador determinista (ya implementado) | Documento decisión | 1 día |
| 4.2 | Reunión operador (15 min) → decisión firmada en ADR | `DOCS/decisions/ADR-0013-regla0-recap-distillation.md` | 0.5 día |
| 4.3 | Implementar path elegido: (A) → pipeline `lai specialist train` con datos RECAP; (B) → `lai specialist register` con LoRA externo + validación; (C) → cerrar issues RECAP/destilación, documentar por qué | Código o closure | Según decisión |

**Justificación (Regla 0/17)**: Regla 0 es inviolable ("Cualquier feature que introduzca dependencia obligatoria de cloud... será rechazada salvo aprobación explícita y documentada"). Luo et al. (2026) RECAP reduce +242% → +4.24% cambios (TERCEROS verificado) — **valor real**, pero implementación debe ser local. Aryan (2024): profesor 7B–14B no cabe FP16 en 4–8 GB — destilación local requiere GPU mayor o excepción documentada.

---

## 5. Ejecutar SWE-bench n≥30 para 1 Configuración — **Primera Medición No-PRELIMINAR (Regla 12)**

**Problema**: 9 runs en registry; solo Qwen3-8B tiene 8/62 (12.9% PRELIMINAR). n<30 = PRELIMINAR; 0 resueltas = cota superior ≈3/n. Regla 13 prohíbe registrar parciales.

**Plan**:
| Paso | Acción | Entregable | Tiempo |
|------|--------|------------|--------|
| 5.1 | Elegir 1 configuración candidata: qwen3:8b (ya medido 8/62) O qwen3:1.7b (30 intentos, 1 resuelta) | Decisión documentada | 0.5 día |
| 5.2 | Preparar muestra SWE-bench Verified: 30 instances estratificadas por dificultad (fácil/medio/duro) + mismo split que 8/62 previo | `swe_sample_30.jsonl` | 1 día |
| 5.3 | Ejecutar `lai auto` en 30 instances con presupuesto fijo (tokens, tiempo, sandbox) — registrar **cada intento** en `registry.jsonl` | 30 runs completos | 20–40 horas CPU |
| 5.4 | Calcular Wilson IC 95% + Regla 12 reporte: `lai swe-estimate --run-id <id>` | Reporte con denominador, IC, n, contexto | 0.5 día |

**Justificación (Regla 12/13/16)**: Regla 12: "cifra de capacidad = estimación medida con denominador, IC Wilson 95%, n". Primera medición **no-PRELIMINAR** establece baseline real. Regla 16: mejora real = comparar con baseline anterior (8/62 = 12.9% [6.5–23.4%]). Costo: ~30 horas CPU; reversión: no hay (solo añade datos).

---

## 6. Router Reparabilidad por EIG (Inferencia Activa Mínima) — **Mejora Tema 8, 9 sin Implementar FEP Completo**

**Problema**: `repair_router.rs` usa heurísticas (entropía, tipo error) → AUROC 0.53–0.57 (Karim & Jamshidi 2026, workshop). Wang et al. (2026) Signed Rescue Routing AUACC 0.6811 vs 0.6659 entropía — **mejora marginal**. EIG (Expected Information Gain) dirige diagnóstico a observaciones que maximizan $I(\text{Causa}; \text{Evidencia}|\pi)$.

**Plan**:
| Paso | Acción | Entregable | Tiempo |
|------|--------|------------|--------|
| 6.1 | Implementar `EIGCalculator` en `repair_router.rs`: para cada acción diagnóstico candidata (grep, read_file, run_test, etc.), estimar $H(\text{Causa}) - \mathbb{E}[H(\text{Causa}|\text{Evidencia})]$ usando distribución actual sobre causas raíz | `eig_calculator.rs` | 3 días |
| 6.2 | Integrar en `RepairRouter::propose_strategy()`: ordenar acciones por EIG descendente, no por heurística | Router v2 | 1 día |
| 6.3 | Benchmark: 20 fallos reales SWE + 20 sintéticos → medir: pasos hasta causa raíz, tokens gastados, éxito reparación | `eig_router_benchmark.md` | 2 días |
| 6.4 | Si EIG > heurística +10% pasos ahorrados o +15% éxito → merge; else documentar por qué no | Decisión + ADR | 0.5 día |

**Justificación (Regla 14/16/18)**: EIG reduce tokens/contexto (Regla 14) al dirigir exploración a observaciones informativas. Pre-registro Regla 18: predicción = "EIG reduce pasos diagnóstico 20% vs heurística"; falsación = "si diferencia <5% en n=40, descartar". Regla 16: comparar alternativas (heurística actual vs EIG vs random) con evidencia.

---

## 7. Completar Fase 2 Planificación: Descomposición Semántica + Subagentes por Nodo — **Cierra Hipótesis Central (Pilar 1)**

**Problema**: `decomposition.rs` y `subagent_executor.rs` existen pero **Fase 2 no completada** (según `PLAN_2026-12-03_SLM_JERARQUICO.md`). Nodos `Required` marcan necesidad de descomposición pero **no se expanden**. Subagentes LLM por nodo no se ejecutan.

**Plan**:
| Paso | Acción | Entregable | Tiempo |
|------|--------|------------|--------|
| 7.1 | Completar `decomposition.rs`: LLM local propone hijos JSON (esquema validado), límites profundidad/hijos/nodos totales, validación contra SPEC + objetivo padre | `decompose_node()` funcional | 5 días |
| 7.2 | Completar `subagent_executor.rs`: prompt acotado por nodo, `RouteRequest` propio, verificador determinista, presupuesto tokens/tiempo, checkpoint/rollback | `execute_leaf_node()` funcional | 5 días |
| 7.3 | Integrar en `planner.rs` + `hierarchy.rs`: nodos `Required` → `decompose` → `execute_subagents` → `aggregate` | Pipeline E2E | 3 días |
| 7.4 | A/B controlado (Regla 18): n=11 por brazo (derivado varianza medida sd=23.1 pp, mde=20 pp) — mismo modelo, mismas tasks, medir pass@1 | `DOCS/ABLACION_JERARQUIA_V3.md` | 20 horas CPU |

**Justificación (Regla 16/18)**: Hipótesis central Pilar 1: "descomposición en niveles + verificación por paso > modelo grande sin estructura". Evidencia actual: A/B n=5 dio 4/5 vs 2/5 y 2/5 vs 3/5; **variabilidad modelo > diferencia variantes** (sd=23.1 pp). Pre-registro: predicción = "jerárquico + subagentes mejora pass@1 ≥20 pp vs plano"; falsación = "si p>0.05 en n=11, hipótesis no soportada". ROMA (2026) y ReCAP (2025) apoyo externo (TERCEROS).

---

## 8. Integrar Memoria 4-tier en Loop `auto`/`plan execute` — **Aprovecha Tema 15 Implementado**

**Problema**: `memory_store.rs` implementado (episódica, semántica, procedural, trabajo) pero **no integrado** en loop principal. Sin invalidación automática tras ediciones. Sin métricas hit-rate.

**Estado (2027-01-01, parcial — `DOCS/CAMBIOS_2027-01-01_MEMORIA_TEMA15.md`)**: 8.1 loop `auto` ya integrado (pre-existente: `search_episodic_merged` + `record_episodic_memory`); 8.2 hecho sin `notify` (invalidación determinista `MemoryStore::invalidate_by_file_change` al editar archivos de la sesión, tag `file:<ruta>` / metadata `file`/`files`); 8.3 hecho (`MemoryLookup` en `telemetry.rs`, `aggregate_memory_hit_rate`, hit-rate por tier en `auto` y `lai metrics`). 8.1 completado también en `plan execute`/subagentes (2027-01-01, `DOCS/CAMBIOS_2027-01-01_MEMORIA_PLAN_EXECUTE.md`: consulta+inyección `query_episodic_memory_for_prompt` en hojas y replanificación, entrada episódica del plan, invalidación por ediciones de hojas). **Falta**: 8.4 evaluación 20 tasks con/sin memoria.

**Plan**:
| Paso | Acción | Entregable | Tiempo |
|------|--------|------------|--------|
| 8.1 | Añadir `MemoryStore` a `AutoMode` / `PlanExecutor`: antes de cada paso, `query_semantic(task_context)` → inyectar en prompt; tras cada escritura, `store_episodic(action, result, sha256_file)` | Integración E2E | 3 días |
| 8.2 | Implementar invalidación: `watch_files()` (notify crate) → tras `write_file`/`edit`/`apply_patch`, `invalidate_semantic(sha256_old)` + `store_procedural(new_pattern)` | Invalidación automática | 2 días |
| 8.3 | Métricas: `memory_hit_rate`, `semantic_recall@k`, `episodic_relevance` — log en `telemetry.rs` | Dashboard métricas | 1 día |
| 8.4 | Evaluar: 20 tasks con/sin memoria → medir tokens ahorrados, pasos repetidos evitados | `memory_integration_report.md` | 2 días |

**Justificación (Regla 14/19)**: Regla 14: minimizar tokens — memoria semántica evita re-leer archivos. Regla 19: bases de conocimiento versionadas con trazabilidad (SHA-256). Memoria propia (soberana, Regla 0) vs Mem0/Graphiti (externos, Tema 24/25). Graphiti (TERCEROS) combina temporal + grafo; memoria 4-tier cubre lo esencial sin dependencias.

---

## 9. Hardening Verificación: Conectar Dafny/TLA+ Reales + Test Manifest SHA-256 — **Completa Tema 11**

**Problema**: Dafny 4.11 OK. TLA+/TLC, Z3/CVC5, αβ-CROWN, Marabou, ERAN **no instalados**. `test_manifest` SHA-256 y `verify_signing` Ed25519 implementados pero no ejercitados con verificadores reales.

**Plan**:
| Paso | Acción | Entregable | Tiempo |
|------|--------|------------|--------|
| 9.1 | Instalar toolchain verificación en CI/desarrollo: `tlc` (TLA+), `z3`, `cvc5`, `dafny` (ya), `marabou`, `eran` (Docker opcional) | `verification_toolchain.sh` | 2 días |
| 9.2 | Implementar adapters en `external_verifiers.rs` para cada uno: health_check, preflight, execute, validate | Adapters funcionales | 5 días |
| 9.3 | Crear `test_manifest` real: SHA-256 de todos tests/oráculos contra base commit; firmar con Ed25519 | `test_manifest.json` + `.sig` | 1 día |
| 9.4 | `verify_clean` en worktree limpio (git archive + sandbox) para 3 módulos críticos: `policy.rs`, `change_engine.rs`, `session_budget.rs` | Verificación E2E | 2 días |

**Justificación (Regla 4/16)**: Verificadores formales son **deterministas, locales, sin cloud** — alineados Regla 0/4. Sharma & Mehta (2025): cascada verificadores schema-first + Dafny (deductiva) + Hypothesis (experimental). Regla 16: mejora real = detectar bugs que tests no cazan (ej. invariantes de estado en `session_budget.rs`).

---

## 10. Publicar `DOCS/MODELOS_LOCALES.md` Auto-generado + Registrar Modelos en Registry — **Cumple Regla 13/12 Transparencia**

**Problema**: `lai modelos-locales` genera `DOCS/MODELOS_LOCALES.md` desde `registry.jsonl` pero **no se ejecuta regularmente**. Solo Qwen3-8B tiene medición registrada (8/62). Falta inventario completo de modelos locales disponibles (Ollama + llama.cpp) con capacidades declaradas.

**Plan**:
| Paso | Acción | Entregable | Tiempo |
|------|--------|------------|--------|
| 10.1 | `lai modelos-locales --scan` : detecta `ollama list` + `ls ~/llama.cpp/models/*.gguf` → genera perfiles sintéticos `measured: false` + evidence="auto-detected" | Inventario completo | 1 día |
| 10.2 | Para cada perfil: medir `lai measure <model> --class general --n 5` (rápido) → actualizar `measured: true` + evidence | Mediciones baseline | 2 horas/modelo |
| 10.3 | Hook `make models-registry` : regenera `DOCS/MODELOS_LOCALES.md` + `swebench/data/registry.jsonl` (solo metadata, no corridas) | Automatización | 0.5 día |
| 10.4 | Documentar en `README.md` y `AGENTS.md`: cómo añadir modelo local, cómo medir, cómo interpretar `measured: false` | Doc usuario | 0.5 día |

**Justificación (Regla 12/13/17)**: Regla 12: "no afirmar flota de modelos medidos" — hoy solo 1 medido. Regla 13: registro inmutable por `run_id`. Regla 17: fuentes primarias = mediciones propias, no specs de vendors. Transparencia: `measured: false` + warning evita overclaiming (routing ya filtra con `require_measured`).

---

## Resumen: Esfuerzo vs Impacto

| # | Mejora | Esfuerzo (días) | Impacto | Desbloquea | Regla Clave |
|---|--------|-----------------|---------|------------|-------------|
| 1 | Backend LoRA real (PEFT/Unsloth CPU) | 7.5 | **Crítico** | Temas 5,6,8,21,22 | 0, 16, 17 |
| 2 | Control olvido ≈3.1K ítems | 8.5 | **Alto** | Tema 6 (potencia real) | 12, 17, 18 |
| 3 | Medir KV q8_0 + especulación | 6.5 | **Alto** | Tema 8 (roadmap gama baja) | 11, 12, 17 |
| 4 | Decisión Regla 0 RECAP/destilación | 2 | **Crítico** | Temas 7,8,22 | 0, 17 |
| 5 | SWE-bench n≥30 (1 config) | 5 + 30h CPU | **Alto** | Tema 10 (primera medición real) | 12, 13, 16 |
| 6 | Router EIG reparabilidad | 6.5 | **Medio-Alto** | Tema 8, 9 (inferencia activa mínima) | 14, 16, 18 |
| 7 | Fase 2 planificación completa | 13 + 20h CPU | **Crítico** | Pilar 1 hipótesis central | 16, 18 |
| 8 | Memoria 4-tier integrada | 8 | **Medio** | Tema 15, Regla 14/19 | 14, 19 |
| 9 | Verificadores formales completos | 10 | **Medio** | Tema 11 | 4, 16 |
| 10 | Modelos locales auto-registrados | 4 | **Bajo-Medio** | Tema 10, 12, 13 (transparencia) | 12, 13, 17 |

**Total estimado**: ~70 días ingeniería + ~50h CPU — **factible en 3–4 meses** con foco secuencial (1→4→2→3→5→6→7→8→9→10).

---

## Orden de Ejecución Recomendado (Dependencias)

```mermaid
graph TD
    A[1. Backend LoRA PEFT] --> B[2. Control olvido 3K ítems]
    A --> C[4. Decisión Regla 0 RECAP]
    B --> D[5. SWE-bench n≥30]
    C --> E[3. Medir KV q8_0 + draft]
    D --> F[6. Router EIG]
    E --> F
    F --> G[7. Fase 2 planificación completa]
    G --> H[8. Memoria 4-tier integrada]
    H --> I[9. Verificadores formales]
    I --> J[10. Modelos auto-registrados]
```

**Decisión inmediata requerida**: Item 4 (Regla 0) — bloquea Items 1, 3, 5, 7 indirectamente. Reunión operador **esta semana**.