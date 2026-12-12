# Plan de Mejoras Basadas en Evidencia Externa (2026-12-11)

**Origen:** Análisis de bloqueos LAI vs. ecosistema 2025–2026 (crates, papers, PRs verificados)
**Reglas aplicables:** 0, 12, 13, 16, 17, 18, 19, 20
**Estado:** Aprobado para ejecución secuencial (P0 → P1 → P2)

---

## Resumen de priorización

| Prioridad | # | Mejora | Pilar que desbloquea | ADR asociado | Esfuerzo |
|-----------|---|--------|----------------------|--------------|----------|
| **P0** | 1 | Backend LoRA real (`aprender-train`) | 2. Especialización | ADR-0014 | 7.5 días |
| **P0** | 3 | Núcleo Inferencia Activa (`elara-active-inference`) | 3. Agencia epistémica (Regla 20) | ADR-0015 | 12 días |
| **P1** | 2 | H-LoRA (rango alto para ≤1B) | 2. Especialización (retención) | — | 5 días |
| **P1** | 4 | RAPL nativo en `measurement.rs` | 10. Energía / Regla 11 | — | 3 días |
| **P1** | 8 | Gate pre-registro automatizado | Metodología (Regla 18) | — | 2 días |
| **P2** | 6 | Tool Classifier DeBERTa-v3 → router dinámico | 14. Tokens (Regla 14) | — | 5 días |
| **P2** | 5 | DafnyPro verificación asistida | 6. Verificación formal | — | 5 días |
| **P2** | 7 | Merging/Destilación (`aprender-train`) | 2. Especialización (combinar) | — | 4 días |
| **P2** | 9 | GGUF nativo (eliminar script conversión) | 2. Especialización (robustez) | — | 2 días |
| **P2** | 10 | Energía en router adaptativo | 5. Routing + 10. Energía | — | 3 días |

**Total estimado:** ~48.5 días ingeniería (~10 semanas, 1 dev) — **factible en Q1 2027**.

---

## Detalle por mejora

### P0-1: Backend LoRA real (`aprender-train`) — **ADR-0014**

**Objetivo:** Sustituir `llama-finetune` (fine-tune completo → olvido −10 pp) por `aprender-train` v0.76+ (LoRA/QLoRA nativo, export GGUF).

**Criterios de aceptación (Regla 16):**
- [ ] `cargo test training::tests` pasa con feature `lora-backend = "aprender"`
- [ ] GGUF exportado carga en `llama.cpp` sin errores
- [ ] **Auditoría de olvido (REQ-048) PASA**: McNemar, control-set 400 ítems, Δcontrol ≤ 1 pp (p > 0.05)
- [ ] Registro en `registry.jsonl` + `MODELOS_LOCALES.md` (Regla 13)

**Dependencias:** Ninguna. **Iniciar ya.**

---

### P0-3: Núcleo Inferencia Activa (`elara-active-inference`) — **ADR-0015**

**Objetivo:** Implementar VFE/EFE/EIG real + gate T-maze causalidad epistémica (Regla 20, 18).

**Criterios de aceptación (Regla 16/18):**
- [ ] `elara-active-inference` integrado en `active_inference.rs` (wrapper `ActiveInferenceEngine`)
- [ ] **Gate T-maze en `make check`**: EIG=1 ≥95% éxito, EIG=0 ≤55% éxito (n≥200, IC Wilson 95%)
- [ ] Matrices A, B, C, D auditables via `get_matrices()`
- [ ] Integración `planner.rs` (nodos `Required` usan `efe_plan()`) y `repair_router.rs` (acciones por EIG)
- [ ] **Pre-registro firmado** en `DOCS/PREREGISTRO_JERARQUICO_2026-12-08.md` **antes** de medir
- [ ] Telemetría `free_energy_trace.jsonl` (REQ-059)

**Dependencias:** Ninguna. **Iniciar en paralelo con P0-1.**

---

### P1-2: H-LoRA para modelos ≤1B

**Objetivo:** Configurar rango alto (r≈512 para d=768) en `aprender-train` para retener conocimiento en especialistas 0.5B–1B.

