# Pendientes — 2026-12-09

**Fuente:** verificado contra el código con los comandos indicados, no de
memoria. Sustituye a `PENDIENTES_2026-12-06.md` como estado vigente; aquel queda
como histórico.

**Estado global medido hoy:**

| Comando | Resultado |
|---|---|
| `cargo test --lib` | 692 passed, 0 failed, 14 ignored |
| `cargo fmt --check` / `clippy --all-targets -D warnings` | limpios |
| `python3 scripts/check_metarules.py` | OK (110 comprobaciones) |
| `python3 scripts/check_docs_index.py` | OK (5 comprobaciones) |
| `python3 scripts/check_docs_stats.py` | 39 subcomandos, 27 herramientas |
| `python3 scripts/check_docs.py` | 0 fallos, 14 avisos históricos |

Leyenda: ❌ pendiente · ⚠️ parcial · 🔶 decisión del operador · ✅ hecho.

---

## 1. Hecho en esta sesión

| # | Elemento | Evidencia |
|---|---|---|
| H1 | Refinador determinista de parches (REQ-049) | `patch_refiner.rs`, `lai patch refine\|compare`, 23 tests |
| H2 | Auditoría de olvido con McNemar exacto (REQ-048) | `forgetting_audit.rs`, `lai forgetting-audit`, 14 tests |
| H3 | Índice de documentación completo y verificador | `scripts/check_docs_index.py`, 116 docs + 65 módulos + 33 de raíz |
| H4 | Compilación, clippy y fmt del crate | 14 errores de clippy y 14 archivos sin formatear corregidos |
| H5 | SIGPIPE restaurado | `lai … \| head` ya no provoca panic |
| H6 | REQ-050 documentado (`training_metrics.rs` lo citaba sin existir) | `.docs/requirements/REQ-050-metricas-entrenamiento.md` |
| H7 | Auditoría de olvido cableada al registro de especialistas (R2) | `register_trained` + `--forgetting-audit`, 2 tests |
| H8 | Conjunto de control + control nulo (R1) | `forgetting_control.rs`, `make_control_set.py`, `lai forgetting-baseline\|run`, `--null-control` |
| H9 | Ruido del arnés medido: 10 % de ítems cambian con el mismo modelo | `DOCS/MEDICION_OLVIDO_2026-12-09.md` |
| H10 | F2 reintentado con evidencia: binario presente, dos causas nuevas identificadas | `DOCS/ESTADO_ENTRENAMIENTO_2026-12-09.md` |
| H11 | KV `f16` vs `q8_0` medido (R8) | `DOCS/MEDICION_KV_CACHE_2026-12-09.md` |
| H12 | Control ampliado a 3.200 ítems (MDE 2,47 pp) | `experiments/forgetting/control-3200.jsonl` |
| H13 | Rebuild aislado de llama.cpp (P0.5 autorizado) | `DOCS/REBUILD_LLAMACPP_2026-12-09.md` |
| H14 | ADR-0010: RECAP/destilación solo en local | `DOCS/decisions/ADR-0010-entrenamiento-solo-local.md` |
| H15 | Circuito completo entrenar → medir → decidir, con modelo real | `DOCS/MEDICION_OLVIDO_ADAPTADOR_2026-12-09.md` |
| H16 | `--adapted-url`: auditar dos servidores distintos | `lai forgetting-run` |
| H17 | Fix: proyecto Python sin manifiesto devolvía éxito sin verificar | `has_python_project` + 4 tests; verificado con `auto` real |
| H18 | Primer parche real de `auto` medido con el refinador (R3) | `experiments/patch_refiner/real-patch-t1.diff` |
| H19 | Experimento de LR bajo pre-registrado, ejecutado y **falsado** | `DOCS/PREREGISTRO_OLVIDO_LR_BAJO_2026-12-09.md` + `DOCS/MEDICION_OLVIDO_LR_BAJO_2026-12-09.md` |
| H20 | Recorte de thinking opt-in (`reasoning_effort=none`) implementado en `llm.rs` | `LAI_AUTO_THINK=0` / `LAI_REASONING_EFFORT=none`; medido 4-5× más rápido en chat trivial (qwen3:8b) |
| H21 | Calidad del recorte medida a n=6: ON 6/6, OFF 6/6 (IC Wilson [61%,100%]); OFF más lento en auto | `DOCS/MEDICION_THINKING_CALIDAD_2026-12-09.md`; recorte se queda **opt-in** |
| H22 | Pre-registro n=30 lanzado (6 tareas × 5 reps × 2 brazos) | `DOCS/PREREGISTRO_THINKING_CALIDAD_3_2026-12-09.md`; `experiments/thinking/runner3_n30.py` en curso |

