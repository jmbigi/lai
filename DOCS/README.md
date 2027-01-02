# Documentation Index

This directory contains technical documentation for lai.

**Verified 2026-12-15:** every file in `DOCS/` is listed below, and
`python3 scripts/check_docs_index.py` fails if a new document is not indexed or
a relative link breaks. The index is grouped by purpose; change records
(`CAMBIOS_*`) are historical and are **not** corrected retroactively — they
describe what was true on their date.

## 1. Reference and architecture (start here)

| File | Description |
|------|-------------|
| [ARQUITECTURA_TECNICA_LAI.md](ARQUITECTURA_TECNICA_LAI.md) | Technical architecture and implementation specification |
| [ARQUITECTURA_SLM_JERARQUICA.md](ARQUITECTURA_SLM_JERARQUICA.md) | SLM evidence, routing and hierarchical planning design |
| [DOCS_REFERENCE.md](DOCS_REFERENCE.md) | **Legacy Python CLI reference** (`lai.py`). The Rust CLI is the primary implementation; do not assume parity |
| [CHANGELOG.md](CHANGELOG.md) | Detailed version history |
| [REVISION_2026.md](REVISION_2026.md) | Comprehensive technical review, research findings, and roadmap |

## 2. Rules, governance and metarules

| File | Description |
|------|-------------|
| [REGLAS_METAPROYECTOS.md](REGLAS_METAPROYECTOS.md) | Adapted P0/P1/P2 ruleset from thinker, better-ai and better-project (Rules 1–3) |
| [PUNTAJES_PROGRAMACION_AUTONOMA.md](PUNTAJES_PROGRAMACION_AUTONOMA.md) | Rule 21: exactly 20 autonomy categories scored 0–100 with local evidence, low-score causes and next improvements |
| [AVANCES.md](AVANCES.md) | Rule 22: dated advance ledger with roadmap before→after and research applied |
| [EVIDENCIA_ESTADOS.md](EVIDENCIA_ESTADOS.md) | Matriz canónica de afirmaciones y estados verificables; fuente `EVIDENCIA_ESTADOS.json` y checker `scripts/check_claims.py` |
| [INVESTIGACION_EVALUACION_AGENTES_2026-12-15.md](INVESTIGACION_EVALUACION_AGENTES_2026-12-15.md) | External studies and standards behind the 20-category scoreboard (Rules 17/21) |
| [METODOLOGIA_INVESTIGACION_AGENTES_2026-12-17.md](METODOLOGIA_INVESTIGACION_AGENTES_2026-12-17.md) | Research methodology for score-board improvements: pre-registration, falsification, honest score ceilings and Fase B gate |
| [INVESTIGACION_AVANZADA_AUTOMEJORA.md](INVESTIGACION_AVANZADA_AUTOMEJORA.md) | Advanced self-improvement research program: local sources, append-only registry, evidence-gated results and `make research-check` |
| [INVESTIGACION_AUTOMEJORA_2026-12-23.md](INVESTIGACION_AUTOMEJORA_2026-12-23.md) | Informe generado: frentes priorizados, registros abiertos y resultados del programa de automejora |
| [PREREGISTRO_IA_AVANZADA_2026-12-23.md](PREREGISTRO_IA_AVANZADA_2026-12-23.md) | Pre-registro del currículo inicial de IA avanzada (12 familias, 96 test, criterio 13→65) |
| [CAMBIOS_2026-12-23_PROGRAMA_INVESTIGACION_AUTOMEJORA.md](CAMBIOS_2026-12-23_PROGRAMA_INVESTIGACION_AUTOMEJORA.md) | Programa de investigación avanzada: registro append-only, pre-registro, evidencia y `make research-check` |
| [REGLA14_TOKENS.md](REGLA14_TOKENS.md) | Rule 14: measure and minimise tokens; tool profile chosen from the real context window (`lai tokens`) |
| [REGLA15_TESTS.md](REGLA15_TESTS.md) | Rule 15: tests must be able to fail; audit of vacuous tests and the deterministic checker |
| [decisions/README.md](decisions/README.md) | Architecture decision records (ADR) index |
| [decisions/ADR-0002-adopcion-metarreglas.md](decisions/ADR-0002-adopcion-metarreglas.md) | Decision: adopt the adapted ruleset, guardrails and traceability |
| [ADR-0014-backend-lora-aprender.md](ADR-0014-backend-lora-aprender.md) | Decision: replace `llama-finetune` with a real LoRA/QLoRA backend (ADR-0014) |
| [ADR-0015-active-inference-elara.md](ADR-0015-active-inference-elara.md) | Decision: adopt an Active Inference (VFE/EFE/EIG) core for Rule 20 (ADR-0015) |

## 3. Roadmaps and plans