**Evidencia externa (Regla 17):** Paper **H-LoRA** (ScienceDirect, mayo 2026) — 0.12B–0.5B:
- 90% retención tópico vs 1% SFT (fine-tune completo) → **+89 pp**
- Precisión dominio 99.81% (nivel SFT) con 5× eficiencia parámetros (20.35% entrenables)
- OTA update 1.4 GB → 96 MB (93% reducción)

**Criterios de aceptación:**
- [ ] Config H-LoRA en `training_pipeline.rs` (feature `h-lora` para modelos ≤1B)
- [ ] Experimento controlado: H-LoRA vs LoRA estándar (r=16/32) mismo dataset → medir retención en control-set
- [ ] Si H-LoRA pasa auditoría olvido (Δcontrol ≤ 1 pp) → default para especialistas ≤1B

**Dependencias:** **P0-1 completado** (backend `aprender-train` operativo).

---

### P1-4: RAPL nativo en `measurement.rs`

**Objetivo:** Integrar lectura RAPL (energy_uj) en flujo `auto`/`measure` y `CostSummary`.

**Evidencia externa (Regla 17):** PR **llama.cpp #31872** (nov 2026) — telemetría RAPL optativa (`-e/--energy`):
- Lee `package` + `DRAM` μJ vía `/sys/class/powercap/intel-rapl`
- Reporta J/token, vatios promedio, % DRAM
- Zero overhead cuando no se usa

**Criterios de aceptación:**
- [ ] `measurement.rs::MeasurementEngine` captura `energy_uj` durante inferencia `llama.cpp`
- [ ] `CostSummary` incluye `energy_wh` cuando perfil declara coeficiente
- [ ] Gateway expone `X-Energy-Joules` header
- [ ] Validación: energía LAI ±5% vs `llama-bench --energy` mismo modelo/prompt
- [ ] Permisos resueltos: `chmod 0444` + udev rule `99-rapl-readable.rules` (ya verificado 2026-12-07)

**Dependencias:** Ninguna. **Ejecutable en paralelo.**

---

### P1-8: Gate pre-registro automatizado (Regla 18)

**Objetivo:** `check_metarules` rechaza registros en `registry.jsonl` sin pre-registro válido.

**Evidencia externa (Regla 17):** Nosek et al. (2018) PNAS DOI 10.1073/pnas.1708274114 — automatización reduce sesgo confirmación.

**Criterios de aceptación:**
- [ ] Esquema pre-registro: `hypothesis`, `primary_metric`, `falsification_criterion`, `min_n` (Regla 12)
- [ ] `check_metarules` verifica existencia archivo pre-registro + `preregistration_sha256` en entrada `registry.jsonl`
- [ ] Test: intentar registrar sin pre-registro → falla con mensaje claro
- [ ] Documentado en `DOCUMENTACION_REGLAS.md` §18

**Dependencias:** Ninguna. **Ejecutable ya (bajo riesgo).**

---

### P2-6: Tool Classifier DeBERTa-v3 → router dinámico perfiles

**Objetivo:** Entrenar `tool_classifier.rs` (DeBERTa-v3-small multi-label) y usarlo para perfil adaptativo (`lazy`/`atomic`/`full`).

**Evidencia externa (Regla 17):** DeBERTa-v3 router — 92% F1, ~50 ms latencia; tool retrieval multi-label — 3.97 tools recall 0.998 vs 6 tools RAG básico recall 0.968.

**Criterios de aceptación:**
- [ ] Entrenamiento con `data/toolcall/train.jsonl` + `val.jsonl` (BCEWithLogitsLoss, multi-label)
- [ ] Integración en `auto`: predicción top-k → perfil dinámico (incertidumbre baja → `lazy`; alta → `full`)
- [ ] Medición: reducción tokens fijos vs perfil `full` sobre 20 tareas (Regla 14)
- [ ] Reporte: `tool_classifier_report.md` con F1, latencia, tokens ahorrados

**Dependencias:** Ninguna. **Ejecutable en paralelo.**

---

### P2-5: DafnyPro verificación asistida por LLM