## 2. Pendientes del roadmap de gama baja

| # | Pendiente | Estado | Qué falta exactamente |
|---|---|---|---|
| R1 | Conjunto de control de olvido | ✅ | 3.200 ítems con SHA-256 y manifiesto, MDE 2,47 pp. Validado de punta a punta con un modelo real: olvido de 10 pp detectado (p=0,0008) frente a 1 pp de ruido. |
| R2 | Cablear la auditoría a `SpecialistRegistry` | ✅ | `register_trained` rechaza veredicto no desplegable; `lai specialist register` exige `--forgetting-audit` para QLoRA/LoRA. |
| R3 | Medir el refinador sobre parches reales de `auto` | ⚠️ | Primer parche real medido: 28 cambios, **0 % de reducción** y veredicto «aceptable para verificación». El refinador no es un corrector: el verificador cazó el parche malo (sintaxis + tests). Muestra n=1. |
| R4 | RECAP como refinador con modelo | ❌ | **Decidido** (ADR-0010: solo local) pero **bloqueado** por la misma causa que R5: el entrenador actual no hace LoRA real. |
| R5 | QLoRA 4 bits en 4–8 GB (REQ-053) | ❌ | **Bloqueado por herramienta**: `llama-finetune` de este build ignora `--rank`/`--alpha` y hace fine-tune completo; dos corridas (lr 2e-4 y 1e-5) perdieron 10 y 11,5 pp. Antes de REQ-053 hace falta decidir entrenador (ADR). |
| R6 | Router por reparabilidad (REQ-051) | ❌ | Requiere corridas emparejadas base/escalado. |
| R7 | Piloto IFIM (REQ-052) | ❌ | Bloqueado por R5; se evalúa con su métrica, no con SWE privado. |
| R8 | KV `f16` vs `q8_0` medido en este equipo | ✅ | `DOCS/MEDICION_KV_CACHE_2026-12-09.md`: 104 MiB menos en 8K; velocidad sin diferencia detectable con n=3; perplejidad **no medida** (falta `llama-perplexity`). |
| R9 | Medir especulación | ✅ | `DOCS/MEDICION_ESPECULACION_2026-12-09.md`: `ngram-simple` +3,5 % con n=3 (no medible) en generación novel; no activar por defecto. |
| **R10** | **Núcleo mínimo de Inferencia Activa (REQ-054)** | ❌ | **NUEVO (Regla 20)**: implementar VFE/EFE/EIG en Rust (POMDP tiempo discreto, matrices A/B/C/D, actualización Dirichlet, Bayesian Model Reduction). Criterio de aceptación: causalidad epistémica en laberinto en T (éxito ≥95 % con EIG, ≤55 % sin EIG, n≥200, IC Wilson 95 %). |
| **R11** | **Criterio de causalidad epistémica automatizado (REQ-055)** | ❌ | Test automatizado del laberinto en T como gate en `cargo test` / `make check`. Pre-registro de predicción y criterio de falsación obligatorio (Regla 18). |
| **R12** | **LLM como proponente de modelos del mundo (REQ-056)** | ❌ | Bucle: LLM genera (A,B,C) → núcleo FEP instancia POMDP → minimiza G(π) → ejecuta política epistémica → VFE F supera umbral → refutación → reconsulta LLM con evidencia. Integración con `planner.rs`/`hierarchy.rs`. |
| **R13** | **Router de reparación por EIG (REQ-058)** | ❌ | Sustituir heurísticas de incertidumbre (entropía, AUROC 0.53–0.57 TERCEROS) por EIG sobre causas raíz: maximizar I(Causa; Evidencia | π). Recalibrar tras cada adaptador (Fase 4) vía aprendizaje de B. |
| **R14** | **Métricas VFE/EIG en telemetría y registro SWE (REQ-059)** | ❌ | Registrar `free_energy_trace.jsonl` junto a `registry.jsonl`; medir (tokens/tarea, resueltas/intentadas) con/sin bucle FEP en misma muestra (n≥30, Regla 12). |

## 3. Pendientes heredados (2026-12-06)