| File | Description |
|------|-------------|
| [ROADMAP_GAMA_BAJA_2026-12-09.md](ROADMAP_GAMA_BAJA_2026-12-09.md) | Low-end hardware roadmap: frugal inference plus 4–8 GB training, phases mapped to real code, backlog REQ-048…052 |
| [PLAN_2026-12-03_SLM_JERARQUICO.md](PLAN_2026-12-03_SLM_JERARQUICO.md) | Phased plan for SLM routing and hierarchy |
| [PLAN_MAESTRO_ESTADO.md](PLAN_MAESTRO_ESTADO.md) | Master plan execution status with evidence per item |
| [PLAN_INTELIGENCIA_POR_COMPUTO_2026-12-22.md](PLAN_INTELIGENCIA_POR_COMPUTO_2026-12-22.md) | Transversal plan: verified success per unit of compute; cascade, shared base + LoRA and verifier-gated test-time compute (proposal, not measured) |
| [PLAN_MEJORAS_2026-11-28.md](PLAN_MEJORAS_2026-11-28.md) | Improvement plan after the sandbox work |
| [PLAN_MEJORAS_2026-12-11_EXTERNAS.md](PLAN_MEJORAS_2026-12-11_EXTERNAS.md) | Improvement plan from verified external evidence (2026-12-11) |
| [PLAN_MEJORAS_2026-12-16_AGENTES_LOCALES.md](PLAN_MEJORAS_2026-12-16_AGENTES_LOCALES.md) | Priorized plan for local agents/small models (PA-Tool, QLoRA, memory, OTel, drafting) |
| [PLAN_MEJORA_REGLA37_2027-01-02.md](PLAN_MEJORA_REGLA37_2027-01-02.md) | Plan de mejora de la Regla 37: 5/5 procesos con artefacto y evidencia real, tareas de desarrollo de LAI, evaluación pareada con oráculos, ledger, compuerta de promoción y checker |
| [AVANCES_REGLA37_2027-01-02.md](AVANCES_REGLA37_2027-01-02.md) | Tabla de avances de la Regla 37: fases F0–F6 con estado y límites, estado de los 5 procesos (checker PARCIAL 3/5 tras integrar el perfil medido en el router), evaluación pareada H1/H2 y siguientes pasos graduales |
| [PLAN_SUPERAR_OPENCODE_2026-12-04.md](PLAN_SUPERAR_OPENCODE_2026-12-04.md) | Plan for lai to surpass opencode |
| [AGENDA_INVESTIGACION_2026-12-08.md](AGENDA_INVESTIGACION_2026-12-08.md) | Research agenda: six lines grounded in measured gaps, each with a falsifiable prediction |
| [PREREGISTRO_THINKING_CALIDAD_2026-12-09.md](PREREGISTRO_THINKING_CALIDAD_2026-12-09.md) | Pre-registered hypothesis on thinking truncation vs output quality (Regla 18) |
| [PREREGISTRO_THINKING_CALIDAD_2_2026-12-09.md](PREREGISTRO_THINKING_CALIDAD_2_2026-12-09.md) | Second pre-registration: thinking ON vs OFF with a corrected protocol (Regla 18) |
| [PREREGISTRO_THINKING_CALIDAD_3_2026-12-09.md](PREREGISTRO_THINKING_CALIDAD_3_2026-12-09.md) | Third pre-registration: thinking ON vs OFF quality at n=30 per arm (Regla 12/18) |
| [PREREGISTRO_ROUTING_ESPECIALISTA_2026-12-14.md](PREREGISTRO_ROUTING_ESPECIALISTA_2026-12-14.md) | Pre-registration: measured small-model routing in auto — H1 falsified by battery (Regla 18) |
| [PREREGISTRO_AUDITORIA_OLVIDO_PEFT_2026-12-14.md](PREREGISTRO_AUDITORIA_OLVIDO_PEFT_2026-12-14.md) | Pre-registration: REQ-048 forgetting audit of the PEFT tool-call adapter (Regla 18) |
| [PREREGISTRO_DOMINIO_PEFT_2026-12-14.md](PREREGISTRO_DOMINIO_PEFT_2026-12-14.md) | Pre-registration: base vs adapted domain A/B (tool-call classification, Regla 18) |
| [PREREGISTRO_AGENTICO_PEFT_2026-12-14.md](PREREGISTRO_AGENTICO_PEFT_2026-12-14.md) | Pre-registration: agentic base vs adapted A/B — H1 falsified (Regla 18) |
| [PREREGISTRO_ENTRENAMIENTO_AGENTICO_2026-12-14.md](PREREGISTRO_ENTRENAMIENTO_AGENTICO_2026-12-14.md) | Pre-registration: fast agentic specialist training with verified trajectories (Regla 18/19) |
| [PREREGISTRO_DESPLIEGUE_V2_2026-12-14.md](PREREGISTRO_DESPLIEGUE_V2_2026-12-14.md) | Pre-registration: measured deployment of v2 (n=20 battery, Regla 18) |
| [PREREGISTRO_SWE_TEMA10_2026-12-14.md](PREREGISTRO_SWE_TEMA10_2026-12-14.md) | Pre-registration: SWE pilot with rebuilt binary (Tema 10, Regla 18) |
| [PREREGISTRO_REGIMEN_SWE_2026-12-14.md](PREREGISTRO_REGIMEN_SWE_2026-12-14.md) | Pre-registration: native tool-calling regime pilot (Regla 18) |
| [PREREGISTRO_CONVERSION_PARCHE_2026-12-14.md](PREREGISTRO_CONVERSION_PARCHE_2026-12-14.md) | Pre-registration: insufficient-close fix — H1 falsified on conversion (Regla 18) |
| [PREREGISTRO_ROUTER_ENERGETICO_2026-12-14.md](PREREGISTRO_ROUTER_ENERGETICO_2026-12-14.md) | Pre-registration: energy tiebreak in adaptive routing + RAPL rollover (Reglas 11/16/17/18) |
| [PREREGISTRO_GENERACION_VERIFICADA_2026-12-14.md](PREREGISTRO_GENERACION_VERIFICADA_2026-12-14.md) | Pre-registration: verified project generation (Reglas 6/15/16/17/18) |
| [PREREGISTRO_MEMORIA_AUTO_2026-12-14.md](PREREGISTRO_MEMORIA_AUTO_2026-12-14.md) | Pre-registration: episodic memory injection in auto (REQ-040, Regla 18) |
| [PREREGISTRO_ESTANCAMIENTO_2026-12-16.md](PREREGISTRO_ESTANCAMIENTO_2026-12-16.md) | Pre-registration: stagnation battery n=30 with a scripted model (Regla 18) |
| [PREREGISTRO_TOOLCALL_2026-12-16.md](PREREGISTRO_TOOLCALL_2026-12-16.md) | Pre-registration: tool-call selection accuracy n=105 with qwen2.5-coder:7b (Regla 18) |
| [PREREGISTRO_TOOLCALL_E2E_2026-12-16.md](PREREGISTRO_TOOLCALL_E2E_2026-12-16.md) | Pre-registration: end-to-end tool execution n=32 over a fixture (Regla 18) |
| [PREREGISTRO_DESCRIPCIONES_2026-12-16.md](PREREGISTRO_DESCRIPCIONES_2026-12-16.md) | Pre-registration: tool description disambiguation vs selection/execution (Regla 18) |
| [PREREGISTRO_TOOLRAG_2026-12-16.md](PREREGISTRO_TOOLRAG_2026-12-16.md) | Pre-registration: keyword Tool RAG recall@k (n=105, Regla 18) |
| [PREREGISTRO_TOOLCALL_MODELOS_2026-12-16.md](PREREGISTRO_TOOLCALL_MODELOS_2026-12-16.md) | Pre-registration: tool selection by model (qwen3:8b / qwen3:1.7b, n=105) |
| [PREREGISTRO_LOCALIZADOR_OFFLINE_2026-12-17.md](PREREGISTRO_LOCALIZADOR_OFFLINE_2026-12-17.md) | Pre-registration: offline BM25 localizer pilot n=5, H1 activation and H2 test-path prior |
| [PREREGISTRO_REQUISITOS_AMBIGUEDAD_2026-12-17.md](PREREGISTRO_REQUISITOS_AMBIGUEDAD_2026-12-17.md) | Pre-registration: deterministic requirements ambiguity lint, n=32 labeled specs |
| [PREREGISTRO_MULTIARCHIVO_ROLLBACK_2026-12-17.md](PREREGISTRO_MULTIARCHIVO_ROLLBACK_2026-12-17.md) | Pre-registration: multi-file patch + SHA-256 rollback battery n=30 |
| [PREREGISTRO_EIG_AB_2026-12-17.md](PREREGISTRO_EIG_AB_2026-12-17.md) | Pre-registration: active inference vs static keyword A/B n=80 |
| [PREREGISTRO_LOCALIZADOR_N30_2026-12-17.md](PREREGISTRO_LOCALIZADOR_N30_2026-12-17.md) | Pre-registration: localizer offline evaluation on n≥30 SWE-bench snapshots |
| [PREREGISTRO_BUCLE_AUTONOMO_2026-12-17.md](PREREGISTRO_BUCLE_AUTONOMO_2026-12-17.md) | Pre-registration: autonomous loop battery 20 tasks with variable duration |
| [PREREGISTRO_MEMORIA_RETRIEVAL_2026-12-17.md](PREREGISTRO_MEMORIA_RETRIEVAL_2026-12-17.md) | Pre-registration: memory retrieval n=32 and SQL candidate-bias fix |
| [PREREGISTRO_JERARQUICO_E2E_2026-12-17.md](PREREGISTRO_JERARQUICO_E2E_2026-12-17.md) | Pre-registration: hierarchical planning e2e battery n=10 + failed-leaf case |
| [PREREGISTRO_PLANIFICACION_AB_2026-12-17.md](PREREGISTRO_PLANIFICACION_AB_2026-12-17.md) | Pre-registration: flat DAG vs hierarchical execution n=30 with fixed budget |
| [PREREGISTRO_EIG_H2_2026-12-17.md](PREREGISTRO_EIG_H2_2026-12-17.md) | Pre-registration: H2 EIG top-5 utility policy on fresh n=80 holdout (marginal criterion) |
| [PREREGISTRO_ROUTING_REAL_2026-12-17.md](PREREGISTRO_ROUTING_REAL_2026-12-17.md) | Pre-registration: real routing 0.5b vs 3b, n=30 for Classification and CodeReview |
| [PREREGISTRO_ROUTING_EXTRACCION_2026-12-17.md](PREREGISTRO_ROUTING_EXTRACCION_2026-12-17.md) | Pre-registration: routing H2 on disjoint Extraction class, n=30 |
| [PREREGISTRO_ROUTING_H3_2026-12-17.md](PREREGISTRO_ROUTING_H3_2026-12-17.md) | Pre-registration: routing H3 1.5b vs 3b on disjoint Extraction sample n=30 |
| [PREREGISTRO_ROUTING_H4_2026-12-17.md](PREREGISTRO_ROUTING_H4_2026-12-17.md) | Pre-registration: routing H4 practical cost threshold 0.65× and measured-quality gate on new sample |
| [PREREGISTRO_MEMORIA_AUTO_REAL_2026-12-17.md](PREREGISTRO_MEMORIA_AUTO_REAL_2026-12-17.md) | Pre-registration: real memory A/B in `auto` n=30 with/without `LAI_MEMORY_INJECT` |
| [PREREGISTRO_MEMORIA_AUTO_V2_2026-12-17.md](PREREGISTRO_MEMORIA_AUTO_V2_2026-12-17.md) | Pre-registration: memory A/B v2 n=30 on `answer.txt` fixture after argument-repair/Windows-quoting fixes |
| [MEDICION_MEMORIA_AUTO_V2_2026-12-17.md](MEDICION_MEMORIA_AUTO_V2_2026-12-17.md) | A/B real memoria v2 n=30: ON 30/30 vs OFF 0/30, McNemar p=1,86e-9; categoría 11 65→75 |
| [PREREGISTRO_AGENTICO_AB_N32_2026-12-18.md](PREREGISTRO_AGENTICO_AB_N32_2026-12-18.md) | Pre-registro del A/B agéntico n=32 base vs LoRA v2, con batería congelada y dos enmiendas declaradas antes de la corrida |
| [MEDICION_AGENTICO_AB_N32_2026-12-18.md](MEDICION_AGENTICO_AB_N32_2026-12-18.md) | A/B agéntico n=32: 3/32 vs 3/32, McNemar p=1,0; **inconcluso por falta de potencia**; categoría 13 sigue en 45 |
| [PREREGISTRO_AGENTIC_CANARY_2026-12-18.md](PREREGISTRO_AGENTIC_CANARY_2026-12-18.md) | Pre-registro del canario de generalización n=16 con familias que no aparecen en el set congelado |
| [PREREGISTRO_AGENTIC_BUDGET_2026-12-18.md](PREREGISTRO_AGENTIC_BUDGET_2026-12-18.md) | Pre-registro del presupuesto de iteraciones (4 vs 8) para medir si el cuello es turnos o corrección |
| [PREREGISTRO_AGENTIC_REPARACION_2026-12-18.md](PREREGISTRO_AGENTIC_REPARACION_2026-12-18.md) | Pre-registro de la reparación guiada por el fallo real del test (el mensaje de reparación antes no incluía la salida) |
| [PREREGISTRO_AGENTIC_REPARACION_PAREADO_2026-12-18.md](PREREGISTRO_AGENTIC_REPARACION_PAREADO_2026-12-18.md) | Pre-registro del A/B pareado intra-corrida (mismo servidor/tarea, con y sin extracto, orden alternado) |
| [PREREGISTRO_AGENTIC_TOOLNAME_GUARD_2026-12-18.md](PREREGISTRO_AGENTIC_TOOLNAME_GUARD_2026-12-18.md) | Pre-registro de la guarda «nombre de herramienta como ruta» tras medir 20/58 fallos con ese patrón |
| [MEDICION_AGENTIC_TOOLNAME_GUARD_2026-12-18.md](MEDICION_AGENTIC_TOOLNAME_GUARD_2026-12-18.md) | Pareado n=32: 3/32 vs 2/32, p=1,0; la guarda no mejora el cierre; queda apagada por defecto |
| [MEDICION_ESCALADA_7B_2026-12-18.md](MEDICION_ESCALADA_7B_2026-12-18.md) | Escalada local medida: mismo arnés, 0,5B 3/32 vs 7b 31/32 y canario 1/16 vs 14/16; el techo es el modelo, no el arnés |
| [MEDICION_BASE_1_7B_2026-12-18.md](MEDICION_BASE_1_7B_2026-12-18.md) | Base ≤3B viable: qwen3:1.7b resuelve 28/32 y 12/16 (vs 3/32 y 1/16 del 0,5B); escalera 0,5B→1.7b→7b medida |
| [PREREGISTRO_SWE_REINTENTO_8_2026-12-18.md](PREREGISTRO_SWE_REINTENTO_8_2026-12-18.md) | Pre-registro del reintento de las 8 instancias SWE 0/8 con el binario actual y localización determinista |
| [MEDICION_SWE_REINTENTO_8_2026-12-18.md](MEDICION_SWE_REINTENTO_8_2026-12-18.md) | Reintento 8 instancias: 0/8 otra vez, pero el modelo pasa de inventar la ruta a editar el archivo real; el fallo se movió al contenido del edit |
| [PREREGISTRO_SWE_READBEFORE_8_2026-12-18.md](PREREGISTRO_SWE_READBEFORE_8_2026-12-18.md) | Pre-registro de read-before-edit en SWE (una variable: LAI_ENFORCE_READ_BEFORE_EDIT=1) |
| [MEDICION_SWE_READBEFORE_8_2026-12-18.md](MEDICION_SWE_READBEFORE_8_2026-12-18.md) | Read-before-edit n=8: 0/8; la guarda funciona (rechaza el edit y el modelo lee), pero tras condensar contexto usa placeholders |
| [PREREGISTRO_SWE_NUMCTX_8_2026-12-18.md](PREREGISTRO_SWE_NUMCTX_8_2026-12-18.md) | Pre-registro del arreglo `num_ctx` (presupuesto vs ventana real) y su efecto en SWE |
| [MEDICION_SWE_NUMCTX_8_2026-12-18.md](MEDICION_SWE_NUMCTX_8_2026-12-18.md) | `num_ctx` derivado de `LAI_CONTEXT_WINDOW` (8/8 logs declaran 16384) pero Ollama carga 4096 vía `/v1/chat/completions`; 0/8 y placeholders persisten |
| [PREREGISTRO_SWE_CTX16K_8_2026-12-18.md](PREREGISTRO_SWE_CTX16K_8_2026-12-18.md) | Pre-registro de la corrida SWE con contexto real 16k fijado en el servidor |
| [MEDICION_SWE_CTX16K_8_2026-12-18.md](MEDICION_SWE_CTX16K_8_2026-12-18.md) | Contexto real 16k verificado en `/api/ps`: primer parche evaluable (1/8, sphinx) y placeholders 0/8; el fallo pasa a corrección del parche |
| [PREREGISTRO_SWE_QWEN3_1_7B_8_2026-12-18.md](PREREGISTRO_SWE_QWEN3_1_7B_8_2026-12-18.md) | Pre-registro de la campaña SWE con `qwen3:1.7b` (≤3B) en las mismas 8 instancias |
| [MEDICION_SWE_QWEN3_1_7B_8_2026-12-18.md](MEDICION_SWE_QWEN3_1_7B_8_2026-12-18.md) | `qwen3:1.7b` (≤3B): **4/8 parches** (vs 1/8 del 7b), 0/8 resueltas, 0 placeholders; la corrección del parche sigue siendo el cuello |
| [PREREGISTRO_SWE_SYNTAX_ROLLBACK_8_2026-12-18.md](PREREGISTRO_SWE_SYNTAX_ROLLBACK_8_2026-12-18.md) | Pre-registro de la reversión determinista ante error de sintaxis (una variable) |
| [MEDICION_SWE_SYNTAX_ROLLBACK_8_2026-12-18.md](MEDICION_SWE_SYNTAX_ROLLBACK_8_2026-12-18.md) | Reversión implementada y con tests; no se activó (0 reversiones) y la corrida dio 0/8 vs 4/8 previa: **varianza alta con n=8**, no efecto del cambio |
| [MEDICION_AGENTIC_REPARACION_PAREADO_2026-12-18.md](MEDICION_AGENTIC_REPARACION_PAREADO_2026-12-18.md) | Pareado n=32: 3/32 vs 3/32 con 0 discordancias; el efecto anterior era ruido; extracto apagado por defecto |
| [MEDICION_AGENTIC_REPARACION_2026-12-18.md](MEDICION_AGENTIC_REPARACION_2026-12-18.md) | Reparación guiada: v2 2/32 → 4/32 y coste por éxito 373 → 182 s; base 3/32 → 2/32; señal direccional sin potencia (p=0,625) |
| [MEDICION_AGENTIC_BUDGET_2026-12-18.md](MEDICION_AGENTIC_BUDGET_2026-12-18.md) | Presupuesto 4 vs 8 iteraciones: base 4/32 vs v2 2/32; duplicar turnos no convierte mutaciones válidas en tareas; H-T1/H-T3 falsadas |
| [MEDICION_AGENTIC_CANARY_2026-12-18.md](MEDICION_AGENTIC_CANARY_2026-12-18.md) | Canario n=16 PRELIMINAR: base 0/16 vs v2 1/16; el adaptador cuadruplica las mutaciones válidas (66,7 % vs 17,2 %) sin cerrar tareas; nota 13 sigue en 45 |
| [PREREGISTRO_AGENTIC_CANARY_V2_2026-12-18.md](PREREGISTRO_AGENTIC_CANARY_V2_2026-12-18.md) | Pre-registro del tercer set independiente (canario v2) y criterio congelado para subir 50→55 |
| [MEDICION_AGENTIC_CANARY_V2_2026-12-18.md](MEDICION_AGENTIC_CANARY_V2_2026-12-18.md) | Canario v2: 51,2 % vs 30,0 % de mutaciones válidas, Fisher p=0,071 (no cruza α); 0/16 éxito; **no se sube a 55** y se publica el negativo |
| [PREREGISTRO_AGENTIC_PASSK_CANARY2_2026-12-18.md](PREREGISTRO_AGENTIC_PASSK_CANARY2_2026-12-18.md) | Pre-registro de pass@k con verificador (best-of-k) sobre el canario v2 |
| [PREREGISTRO_ADAPTADOR_V3_2026-12-18.md](PREREGISTRO_ADAPTADOR_V3_2026-12-18.md) | Pre-registro del adaptador v3 (contenido exacto verificado): hipótesis de cierre y criterios |
| [MEDICION_ADAPTADOR_V3_2026-12-18.md](MEDICION_ADAPTADOR_V3_2026-12-18.md) | v3: 0/16 cierre y **24,3 %** de mutaciones válidas (v2: 51,2 %); el contenido exacto no cierra y degrada el formato; no se despliega |
| [PREREGISTRO_ADAPTADOR_1_5B_2026-12-18.md](PREREGISTRO_ADAPTADOR_1_5B_2026-12-18.md) | Pre-registro de especializar 1.5B; **descartado** por indicación del operador (modelos más livianos) |
| [PREREGISTRO_ADAPTADOR_V4_2026-12-19.md](PREREGISTRO_ADAPTADOR_V4_2026-12-19.md) | Pre-registro de v4 (transcripciones tarea+archivo→edición exacta) |
| [MEDICION_ADAPTADOR_V4_2026-12-19.md](MEDICION_ADAPTADOR_V4_2026-12-19.md) | v4: el adaptador fija `src/main.rs` (sesgo del dataset) y el gate aborta con 0 mutaciones válidas |
| [MEDICION_FLYWHEEL_V7_2026-12-19.md](MEDICION_FLYWHEEL_V7_2026-12-19.md) | **Flywheel local**: 58/60 trayectorias verificadas del 7b entrenan al 0,5B → 2/32 a 11/32 (p=0,0039) sin transferencia al canario; **nota 13 50→55** |
| [PREREGISTRO_FLYWHEEL_V8_2026-12-19.md](PREREGISTRO_FLYWHEEL_V8_2026-12-19.md) | Pre-registro del flywheel amplio (20 familias) y transferencia a canario v3 |
| [PREREGISTRO_V9_OOD_2026-12-19.md](PREREGISTRO_V9_OOD_2026-12-19.md) | Pre-registro v9: benchmark OOD de 96 tareas/32 familias, potencia Connor, bootstrap por familia y criterios congelados |
| [MEDICION_V9_OOD_2026-12-19.md](MEDICION_V9_OOD_2026-12-19.md) | **Transferencia OOD medida**: 0/96 → 7/96 (McNemar p=0,0156; bootstrap por familia +7,3 pp [3,1–12,5]); 7 familias distintas; <10 pp → nota 13 sigue 55 |
| [PREREGISTRO_V9_L1_2026-12-19.md](PREREGISTRO_V9_L1_2026-12-19.md) | Pre-registro del control L1: mismos contenidos con 5 estilos de enunciado no vistos |
| [REPRODUCIR_V10_2026-12-19.md](REPRODUCIR_V10_2026-12-19.md) | Comandos exactos y SHA-256 para reproducir el flywheel, el entrenamiento, la conversión y la evaluación de v10 |
| [MEDICION_V10_ESTILOS_2026-12-19.md](MEDICION_V10_ESTILOS_2026-12-19.md) | **Diversidad de estilos**: 192 tareas OOD de 64 familias; base 3/192 vs v10 24/192 (McNemar p=2,0e-05; bootstrap +10,9 pp [5,7–16,7]; 18/64 familias) → **nota 13 50→60** |
| [MEDICION_V9_L1_2026-12-19.md](MEDICION_V9_L1_2026-12-19.md) | **Control L1**: v9 4/96 vs base 3/96 (p=1,0) con estilos nuevos; la mejora OOD era adaptación al estilo del prompt → **nota 13 baja 55→50** |
| [PREREGISTRO_V10_ESTILOS_2026-12-19.md](PREREGISTRO_V10_ESTILOS_2026-12-19.md) | Pre-registro v10: 8 estilos de entrenamiento disjuntos de L1, 3 semillas, regla de decisión congelada |
| [PREREGISTRO_L3B_2026-12-20.md](PREREGISTRO_L3B_2026-12-20.md) | L3b: mismas familias nuevas con estilos vistos (familia OOD sin suelo de estilo) |
| [PREREGISTRO_L3_2026-12-20.md](PREREGISTRO_L3_2026-12-20.md) | L3 independiente: 96 tareas de 16 familias nuevas (CANARY4) para confirmar el candidato del servicio |
| [PREREGISTRO_CONFIRMACION_SERVICIO_L1_2026-12-20.md](PREREGISTRO_CONFIRMACION_SERVICIO_L1_2026-12-20.md) | Confirmación externa en L1 de candidatos aceptados: p<0,05 y Δ≥+5 pp; L2 no se reutiliza |
| [PREREGISTRO_SERVICIO_ESPECIALIZACION_2026-12-20.md](PREREGISTRO_SERVICIO_ESPECIALIZACION_2026-12-20.md) | Pre-registro del servicio: guardián congelado 32+32, ciclo acotado y criterio de aceptación sin regresión |
| [PREREGISTRO_MULTIPLICIDAD_SERVICIO_2026-12-23.md](PREREGISTRO_MULTIPLICIDAD_SERVICIO_2026-12-23.md) | Propuesta de regla de multiplicidad para el bloque 31–42: 12 pruebas, Bonferroni fijo, Holm con `m=12` fijo y sin parada opcional; no activa hasta aprobación |
| [SERVICIO_ESPECIALIZACION_2026-12-20.md](SERVICIO_ESPECIALIZACION_2026-12-20.md) | Servicio local persistente (Regla 30): arranque, guardián, aceptación, KPIs y anti-excusas |
| [MEDICION_SERVICIO_CICLO9_2026-12-21.md](MEDICION_SERVICIO_CICLO9_2026-12-21.md) | Ciclo 9 aceptado v3 (id y family_b); L3b supera su test pre-registrado nominalmente (+10,4 pp, p=0,0129); L1 +6,2 pp p=0,18; combinado +8,3 pp p=0,0037; p nominales sin superar Bonferroni de 18 ciclos (α≈0,00278) |
| [MEDICION_L3_L3B_2026-12-20.md](MEDICION_L3_L3B_2026-12-20.md) | L3/L3b independientes: L3 con suelo 0/0; L3b +2,1 pp (p=0,754) → candidato del servicio **no confirmado** |
| [MEDICION_SERVICIO_CICLO2_2026-12-20.md](MEDICION_SERVICIO_CICLO2_2026-12-20.md) | Ciclo 2 del servicio: aceptado v1 y +13,5 pp en L2 (McNemar p=0,0106; L1 en curso); luego **no confirmado** en L1 ni L3b (+2,1 pp, p=0,754 cada uno) y el +13,5 de L2 era selección (guardián CANARY2) |
| [REVISION_HUMANA_2026-12-20.md](REVISION_HUMANA_2026-12-20.md) | Revisión humana del alcance Reglas 30/31/32, servicio y caso LAI `suma(a,b)` |
| [REVISION_PROGRESO_2026-12-21.md](REVISION_PROGRESO_2026-12-21.md) | Revisión de progreso 2026-12-21: CUMPLE; sin cambios de nota |
| [REVISION_PROGRESO_2026-12-20.md](REVISION_PROGRESO_2026-12-20.md) | Revisión de progreso (Regla 32): calificaciones, Roadmap 26 temas y KPIs del servicio |
| [CAMBIOS_2026-12-20_ALINEACION_ROADMAP.md](CAMBIOS_2026-12-20_ALINEACION_ROADMAP.md) | Alineación del roadmap grande (25→26 temas) con Reglas 30/31, v10 y el servicio |
| [CAMBIOS_2026-12-20_SERVICIO_ESPECIALIZACION.md](CAMBIOS_2026-12-20_SERVICIO_ESPECIALIZACION.md) | Cambio antes/después de las Reglas 30 y 31 con evidencia y fuentes |
| [PREREGISTRO_RECUPERACION_2026-12-20.md](PREREGISTRO_RECUPERACION_2026-12-20.md) | Pre-registro de la ablación fail→fix: fallos reales del alumno corregidos por el profesor local, solo correcciones verificadas |
| [MEDICION_SWE_PILOTO_7B_2026-12-21.md](MEDICION_SWE_PILOTO_7B_2026-12-21.md) | Piloto 7B: 0/5; comparación 0,5B/3B/7B = 0/5; **pilotos invalidados como medición del modelo** (binario obsoleto y bug de `working_dir`, `MEDICION_SWE_SCAFFOLDS_2026-12-21.md`) |
| [PREREGISTRO_CONTINUACION_2026-12-21.md](PREREGISTRO_CONTINUACION_2026-12-21.md) | Continuar desde el adaptador del ciclo 9 (incremental) y confirmar con la regla 65 |
| [PREREGISTRO_NOTA13_65_2026-12-21.md](PREREGISTRO_NOTA13_65_2026-12-21.md) | Regla para 13→65: candidato nuevo con Δ≥10 pp en 192 (L1+L3b), p<0,05, IC95 inferior ≥+5, dirección positiva en ambos y p<0,05 en uno |
| [PREREGISTRO_SWE_LINES_2026-12-21.md](PREREGISTRO_SWE_LINES_2026-12-21.md) | SWE con JSON por líneas (start/end/new_content) aplicado determinísticamente |
| [PREREGISTRO_SWE_DIFF_2026-12-21.md](PREREGISTRO_SWE_DIFF_2026-12-21.md) | SWE con diff unificado: `git apply --recount` en vez de copiar `old_string` |
| [MEDICION_SWE_SCAFFOLDS_2026-12-21.md](MEDICION_SWE_SCAFFOLDS_2026-12-21.md) | Cinco andamiajes SWE (base/edit/locate/agentless/locate+edit) = 0 parches; **invalidados como medición del modelo** (binario obsoleto y bug de `working_dir`); la nota 14 sigue en 45 hasta repetir con el arreglo |
| [MEDICION_TOOLCALL_ATRIBUCION_2026-12-21.md](MEDICION_TOOLCALL_ATRIBUCION_2026-12-21.md) | Atribución medida del 0/105 nativo: es el checkpoint (qwen2.5-coder), no la shim ni el parser; logprobs locales y control con qwen3:8b |
| [MEDICION_TOOLCALL_NATIVO_N105_2026-12-21.md](MEDICION_TOOLCALL_NATIVO_N105_2026-12-21.md) | n=105 con `qwen3:8b` (nativo): 72/105 = 68,6 % [59,2–76,7]; el formato nativo no mejora la selección, el modelo la domina |
| [MEDICION_LOCALIZADOR_DOCS_2026-12-21.md](MEDICION_LOCALIZADOR_DOCS_2026-12-21.md) | A/B pareado n=58 en contenedores reales: excluir docs del ranking sube hit@1 10,3→20,7 % (p=0,031) y hit@8 48,3→60,3 % (p=0,016), 0 regresiones |
| [MEDICION_SELECCION_HERRAMIENTA_2026-12-21.md](MEDICION_SELECCION_HERRAMIENTA_2026-12-21.md) | Taxonomía por caso en 105: 95 tool_call, 1 server_dropped, 1 parse_failure; descripciones del catálogo mejoran selección 50→71,4 % (n=14, p=0,25) |
| [CAMBIOS_2026-12-21_SALIDA_ESTRUCTURADA_GRAMMAR.md](CAMBIOS_2026-12-21_SALIDA_ESTRUCTURADA_GRAMMAR.md) | `--grammar`/`--json-schema` no se aplicaban (marcador en `draft_model`); ahora `response_format` en Ollama y error accionable para GBNF |
| [CAMBIOS_2026-12-22_REVISION_RUTAS_DIRECTORIOS.md](CAMBIOS_2026-12-22_REVISION_RUTAS_DIRECTORIOS.md) | Rutas absolutas Windows, directorios como archivo y recuperación accionable en `read_file`/`write_file` |
| [CAMBIOS_2026-12-22_TIMEOUT_AUTO.md](CAMBIOS_2026-12-22_TIMEOUT_AUTO.md) | `--max-seconds` ahora acota también una inferencia en vuelo; timeout HTTP ligado al presupuesto restante |
| [CAMBIOS_2026-12-22_PLANES_INTELIGENCIA_COMPUTO.md](CAMBIOS_2026-12-22_PLANES_INTELIGENCIA_COMPUTO.md) | Plan transversal de inteligencia por cómputo y corrección de estados obsoletos del Roadmap (Temas 1, 2 y 9) |
| [CAMBIOS_2026-12-22_CPU_SWE_MEJORAS.md](CAMBIOS_2026-12-22_CPU_SWE_MEJORAS.md) | Mejoras CPU: diagnóstico de timeout, ranking de líneas SWE, `best_line` y comprobación de entrenamiento sin GPU |
| [CAMBIOS_2026-12-23_LINT_RUFF_6_ERRORES.md](CAMBIOS_2026-12-23_LINT_RUFF_6_ERRORES.md) | `ruff check .` de 6 a 0: exclusión de la demo `lai_rust/data/hello.py`, cierre B023 fuera del bucle y C416/SIM103 en tests |
| [CAMBIOS_2026-12-23_REQ_EIG_TRAZABILIDAD.md](CAMBIOS_2026-12-23_REQ_EIG_TRAZABILIDAD.md) | Trazabilidad REQ-056..059 (EIG) como borrador, colisión REQ-054/055 y corrección de la ruta del ADR-0015 |
| [CAMBIOS_2026-12-23_CENSO_REQ_N46_Y_ORACULO.md](CAMBIOS_2026-12-23_CENSO_REQ_N46_Y_ORACULO.md) | Censo de requisitos n=46 pre-registrado y protección de `conftest.py`/config de pytest como oráculo |
| [PREREGISTRO_REQUISITOS_REALES_N46_2026-12-23.md](PREREGISTRO_REQUISITOS_REALES_N46_2026-12-23.md) | Pre-registro del censo n=46: umbrales H1–H11 y regla de no ajuste post-hoc |
| [REVISION_SEGURIDAD_ORACULO_2026-12-23.md](REVISION_SEGURIDAD_ORACULO_2026-12-23.md) | Revisión de seguridad estática de la puerta de aceptación: hallazgos C1–C3, A1–A4, M1–M6 y estado |
| [CAMBIOS_2026-12-23_ENTRENAMIENTO_CAPAS.md](CAMBIOS_2026-12-23_ENTRENAMIENTO_CAPAS.md) | Ablación de capas/módulos LoRA (ola 3), knobs del trainer y fix del informe `collect_only` |
| [CAMBIOS_2026-12-23_ORACULO_BORRADOS_RUNPYTHON.md](CAMBIOS_2026-12-23_ORACULO_BORRADOS_RUNPYTHON.md) | Oráculo: `run_python` y archivos borrados entran en la foto de cambios (tests unitarios) |
| [CAMBIOS_2026-12-23_VERIFY_FAIL_CLOSED.md](CAMBIOS_2026-12-23_VERIFY_FAIL_CLOSED.md) | `auto --verify` fail-closed: parche del working tree y rechazo si no se puede verificar |
| [MEDICION_PLANIFICACION_AB_N30_2026-12-23.md](MEDICION_PLANIFICACION_AB_N30_2026-12-23.md) | Réplica del A/B plano vs jerárquico n=30: 30/30 ambos, 4× peticiones, 0 fallbacks |
| [MEDICION_ESPECIALIZACION_CAPAS_2026-12-23.md](MEDICION_ESPECIALIZACION_CAPAS_2026-12-23.md) | Ciclo 21: LoRA solo en capas 16–23 empeora (id 3/32 vs 13/32, p=0,002); resultado negativo publicado |
| [CAMBIOS_2026-12-23_ESTRATEGIA_CAPACIDAD.md](CAMBIOS_2026-12-23_ESTRATEGIA_CAPACIDAD.md) | Preflight de capacidad: omite hipótesis <50 % de parámetros del mejor antes de gastar GPU (activo en ciclo 22) |
| [ESTRATEGIAS_ESPECIALIZACION_2026-12-23.md](ESTRATEGIAS_ESPECIALIZACION_2026-12-23.md) | Estrategias exitosas y fallidas de especialización, evidencia local y referencias primarias |
| [CAMBIOS_2026-12-23_REGLA_PRIMERA_IA_AGENTES.md](CAMBIOS_2026-12-23_REGLA_PRIMERA_IA_AGENTES.md) | Regla Primera: prioridad oficial de saber, investigar y entrenar sobre IA, agentes y arneses |
| [CAMBIOS_2026-12-24_REGLA34_GRADUALIDAD.md](CAMBIOS_2026-12-24_REGLA34_GRADUALIDAD.md) | Regla 34: gradualidad **opcional** en diseño, entrenamiento y evaluación; el operador puede parar/continuar o pedir una corrida completa sin presión; `eval_loss` parcial no es evidencia |
| [CAMBIOS_2026-12-24_REGLA35_UMBRAL_REFERENCIA.md](CAMBIOS_2026-12-24_REGLA35_UMBRAL_REFERENCIA.md) | Regla 35: umbral de rechazo anclado al modelo frontera-adyacente (`provider/refuseless` / `deepseek-v4.1-flash-fast`); `T ≤ R`, descalibrado si no se mide; acreditar sí puede superar el ancla |
| [UMBRAL_REFERENCIA_CALIDAD_2026-12-24.md](UMBRAL_REFERENCIA_CALIDAD_2026-12-24.md) | Ficha del ancla: identidad fijada, `R(P_batalla)`=0/5 con cloud 5/5 parches, deuda de calibración y qué no autoriza |
| [DISENO_ESCALERA_CALIBRADA_2026-12-24.md](DISENO_ESCALERA_CALIBRADA_2026-12-24.md) | Banco de desarrollo por mutación con tests públicos (L1–L3) para encontrar un umbral de 30–70 % (IRT) y medir ahí el 3B; no sustituye la puerta de 29 |
| [PREREGISTRO_ESCALERA_CALIBRADA_2026-12-24.md](PREREGISTRO_ESCALERA_CALIBRADA_2026-12-24.md) | Pre-registro H1–H3 de la escalera: monotonía, banda 30–70 % y brecha de tamaño; criterios de falsación y reglas de no ajuste |
| [ANTITRAMPA_2026-12-24.md](ANTITRAMPA_2026-12-24.md) | Invariantes anti-trampa, 960 prompts sin fuga del oráculo, factibilidad medida con `deepseek-v4.1-flash-fast` y `openrouter/free`, y qué invalidaría una corrida |
| [MEDICION_ARNEZ_OPENCODE_2026-12-24.md](MEDICION_ARNEZ_OPENCODE_2026-12-24.md) | El cuello era el andamiaje: ancla 0/6 en bloque → **6/6** en OpenCode; lightning 5/6; 3B local sigue 0; ultra no disponible (404) |
| [ESTRATEGIA_14_ARNEZ_LAI_2026-12-24.md](ESTRATEGIA_14_ARNEZ_LAI_2026-12-24.md) | El arnés del proyecto es **lai**; OpenCode solo como techo de referencia. Plan L1–L4 (guardarraíl de tests, bucle con tests públicos, etapas, 29) |
| [INVESTIGACION_14_TRAYECTORIAS_2026-12-24.md](INVESTIGACION_14_TRAYECTORIAS_2026-12-24.md) | Por qué fallaron P4/P5/D1+D2 (parches) y plan T1–T5: entrenar **trayectorias** verificadas con profesor local (MenteE 3B, SWE-smith, SWE-Lego) |
| [MEDICION_LOCALES_ARNEZ_LAI_2026-12-25.md](MEDICION_LOCALES_ARNEZ_LAI_2026-12-25.md) | Barrido local completo: ref. cloud 5/6, `qwen3:8b` 1/6, Nanbeige 1/3, resto 0; H-a a H-d **falsadas**; el cuello es el modelo |
| [INVESTIGACION_14_TRAYECTORIAS_II_2026-12-25.md](INVESTIGACION_14_TRAYECTORIAS_II_2026-12-25.md) | MenteE 3B con 53.567 trayectorias **bajó** HumanEval 94→50 % por pérdida en todos los roles; T1 exige **assistant-only loss** y guardián de capacidad base |
| [MEDICION_T1A_TRAYECTORIAS_2026-12-25.md](MEDICION_T1A_TRAYECTORIAS_2026-12-25.md) | T1a **negativo**: 64 sitios, **0 trayectorias** con test verde; el profesor local 8B no enseña lo que el 3B debe aprender. 14 sigue 45 |
| [LOG_PROFESOR_CLOUD_REGLA29_2026-12-25.md](LOG_PROFESOR_CLOUD_REGLA29_2026-12-25.md) | Excepción Regla 29 acotada: profesor NVIDIA/openrouter solo para trayectorias, cuota ≤600 llamadas, sin datos privados, verificación local |
| [PREREGISTRO_T1A_DEV6_2026-12-25.md](PREREGISTRO_T1A_DEV6_2026-12-25.md) | Pre-registro T1c/E8: guardián L1 ≥5/9 y retenidos ≥1/8; solo si pasa, cribado Dev6 ≥2/6 y ≥4/6 parches; n=29 solo tras Gate C |
| [PREREGISTRO_T1A_N29_2026-12-25.md](PREREGISTRO_T1A_N29_2026-12-25.md) | Pre-registro condicional de la corrida pareada n=29 S0-válidas: ≥6/29 netas, 0 regresiones, McNemar p<0,05; baseline congelado 0/29 |
| [MEDICION_T1A_E8_2026-12-25.md](MEDICION_T1A_E8_2026-12-25.md) | T1a-E8: 8 épocas, guardián L1 5/9 y retenidos 3/8; **Dev6 0/6 resueltas, 4/6 parches** → Gate C falla; no se corre n=29; 14 sigue 45 |
| [ESTRATEGIA_14_2026-12-25.md](ESTRATEGIA_14_2026-12-25.md) | Estado tras T1a-E8: tabla de objetivos, calificación parcial, tiempo honesto (~2–3 h) y siguiente hipótesis T1b (repro/test público + selección); 14 sigue 45 |
| [CAMBIOS_2026-12-25_T1A_E8.md](CAMBIOS_2026-12-25_T1A_E8.md) | Cambio documental y de estado de T1a-E8: antes/después, Gate C 0/6, registro SWE y verificación; sin cambios de código de producto |
| [PREREGISTRO_T1B_2026-12-25.md](PREREGISTRO_T1B_2026-12-25.md) | Pre-registro T1b: 3 candidatos E8 y selección por tests públicos, sin oráculo oculto; Gate C ≥2/6 y ≥4/6 parches, luego n=29 |
| [MEDICION_T1B_2026-12-25.md](MEDICION_T1B_2026-12-25.md) | T1b: 3 candidatos + selección por tests públicos; Dev6 6/6 parches, **0/6 resueltas**; `django-13417` 2/2 F2P pero 27 P2P rotos; Gate C falla, no n=29; 14 sigue 45 |
| [CAMBIOS_2026-12-25_T1B.md](CAMBIOS_2026-12-25_T1B.md) | Cambio del arnés T1b (`edits_multi`) y su medición: antes/después, verificación y límites; sin cambios de producto |
| [PREREGISTRO_T1C_2026-12-25.md](PREREGISTRO_T1C_2026-12-25.md) | Pre-registro T1c: reparación con feedback de tests públicos (2 rondas), sin oráculo oculto; Gate C ≥2/6 y ≥4/6 parches |
| [MEDICION_T1C_2026-12-25.md](MEDICION_T1C_2026-12-25.md) | T1c: feedback de tests públicos; Dev6 **0/6 resueltas**, 5/6 parches; la reparación no convierte casi-aciertos; Gate C falla, no n=29; 14 sigue 45 |
| [CAMBIOS_2026-12-25_T1C.md](CAMBIOS_2026-12-25_T1C.md) | Cambio del arnés T1c (feedback de tests públicos) y su medición: antes/después, verificación y límites; sin cambios de producto |
| [PREREGISTRO_T1D_2026-12-25.md](PREREGISTRO_T1D_2026-12-25.md) | Pre-registro T1d: self-test generado desde el issue (debe fallar antes), usado para seleccionar 3 candidatos; Gate C ≥2/6 y ≥4/6 parches |
| [INVESTIGACION_14_TRAYECTORIAS_III_2026-12-25.md](INVESTIGACION_14_TRAYECTORIAS_III_2026-12-25.md) | CodeFuse-Agent: 88 % con self-tests y 35,7 % de falsa confianza; consolidar tests de varias trayectorias y ordenar parches; base de T1e |
| [PREREGISTRO_T1E_2026-12-25.md](PREREGISTRO_T1E_2026-12-25.md) | Pre-registro T1e: consolidar 3 self-tests y ordenar candidatos por pass-rate; se activa solo si T1d falla; Gate C ≥2/6 |
| [MEDICION_T1D_2026-12-25.md](MEDICION_T1D_2026-12-25.md) | T1d: self-test generado desde el issue; Dev6 **0/6 resueltas**, 4/6 parches; reproducía en 4 tareas pero ningún candidato lo pasó; Gate C falla, no n=29 |
| [CAMBIOS_2026-12-25_T1D.md](CAMBIOS_2026-12-25_T1D.md) | Cambio del arnés T1d (self-test) y su medición: antes/después, verificación y límites; sin cambios de producto |
| [PREREGISTRO_T2_MINI_CODER_2026-12-25.md](PREREGISTRO_T2_MINI_CODER_2026-12-25.md) | Pre-registro T2: `mini-coder-1.7b` (MIT, 18,6 % publicado en SWE-bench Bash) con arnés bash local; Gate C ≥2/6 |
| [PREREGISTRO_T3_MINI_SWE_AGENT_2026-12-27.md](PREREGISTRO_T3_MINI_SWE_AGENT_2026-12-27.md) | Pre-registro T3: mismo `mini-coder-1.7b` con mini-swe-agent nativo (100 pasos, dataset Dev6 saneado); Gate C ≥2/6 |
| [PREREGISTRO_T3_N29_2026-12-27.md](PREREGISTRO_T3_N29_2026-12-27.md) | Pre-registro condicional n=29 para T3: ≥6/29 netas, 0 regresiones, McNemar p<0,05; solo si T3 pasa Dev6 |
| [PREREGISTRO_T4_HINT_SEARCH_2026-12-28.md](PREREGISTRO_T4_HINT_SEARCH_2026-12-28.md) | Pre-registro T4: búsqueda determinista de pistas del issue + guardas de código, validada con tests públicos; Gate C ≥2/6 |
| [PREREGISTRO_T4_N29_2026-12-28.md](PREREGISTRO_T4_N29_2026-12-28.md) | Pre-registro n=29 de T4 tras pasar Gate C: ≥6/29 netas, 0 regresiones, McNemar p<0,05 |
| [MEDICION_T4_HINT_SEARCH_2026-12-28.md](MEDICION_T4_HINT_SEARCH_2026-12-28.md) | T4: pistas + guardas deterministas y fallback 3B; Dev6 **2/6 resueltas** (Gate C); n=29 **3/29 resueltas** (2 pista/guarda + 1 fallback), McNemar p=0,25 → puerta n=29 falla; 14 sigue 45/100 |
| [CAMBIOS_2026-12-28_T4_HINT_SEARCH.md](CAMBIOS_2026-12-28_T4_HINT_SEARCH.md) | Cambio del arnés T4 (hint_search) y su medición; sin cambios de tests del producto |
| [MEDICION_T2_MINI_CODER_2026-12-27.md](MEDICION_T2_MINI_CODER_2026-12-27.md) | T2: `mini-coder-1.7b` + arnés bash local; Dev6 **0/6 resueltas**, 5/6 parches; django-13417 2/2 F2P y 25 P2P rotos; Gate C falla |
| [CAMBIOS_2026-12-27_T2_MINI_CODER.md](CAMBIOS_2026-12-27_T2_MINI_CODER.md) | Cambio del modelo/arnés T2 y su medición; sin cambios de tests del producto |
| [MEDICION_T3_MINI_SWE_AGENT_2026-12-27.md](MEDICION_T3_MINI_SWE_AGENT_2026-12-27.md) | T3: `mini-coder-1.7b` + mini-swe-agent nativo; Dev6 **0/6 resueltas**, 2/6 parches, 4 vacías; django-13417 F2P 2/2 y P2P 0,911; Gate C falla |
| [CAMBIOS_2026-12-27_T3.md](CAMBIOS_2026-12-27_T3.md) | Cambio del arnés T3 (mini-swe-agent nativo) y su medición; sin cambios de producto |
| [PREREGISTRO_T5_DEV6_2026-12-28.md](PREREGISTRO_T5_DEV6_2026-12-28.md) | Pre-registro T5: corrida Dev6 (`t5_focus`); Gate C ≥2/6 resueltas y ≥4/6 parches |
| [MEDICION_T5_FOCUS_2026-12-28.md](MEDICION_T5_FOCUS_2026-12-28.md) | T5 Focus n=29: **6/29 resueltas**, McNemar p=0,03125 → puerta n=29 cumple; categoría 14 sube 45→78 |
| [PREREGISTRO_T5_N29_2026-12-28.md](PREREGISTRO_T5_N29_2026-12-28.md) | Pre-registro condicional n=29 de T5: ≥6/29 netas, 0 regresiones, McNemar p<0,05; solo si Dev6 pasa Gate C |
| [PREREGISTRO_T6_13_2026-12-28.md](PREREGISTRO_T6_13_2026-12-28.md) | Pre-registro T6: especialización con modelos ≤3B para SWE (OOD-C); categoría 13 65→objetivo ≥70 |
| [PREREGISTRO_T7_LOCATE_2026-12-30.md](PREREGISTRO_T7_LOCATE_2026-12-30.md) | Pre-registro T7: localización determinista inyectada en `t5_focus` (única variable); ≥7/30 sin regresiones para 14→80, con falsación escrita antes de medir |
| [ESTRATEGIA_PUNTAJES_2026-12-30.md](ESTRATEGIA_PUNTAJES_2026-12-30.md) | Estrategia de mejora de las 20 categorías <90 (excluye #13 y #14 por decisión del operador): tabla tarea/objetivo/estado/avance/calificación parcial por categoría con la próxima acción concreta pre-registrada de cada una |
| [PREREGISTRO_T6_DEFECTS_2026-12-28.md](PREREGISTRO_T6_DEFECTS_2026-12-28.md) | Pre-registro T6: corrección de defectos conocidos en T5 Focus n=29 |
| [PREREGISTRO_T6_FIXES_2026-12-28.md](PREREGISTRO_T6_FIXES_2026-12-28.md) | Pre-registro T6: re-ejecución T5 Focus n=29 con guardas; mantener o superar 78/100 |
| [PREREGISTRO_ESTANCAMIENTO_H9_NOPROGRESO_2026-12-29.md](PREREGISTRO_ESTANCAMIENTO_H9_NOPROGRESO_2026-12-29.md) | Pre-registro H9: presupuesto de no-progreso sin edición (#9); Reglas 15/18/21/22/24/26/31 |
| [CAMBIOS_2026-12-29_LINT_CARGO_DOCS.md](CAMBIOS_2026-12-29_LINT_CARGO_DOCS.md) | Lint 71→0 (ruff 0.15.2/0.17.6), fix E0432 de `elara-active-inference`/`aprender-train` en Windows e índice de 7 docs; antes/después y fuentes Regla 17 |
| [CAMBIOS_2026-12-30_DEFECTOS_LAI_CODE_FIX_PLAN.md](CAMBIOS_2026-12-30_DEFECTOS_LAI_CODE_FIX_PLAN.md) | 3 defectos medidos en pruebas locales arreglados: `code` valida por extensión (rustc/node), `plan generate` respeta `--model` + exit codes, `fix` con ruff y sin éxito falso; 832/0 tests |
| [CAMBIOS_2026-12-30_REPARACION_CORRECTIVA_T5.md](CAMBIOS_2026-12-30_REPARACION_CORRECTIVA_T5.md) | Reparación correctiva determinista T5 (mpl-26466/sk-25232/sk-13439): `correct_candidate` corrige en vez de filtrar; 464/0 tests, lint 0; medición n=29 pendiente (modelo solo en kubuntu) |
| [CAMBIOS_2026-12-30_FUSION_WINDOWS.md](CAMBIOS_2026-12-30_FUSION_WINDOWS.md) | Fusión fast-forward de `origin/windows` (16 commits) en `main` con reconciliación de 4 archivos locales: fila `t5-focus-n30-real` (6/30), tablero, pre-registro (corrida OOD-C previa conservada como histórica) y registro regenerado; 852/0 Rust + 27/0 pytest, sin cambio de notas |
| [CAMBIOS_2026-12-30_REGLA36_APERTURA_EVIDENCIA.md](CAMBIOS_2026-12-30_REGLA36_APERTURA_EVIDENCIA.md) | Regla 36 — apertura a insumos externos y superación del propio entrenamiento: texto con enmiendas E1–E8 (subordinación a P0/jerarquía, anti-inyección P0.13, límites honestos, registro de alcance, sin secretos, nunca oráculo, licencias, última palabra humana); numeración 1–36, 6 docs + checker actualizados |
| [CAMBIOS_2026-12-31_REGLA37_MODELOS_LOCALES_DESARROLLO.md](CAMBIOS_2026-12-31_REGLA37_MODELOS_LOCALES_DESARROLLO.md) | Regla 37 — modelos locales y entrenados de LAI para mejorar el desarrollo de LAI: uso por defecto en la ingeniería propia + procesos que lo garanticen (servicio especialización KPIs, evaluación previa a adopción, routing medido, herramientas integradas, revisión de progreso); numeración 1–37, 6 docs + checker actualizados |
| [CAMBIOS_2026-12-31_SERVICIO_REGLA30_KPIS.md](CAMBIOS_2026-12-31_SERVICIO_REGLA30_KPIS.md) | Guards fail-closed del servicio Regla 30 + `service_kpis()` en progress_review; 33 tests, progress_review CUMPLE |
| [CAMBIOS_2026-12-31_GENERACION_PROYECTOS_ROBUSTA.md](CAMBIOS_2026-12-31_GENERACION_PROYECTOS_ROBUSTA.md) | Cambio de generación robusta de proyectos (antes/después, evidencia local) |
| [CAMBIOS_2026-12-31_REQ057_059_ACTIVE_INFERENCE.md](CAMBIOS_2026-12-31_REQ057_059_ACTIVE_INFERENCE.md) | REQ-057/059 inferencia activa: `reduce_hypotheses` (VFE, 5 tests) + telemetría VFE/EIG en `cmd_auto` (Wilson 95% CI, PRELIMINAR si n<30) |
| [CAMBIOS_2027-01-01_CONFIG_CLI.md](CAMBIOS_2027-01-01_CONFIG_CLI.md) | Paridad CLI (Tema 1): `lai config` portado a Rust (get/set/list/edit, `./.lai/config.json` o `--global`), 6 tests, texto obsoleto del roadmap corregido con evidencia de `lai --help` |
| [CAMBIOS_2027-01-01_MEMORIA_TEMA15.md](CAMBIOS_2027-01-01_MEMORIA_TEMA15.md) | Memoria 4-tier (Tema 15/REQ-040): invalidación por archivo editado (`invalidate_by_file_change`), evento `MemoryLookup` + hit-rate por tier en `auto`/`metrics`, 4 tests nuevos |
| [CAMBIOS_2027-01-01_MEMORIA_PLAN_EXECUTE.md](CAMBIOS_2027-01-01_MEMORIA_PLAN_EXECUTE.md) | Memoria episódica en `plan execute` y subagentes (Tema 15/REQ-040): `query_episodic_memory_for_prompt`, inyección en prompts/hojas/replan, invalidación por ediciones de hojas, entrada episódica del plan, 6 tests nuevos |
| [CAMBIOS_2027-01-01_VERIFICACION_EXTERNA_TIMEOUT_CACHE.md](CAMBIOS_2027-01-01_VERIFICACION_EXTERNA_TIMEOUT_CACHE.md) | Verificación externa: timeout real con kill de árbol, router SMT z3/cvc5 con timeout escalonado y caché local SQLite conservadora (solo Safe/Unsafe, clave por identidad/args/fuente/dependencias); `required` respetado; tests nuevos |
| [CAMBIOS_2027-01-01_REQ058_ROUTER_EIG.md](CAMBIOS_2027-01-01_REQ058_ROUTER_EIG.md) | REQ-058: sondas del bucle `lai repair` ordenadas por EIG (`plan_repair_diagnostic_probes`, verosimilitud `A[a]` por sonda, creencias del error), ejecución de la sonda de mayor EIG antes del primer prompt LLM, recalibración de `B` ligada al adaptador (`recalibrate_after_adapter`); 15 tests nuevos/pasados, clippy limpio |
| [CAMBIOS_2027-01-01_REGLA39_CAPACIDAD_MINIMA_ARCHIVOS.md](CAMBIOS_2027-01-01_REGLA39_CAPACIDAD_MINIMA_ARCHIVOS.md) | Regla 39 — capacidad mínima verificable de creación/edición de archivos de código (suelo `hola.py` de extremo a extremo); numeración 1–39, 7 docs + `check_metarules.py` actualizados; fuentes globales (Reglas 17/25) |
| [CAMBIOS_2027-01-01_REQ056_BUCLE_PROPOSICION_REFUTACION.md](CAMBIOS_2027-01-01_REQ056_BUCLE_PROPOSICION_REFUTACION.md) | REQ-056: bucle real `lai hypothesize` (LLM local propone A/B/C → `GenerativeMatrices::validate` → `ActiveInferenceEngine` → `efe_plan(1)` → refutación `P<1/num_obs` → reconsulta con evidencia acumulada); matriz inválida ⇒ `Rechazado` nunca aceptado; atribución arXiv:2512.21129 corregida (Wen → Friston et al. 2025); 11 tests nuevos |
| [CAMBIOS_2027-01-01_REGLA39_HOLA_PY_E2E.md](CAMBIOS_2027-01-01_REGLA39_HOLA_PY_E2E.md) | Regla 39 — prueba E2E `hola.py` con modelo LoRA local + arnés `lai auto`: servidor loopback (`serve_local_adapter.py`), orquestador `check_regla39_hola.py`; v13/v14 NO_CUMPLE, `adapter-v15-stop` **CUMPLE** canónico (`hola`→`hola desde lai`) + variante (`saludo.py`: `buenos dias`→`buenas tardes`), oráculo print y cierre temprano del arnés, n=2 PRELIMINAR (`regla39_tmp_*`) |
| [CAMBIOS_2027-01-02_VERSION_CLI.md](CAMBIOS_2027-01-02_VERSION_CLI.md) | Paridad CLI (Tema 1): `lai version` portado a Rust (variante `Commands::Version`, `lai <VERSION>` de Cargo.toml), test de parseo, stats 43→44 subcomandos |
| [CAMBIOS_2027-01-02_REGLA37_PLAN.md](CAMBIOS_2027-01-02_REGLA37_PLAN.md) | Regla 37: plan completo de mejora (F0–F6), adición de fuentes verificadas multi-región (Reglas 17/25), índice actualizado; sin cambios de código ni del texto de la regla |
| [CAMBIOS_2027-01-02_REGLA37_ROUTING_PERFIL.md](CAMBIOS_2027-01-02_REGLA37_ROUTING_PERFIL.md) | Regla 37: perfil medido H2 integrado en `lai_models.json`, checker `_process_c` endurecido (coherencia con la evidencia, no subcadena), tests 6→8 y contrato Rust verificado; proceso c → CUMPLE (veredicto 3/5) |
| [CAMBIOS_2026-12-31_REGLA38_MEJORA_ACUMULATIVA.md](CAMBIOS_2026-12-31_REGLA38_MEJORA_ACUMULATIVA.md) | Regla 38 — mejora acumulativa con verificación permanente (anti-regresión): toda corrección deja un check que falla antes/pasa después; numeración 1–38, 6 docs + checker actualizados |
| [PREREGISTRO_V12_LOCAL_2026-12-31.md](PREREGISTRO_V12_LOCAL_2026-12-31.md) | Pre-registro de la corrida local v12 (tool-call, misma vara) |
| [PREREGISTRO_REGLA39_GENERALIZACION_2027-01-02.md](PREREGISTRO_REGLA39_GENERALIZACION_2027-01-02.md) | Regla 39 — pre-registro de suite held-out (4 pares/8 pasos, nombres/mensajes ausentes del corpus v11/v15): predicción 4/4, falsación cualquier fallo; resultado real NO_CUMPLE 3/4 pares, 7/8 pasos (Wilson 95 %), fallo `suma` edit, PRELIMINAR n<30 |
| [PREREGISTRO_REGLA39_V16_LITERALES_2027-01-02.md](PREREGISTRO_REGLA39_V16_LITERALES_2027-01-02.md) | Regla 39 — pre-registro v16: dataset de 96 muestras de edición de literales exactos (`read_file → edit` completo con operadores/`=`), disjunto de nombres/mensajes `.py` de la suite v15 (auditoría mecánica), entrenamiento resume de `adapter-v15-stop` con una sola variable; evaluación fijada en la suite v15 + E2E sin olvido, predicción 4/4 pares y 8/8 pasos, falsación cualquier fallo, n<30 PRELIMINAR (la suite ya observada es regresión, no generalización fresca) |
| [INVESTIGACION_REGLA39_FUENTES_2027-01-02.md](INVESTIGACION_REGLA39_FUENTES_2027-01-02.md) | Regla 39/17/25 — investigación de fuentes primarias verificadas (fetch arXiv): fine-tune de SLMs para tool calling (arXiv:2512.15943, workshop AAAI 2026), recuperación ante interrupciones de tools —TRIAL— (arXiv:2612.23508, AAAI 2027 peer-review), copia exacta de spans —CopyGen— (arXiv:2610.28393, NeurIPS 2026), QLoRA internalizando tools (arXiv:2605.17774, preprint); traducción a medición local v16/v17 y candidato dataset de recuperación de errores de tool |
| [PREREGISTRO_LORA_V13_2026-12-31.md](PREREGISTRO_LORA_V13_2026-12-31.md) | Pre-registro LoRA v13 (flywheel_v10, 174 filas, lr 1e-4, early stopping): criterio A1–A4 de no-regresión antes de entrenar (Reglas 17/18/34) |
| [MEDICION_LORA_V13_2027-01-01.md](MEDICION_LORA_V13_2027-01-01.md) | LoRA v13 (flywheel_v10, 174 filas): 11/12 = 11/12 vs base (gained 1/lost 1, McNemar p=1,0), control 27/100, A1–A4 cumplidos; paridad validada sin regresión neta |
| [MEDICION_V12_LOCAL_2026-12-31.md](MEDICION_V12_LOCAL_2026-12-31.md) | v12 local: tool-call 58/62 = 93,55 % (McNemar p=6,9e-18 vs v11) |
| [HALLAZGOS_ENTRENAMIENTO_2026-12-31.md](HALLAZGOS_ENTRENAMIENTO_2026-12-31.md) | Hallazgos de entrenamiento locales (LoRA/QLoRA, datasets, validación) |
| [PREREGISTRO_ESTANCAMIENTO_H8_2026-12-30.md](PREREGISTRO_ESTANCAMIENTO_H8_2026-12-30.md) | Pre-registro H8: detección de estancamiento (Reglas 15/18) |
| [PREREGISTRO_JERARQUICA_H9_2026-12-30.md](PREREGISTRO_JERARQUICA_H9_2026-12-30.md) | Pre-registro H9: planificación jerárquica (Reglas 15/18) |
| [PREREGISTRO_EDICION_H10_2026-12-30.md](PREREGISTRO_EDICION_H10_2026-12-30.md) | Pre-registro H10: edición de código con modelo local (Reglas 15/18) |
| [REVISION_PROGRESO_2026-12-31.md](REVISION_PROGRESO_2026-12-31.md) | Revisión de progreso 2026-12-31 (Regla 32): 26 temas, KPIs servicio, CUMPLE |
| [REVISION_PROGRESO_2027-01-01.md](REVISION_PROGRESO_2027-01-01.md) | Revisión de progreso 2027-01-01 (Regla 32): 26 temas, KPIs servicio, CUMPLE |
| [MEDICION_T1E_2026-12-25.md](MEDICION_T1E_2026-12-25.md) | T1e: consolidar 3 self-tests; Dev6 **0/6 resueltas**, 5/6 parches; ningún candidato pasa ningún self-test; Gate C falla, no n=29 |
| [CAMBIOS_2026-12-25_T1E.md](CAMBIOS_2026-12-25_T1E.md) | Cambio del arnés T1e (consolidación de self-tests) y su medición; sin cambios de producto |
| [CAMBIOS_2026-12-23_DESAFIOS_IA.md](CAMBIOS_2026-12-23_DESAFIOS_IA.md) | Banco ejecutable de desafíos de IA, dataset y evaluación base vs adaptador (piloto) |
| [MEDICION_DESAFIOS_IA_2026-12-23.md](MEDICION_DESAFIOS_IA_2026-12-23.md) | Piloto: base 2/3, adaptador agresivo 0/3 (olvido), conservador 2/3; sin mejora demostrada |
| [PREREGISTRO_DESAFIOS_IA_2026-12-23.md](PREREGISTRO_DESAFIOS_IA_2026-12-23.md) | Pre-registro de la campaña confirmatoria n≥30 con control de olvido |
| [PREREGISTRO_REQUISITOS_REALES_N47_2026-12-23.md](PREREGISTRO_REQUISITOS_REALES_N47_2026-12-23.md) | Censo de requisitos n=47 tras añadir REQ-062; umbrales y regla de no ajuste |
| [INVESTIGACION_ENTRENAMIENTO_DESAFIOS_IA_2026-12-23.md](INVESTIGACION_ENTRENAMIENTO_DESAFIOS_IA_2026-12-23.md) | Causa raíz del adaptador sin mejora: 3 pasos, `lora_B`≈0,003 y test saturado; estrategia |
| [MEDICION_LAI_KNOWLEDGE_2026-12-23.md](MEDICION_LAI_KNOWLEDGE_2026-12-23.md) | Piloto Q&A LAI: base 1/8, adaptador 0/8; el fine-tuning con 20 ejemplos no instala conocimiento |
| [PREREGISTRO_LAI_KNOWLEDGE_2026-12-23.md](PREREGISTRO_LAI_KNOWLEDGE_2026-12-23.md) | Pre-registro confirmatorio: RAG vs fine-tuning con ≥30 preguntas y rúbrica con cita |
| [CAMBIOS_2026-12-23_REVISION_SERVICIO_ENTRENAMIENTO.md](CAMBIOS_2026-12-23_REVISION_SERVICIO_ENTRENAMIENTO.md) | Revisión humana del casi-acierto del ciclo 22 y reanudación del servicio en `mode=train` (ciclo 24) |
| [CAMBIOS_2026-12-23_EVIDENCIA_Y_ESTADO.md](CAMBIOS_2026-12-23_EVIDENCIA_Y_ESTADO.md) | Matriz de evidencia + checker, estado vivo generado y pre-registro de multiplicidad; sin cambiar notas |
| [CAMBIOS_2026-12-23_RIGOR_ESTADISTICO_Y_ESTADO.md](CAMBIOS_2026-12-23_RIGOR_ESTADISTICO_Y_ESTADO.md) | Rigor estadístico (H4 McNemar/IC, H2/H3/H6, multiplicidad), estado vivo del servicio en error y etiquetas del Roadmap; sin cambiar notas |
| [CAMBIOS_2026-12-23_ETIQUETAS_DE_ESTADO.md](CAMBIOS_2026-12-23_ETIQUETAS_DE_ESTADO.md) | Cierre de etiquetas sobreafirmadas en tablero, Roadmap, índices y planes: H4 criterio puntual, H2 marginal sin b/c, pilotos SWE 0/5 invalidados, ciclo 9 nominal con multiplicidad; sin cambiar notas |
| [PREREGISTRO_MOE_VS_DENSO_2026-12-23.md](PREREGISTRO_MOE_VS_DENSO_2026-12-23.md) | Hipótesis: MoE pequeño optimizado/entrenado vs denso 3B sin optimizar; brazos, métricas y falsación |
| [PREREGISTRO_ESPECIALIZACION_RECETA_2026-12-23.md](PREREGISTRO_ESPECIALIZACION_RECETA_2026-12-23.md) | Receta de especialización ajustada (datos, lr, rank, validación) y falsación |
| [MEDICION_ESPECIALIZACION_RECETA_2026-12-23.md](MEDICION_ESPECIALIZACION_RECETA_2026-12-23.md) | Resultado: 4/21 en base, especializado, enfocado y 3B; 0 discordancias, sin mejora |
| [PREREGISTRO_CURRICULUM_IA_2026-12-23.md](PREREGISTRO_CURRICULUM_IA_2026-12-23.md) | Currículo sintético por familia: 160 train / 40 test, hipótesis y falsación |
| [PREREGISTRO_CURRICULUM_OOD_2026-12-23.md](PREREGISTRO_CURRICULUM_OOD_2026-12-23.md) | Test OOD de 40 tareas y transferencia exploratoria a 2 familias nuevas; hipótesis, falsación y regla de no ajuste |
| [MEDICION_CURRICULUM_IA_2026-12-23.md](MEDICION_CURRICULUM_IA_2026-12-23.md) | **Mejora real**: base 14/40 → adaptado 40/40 en 4-bit (McNemar p=2,98e-8); el 31/40 fp16 era artefacto de precisión |
| [MEDICION_CURRICULUM_OOD_2026-12-23.md](MEDICION_CURRICULUM_OOD_2026-12-23.md) | OOD familias entrenadas 16/40 → 40/40 (p=1,19e-7); transferencia a familias nuevas 8/20 → 0/20 (negativo publicado) |
| [PREREGISTRO_CURRICULUM_V2_2026-12-23.md](PREREGISTRO_CURRICULUM_V2_2026-12-23.md) | Currículo v2 de 6 familias, enmienda de ventana a 512 y OOD-B con semilla nueva |
| [MEDICION_CURRICULUM_V2_2026-12-23.md](MEDICION_CURRICULUM_V2_2026-12-23.md) | **v2 corrige el olvido**: OOD-B base 24/60 → v1 40/60 → v2 60/60 (p=1,91e-6); sin regresión y softmax/layernorm 10/10 |
| [MEDICION_IA_AVANZADA_2026-12-23.md](MEDICION_IA_AVANZADA_2026-12-23.md) | **Conocimiento avanzado de IA**: base 30/96 → adaptador 96/96 (+68,8 pp, p=2,71e-20); nota 13 60→65 |
| [CAMBIOS_2026-12-23_IA_AVANZADA.md](CAMBIOS_2026-12-23_IA_AVANZADA.md) | Cambio: currículo inicial de IA avanzada, resultado 96/96, nota 13 60→65 y fix de eval batch |
| [ESTRATEGIA_SWE_2026-12-23.md](ESTRATEGIA_SWE_2026-12-23.md) | Estrategia categoría 14: validez S0 → baseline n=30 → localización/edición → reparación verificada → held-out; nota 45 sin cambio |
| [INVESTIGACION_SWE_2026-12-23.md](INVESTIGACION_SWE_2026-12-23.md) | Fuentes primarias SWE: Agentless, modelos pequeños con tools, SWE-Gym/R2E-Gym/SWE-smith/SWE-Flow, Qwen2.5-Coder y contaminación |
| [PREREGISTRO_SWE_EDIT_2026-12-23.md](PREREGISTRO_SWE_EDIT_2026-12-23.md) | Pre-registro S4: especialista local de parches sintéticos con Qwen2.5-Coder-3B, 240/36/60 y McNemar |
| [PLAN_ENTRENAMIENTO_SWE_2026-12-23.md](PLAN_ENTRENAMIENTO_SWE_2026-12-23.md) | S5: investigar y entrenar con repos locales, bugs inyectados, tests y held-out; evaluación como verificación |
| [PREREGISTRO_SWE_S6_2026-12-23.md](PREREGISTRO_SWE_S6_2026-12-23.md) | Pre-registro S6: reparación en repos reales, split por módulo, 200–400 train/60 held-out y criterio SWE n=30 |
| [INVESTIGACION_SWE_SLM_2026-12-24.md](INVESTIGACION_SWE_SLM_2026-12-24.md) | Evidencia primaria para mejorar SWE con ≤3B sin modelos mayores: FLAMES, PSearch, Agentless, RepairAgent |
| [PREREGISTRO_SWE_BUSQUEDA_2026-12-24.md](PREREGISTRO_SWE_BUSQUEDA_2026-12-24.md) | Pre-registro: edición AST de la función objetivo + N candidatos + feedback de tests; éxito = B>A y B≥1/10 |
| [MEDICION_SWE_BUSQUEDA_2026-12-24.md](MEDICION_SWE_BUSQUEDA_2026-12-24.md) | n=20: diff 0/20 vs edición AST 3/20 (p=0,25); aplicabilidad 11/20→19/20; feedback no añade resolución; 14 sigue 45 |
| [PREREGISTRO_SWE_GRANULARIDAD_2026-12-24.md](PREREGISTRO_SWE_GRANULARIDAD_2026-12-24.md) | Pre-registro: adaptador 3B entrenado con pares función→función y contexto compacto; señal = ≥6 tareas más sin regresiones |
| [PREREGISTRO_SWE_FEEDBACK_2026-12-24.md](PREREGISTRO_SWE_FEEDBACK_2026-12-24.md) | Pre-registro P2: reintento greedy con feedback estructurado de tests (test fallido, aserción, esperado/obtenido); puerta ≥8/20 vs single 5/20 |
| [MEDICION_SWE_FEEDBACK_2026-12-24.md](MEDICION_SWE_FEEDBACK_2026-12-24.md) | P2: retry con feedback estructurado **7/20 vs 5/20** (+2, p=0,5, 0 regresiones); puerta ≥8/20 no superada; confundido con acceso a tests vs one-shot; 14 sigue 45 |
| [PREREGISTRO_SWE_CODER3B_2026-12-24.md](PREREGISTRO_SWE_CODER3B_2026-12-24.md) | Pre-registro RP-2026-010: Qwen2.5-Coder-3B-Instruct vs Qwen2.5-3B-Instruct en 20 held-out, puerta ≥11/20 y 0 regresiones |
| [MEDICION_SWE_CODER3B_2026-12-24.md](MEDICION_SWE_CODER3B_2026-12-24.md) | Coder-3B **4/20 vs 5/20** base general (Δ−1, McNemar p=1,0; 1 ganancia, 2 regresiones); H1 refutada en cribado; se conserva base general; 14 sigue 45 |
| [PREREGISTRO_SWE_P3_BASELINE_2026-12-24.md](PREREGISTRO_SWE_P3_BASELINE_2026-12-24.md) | Pre-registro RP-2026-011: baseline válido n=30 con oráculo oculto, sin `FAIL_TO_PASS` en prompt/`LAI_TEST_CMD`, artefactos aislados por brazo y S0 auditable |
| [PREREGISTRO_SWE_REAL_3B_2026-12-24.md](PREREGISTRO_SWE_REAL_3B_2026-12-24.md) | Pre-registro RP-2026-012: especialización 3B con 328 parches gold reales del split train (conan/celery/compose), repos disjuntos; puerta ≥6 ganancias netas y 0 regresiones en n=29 |
| [MEDICION_S0_VALIDEZ_2026-12-24.md](MEDICION_S0_VALIDEZ_2026-12-24.md) | Auditoría S0 completa: **29/30 válidas**; `django__django-10097` inválida (gold no resuelve, no-op deja 431/438 F2P en verde); muestra primaria pasa a 29; 14 sigue 45 |
| [MEDICION_SWE_BASELINE_N30_2026-12-24.md](MEDICION_SWE_BASELINE_N30_2026-12-24.md) | Baseline real ≤3B: **0/29 válidas** (0/30 intentos), 19 parches evaluados, 11 vacíos, 0 infra; sin señal para intervención; 14 sigue 45 |
| [MEDICION_SWE_REAL_3B_2026-12-24.md](MEDICION_SWE_REAL_3B_2026-12-24.md) | P4: adaptador 3B con 328 parches reales **0/29**; control base+block **0/29**; 0 ganancias/regresiones; no transfiere; 14 sigue 45 |
| [MEDICION_SWE_REAL_3B_2026-12-24.md](MEDICION_SWE_REAL_3B_2026-12-24.md) | P4: adaptador 3B con 328 parches reales **0/29**; control base+block **0/29**; 0 ganancias/regresiones; no transfiere; 14 sigue 45 |
| [MEDICION_SWE_GRANULARIDAD_2026-12-24.md](MEDICION_SWE_GRANULARIDAD_2026-12-24.md) | Piloto 37 filas 6/20 vs base 5/20 (p=1,0); **ampliación P0 224 filas: adaptador 8/20 vs base 5/20 (+3, p=0,375, 1 regresión) → puerta no superada/no concluyente; 14 sigue 45**; contexto compacto 5/20 vs archivo 3/20 (p=0,625) |
| [ESTRATEGIA_14_2026-12-24.md](ESTRATEGIA_14_2026-12-24.md) | Plan P0–P3 con modelos ≤3B, rev. 2: **P0/P2 cerrados sin superar puerta**; corrige potencia (a n=30, p<0,05 exige ≥20 pp), paridad de oráculo/información, contaminación y validez del oráculo |
| [CAMINO_14_2026-12-24.md](CAMINO_14_2026-12-24.md) | Bitácora consolidada del camino de la categoría 14: fases, resultados negativos, baseline 0/29, S0 29/30 y piloto P4 de especialización 3B con datos reales |
| [PLAN_RAG_SWE_2026-12-24.md](PLAN_RAG_SWE_2026-12-24.md) | Plan RAG por etapas para categoría 14: corpus train, embeddings/BM25, abstención, contaminación, variantes R0–R4, puertas G0–G4 y presupuesto 2,5–4 h |
| [PLAN_MEJORA_DATOS_14_2026-12-24.md](PLAN_MEJORA_DATOS_14_2026-12-24.md) | Plan de calidad de datos/etapas previas: auditoría P5 (716), contexto AST de función, tests públicos, negativos duros, estratificación y prueba rápida de 90 min |
| [MEDICION_RAG_F0F1_2026-12-24.md](MEDICION_RAG_F0F1_2026-12-24.md) | F0/F1: corpus 2.500 (15 repos) y auditoría de recuperación; same-repo G1 pasa (same_file@5 0,973/0,751), cross-repo falla (0,070/0,038); se prioriza R1 |
| [MEDICION_R1_SAME_REPO_2026-12-24.md](MEDICION_R1_SAME_REPO_2026-12-24.md) | R1 exploratorio: **0/29**, 11 parches/18 vacíos; control 18 parches/0 resueltas; contexto same-repo no ayuda; 14 sigue 45 |
| [MEDICION_P5_CK16_PARCIAL_2026-12-24.md](MEDICION_P5_CK16_PARCIAL_2026-12-24.md) | P5 checkpoint-16: **0/5** en muestra parcial (2 parches, 3 vacíos); sin señal; no es la muestra de 29; 14 sigue 45 |
| [MEDICION_D1D2_2026-12-24.md](MEDICION_D1D2_2026-12-24.md) | D1+D2 (función completa + tests públicos): **0/29**; 13 parches/16 vacíos; sin señal; 14 sigue 45 |
| [PREREGISTRO_SCREEN_MINICPM5_2026-12-24.md](PREREGISTRO_SCREEN_MINICPM5_2026-12-24.md) | Pre-registro del cribado Dev6 con MiniCPM5-2B (2,52B, Apache-2.0): go si ≥2/6 resueltas y ≥4/6 con parche |
| [MEDICION_SCREEN_MINICPM5_2026-12-24.md](MEDICION_SCREEN_MINICPM5_2026-12-24.md) | Cribado MiniCPM5-2B Dev6: **0/6** en `lai auto` y **0/6** en Agentless block; no-go; 14 sigue 45 |
| [ESTRATEGIA_14_RAPIDA_2026-12-24.md](ESTRATEGIA_14_RAPIDA_2026-12-24.md) | Estrategia rápida 14: tabla de objetivos, calificación parcial (ruta ≈39/100), investigación 2026 y plan corto con puerta de parada |
| [PREREGISTRO_SWE_P5_2026-12-24.md](PREREGISTRO_SWE_P5_2026-12-24.md) | Pre-registro P5/P5-716: especialización 3B con 716 parches reales de 8 repos; puerta ≥6/29 netas y 0 regresiones |
| [PLAN_EFECTIVO_14_2026-12-23.md](PLAN_EFECTIVO_14_2026-12-23.md) | Plan go/no-go de 3 h: datos reales, puertas G0–G3, presupuesto y regla de no inflar la nota |
| [PLAN_EFECTIVO_14_V2_2026-12-23.md](PLAN_EFECTIVO_14_V2_2026-12-23.md) | Plan v2 tras S6: profesor local 7B + feedback de tests + destilación 3B; F0–F5 y parada honesta |
| [MEDICION_SWE_S6_PILOTO_2026-12-23.md](MEDICION_SWE_S6_PILOTO_2026-12-23.md) | Piloto S6 real: base 0/20 y adaptador 0/20 (p=1,0); diffs truncados/hunk/semántica; 14 sigue 45 |
| [MEDICION_SWE_S6B_2026-12-24.md](MEDICION_SWE_S6B_2026-12-24.md) | Multi-tarea S5a+S6 y profesor 7B: 0/10 held-out, p=1,0; 3B no generaliza; 14 sigue 45 |
| [ENTREGA_2026-12-24.md](ENTREGA_2026-12-24.md) | Informe de entrega: investigación, artefactos, mejoras (13→65), negativos y límites de 14 |


| [MEDICION_SWE_TRAIN_S5_2026-12-23.md](MEDICION_SWE_TRAIN_S5_2026-12-23.md) | S5a contexto realista: base 5/60 → adaptador 60/60 (p=5,55e-17); componente, no SWE real |

| [MEDICION_SWE_EDIT_2026-12-23.md](MEDICION_SWE_EDIT_2026-12-23.md) | **Componente S4**: base 8/60 → adaptador 60/60 (+86,7 pp, p=4,44e-16); sintético, no SWE real; nota 14 sin cambio |
| [PREREGISTRO_SWE_2026-12-23.md](PREREGISTRO_SWE_2026-12-23.md) | Pre-registro SWE: muestra n=30, `--locate-hint` code-only, Δ≥10 pp y McNemar p<0,05 |
| [EXITOS_VERIFICADOS_2026-12-23.md](EXITOS_VERIFICADOS_2026-12-23.md) | Registro de éxitos con alcance, empates y negativos; estado real del entrenamiento |
| [PLAN_MEJORA_2026-12-21_CONTINUACION.md](PLAN_MEJORA_2026-12-21_CONTINUACION.md) | Huecos accionables del plan maestro: streaming sin fallback silencioso, arnés H9 con log íntegro y tool_errors, n=105 nativo en curso |
| [PREREGISTRO_SWE_LOCATE_HINT_2026-12-21.md](PREREGISTRO_SWE_LOCATE_HINT_2026-12-21.md) | SWE v3: pista determinista de localización (estilo Agentless) |
| [PREREGISTRO_SWE_PILOTO_7B_2026-12-21.md](PREREGISTRO_SWE_PILOTO_7B_2026-12-21.md) | Piloto SWE con el 7B local: ¿el fallo de edición es de tamaño o de andamiaje? |
| [PREREGISTRO_SWE_SCAFFOLD_V2_2026-12-21.md](PREREGISTRO_SWE_SCAFFOLD_V2_2026-12-21.md) | Andamiaje v2 (`--edit-hint` + 15 iteraciones) para el fallo `edit_not_found` del 3B |
| [MEDICION_SWE_PILOTO_3B_2026-12-21.md](MEDICION_SWE_PILOTO_3B_2026-12-21.md) | Piloto SWE 3B: 0/5 parches; el 3B sí emite tool calls, falla en edición (`tool_edit_not_found`, `repeat_identical`); **invalidado como medición del modelo** (binario obsoleto y bug de `working_dir`) |
| [MEDICION_SWE_PILOTO_V10_2026-12-20.md](MEDICION_SWE_PILOTO_V10_2026-12-20.md) | Piloto SWE real de v10: 0/5 parches (0 % [0–43,4 %], PRELIMINAR); el 0,5B no emite ediciones en repos grandes; **invalidado como medición del modelo** (binario obsoleto y bug de `working_dir`) |
| [MEDICION_TAMANOS_2026-12-20.md](MEDICION_TAMANOS_2026-12-20.md) | Comparativo 0,5B/1,5B/3B con la misma receta; 1,5B: Δ=+2,1 pp, p=0,86 (no concluyente) |
| [MEDICION_OOD_C_GPU_2026-12-30.md](MEDICION_OOD_C_GPU_2026-12-30.md) | **Resultado negativo**: adaptador QLoRA NF4 20/270 (7,4 %) vs base 64/270 (23,7 %), Δ −16,3 pp, McNemar p=1,0e-09 → predicción falsada, **#13 sigue 65**; entrenamiento GPU 27,7 min |
| [PREREGISTRO_TAMANOS_2026-12-20.md](PREREGISTRO_TAMANOS_2026-12-20.md) | Pre-registro del comparativo 0,5B/1,5B/3B: misma receta, mismo test, regla de decisión y potencia antes de medir |
| [PREREGISTRO_V10_L2_2026-12-19.md](PREREGISTRO_V10_L2_2026-12-19.md) | Pre-registro L2: 96 tareas de 32 familias nuevas y 5 estilos nuevos; análisis confirmatorio L1+L2 (192 pares) y regla de decisión |
| [PREREGISTRO_REQUISITOS_REALES_2026-12-19.md](PREREGISTRO_REQUISITOS_REALES_2026-12-19.md) | Pre-registro: validar el lint de requisitos con especificaciones reales del repo (categoría 2) |
| [MEDICION_FLYWHEEL_V8_2026-12-19.md](MEDICION_FLYWHEEL_V8_2026-12-19.md) | v8 (107 trayectorias): 13/32 (p=0,00098) y canario v2 5/16; canario v3 familias nuevas 2/16 (p=0,5, mutaciones p=0,235): sin transferencia significativa; nota 13 sigue 55 |
| [MEDICION_ADAPTADOR_V5_V6_2026-12-19.md](MEDICION_ADAPTADOR_V5_V6_2026-12-19.md) | v5 (datos curados) fija `edit`; v6 (balanceado) 1/32 vs 3/32 y p95 18 s vs 116 s: formato y latencia, no cierre |
| [MEDICION_AGENTIC_PASSK_CANARY2_2026-12-18.md](MEDICION_AGENTIC_PASSK_CANARY2_2026-12-18.md) | pass@3 con oráculo perfecto: base 0/16 y v2 1/16 (p=1,0); el fallo del 0,5B es sistemático y repetir no rescata |
| [PREREGISTRO_SWE_REFINADOR_N32_2026-12-18.md](PREREGISTRO_SWE_REFINADOR_N32_2026-12-18.md) | Pre-registro del refinador determinista sobre 32 instancias SWE congeladas, hipótesis y regla de decisión |
| [MEDICION_SWE_REFINADOR_N32_2026-12-18.md](MEDICION_SWE_REFINADOR_N32_2026-12-18.md) | Refinador n=32: baseline 5/32 vs refinado 5/32; rechaza 2/32 que tocan tests; corrige un `apply_failed` por marcador de fin de archivo |
| [MEDICION_SERVING_DIAGNOSTICS_2026-12-17.md](MEDICION_SERVING_DIAGNOSTICS_2026-12-17.md) | Diagnóstico estructurado de serving/tool calling L4: backend, formato native/text/none, errores HTTP/transporte y límites |
| [PREREGISTRO_JERARQUICO_REAL_2026-12-17.md](PREREGISTRO_JERARQUICO_REAL_2026-12-17.md) | Pre-registration: real hierarchical auto run with local model |
| [PREREGISTRO_JERARQUICO_REAL_V2_2026-12-17.md](PREREGISTRO_JERARQUICO_REAL_V2_2026-12-17.md) | Pre-registration: v2 after harness config fix (max_output_tokens 1024, context 8192, timeout 900 s) |
| [PREREGISTRO_JERARQUICO_REAL_V3_2026-12-17.md](PREREGISTRO_JERARQUICO_REAL_V3_2026-12-17.md) | Pre-registration: v3 with max_output_tokens 2048 required by SPEC/PLAN routing |
| [PREREGISTRO_SWE_MUESTRA_PREPARADA_2026-12-14.md](PREREGISTRO_SWE_MUESTRA_PREPARADA_2026-12-14.md) | Pre-registration: SWE run over already-prepared images (availability sample, Regla 18) |
| [MEDICION_THINKING_CALIDAD_3_2026-12-09.md](MEDICION_THINKING_CALIDAD_3_2026-12-09.md) | Measured quality with/without thinking truncation at n=30 (Regla 12/18) |
| [MEDICION_THINKING_CALIDAD_2026-12-09.md](MEDICION_THINKING_CALIDAD_2026-12-09.md) | Measured quality with/without thinking truncation (Regla 14/18) |
| [PREREGISTRO_OLVIDO_LR_BAJO_2026-12-09.md](PREREGISTRO_OLVIDO_LR_BAJO_2026-12-09.md) | Pre-registered prediction and falsification criterion for the low-LR training experiment (Regla 18) |
| [PREREGISTRO_JERARQUICO_2026-12-08.md](PREREGISTRO_JERARQUICO_2026-12-08.md) | Pre-registered hypothesis and falsification criterion for hierarchical planning (Regla 18) |
| [PREREGISTRO_ESPECIALIZACION_2026-12-08.md](PREREGISTRO_ESPECIALIZACION_2026-12-08.md) | Pre-registration: can a specialised 0.5B compete with a generalist 8B? |
| [PREREGISTRO_LORA_2026-12-10.md](PREREGISTRO_LORA_2026-12-10.md) | Pre-registration: LoRA real on CPU for 0.5B specialist, measured with Wilson and McNemar (Regla 18) |

## 4. Project state and pending work

| File | Description |
|------|-------------|
| [ESTADO_VIVO_SERVICIO.md](ESTADO_VIVO_SERVICIO.md) | Estado vivo generado desde `state.json`/`kpis.json`; `scripts/render_live_status.py --check` falla si hay deriva |
| [ESTADO_2026-12-18.md](ESTADO_2026-12-18.md) | **Current** project state: escalera de modelos (0,5B/1.7b/7b), tres palancas de arnés falsadas, SWE 0/8 con causa aislada (`num_ctx` ignorado por Ollama) y pendientes priorizados |
| [ESTADO_2026-12-17.md](ESTADO_2026-12-17.md) | project state: main→windows integration, Windows shell fix, localizer pilot (2026-12-17) |
| [ESTADO_2026-12-15.md](ESTADO_2026-12-15.md) | Previous project state: session advances, honest scorecard and limits (2026-12-15) |
| [ESTADO_2026-12-14.md](ESTADO_2026-12-14.md) | Previous project state: roadmap themes 5/6/8/9/10/15/20 advanced with evidence (2026-12-14) |
| [ESTADO_2026-12-09.md](ESTADO_2026-12-09.md) | Previous project state, measurements, and pending items (2026-12-09) |
| [ESTADO_2026-12-06.md](ESTADO_2026-12-06.md) | Project state and verified capabilities (2026-12-06) |
| [ESTADO_2026-12-05.md](ESTADO_2026-12-05.md) | Project state (2026-12-05) |
| [ESTADO_2026-12-04.md](ESTADO_2026-12-04.md) | Project state: phases 0–5, specialist pipeline, real benchmarks |
| [ESTADO_2026-12-02_LAI_VS_OPENCODE.md](ESTADO_2026-12-02_LAI_VS_OPENCODE.md) | Project state after the gpt-oss robustness work |
| [ESTADO_2026-11-30.md](ESTADO_2026-11-30.md) | Project state and full pending list (2026-11-30) |
| [PENDIENTES_2026-12-17.md](PENDIENTES_2026-12-17.md) | **Current** pending table after integration and localizer pilot (2026-12-17) |
| [PENDIENTES_2026-12-15.md](PENDIENTES_2026-12-15.md) | Previous pending table: what is done and what remains after 2026-12-15 |
| [PENDIENTES_2026-12-09.md](PENDIENTES_2026-12-09.md) | Previous pending table: roadmap items, inherited work and known documentation debt |
| [PENDIENTES_2026-12-06.md](PENDIENTES_2026-12-06.md) | Previous pending table (2026-12-06), kept as history |
| [PENDIENTES_2026-11-30.md](PENDIENTES_2026-11-30.md) | Prioritised pending list (2026-11-30) |

## 5. Measurement, benchmarks and statistics

| File | Description |
|------|-------------|
| [REGISTRO_SWE.md](REGISTRO_SWE.md) | **Generated** historical SWE ledger for local models (Regla 13) |
| [MODELOS_LOCALES.md](MODELOS_LOCALES.md) | Local model inventory: which are measured and which are not (Regla 13) |
| [MODELO_14B_DESCARGA_2026-12-09.md](MODELO_14B_DESCARGA_2026-12-09.md) | `qwen2.5-coder:14b` download and verification: 9,0 GB, works, but 69 % runs on CPU (10 GB > 8 GB VRAM) |
| [SWE_PILOT_GUIDE.md](../docs/SWE_PILOT_GUIDE.md) | Pilot guide for SWE-bench evaluation with local models (Docker, Ollama, binary build) |
| [MEDICION_A4_HOLDOUT_2026-12-06.md](MEDICION_A4_HOLDOUT_2026-12-06.md) | Measured synthesis with holdout cases |
| [MEDICION_REFINADOR_2026-12-09.md](MEDICION_REFINADOR_2026-12-09.md) | First real `auto` patch through the refiner: 0 % reduction, and the false-pass verification bug it exposed |
| [MEDICION_ESPECULACION_2026-12-09.md](MEDICION_ESPECULACION_2026-12-09.md) | Measured `ngram-simple` speculation: +3,5 % with n=3, i.e. no measurable gain on novel code generation |
| [MEDICION_KV_CACHE_2026-12-09.md](MEDICION_KV_CACHE_2026-12-09.md) | Measured `f16` vs `q8_0` KV cache: 104 MiB saved at 8K context, no detectable speed difference with n=3 |
| [MEDICION_THINKING_2026-12-09.md](MEDICION_THINKING_2026-12-09.md) | Measured `thinking`/reasoning-effort truncation (Regla 14), opt-in, default unchanged |
| [MEDICION_LOCALIZADOR_OFFLINE_2026-12-17.md](MEDICION_LOCALIZADOR_OFFLINE_2026-12-17.md) | Offline BM25 localizer pilot n=5 (PRELIMINAR): baseline vs test-path prior H2 (MRR 0,367→0,507) |
| [MEDICION_REQUISITOS_AMBIGUEDAD_2026-12-17.md](MEDICION_REQUISITOS_AMBIGUEDAD_2026-12-17.md) | Requirements ambiguity lint n=32: recall 16/16, FP 0/16, accuracy 1,000 |
| [MEDICION_MULTIARCHIVO_ROLLBACK_2026-12-17.md](MEDICION_MULTIARCHIVO_ROLLBACK_2026-12-17.md) | Multi-file patch + rollback battery n=30: 30/30 exact |
| [MEDICION_EIG_AB_2026-12-17.md](MEDICION_EIG_AB_2026-12-17.md) | Active inference A/B n=80: H1 falsified (EIG 0,588 vs baseline 0,738), no score change |
| [MEDICION_LOCALIZADOR_N30_2026-12-17.md](MEDICION_LOCALIZADOR_N30_2026-12-17.md) | Localizer offline n=30: hit@5 0,733 [0,556–0,858], MRR 0,433, complete 30/30 |
| [MEDICION_BUCLE_AUTONOMO_2026-12-17.md](MEDICION_BUCLE_AUTONOMO_2026-12-17.md) | Autonomous loop battery n=20: 16/16 solved, 4/4 clean stops, max_writes fix |
| [MEDICION_MEMORIA_RETRIEVAL_2026-12-17.md](MEDICION_MEMORIA_RETRIEVAL_2026-12-17.md) | Memory retrieval n=32: Recall@3 0/32→32/32, MRR 0→1,000 after SQL fix |
| [MEDICION_JERARQUICO_E2E_2026-12-17.md](MEDICION_JERARQUICO_E2E_2026-12-17.md) | Hierarchical e2e n=10 without fallback + failed-leaf case |
| [MEDICION_PLANIFICACION_AB_2026-12-17.md](MEDICION_PLANIFICACION_AB_2026-12-17.md) | Flat DAG vs hierarchical n=30: both 30/30, 60 vs 240 requests, 0 fallbacks |
| [MEDICION_EIG_H2_2026-12-17.md](MEDICION_EIG_H2_2026-12-17.md) | EIG H2 holdout n=80: 75/80 vs baseline 73/80, smaller mean set, mechanism active 80/80; criterio marginal pre-registrado, sin b/c reportados |
| [MEDICION_ROUTING_REAL_2026-12-17.md](MEDICION_ROUTING_REAL_2026-12-17.md) | Real routing n=30/class 0.5b vs 3b: H1 and H2 refuted, no score change (65) |
| [MEDICION_MEMORIA_AUTO_PILOTO_2026-12-17.md](MEDICION_MEMORIA_AUTO_PILOTO_2026-12-17.md) | Memory `auto` A/B pilot n=1 per model: mechanism active, blocked by small-model tool calling |
| [MEDICION_JERARQUICO_REAL_2026-12-17.md](MEDICION_JERARQUICO_REAL_2026-12-17.md) | Real hierarchical auto run with local 3b model: v1 harness config failure; v2 corrected |
| [MEDICION_OLVIDO_LR_BAJO_2026-12-09.md](MEDICION_OLVIDO_LR_BAJO_2026-12-09.md) | Pre-registered hypothesis falsified: lr 20x lower did not prevent forgetting (-11,5 pp, p=0,0002) |
| [MEDICION_OLVIDO_ADAPTADOR_2026-12-09.md](MEDICION_OLVIDO_ADAPTADOR_2026-12-09.md) | Real end-to-end audit: a locally trained model lost 10 pp (McNemar p=0.0008) against a 1 pp null-control noise; verdict REJECTED |
| [MEDICION_OLVIDO_PEFT_TOOLCALL_2026-12-14.md](MEDICION_OLVIDO_PEFT_TOOLCALL_2026-12-14.md) | REQ-048 audit of the PEFT tool-call adapter: +5,34 pp, verdict Deployable (n=5224) |
| [MEDICION_DOMINIO_PEFT_TOOLCALL_2026-12-14.md](MEDICION_DOMINIO_PEFT_TOOLCALL_2026-12-14.md) | Domain A/B base vs PEFT adapter: EM 91,6 % vs 28,9 %, F1 0,988 vs 0,289 (n=83) |
| [MEDICION_AGENTICO_PEFT_TOOLCALL_2026-12-14.md](MEDICION_AGENTICO_PEFT_TOOLCALL_2026-12-14.md) | Agentic A/B: adapter 2/6 vs base 4/6 (H1 falsified, no deployment) |
| [MEDICION_ENTRENAMIENTO_AGENTICO_V2_2026-12-14.md](MEDICION_ENTRENAMIENTO_AGENTICO_V2_2026-12-14.md) | Agentic specialist v2: trained in 427 s GPU, 5/6 agentic, REQ-048 Deployable |
| [MEDICION_DESPLIEGUE_V2_2026-12-14.md](MEDICION_DESPLIEGUE_V2_2026-12-14.md) | Measured deployment: 20-task battery tie 15/20, opt-in routing live |
| [MEDICION_OLVIDO_2026-12-09.md](MEDICION_OLVIDO_2026-12-09.md) | Forgetting control set (400 items, SHA-256) and the measured 10 % same-model noise that forces a null control |
| [CORRECCIONES_MEDICION_2026-12-06.md](CORRECCIONES_MEDICION_2026-12-06.md) | Two real bugs found by measuring (bare-JSON tool calls, Dafny verdict) |
| [JERARQUICO_2026-12-08.md](JERARQUICO_2026-12-08.md) | Classic A/B vs hierarchical: statistical analysis |
| [VARIANZA_ARNES_2026-12-08.md](VARIANZA_ARNES_2026-12-08.md) | Harness variance: experimental design |
| [ABLACION_JERARQUIA.md](ABLACION_JERARQUIA.md) | Hierarchy ablation (phase 6 of the master plan) |
| [ABLACION_JERARQUIA_V2.md](ABLACION_JERARQUIA_V2.md) | Hierarchy ablation, second iteration |
| [ABLACIONES_PERFIL.md](ABLACIONES_PERFIL.md) | Tool-profile ablations |
| [ABLACIONES_E0_E8.md](ABLACIONES_E0_E8.md) | Ablations E0–E8 |
| [COMPARATIVA_AGENTES_2026-12-07.md](COMPARATIVA_AGENTES_2026-12-07.md) | lai vs opencode with the same local model (2026-12-07) |
| [COMPARATIVA_AGENTES_2026-12-06.md](COMPARATIVA_AGENTES_2026-12-06.md) | lai vs opencode with the same local model (2026-12-06) |
| [COMPARATIVA_OPENCODE.md](COMPARATIVA_OPENCODE.md) | lai vs opencode and other tools: feature comparison |
| [quality_comparison.md](quality_comparison.md) | Quality metrics and comparison methodology |
| [GPU_ESTADO_2026-12-06.md](GPU_ESTADO_2026-12-06.md) | GPU diagnostic: present but unused, and why small models do not depend on it |
| [RAPL_MONITORING.md](RAPL_MONITORING.md) | Energy monitoring with RAPL |

## 6. Inference, context and isolation

| File | Description |
|------|-------------|
| [REBUILD_LLAMACPP_2026-12-09.md](REBUILD_LLAMACPP_2026-12-09.md) | Isolated llama.cpp rebuild for training (P0.5 authorized): what changed, what stayed intact, and the real FP32 cause of the blocker |
| [INFERENCIA_LOCAL_BAJA_GAMA.md](INFERENCIA_LOCAL_BAJA_GAMA.md) | CPU inference guide for low-end teams (Regla 11) |
| [SPECULATIVE_DECODING.md](SPECULATIVE_DECODING.md) | Speculative decoding in the gateway |
| [TREE_SITTER_REPOMAP.md](TREE_SITTER_REPOMAP.md) | RepoMap with tree-sitter |
| [HYBRID_RAG.md](HYBRID_RAG.md) | Hybrid RAG and context budget |
| [LANDLOCK_SANDBOX.md](LANDLOCK_SANDBOX.md) | Sandbox and Landlock confinement |

## 7. Training and specialisation

| File | Description |
|------|-------------|
| [ESTADO_ENTRENAMIENTO_2026-12-09.md](ESTADO_ENTRENAMIENTO_2026-12-09.md) | Real training status: `llama-finetune` is installed but its build aborts (`GGML_ASSERT cur_backend_id`); local 725M GGUF are unloadable |
| [ENTRENAMIENTO_METODOLOGIA.md](ENTRENAMIENTO_METODOLOGIA.md) | Why quality must come from the method, not the model |
| [ANALISIS_ENTRENAMIENTO_2026-12-06.md](ANALISIS_ENTRENAMIENTO_2026-12-06.md) | Measured analysis: does lai work, is generated code advanced, independent dataset verification |
| [PROBLEMAS_F2_A1_INVESTIGACION_2026-12-07.md](PROBLEMAS_F2_A1_INVESTIGACION_2026-12-07.md) | Investigation of the F2 (training) and A1 (SWE campaign) problems |
| [MODELOS_VIABLES_4_8GB_2026-12-09.md](MODELOS_VIABLES_4_8GB_2026-12-09.md) | Modelos viables en 4–8 GB: mapeo contra el Roadmap grande, estado actual de cada uno y condiciones operativas |

## 8. Reference verification and external reviews

| File | Description |
|------|-------------|
| [VERIFICACION_REFERENCIAS_2026-12-09.md](VERIFICACION_REFERENCIAS_2026-12-09.md) | The 16 references of the low-end roadmap checked one by one; six misattributions and one unsupported claim reported (Reglas 17/12) |
| [VERIFICACION_REFERENCIAS_2026-12-08.md](VERIFICACION_REFERENCIAS_2026-12-08.md) | References checked against the arXiv API and modules checked against the code (Regla 17) |
| [REVISION_DISENO_JERARQUICO_2026-12-08.md](REVISION_DISENO_JERARQUICO_2026-12-08.md) | Hierarchical mode design review against ReCAP and ROMA |
| [REVISION_EXTERNA_2026-11-30.md](REVISION_EXTERNA_2026-11-30.md) | What an external review got right, what is unverifiable, and what was measured |
| [PROPUESTAS_MEJORA_2026-12-08.md](PROPUESTAS_MEJORA_2026-12-08.md) | External improvement proposals (10); third-party figures, not verified by lai |
| [AVANCES_2026-11-28.md](AVANCES_2026-11-28.md) | Session summary: what was done, evidence, and explicit pending items |
| [CAMBIOS_2026-11-30_ANALYSIS.md](CAMBIOS_2026-11-30_ANALYSIS.md) | Critical analysis: lai vs open-source harnesses |

## 9. Change records (Regla 10)

Every change must have a before/after record. These are historical: they
describe the state on their date and are not rewritten.

| File | Description |
|------|-------------|
| [CAMBIOS_2027-01-01_PRIORIDADES_NO_PROGRESO_EVIDENCIA_ERROR_LEDGER_PARETO.md](CAMBIOS_2027-01-01_PRIORIDADES_NO_PROGRESO_EVIDENCIA_ERROR_LEDGER_PARETO.md) | Prioridades: `NoProgressBudget` cableado a `auto` (deshabilitable con `LAI_NO_PROGRESS_STOP=0`), contrato de evidencia derivada `DerivedCommandOutcome` (`ok` privado, colas 64/16 KiB), `ErrorLedger` persistente sobre `MemoryStore` (Beta(1,1), cota 5/tipo, invalidación) y selección Pareto con compuerta dura de corrección en `best_of_n`/`patch_refiner`; 87 tests nuevos/pasados, clippy limpio; #9 sigue 78 |
| [PREREGISTRO_NO_PROGRESO_H9_ADDENDUM_2027-01-01.md](PREREGISTRO_NO_PROGRESO_H9_ADDENDUM_2027-01-01.md) | Addendum de ejecución de H9 (`PREREGISTRO_ESTANCAMIENTO_H9_NOPROGRESO_2026-12-29.md`): paso 1 (cableado) completado con tests; detalle congelado de la campaña pareada control `LAI_NO_PROGRESS_STOP=0` vs tratamiento `=1`, n=30, criterios de H9 sin cambio; campaña NO ejecutada |
| [CAMBIOS_2026-12-17_THINK_CONTROL.md](CAMBIOS_2026-12-17_THINK_CONTROL.md) | Control de `think` en el cliente nativo (`LAI_OLLAMA_THINK`) |
| [CAMBIOS_2026-12-17_REGLAS_23_24.md](CAMBIOS_2026-12-17_REGLAS_23_24.md) | Reglas 23 (contención emocional y autonomía responsable) y 24 (fidelidad al alcance, humildad estructural y verificación en la realidad) |
| [CAMBIOS_2026-12-17_EVIDENCIA_REAL_RONDA3.md](CAMBIOS_2026-12-17_EVIDENCIA_REAL_RONDA3.md) | Ronda 3 con modelos locales reales: routing n=30/clase (H1/H2 refutadas), piloto memoria bloqueado, jerárquico real sin completar; notas sin cambio |
| [CAMBIOS_2026-12-17_OTLP_STREAMING.md](CAMBIOS_2026-12-17_OTLP_STREAMING.md) | OTLP/HTTP JSON de `gen_ai.*` (feature `otel`) y streaming SSE real en `auto --streaming` con `LlmCall`; observabilidad 80→84 |
| [CAMBIOS_2026-12-17_FUENTES_GLOBALES_REGLA25.md](CAMBIOS_2026-12-17_FUENTES_GLOBALES_REGLA25.md) | Regla 25 (diversidad geográfica y rigor de fuentes) y catálogo verificado de fuentes globales |
| [CAMBIOS_2026-12-17_ROUTING_CALIDAD_MEDIDA.md](CAMBIOS_2026-12-17_ROUTING_CALIDAD_MEDIDA.md) | Routing H4 cumple el criterio puntual pre-registrado (`b=1,c=0`, McNemar exacto p=1,000, IC95% pareado [-9,8;+3,1] pp; no-inferioridad formal no demostrada) y compuerta de calidad medida `min_measured_success_rate`; categoría 12 65→70 |
| [CAMBIOS_2026-12-18_AB_AGENTICO_Y_REFINADOR_SWE.md](CAMBIOS_2026-12-18_AB_AGENTICO_Y_REFINADOR_SWE.md) | A/B agéntico n=32 y refinador SWE n=32: dos mediciones nuevas reproducibles y notas 13/14 sin cambio (inconcluso y empate de higiene) |
| [CAMBIOS_2026-12-18_ARNES_CAUSAL_CANARIO.md](CAMBIOS_2026-12-18_ARNES_CAUSAL_CANARIO.md) | Indicadores leading (mutaciones válidas), gate de preflight con aborto barato, coste p50/p95 y canario de familias nuevas; nota 13 sigue en 45 |
| [CAMBIOS_2026-12-18_PRESUPUESTO_ITERACIONES.md](CAMBIOS_2026-12-18_PRESUPUESTO_ITERACIONES.md) | Presupuesto 4 vs 8 iteraciones: hipótesis de test-time compute falsada; más turnos no cierran tareas y suben errores |
| [CAMBIOS_2026-12-18_REPARACION_GUIADA.md](CAMBIOS_2026-12-18_REPARACION_GUIADA.md) | Reparación guiada con la salida real del test: mejora en el set congelado, **no replica** en el canario; se conserva sin atribuir mejora |
| [CAMBIOS_2026-12-18_ESCALADA_7B.md](CAMBIOS_2026-12-18_ESCALADA_7B.md) | Escalada local 0,5B→7b con el mismo arnés: 3/32→31/32 y 1/16→14/16; el techo es el modelo; gate corregido para un brazo |
| [CAMBIOS_2026-12-18_LOCALIZACION_SWE.md](CAMBIOS_2026-12-18_LOCALIZACION_SWE.md) | Localización determinista en SWE: el 7b pasa de inventar la ruta a editar el archivo real, pero sigue 0/8 porque el `old_string` no coincide |
| [CAMBIOS_2026-12-18_READBEFORE_SWE.md](CAMBIOS_2026-12-18_READBEFORE_SWE.md) | `--env` en el arnés SWE y read-before-edit medido: la guarda funciona, pero tras condensar contexto el modelo usa placeholders; 0/8 |
| [CAMBIOS_2026-12-18_CALIDAD_PASSK_AVISO.md](CAMBIOS_2026-12-18_CALIDAD_PASSK_AVISO.md) | pass@k negativo (no rescata al 0,5B) y aviso de calidad medida en `auto` con recomendación de escalada |
| [CAMBIOS_2026-12-19_REGLA29_PROFESOR_CLOUD_ACOTADO.md](CAMBIOS_2026-12-19_REGLA29_PROFESOR_CLOUD_ACOTADO.md) | Regla 29: profesor cloud excepcional y acotado (solo enunciado sintético, salida no confiable, verificación local obligatoria, registrado y revocable) |
| [CAMBIOS_2026-12-17_TOOLCALL_WINDOWS.md](CAMBIOS_2026-12-17_TOOLCALL_WINDOWS.md) | Reparación de argumentos de herramientas, guía de Args y comillas `cmd /S /C` en Windows; tests y piloto de memoria |
| [CAMBIOS_2026-12-17_HARNESS_FASE2.md](CAMBIOS_2026-12-17_HARNESS_FASE2.md) | Procedencia de memoria, contratos jerárquicos opcionales, estado de perfiles lazy y bloqueos de routing/especialización/SWE |
| [MEDICION_DESBLOQUEO_LORA_SWE_2026-12-17.md](MEDICION_DESBLOQUEO_LORA_SWE_2026-12-17.md) | Conversión LoRA PEFT→GGUF verificada con llama-server y estado real del harness SWE/oracle5; sin subir notas 13/14 |
| [FUENTES_GLOBALES_2026-12-17.md](FUENTES_GLOBALES_2026-12-17.md) | Catálogo verificado de fuentes de Asia, India, Oriente Medio, África, Latinoamérica y Europa/EE. UU. (Regla 25) |
| [CAMBIOS_2026-12-17_MEJORAS_CALIFICACIONES.md](CAMBIOS_2026-12-17_MEJORAS_CALIFICACIONES.md) | Ronda de mejora de notas bajas (WP1–WP7): pre-registros, mediciones, fixes y actualización del tablero |
| [CAMBIOS_2026-12-17_INTEGRACION_WINDOWS.md](CAMBIOS_2026-12-17_INTEGRACION_WINDOWS.md) | Integración main→windows, `raw_arg` para `cmd /C` en Windows y piloto del localizador (REQ-055) |
| [CAMBIOS_2026-12-17_MEMORY_SEARCH.md](CAMBIOS_2026-12-17_MEMORY_SEARCH.md) | Memoria: `search` respeta `limit` y registra uso para la relevancia |
| [CAMBIOS_2026-12-17_TRAINING_MANIFEST.md](CAMBIOS_2026-12-17_TRAINING_MANIFEST.md) | Manifiesto reproducible de entrenamiento (SHA-256 de dataset y config) |
| [CAMBIOS_2026-12-17_HIERARCHY_VALIDATE.md](CAMBIOS_2026-12-17_HIERARCHY_VALIDATE.md) | Validación de invariantes del árbol jerárquico al cargar `PLAN_TREE.json` |
| [CAMBIOS_2026-12-17_NIVEL_FORMAL.md](CAMBIOS_2026-12-17_NIVEL_FORMAL.md) | Nivel 10 formal en `VerificationEngine` (Dafny/Z3/TLC, fail-closed) |
| [CAMBIOS_2026-12-17_DATASET_DEDUP.md](CAMBIOS_2026-12-17_DATASET_DEDUP.md) | Dedup real (exacto + SimHash) en el pipeline de datos; flags antes no-op |
| [CAMBIOS_2026-12-18_REGLA26_MODELO_PEQUENO_INTELIGENTE.md](CAMBIOS_2026-12-18_REGLA26_MODELO_PEQUENO_INTELIGENTE.md) | Regla 26 (hipótesis de modelo pequeño inteligente, no depender de LLMs grandes) en reglas y roadmap; parser CLI de herramientas y harness jerárquico honesto; evidencia real 7b/14b |
| [PREREGISTRO_AGENTICO_AB_N32_2026-12-18.md](PREREGISTRO_AGENTICO_AB_N32_2026-12-18.md) | Pre-registro A/B agéntico n=32 base vs especialista LoRA v2 (categoría 13, REQ-060); autor agente, revisión humana pendiente; batería congelada `experiments/agentic_ab/tasks_v1.json` |
| [PREREGISTRO_BUCLE_REAL_N16_2026-12-18.md](PREREGISTRO_BUCLE_REAL_N16_2026-12-18.md) | Pre-registro campaña real de bucle autónomo n=16 con qwen2.5-coder:7b local (categoría 4, 79→¿80?); criterios de aceptación y subida congelados antes de medir |
| [MEDICION_BUCLE_REAL_N16_2026-12-18.md](MEDICION_BUCLE_REAL_N16_2026-12-18.md) | Campaña real bucle n=16 (7b GPU): 8/16=0,500 [0,280–0,720], raise 79→80 NO cumplido; 1 aceptación inválida por test reescrito a prueba vacía; #4 permanece 79 |
| [MEDICION_VERIFICACION_FORMAL_BATERIA_2026-12-19.md](MEDICION_VERIFICACION_FORMAL_BATERIA_2026-12-19.md) | Batería formal real (z3/cvc5/dafny): 42 invocaciones válidas/inválidas, 0 falsos rechazos, 0 falsos aceptados, coste medido, malformados unknown, fail-closed de tlc/crown/marabou/eran; fix is_available Crown/ERAN; #18 82→86 |
| [MEDICION_SANDBOX_REAL_LINUX_2026-12-19.md](MEDICION_SANDBOX_REAL_LINUX_2026-12-19.md) | Batería e2e real Linux+bwrap 7/7: escritura confinada, /tmp privado, env scrubbed, cwd=workspace, red bloqueada/permitida; #17 80→84; matriz Windows/macOS y Landlock L3 pendientes |
| [MEDICION_LOCALIZADOR_N40_2026-12-19.md](MEDICION_LOCALIZADOR_N40_2026-12-19.md) | Localizador SWE-bench n=40 (5 repos): hit@5 0,725 [0,572–0,839], MRR 0,455; línea/hunk débil (line_hit@5 0,125, hunk 0,225, recall 0,038); #1 80→84 |
| [MEDICION_REQUISITOS_REALES_2026-12-19.md](MEDICION_REQUISITOS_REALES_2026-12-19.md) | Lint de requisitos validado con n=42 specs reales: antes 8/42 con aviso → después 5/42 solo vago; corregidos placeholder «Todo/REQ-XXX» y sin-objetivo/sin-criterio documentales; H9/H10 pre-reg NO CUMPLE (5/42 > 4/42); #2 80→83 |
| [MEDICION_LANDLOCK_REAL_LINUX_2026-12-19.md](MEDICION_LANDLOCK_REAL_LINUX_2026-12-19.md) | Batería e2e Landlock L3 real (Linux ABI 8): 11/11 escenarios en 17 ms (fuera denegado, symlink/`../`/rename/truncate bloqueados, extra permitido, lectura fuera ok, padre intacto) + integración run_command; #17 84→87; Win/macOS pendientes |
| [MEDICION_TOKENS_PROMPT_N32_2026-12-19.md](MEDICION_TOKENS_PROMPT_N32_2026-12-19.md) | Tokens de prompt n=32×3 perfiles con tokenizer Qwen real: nativo más barato 96/96 (full −17,0 %, lazy −32,2 %, bash −0,8 %); paridad de catálogo/reglas; calidad sin medir; #10 80→83 |
| [MEDICION_TLC_REAL_LINUX_2026-12-19.md](MEDICION_TLC_REAL_LINUX_2026-12-19.md) | TLC real (tla2tools.jar v1.8.0, Java 17): 10 casos TLA+ (5 Safe/5 Unsafe), 0/0/0, 5 171 ms; malformado Unknown; fix `parse_tlc_output` (errores→Unknown, no Unsafe); combinado formal 52 invocaciones 0/0; #18 86→89 |
| [MEDICION_OTLP_BATCH_TRAZAS_2026-12-19.md](MEDICION_OTLP_BATCH_TRAZAS_2026-12-19.md) | OTLP batch + correlación por sesión: 3 spans en 1 petición, `traceId`/`parentSpanId` estables por sesión, 2 tests 3/3; fix carrera globals con Mutex; límite colector mock; #19 87→89 |
| [MEDICION_OSV_AUDIT_2026-12-19.md](MEDICION_OSV_AUDIT_2026-12-19.md) | Auditoría OSV.dev real de 330 crates.io: 0 vulnerabilidades activas, 7 informativos; cruce con RustSec 7/7 exacto (0 solo-OSV/0 solo-RustSec); 9 tests; target opcional `osv-audit`; #20 86→89 |
| [PREREGISTRO_LOCALIZADOR_H3_HOLDOUT_2026-12-19.md](PREREGISTRO_LOCALIZADOR_H3_HOLDOUT_2026-12-19.md) | Pre-registro H3: ventana de contexto ±2 de líneas en holdout nuevo xarray+sphinx n=40; umbrales H3a–H3f y regla de reversión si falla |
| [MEDICION_LOCALIZADOR_H3_HOLDOUT_2026-12-19.md](MEDICION_LOCALIZADOR_H3_HOLDOUT_2026-12-19.md) | Localizador holdout xarray+sphinx n=40: hit@5 0,425; ventana ±2 falla H3a/b/c (+0,025 hunk/line) y se revierte; #1 sigue 84; brecha de generalización documentada |
| [PREREGISTRO_EIG_H3_27TOOLS_2026-12-19.md](PREREGISTRO_EIG_H3_27TOOLS_2026-12-19.md) | Pre-registro H3: cobertura de las 27 herramientas en selección EIG (holdout n=108, no-regresión H2) |
| [MEDICION_EIG_H3_27TOOLS_2026-12-19.md](MEDICION_EIG_H3_27TOOLS_2026-12-19.md) | EIG H3 27 herramientas: 108/108 mecanismo activo, hit 107/108=0,991 ambos, nuevas 44/44, H2 72→74/80; techo/sintéticas; #15 80→83 |
| [PREREGISTRO_BUCLE_REAL_N30_INDEPENDIENTE_2026-12-19.md](PREREGISTRO_BUCLE_REAL_N30_INDEPENDIENTE_2026-12-19.md) | Pre-registro #4: campaña real n=30 fixtures independientes + 6 sondas de parada; umbral ≥0,80 y 0 tamper; predicción basada en 8/16 previo; ejecución pendiente de lane modelo |
| [MEDICION_BUCLE_REAL_N30_2026-12-19.md](MEDICION_BUCLE_REAL_N30_2026-12-19.md) | Bucle #4 real n=30 (qwen2.5-coder:7b): true success 6/30=0,200 [0,095–0,373], loop accepted 6, host green 7, false positives 0, oracle tamper 17/30, timeouts 8/30, stop probes 0/6 limpias; raise 79→83 NO (negativo documentado) |
| [PREREGISTRO_ROUTING_MULTILINGUAL_2026-12-19.md](PREREGISTRO_ROUTING_MULTILINGUAL_2026-12-19.md) | Pre-registro Routing H5: suites multilingües de 30 tareas (clasificación y extracción, 6 idiomas); modelos locales 1.7b vs 7b; ejecución pendiente de lane |
| [MEDICION_ROUTING_MULTILINGUAL_H5_2026-12-19.md](MEDICION_ROUTING_MULTILINGUAL_H5_2026-12-19.md) | Routing #12 H5 real: 7b 29/30 y 30/30; qwen3:1.7b 15/30 y 1/30; latencia ratio >0,65; routed_by_class=always_large sin ahorro; harness `think:false` por thinking starvation; #12 sigue 70 (negativo) |
| [PREREGISTRO_MEMORIA_MULTIFILE_2026-12-19.md](PREREGISTRO_MEMORIA_MULTIFILE_2026-12-19.md) | Pre-registro H6 memoria multiarchivo n=30 (`pkg/config.py` + `pkg/service.py`, 5 memorias con distractores, oráculo con recarga dinámica; modelo 7b); pendiente de lane |
| [MEDICION_MEMORIA_MULTIFILE_H6_2026-12-19.md](MEDICION_MEMORIA_MULTIFILE_H6_2026-12-19.md) | Memoria #11 H6 real multiarchivo 7b: ON 30/30 vs OFF 0/30, oráculo/mecanismo 30/30, McNemar 1,86e-9, 0 tamper/timeouts; #11 75→83 |
| [MEDICION_EDICION_MULTIARCHIVO_EXPLORATORIA_2026-12-19.md](MEDICION_EDICION_MULTIARCHIVO_EXPLORATORIA_2026-12-19.md) | Piloto exploratorio #6 edición multiarchivo auto-contenida 7b: 11/30 accepted/oracle, config 30/30 pero service dinámico 11/30, 0 timeouts; sin gate pre-registrado, #6 sigue 80 |
| [PREREGISTRO_EDICION_MULTIARCHIVO_H9_2026-12-20.md](PREREGISTRO_EDICION_MULTIARCHIVO_H9_2026-12-20.md) | Pre-registro H9 confirmatorio #6: test visible + feedback, n=30, 7b local, max-iterations 8; umbral ≥24/30, 0 tests visibles manipulados; smoke n=2 solo de plomería |
| [MEDICION_EDICION_MULTIARCHIVO_H9_2026-12-20.md](MEDICION_EDICION_MULTIARCHIVO_H9_2026-12-20.md) | H9 final #6 test visible/feedback 7b n=30: 8/30 accepted, 10/30 HIDDEN_OK, 12 timeouts, 0 manipulación; umbral ≥24/30 fallado; #6 sigue 80 |
| [PREREGISTRO_EDICION_GREENFIELD_H10_2026-12-20.md](PREREGISTRO_EDICION_GREENFIELD_H10_2026-12-20.md) | Pre-registro H10: emisión de herramientas en proyecto vacío/greenfield; fallback de corrección de formato ante llamadas en prosa; n=30 futuro, sin corrida de modelo en la preparación |
| [GOBERNANZA_HARNESSES_MODELOS_2026-12-20.md](GOBERNANZA_HARNESSES_MODELOS_2026-12-20.md) | Registro inicial trazable de harnesses, modelos locales, campañas positivas/negativas/inválidas y Regla 33 de revisión de commits |
| [PREREGISTRO_ESTANCAMIENTO_REAL_N30_2026-12-19.md](PREREGISTRO_ESTANCAMIENTO_REAL_N30_2026-12-19.md) | Pre-registro H7 estancamiento real n=30 tareas irresolubles (asserts contradictorios, modelo local 7b, detección vs falsos negativos); ejecución pendiente de lane |
| [MEDICION_ESTANCAMIENTO_REAL_N30_2026-12-19.md](MEDICION_ESTANCAMIENTO_REAL_N30_2026-12-19.md) | Estancamiento #9 real N30 qwen2.5-coder:7b: 0/30 detecciones, 11 FN (10 exhausted+1 timeout), 19 tamper, 0 accepted; H7a/H7b/H7d fallan; #9 sigue 78 (negativo) |
| [PREREGISTRO_JERARQUICO_1HOJA_2026-12-19.md](PREREGISTRO_JERARQUICO_1HOJA_2026-12-19.md) | Pre-registro H8 jerárquico real de 1 hoja con presupuesto ampliado (`plan execute --decompose`, árbol podado root→phase-1→step-1, qwen2.5-coder:7b local, oráculo congelado); ejecución pendiente |
| [MEDICION_JERARQUICO_1HOJA_REAL_2026-12-19.md](MEDICION_JERARQUICO_1HOJA_REAL_2026-12-19.md) | Jerárquico #16 real 1 hoja qwen2.5-coder:7b: fallo `success=false completed=0/1`, límite de 8 tool calls sin editar `app.py`, sin timeout/tamper; H8a/H8b NO; #16 sigue 75 (negativo documentado) |
| [PREREGISTRO_SWE_REFINADOR_N32_2026-12-18.md](PREREGISTRO_SWE_REFINADOR_N32_2026-12-18.md) | Pre-registro refinamiento determinista de parches SWE n=32 (categoría 14, REQ-061/049); autor agente, revisión humana pendiente; `experiments/swe_refiner/`, `scripts/swe_refine_predictions.py` |
| [CAMBIOS_2026-12-16_TOOLRAG.md](CAMBIOS_2026-12-16_TOOLRAG.md) | Tool RAG: 1595 s → 12,7 s con degradación a palabras clave; recall@5 52,4 % medido |
| [CAMBIOS_2026-12-16_DESCRIPCIONES_HERRAMIENTAS.md](CAMBIOS_2026-12-16_DESCRIPCIONES_HERRAMIENTAS.md) | Experimento de descripciones contrastivas: falsado por umbral pre-registrado y revertido |
| [CAMBIOS_2026-12-16_TOOLCALL_E2E.md](CAMBIOS_2026-12-16_TOOLCALL_E2E.md) | Ejecución end-to-end n=32 (90,6 %) y corrección de `working_dir` en las herramientas de lectura |
| [CAMBIOS_2026-12-16_TOOLCALL_MEDICION.md](CAMBIOS_2026-12-16_TOOLCALL_MEDICION.md) | Medición n=105 de tool calling (95,2 % efectivo; 0/105 nativo) y sonda honesta de `doctor --strict` |
| [CAMBIOS_2026-12-16_CASCADA_FORMAL.md](CAMBIOS_2026-12-16_CASCADA_FORMAL.md) | Cascada formal en la puerta de `auto`: Z3/Dafny fail-closed con e2e `sat`/`unsat` |
| [CAMBIOS_2026-12-16_ESTANCAMIENTO_OBSERVABILIDAD.md](CAMBIOS_2026-12-16_ESTANCAMIENTO_OBSERVABILIDAD.md) | Estancamiento con identidad de fallo correcta, batería e2e n=30 y traza `task_id`/`gen_ai.*` |
| [CAMBIOS_2026-12-16_STAGNATION_PROGRESS.md](CAMBIOS_2026-12-16_STAGNATION_PROGRESS.md) | Estancamiento con progreso verificado: menos tests fallidos no se trata como el mismo fallo |
| [CAMBIOS_2026-12-16_DOCTOR_STRICT.md](CAMBIOS_2026-12-16_DOCTOR_STRICT.md) | `doctor --strict` con sonda real de tool calling, modelo configurado y `plan --plan-only` |
| [CAMBIOS_2026-12-16_CODIGO_EXIT_BENCHMARK.md](CAMBIOS_2026-12-16_CODIGO_EXIT_BENCHMARK.md) | `lai code` con exit code real, sin archivos inválidos con `--yolo`, y benchmark avanzado de modelos |
| [CAMBIOS_2026-12-15_REGLA21_PUNTAJES.md](CAMBIOS_2026-12-15_REGLA21_PUNTAJES.md) | Regla 21: tablero de 20 categorías, verificador y marco de evaluación externa |
| [CAMBIOS_2026-12-15_LINT_PRODUCCION.md](CAMBIOS_2026-12-15_LINT_PRODUCCION.md) | Lint de producción: `lora_train.py` corregido, fixtures/arneses excluidos y `make check` verde |
| [CAMBIOS_2026-12-15_LOCALIZADOR_BM25.md](CAMBIOS_2026-12-15_LOCALIZADOR_BM25.md) | Localizador BM25 determinista (`lai locate`) e inyección compacta en `auto` |
| [CAMBIOS_2026-12-15_INFERENCIA_ACTIVA_MEMORIA.md](CAMBIOS_2026-12-15_INFERENCIA_ACTIVA_MEMORIA.md) | EIG exacto en tool_rag y recuperación de memoria por tokens/resultado aceptado |
| [CAMBIOS_2026-12-15_DOCKER_FORMAL_PLANIFICACION.md](CAMBIOS_2026-12-15_DOCKER_FORMAL_PLANIFICACION.md) | Sandbox Docker real en Windows, verificación formal Dafny/TLC/Z3/cvc5 y planificación jerárquica conectada a auto |
| [CAMBIOS_2026-12-15_AUTO_REPARACION_VERIFICACION_OBSERVABILIDAD.md](CAMBIOS_2026-12-15_AUTO_REPARACION_VERIFICACION_OBSERVABILIDAD.md) | Reparación real, verificación por lenguaje, prompt compacto, telemetría JSONL y ACP con modelo local |
| [CAMBIOS_2026-12-15_PYTEST_INTERPRETE.md](CAMBIOS_2026-12-15_PYTEST_INTERPRETE.md) | pytest elige un intérprete que pueda importar pytest; 719 tests sin fallos |
| [CAMBIOS_2026-12-14_MEMORIA_AUTO.md](CAMBIOS_2026-12-14_MEMORIA_AUTO.md) | Memoria episódica en auto: inyección delimitada, registro del veredicto real |
| [CAMBIOS_2026-12-14_ROUTER_ENERGETICO.md](CAMBIOS_2026-12-14_ROUTER_ENERGETICO.md) | Router energético: rollover RAPL por dominio, J/token medido y desempate ≤0,02 |
| [CAMBIOS_2026-12-14_GENERACION_VERIFICADA.md](CAMBIOS_2026-12-14_GENERACION_VERIFICADA.md) | Generación verificada: proyecto no se anuncia sin sintaxis+tests |
| [CAMBIOS_2026-12-14_GATE_FIRMA.md](CAMBIOS_2026-12-14_GATE_FIRMA.md) | Gate de firma: la función derivada de la tarea debe existir en el artefacto |
| [CAMBIOS_2026-12-14_CONVERSION_PARCHE.md](CAMBIOS_2026-12-14_CONVERSION_PARCHE.md) | Cierre insuficiente: sin evidencia verificable no hay éxito declarado |
| [CAMBIOS_2026-12-14_REGIMEN_SWE.md](CAMBIOS_2026-12-14_REGIMEN_SWE.md) | Régimen SWE viable: piloto qwen3:1.7b con parches evaluables, 1/35 |
| [CAMBIOS_2026-12-14_SWE_TEMA10.md](CAMBIOS_2026-12-14_SWE_TEMA10.md) | Piloto SWE Tema 10: binario reconstruido, 0/8 PRELIMINAR registrado |
| [CAMBIOS_2026-12-14_DESPLIEGUE_V2.md](CAMBIOS_2026-12-14_DESPLIEGUE_V2.md) | Despliegue medido del v2: perfil measured + routing opt-in verificado en vivo |
| [CAMBIOS_2026-12-14_ENTRENAMIENTO_AGENTICO_V2.md](CAMBIOS_2026-12-14_ENTRENAMIENTO_AGENTICO_V2.md) | Entrenamiento rápido v2 (GPU 427 s): agéntico 5/6, registrado sin despliegue |
| [CAMBIOS_2026-12-14_GATE_SIN_FRAMEWORK.md](CAMBIOS_2026-12-14_GATE_SIN_FRAMEWORK.md) | Gate final: contenido exacto/contrato verificables o mensaje honesto sin oráculo |
| [CAMBIOS_2026-12-14_AGENTICO_PEFT.md](CAMBIOS_2026-12-14_AGENTICO_PEFT.md) | Agéntico del adaptador PEFT: H1 falsada (2/6 vs 4/6), cero despliegue |
| [CAMBIOS_2026-12-14_DOMINIO_PEFT.md](CAMBIOS_2026-12-14_DOMINIO_PEFT.md) | Dominio del adaptador PEFT: A/B equitativo ganado y registrado, sin despliegue en auto |
| [CAMBIOS_2026-12-14_AUDITORIA_OLVIDO_PEFT.md](CAMBIOS_2026-12-14_AUDITORIA_OLVIDO_PEFT.md) | REQ-048 del adaptador PEFT tool-call: Deployable, evidencia archivada, sin despliegue en auto |
| [CAMBIOS_2026-12-14_ROUTING_ESPECIALISTA.md](CAMBIOS_2026-12-14_ROUTING_ESPECIALISTA.md) | Routing al pequeño medido (opt-in): registro real + H1 falsada por batería |
| [CAMBIOS_2026-12-14_AUTO_TOOLCALL_FALLBACK_GATE.md](CAMBIOS_2026-12-14_AUTO_TOOLCALL_FALLBACK_GATE.md) | Por qué fallaba `auto`, parser multilínea + gate de edición por shell |
| [CAMBIOS_2026-12-14_P0_APRENDER_ELARA.md](CAMBIOS_2026-12-14_P0_APRENDER_ELARA.md) | P0: aprender-train feature-gated + inferencia activa cableada (EIG exacto, T-maze determinista) |
| [CAMBIOS_2026-12-14_SUITE_DETERMINISTA_FIM_HIGIENE.md](CAMBIOS_2026-12-14_SUITE_DETERMINISTA_FIM_HIGIENE.md) | Suite determinista, FIM restaurado, higiene de artefactos + verificación local real |
| [CAMBIOS_2026-12-11_LORA_TOOLCALL.md](CAMBIOS_2026-12-11_LORA_TOOLCALL.md) | LoRA Qwen2.5-0.5B tool-call: CPU training 73 min, 26.5% EM, 39.4% F1 (GPU eval) |
| [CAMBIOS_2026-12-11_QLORA_4BIT.md](CAMBIOS_2026-12-11_QLORA_4BIT.md) | Protocolo QLoRA 4-bit NF4 para 4-8 GB VRAM/RAM (REQ-053) |
| [CAMBIOS_2026-12-11_BEST_OF_N.md](CAMBIOS_2026-12-11_BEST_OF_N.md) | Best@N pipeline: test-time scaling, P2P filtering, num_ctx=8192 obligatorio, KV cache q8_0 |
| [CAMBIOS_2026-12-11_TOOL_CLASSIFIER.md](CAMBIOS_2026-12-11_TOOL_CLASSIFIER.md) | Tool RAG: clasificador DeBERTa multi-label para selección de tools (TinyAgent style) |
| [CAMBIOS_2026-12-11_REGLA19.md](CAMBIOS_2026-12-11_REGLA19.md) | Regla 19: modelos locales ultra-ligeros especializados y bases de conocimiento verificables (Rules 0/11/17/18) |
| [CAMBIOS_2026-12-11_REGLA17.md](CAMBIOS_2026-12-11_REGLA17.md) | Regla 17 reforzada: investigación externa obligatoria, IA/LLM solo apoyo (Rules 0/16/17) |
| [CAMBIOS_2026-12-11_TOOLS_ESCRITURA.md](CAMBIOS_2026-12-11_TOOLS_ESCRITURA.md) | Write guards and read-before-edit: tree-sitter verification before writing, shrink guard restored, tracker fixed (Rules 10/15/17) |
| [CAMBIOS_2026-12-10_LOWEND.md](CAMBIOS_2026-12-10_LOWEND.md) | Windows portability, text-tools fallback, LoRA training on CPU, honest falsification (Regla 18) |
| [CAMBIOS_2026-12-09_ROADMAP_GAMA_BAJA.md](CAMBIOS_2026-12-09_ROADMAP_GAMA_BAJA.md) | Roadmap integration, reference verification and new requirements REQ-048…052 |
| [CAMBIOS_2026-12-09_INIT_PROGRESO_REAL.md](CAMBIOS_2026-12-09_INIT_PROGRESO_REAL.md) | `lai init` now shows real Ollama download progress instead of a simulated bar |
| [CAMBIOS_2026-12-09_INIT_CHAT_DEBUG.md](CAMBIOS_2026-12-09_INIT_CHAT_DEBUG.md) | `lai init`/`chat` fixes: real Ollama tags, interactive tool calls, version and `--debug`/`--verbose` |
| [CAMBIOS_2026-12-09_R1_CONTROL_OLVIDO.md](CAMBIOS_2026-12-09_R1_CONTROL_OLVIDO.md) | Control set, reproducible generator and the measured same-model noise that forced a null control |
| [CAMBIOS_2026-12-09_REQ048.md](CAMBIOS_2026-12-09_REQ048.md) | Forgetting audit (REQ-048): exact McNemar, MDE, required n, and the corrected sample-size figure |
| [CAMBIOS_2026-12-09_REQ049.md](CAMBIOS_2026-12-09_REQ049.md) | Deterministic patch refiner (REQ-049): module, `lai patch`, and the bug found by measuring on a real diff |
| [CAMBIOS_2026-12-09_DOCS.md](CAMBIOS_2026-12-09_DOCS.md) | Documentation overhaul: complete index, module inventory, docs checker, REQ-050/053 and build/lint hygiene |
| [CAMBIOS_2026-12-08_VARIANZA.md](CAMBIOS_2026-12-08_VARIANZA.md) | Harness variance: harness fix and re-measurement |
| [CAMBIOS_2026-12-08_JERARQUICO.md](CAMBIOS_2026-12-08_JERARQUICO.md) | Hierarchical mode repair and clean measurement |
| [CAMBIOS_2026-12-08_ESPECIALIZACION.md](CAMBIOS_2026-12-08_ESPECIALIZACION.md) | Specialisation experiment ready to run |
| [CAMBIOS_2026-12-07_REGLA17_EVIDENCIA.md](CAMBIOS_2026-12-07_REGLA17_EVIDENCIA.md) | Addition of Rule 17: evidence-based changes |
| [CAMBIOS_2026-12-07.md](CAMBIOS_2026-12-07.md) | Before/after record (2026-12-07) |
| [CAMBIOS_2026-12-06_REGLA15_TESTS.md](CAMBIOS_2026-12-06_REGLA15_TESTS.md) | Rule 15: tests that can fail |
| [CAMBIOS_2026-12-06_RECUPERACION_LAI_PY.md](CAMBIOS_2026-12-06_RECUPERACION_LAI_PY.md) | Recovery of `lai.py` (HEAD corruption) |
| [CAMBIOS_2026-12-06_QUICKWINS_DOCS.md](CAMBIOS_2026-12-06_QUICKWINS_DOCS.md) | Documentation and configuration quick wins |
| [CAMBIOS_2026-12-06_PENDIENTES_TESTS.md](CAMBIOS_2026-12-06_PENDIENTES_TESTS.md) | Tests for the four integrity components |
| [CAMBIOS_2026-12-06_FASE3_INTEGRIDAD.md](CAMBIOS_2026-12-06_FASE3_INTEGRIDAD.md) | Phase 3: oracle integrity and authority |
| [CAMBIOS_2026-12-06_FASE2_SCOPE_VERIFY.md](CAMBIOS_2026-12-06_FASE2_SCOPE_VERIFY.md) | Phase 2: write scope and clean verification |
| [CAMBIOS_2026-12-06_FASE2_FASE3.md](CAMBIOS_2026-12-06_FASE2_FASE3.md) | Phase 2 and 3 pending items |
| [CAMBIOS_2026-12-06_FASE1_VERDAD_DEUDA.md](CAMBIOS_2026-12-06_FASE1_VERDAD_DEUDA.md) | Phase 1: truth and debt |
| [CAMBIOS_2026-12-06_FASE0_QUICKWINS.md](CAMBIOS_2026-12-06_FASE0_QUICKWINS.md) | Phase 0 and quick wins |
| [CAMBIOS_2026-12-06_ENTRENAMIENTO_VERIFICADO.md](CAMBIOS_2026-12-06_ENTRENAMIENTO_VERIFICADO.md) | Training with verifiable methodology |
| [CAMBIOS_2026-12-06_DATOS_VERIFICADOS.md](CAMBIOS_2026-12-06_DATOS_VERIFICADOS.md) | Contract-verified data synthesis |
| [CAMBIOS_2026-12-06_CONTRATOS_PASO_REGLA14.md](CAMBIOS_2026-12-06_CONTRATOS_PASO_REGLA14.md) | Per-step contracts and Rule 14 (tokens) |
| [CAMBIOS_2026-12-06_CONTRATO_CODE.md](CAMBIOS_2026-12-06_CONTRATO_CODE.md) | Executable contract in `lai code` |
| [CAMBIOS_2026-12-06_CIERRE_BRECHA.md](CAMBIOS_2026-12-06_CIERRE_BRECHA.md) | Closing the gaps of plan 2.0 |
| [CAMBIOS_2026-12-06_ATAQUE_PENDIENTES_2.md](CAMBIOS_2026-12-06_ATAQUE_PENDIENTES_2.md) | Pending-work attack, second round |
| [CAMBIOS_2026-12-04_FASE5_ROUTING_ADAPTATIVO.md](CAMBIOS_2026-12-04_FASE5_ROUTING_ADAPTATIVO.md) | Phase 5: adaptive routing (REQ-014) |
| [CAMBIOS_2026-12-04_FASE4_ENTRENAMIENTO_REAL.md](CAMBIOS_2026-12-04_FASE4_ENTRENAMIENTO_REAL.md) | Phase 4: real specialist train/quantize/validate |
| [CAMBIOS_2026-12-04_BENCHMARKS_REALES.md](CAMBIOS_2026-12-04_BENCHMARKS_REALES.md) | Real benchmarks and SWE-bench CLI wired to the harness |
| [CAMBIOS_2026-12-03_SLM_JERARQUICO.md](CAMBIOS_2026-12-03_SLM_JERARQUICO.md) | Model routing and hierarchical planning |
| [CAMBIOS_2026-12-03_ROLLBACK_ATOMICO.md](CAMBIOS_2026-12-03_ROLLBACK_ATOMICO.md) | Atomic rollback in SubAgentExecutor |
| [CAMBIOS_2026-12-03_METRICAS_REALES.md](CAMBIOS_2026-12-03_METRICAS_REALES.md) | Real metrics per ModelProfile |
| [CAMBIOS_2026-12-03_METARREGLAS.md](CAMBIOS_2026-12-03_METARREGLAS.md) | Before/after record of the metarules adoption |
| [CAMBIOS_2026-12-03_FASE4.md](CAMBIOS_2026-12-03_FASE4.md) | Phase 4: LoRA/QLoRA training and quantisation on CPU |
| [CAMBIOS_2026-12-03_FASE3.md](CAMBIOS_2026-12-03_FASE3.md) | Phase 3: semantic aggregation, real measurement and specialists |
| [CAMBIOS_2026-12-03_FASE2_5.md](CAMBIOS_2026-12-03_FASE2_5.md) | Phase 2.5: real SubAgentExecutor |
| [CAMBIOS_2026-12-03_FASE2.md](CAMBIOS_2026-12-03_FASE2.md) | Phase 2: semantic decomposition and per-node subagents |
| [CAMBIOS_2026-12-02_MEJORAS_HARNESS.md](CAMBIOS_2026-12-02_MEJORAS_HARNESS.md) | Harness improvements to surpass OpenCode |
| [CAMBIOS_2026-12-02_GPTOSS_ROBUSTEZ.md](CAMBIOS_2026-12-02_GPTOSS_ROBUSTEZ.md) | `auto` loop robustness for gpt-oss-20b |
| [CAMBIOS_2026-12-01_BENCHMARK_HARNESS_CLOUD.md](CAMBIOS_2026-12-01_BENCHMARK_HARNESS_CLOUD.md) | Experimental harness comparison lai vs OpenCode with a cloud model (Rule 4 exception) |
| [CAMBIOS_2026-11-30_TUI_SESSIONS.md](CAMBIOS_2026-11-30_TUI_SESSIONS.md) | TUI session panel |
| [CAMBIOS_2026-11-30_TUI_RESIZABLE.md](CAMBIOS_2026-11-30_TUI_RESIZABLE.md) | Resizable layout with mouse drag |
| [CAMBIOS_2026-11-30_TUI_PLAN_ACT.md](CAMBIOS_2026-11-30_TUI_PLAN_ACT.md) | TUI plan/act mode |
| [CAMBIOS_2026-11-30_TUI_GIT.md](CAMBIOS_2026-11-30_TUI_GIT.md) | TUI git panel |
| [CAMBIOS_2026-11-30_INIT_WIZARD.md](CAMBIOS_2026-11-30_INIT_WIZARD.md) | `init_wizard` model recommendation |
| [CAMBIOS_2026-11-30_GIT_TOOLS.md](CAMBIOS_2026-11-30_GIT_TOOLS.md) | `git_rollback` and `git_undo` |
| [CAMBIOS_2026-11-30_AUTO_COMMIT.md](CAMBIOS_2026-11-30_AUTO_COMMIT.md) | Auto-commit after successful edits |
| [CAMBIOS_2026-11-29_REGISTRO.md](CAMBIOS_2026-11-29_REGISTRO.md) | Rule 13: historical SWE registry |
| [CAMBIOS_2026-11-29_HARNESS.md](CAMBIOS_2026-11-29_HARNESS.md) | Harness fixes after analysing the 27 empty patches |
| [CAMBIOS_2026-11-28_SANDBOX.md](CAMBIOS_2026-11-28_SANDBOX.md) | bubblewrap sandbox, contracts, `apply_patch` manifest guard |
| [CAMBIOS_2026-11-28_REGLA12.md](CAMBIOS_2026-11-28_REGLA12.md) | Rule 12: SWE estimation with Wilson CI and sample sizes |
| [CAMBIOS_2026-11-28_MUESTRA62.md](CAMBIOS_2026-11-28_MUESTRA62.md) | Reproducible 62-instance sample, ICC and cluster bootstrap |
| [CAMBIOS_2026-11-28_MEJORAS4.md](CAMBIOS_2026-11-28_MEJORAS4.md) | Prompt cache, truncation guard, credential read guard |
| [CAMBIOS_2026-11-28_MEJORAS3.md](CAMBIOS_2026-11-28_MEJORAS3.md) | Sandbox env scrub, `/run` masking, indentation-tolerant `edit` |
| [CAMBIOS_2026-11-28_MEJORAS2.md](CAMBIOS_2026-11-28_MEJORAS2.md) | Sandbox diagnostics, network opt-in, command allowlist |
| [CAMBIOS_2026-11-28_LLAMACPP.md](CAMBIOS_2026-11-28_LLAMACPP.md) | llama.cpp enabled locally, GPU/context cascade, throughput |
| [CAMBIOS_2026-11-28_GATEWAY.md](CAMBIOS_2026-11-28_GATEWAY.md) | Gateway reports real upstream context; gateway/serve tests enabled |
| [CAMBIOS_2026-11-28_CI_HIGIENE.md](CAMBIOS_2026-11-28_CI_HIGIENE.md) | Repository hygiene, Rust in local CI, docs truth pass |
| [CAMBIOS_2026-11-28.md](CAMBIOS_2026-11-28.md) | Manifest guard, TUI without TTY, benchmark pending items |
| [CAMBIOS_2026-11-27_SWEBENCH.md](CAMBIOS_2026-11-27_SWEBENCH.md) | llama.cpp GPU run, patch application review and fixes |
| [CAMBIOS_2026-11-27_MEJORAS.md](CAMBIOS_2026-11-27_MEJORAS.md) | `bash` profile, context budget, `edit`, telemetry deadlock |
| [CAMBIOS_2026-11-27.md](CAMBIOS_2026-11-27.md) | LLM client, tools, policy, MCP server and lint review |
| [CAMBIOS_2026-11-26_MEJORAS2.md](CAMBIOS_2026-11-26_MEJORAS2.md) | Rule 4 guard, tool-call parser fix, fmt/clippy, measurements |
| [CAMBIOS_2026-11-26_DOCKER.md](CAMBIOS_2026-11-26_DOCKER.md) | Docker unblocked, dataset download, container networking |
| [CAMBIOS_2026-11-26_PENDIENTES.md](CAMBIOS_2026-11-26_PENDIENTES.md) | Docker-free pending work: offline tests, docs fixes |
| [CAMBIOS_2026-11-26.md](CAMBIOS_2026-11-26.md) | Before/after record of the 2026-11-26 changes |

## 10. Decision records

| File | Description |
|------|-------------|
| [decisions/README.md](decisions/README.md) | Index of all ADRs |
| [ADR-0001-rama-fase-0-1-harness.md](ADR-0001-rama-fase-0-1-harness.md) | Decision: rescue sandbox + contracts from the old branch, archive the rest |
| [decisions/ADR-0002-adopcion-metarreglas.md](decisions/ADR-0002-adopcion-metarreglas.md) | Decision: adopt the adapted ruleset, guardrails and traceability |
| [decisions/ADR-0003-routing-jerarquico.md](decisions/ADR-0003-routing-jerarquico.md) | Routing and hierarchy decision |
| [decisions/ADR-0010-entrenamiento-solo-local.md](decisions/ADR-0010-entrenamiento-solo-local.md) | Decision: RECAP and distillation are trained locally only; no external adapters or API teachers (Regla 0) |
| [decisions/ADR-0011-finetune-completo-no-lora.md](decisions/ADR-0011-finetune-completo-no-lora.md) | Decision: `llama-finetune` is full fine-tuning, not LoRA; `--rank/--alpha` are not applied and the CLI now says so |

## External References

- [DOCUMENTACION_REGLAS.md](../DOCUMENTACION_REGLAS.md) — Single source of truth for project rules
- [REGLAS_METAPROYECTOS.md](REGLAS_METAPROYECTOS.md) — Adapted ruleset P0/P1/P2
- [CHECKLIST_ENTREGA.md](../CHECKLIST_ENTREGA.md) — Mandatory pre-delivery checklist
- [README.md](../README.md) — User-facing project overview
- [AGENTS.md](../AGENTS.md) — Agent/developer reference
- [CONTRIBUTING.md](../CONTRIBUTING.md) — Contribution guidelines
- [BENCHMARKS.md](../BENCHMARKS.md) — Measured results and declared limitations

## Architecture (current)

The primary implementation is the Rust CLI. The Python CLI is legacy and is
kept in maintenance mode; the Go gateway is optional.

```
User → lai (Rust CLI) ──────────────────────▶ llama.cpp (8080)
                    └──▶ gateway-go (8081) ──▶ llama.cpp (8080)

Legacy: lai.py (CLI) ──▶ ToolRegistry ──▶ llama.cpp (8080)
        lai.py serve (8082) ──▶ OpenCode / [OI]-compatible clients
```

> The Rust CLI has **42 subcommands**, including `serve`, `review`, `fix`,
> `search` and `project`. The Python CLI still exposes `serve` on 8082 and some
> behaviours the Rust port does not, so **do not assume parity in either
> direction**: check `lai --help` and `lai_rust/src/main.rs`.
> Verified 2026-12-17 with `lai --help`.

## Service Ports

| Service | Port | Bind | Protocol |
|---------|------|------|----------|
| llama.cpp | 8080 | 127.0.0.1 | HTTP + SSE |
| gateway-go | 8081 | 127.0.0.1 | HTTP + SSE |
| Ollama | 11434 | 127.0.0.1 | HTTP |
| lai serve (legacy) | 8082 | 127.0.0.1 | HTTP + SSE |

## Model Configuration

Defaults in `scripts/start-llama.sh` (override with `LAI_CONTEXT`, `LAI_NGL`):

- **Model**: Qwen3-8B-Q4_K_M
- **Context**: 32768 tokens
- **GPU layers**: `auto` by default. `scripts/start-llama.sh` tries
  `99:32768 → 99:16384 → 50:18432 → auto:16384 → auto:8192 → 0:4096` and uses
  the first that starts. On this 8 GB GPU the winner is `-ngl 99 -c 16384`
  (72 t/s generation); see `BENCHMARKS.md`.
- **Reasoning**: `--reasoning-format deepseek --reasoning-budget 1024`
- **Sampling (agent)**: temp=0.2, top_p=0.95, top_k=20, min_p=0, thinking=false

## Quality Gates

Local CI covers both implementations:

```bash
make check        # Python compile + ruff + pytest + Rust fmt/clippy/test + docs + metarules
make ci           # full local pipeline (scripts/ci_local.sh --ci)
make quality      # extended quality gates (coverage, security, complexity)
make gateway-check
```

The Rust steps require `cargo`; in `--ci` mode a missing toolchain is a failure,
because Rust is the primary implementation. `go` is optional and only builds the
gateway.

## Documentation checks

| Command | What it guarantees |
|---|---|
| `python3 scripts/check_docs_stats.py` | `README.md` and `AGENTS.md` CLI stats match the binary and `tools.rs` (Regla 14) |
| `python3 scripts/check_docs_index.py` | Every `DOCS/*.md` is indexed here, every `pub mod` in `lib.rs` is in `AGENTS.md`, and no relative link is broken |
| `python3 scripts/check_docs.py` | Ports, context sizes and deprecated flags across all docs (Regla 6/7) |
| `python3 scripts/check_metarules.py` | Governance artefacts, P0/P1 rules, traceability, secrets (Regla 3) |