**Objetivo:** Capa opcional `lai verify --dafny` que pase contratos generados por LLM a Dafny; contraejemplo → planificador para reparación.

**Evidencia externa (Regla 17):** DafnyPro (2026) — 86% pruebas correctas en DafnyBench con Claude 3.5 Sonnet; ecosistema converge a Dafny como puente generación verificada.

**Criterios de aceptación:**
- [ ] Dafny 4.11+ + DafnyPro toolchain en CI (binarios precompilados, sin `sudo`)
- [ ] Subcomando `lai verify --dafny <contract.dfy>` funcional
- [ ] Medición: tasa aceptación Dafny en contratos generados por agente (antes de gate obligatorio)
- [ ] Regla 16: validar mejora real antes de gate obligatorio

**Dependencias:** Tema 6 (Verificación formal) parcialmente completado (Dafny OK). **Ejecutable en paralelo.**

---

### P2-7: Merging/Destilación (`aprender-train`)

**Objetivo:** Usar `aprender-train` para merging (TIES, DARE, SLERP) y destilación multi-profesor de especialistas.

**Evidencia externa (Regla 17):** `aprender-train` incluye merging + destilación progresiva; paper **Finetune-Then-Merge** (IEEE feb 2026) valida retención conocimiento sin crecer coste.

**Criterios de aceptación:**
- [ ] Subcomando `lai merge-specialists --method TIES|DARE|SLERP <adapter1> <adapter2>`
- [ ] Experimento: merging especialista código + matemáticas → evaluar retención en conjunto mixto
- [ ] Destilación 1.5B → 0.5B sobre dataset verificado por contrato (REQ-049/051)
- [ ] Si preserva rendimiento → integrar en `training_pipeline.rs`

**Dependencias:** **P0-1 completado** (backend `aprender-train` operativo).

---

### P2-9: GGUF nativo (eliminar `convert_lora_to_gguf.py`)

**Objetivo:** Exportación GGUF directa desde `aprender-train` → cargar en `llama.cpp` sin script externo.

**Evidencia externa (Regla 17):** `aprender-train` exporta GGUF compatible nativo; ecosistema converge a esto como estándar.

**Criterios de aceptación:**
- [ ] Verificar GGUF `aprender-train` carga en `llama.cpp` para Qwen2.5-0.5B y Qwen3-1.7B
- [ ] Si OK: eliminar dependencia `convert_lora_to_gguf.py` en `quantization.rs`
- [ ] Test de regresión: arquitecturas no soportadas detectadas antes de conversión (fallback explícito)

**Dependencias:** **P0-1 completado**.

---

### P2-10: Energía en router adaptativo

**Objetivo:** `AdaptiveRouter` usa `energy_j_per_token` como variable de decisión (penaliza alto coste energético si precisión empata).

**Evidencia externa (Regla 17):** PR llama.cpp #31872 — J/token medible userspace; Sundaram et al. (2025) DOI 10.34190/icair.5.1.4345 — SLM 60–70% menos energía.

**Criterios de aceptación:**
- [ ] `measurement.rs` provee `energy_j_per_token` por (modelo, task_class)
- [ ] `adaptive_routing.rs` reward function penaliza energía cuando precisión dentro de margen error
- [ ] A/B: router energético vs solo-precisión (10 tareas) → ahorro energético >10% sin degradar precisión >2 pp

**Dependencias:** **P1-4 completado** (RAPL nativo integrado).

---

## Cronograma sugerido (semanas)

| Semana | Foco principal | Entregables clave |
|--------|----------------|-------------------|
| 1–2 | **P0-1** (aprender-train) + **P0-3** (elara-active-inference) en paralelo | Backend LoRA compila; wrapper ActiveInferenceEngine |
| 3–4 | P0-1: prueba humo + auditoría olvido | Adaptador pasa auditoría (Δcontrol ≤ 1 pp) |
| 3–4 | P0-3: T-maze reproducción + gate CI | Gate `make check` pasando |
| 5 | **P1-2** (H-LoRA) + **P1-4** (RAPL) + **P1-8** (pre-reg gate) | H-LoRA config; RAPL en measurement; check_metarules gate |
| 6 | **P2-6** (Tool Classifier) + **P2-5** (DafnyPro) | Clasificador entrenado; verify --dafny funcional |
| 7 | **P2-7** (Merging) + **P2-9** (GGUF nativo) | merge-specialists; script conversión eliminado |
| 8 | **P2-10** (Energía en router) | Router energético validado A/B |
| 9–10 | Integración E2E, documentación, CHANGELOG | ADRs cerrados, `MODELOS_LOCALES.md` actualizado |