| # | Pendiente | Estado | Nota |
|---|---|---|---|
| A1 | Campaña SWE E0–E8 con árbol congelado | ❌ | Requiere horas de cómputo |
| A2 | Pequeño+metodología vs grande sin metodología | ❌ | Depende de A1 |
| A5 | Selector entre modelos distintos | ❌ | Necesita datos de A2 |
| B2 | Propiedades más allá de idempotencia/determinismo | ⚠️ | Terminación, complejidad y efectos secundarios sin cubrir |
| C2 | Reutilización de caché leída automáticamente | ⚠️ | Hoy la aporta el operador |
| D1 | Separación real de privilegios | 🔶 | Requiere root (prohibido por P0.5) |
| D5 | Presupuesto de CPU que bloquee, no solo mida | ⚠️ | `cpu_time_ms()` mide |
| E2 | RAPL E2E | 🔶 | Requiere leer `powercap` (root) |
| F2 | Entrenamiento real con datos verificados | ✅ | Entrenamiento completado (3,09 GB, ~2 min/paso en CPU) y modelo verificado generando código. Causa raíz documentada: el upstream exige FP32; los GGUF estaban cuantizados |

## 4. Deuda de documentación conocida

| # | Elemento | Estado |
|---|---|---|
| D1 | 24 documentos históricos de la raíz (`DOCUMENTACION_*.md`, `COMPARACION_*.md`) | ✅ Enlazados en una sección «historical» de `README.md`; no se reescriben |
| D2 | 14 avisos informativos de `check_docs.py` | ✅ Declarados: son documentos históricos |
| D3 | `LECCIONES_APRENDIDAS.md` sigue siendo narrativo y desactualizado en su parte antigua | ⚠️ La fuente estructurada es `.docs/lessons/2026.yaml` (94 lecciones) |
| D4 | `CHECKLIST.md` (release) convive con `CHECKLIST_ENTREGA.md` | ⚠️ El segundo es el obligatorio; el primero está marcado como histórico en `README.md` |

## 5. Orden recomendado

1. ~~R1~~ — mecanismo y conjunto de 400 ítems hechos. Queda decidir si se amplía
   a ≈3.136 (sintético) o se incorpora C-Eval/CMMLU (Regla 0).
2. ~~R2~~ — hecho: registrar un adaptador sin auditoría ya es un error explícito.
3. **R3** — medir el refinador sobre parches de `auto`; si la muestra es pequeña,
   declararlo PRELIMINAR (Regla 12).
4. ~~R8~~ y ~~R9~~ — medidos. Ninguno muestra ganancia clara en CPU.
5. **R4/R5** — solo con decisión explícita de Regla 0.
6. **F2** — decisión del operador (instalar llama.cpp con `LLAMA_BUILD_TESTS=ON`).
7. **R10/R11** — **núcleo FEP + causalidad epistémica** (Regla 20, P0). Sin esto no hay inferencia activa real; es la base para R12/R13/R14. Pre-registro obligatorio (Regla 18).
8. **R12** — LLM proponente (Wen 2025; Chouhan 2026). Requiere R10/R11 hechos.
9. **R13** — Router por EIG (integra con `repair_router.rs`, `stagnation.rs`). Requiere R10.
10. **R14** — Métricas VFE/EIG en telemetría (integra con `telemetry.rs`, `estimate.rs`, `registry.py`). Requiere R10.

## 6. Regla 18 (pre-registro)

Cualquier comparación de R3/R4/R5 debe pre-registrar la predicción y el criterio
de falsación **antes** de medir, como en
`DOCS/PREREGISTRO_JERARQUICO_2026-12-08.md`.

## 7. Experimento completado: calidad del recorte de thinking (n=30)

| Elemento | Estado |
|---|---|
| Pre-registro | `DOCS/PREREGISTRO_THINKING_CALIDAD_3_2026-12-09.md` |
| Runner | `experiments/thinking/runner3_n30.py` |
| Resultados | 60/60 corridas completadas: ON 29/30, OFF 29/30 |
| Medición | `DOCS/MEDICION_THINKING_CALIDAD_3_2026-12-09.md` |
| Decisión | **Se queda opt-in** (no hay degradación, pero OFF más lento en auto) |

Resultado: ON 29/30 vs OFF 29/30 (IC95 % Wilson [83.3 %, 99.4 %] ambos).
Sin degradación de calidad, pero OFF fue más lento en auto (mediana 83.6 s
vs 69.5 s). La ganancia de 4-5× medida en chat trivial **no se reprodujo** en
`auto`. El recorte **sigue opt-in**; el default no cambia.