---

## Métricas de éxito globales (Regla 12/16)

| Métrica | Target | Medición |
|---------|--------|----------|
| **Especialistas que pasan auditoría olvido** | ≥ 1 | `registry.jsonl` entradas con `forgetting_audit: pass` |
| **Gate T-maze causalidad epistémica** | Pasa en CI | `make check` incluye test, 0 falsos positivos |
| **Reducción tokens fijos (perfil dinámico)** | ≥ 20% vs `full` | `tool_classifier_report.md` sobre 20 tareas |
| **Energía/token router energético** | >10% ahorro vs solo-precisión | A/B 10 tareas, precisión Δ ≤ 2 pp |
| **Cobertura verificación formal** | Dafny + 1 más (TLA+/CROWN) | `external_verifiers.rs` adapters operativos |
| **Trazabilidad completa** | 100% corridas con pre-registro | `registry.jsonl` entradas con `preregistration_sha256` |

---

## Gobernanza (Regla 10/13/17/18)

1. **Cada mejora** tiene su ADR o issue con: contexto, decisión, criterios aceptación, riesgos, referencias.
2. **Pre-registro obligatorio** antes de medir (P0-3, P1-2, P2-6, P2-10).
3. **Registro inmutable** en `registry.jsonl` para toda corrida SWE/benchmark (Regla 13).
3. **Documentación antes/después** en `DOCS/CAMBIOS_*.md` para cada cambio (Regla 10).
4. **Revisión semanal** con operador: estado, bloqueos, decisiones pendientes.

---

## Referencias consolidadas (Regla 17)

| # | Referencia | Uso en plan |
|---|------------|-------------|
| 1 | `aprender-train` v0.76.1 (crates.io, 2026) | P0-1, P1-2, P2-7, P2-9 |
| 2 | `elara-active-inference` v0.1.0 (crates.io, 2026) | P0-3 |
| 3 | H-LoRA paper (ScienceDirect, mayo 2026) | P1-2 |
| 4 | PR llama.cpp #31872 (nov 2026) — RAPL telemetry | P1-4, P2-10 |
| 5 | DafnyPro (2026) — 86% DafnyBench | P2-5 |
| 6 | DeBERTa-v3 router (2026) — 92% F1, 50ms | P2-6 |
| 7 | Finetune-Then-Merge (IEEE feb 2026) — TIES/DARE/SLERP | P2-7 |
| 8 | Sundaram et al. (2025) DOI 10.34190/icair.5.1.4345 — SLM energía | P1-4, P2-10 |
| 9 | Nosek et al. (2018) PNAS DOI 10.1073/pnas.1708274114 — preregistration | P1-8 |
| 10 | Simmons et al. (2011) DOI 10.1177/0956797611417632 — false-positive psych | P1-8, Regla 18 |
| 11 | Friston et al. (2017) DOI 10.1162/NECO_a_00912 — Active Inference base | P0-3, Regla 20 |
| 12 | Da Costa et al. (2020) DOI 10.1016/j.jmp.2020.102447 — POMDP discreto | P0-3 |
| 13 | Champion et al. (2025) — VFE/EFE math | P0-3 |
| 14 | Wen (2025) arXiv:2512.21129 — LLM proponente modelos mundo | P0-3, Regla 20 |
| 15 | Dikici & Bilgin (2026) DOI 10.1111/exsy.70331 — LoRA 95-99% retención | P0-1, P1-2 |
| 16 | Zhang & Fan (2026) arXiv:2611.37140 — olvido catastrófico, McNemar | P0-1, REQ-048 |

---

**Firmado:** Operador LAI, 2026-12-11
**Próxima revisión:** 2026-12-18 (semana 1)