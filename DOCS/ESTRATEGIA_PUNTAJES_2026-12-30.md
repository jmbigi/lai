# Estrategia de mejora de puntajes de autonomía — 2026-12-30

**Objetivo:** Subir todas las categorías < 80 a ≥ 80, y las 80-89 a ≥ 90 (salvo #13 y #14 que se excluyen por decisión del operador).

**Reglas:** Gradual, pre-registrado, medición local real, sin modelos grandes, investigación externa antes de cambiar código (Regla 17/25/26/27).

---

## Tabla de tareas/objetivos por categoría

| # | Categoría | Nota | Objetivo | Estado | Avance | Calificación parcial | Próxima acción concreta |
|---|---|---:|---|---|---|---|---|
| 1 | Comprensión repositorio/contexto | 86 | ≥ 90 | Holdout xarray/sphinx n=40: hit@5 0,425; línea/hunk débiles; H3 ±2 falló y revertido. **Investigación completa: BGE-small GGUF validado** | **Línea/hunk es el cuello**; embeddings locales no probados | 86 → 87 si embeddings locales + holdout distinto demuestran Δ ≥ +0,05 line_hit@5 | **Implementar BGE-small GGUF via Ollama + sqlite-vec híbrido RRF + pre-registro H4 holdout nuevo** |
| 2 | Comprensión requisitos/espec | 83 | ≥ 90 | H9/H10 NO CUMPLE (vago 5/42=0,119 > 0,10); 2 FP contextuales auditados | Léxico-estructural; sin desambiguación semántica | 83 → 84 si desambiguación "mejora" como etiqueta/negación en holdout externo | **Pre-registro H11 desambiguación contextual con corpus externo (SWE-reqs, GitHub issues)** |
| 3 | Planificación y descomposición | 75 | ≥ 80 | Solo A/B guionizado n=30 OK; descomposición semántica con LLM real **no medida** | Falta campaña real multiarchivo con modelo | 75 → 76 si campaña real 1 modelo + n≥20 tareas multiarchivo | **Pre-registro H3-real: qwen2.5-coder:7b GPU, n≥20 SPEC→PLAN_TREE, oráculo congelado** |
| 4 | Bucle autónomo | 79 | ≥ 80 | Campaña n=30 independiente: 6/30=0,200 [0,095–0,373]; 17 tamper, 8 timeout; **H1/H2/H3 fallaron**. **Mejoras prompt subagente implementadas (subagent_executor.rs)** | Cuello: fiabilidad de edición (write_file completo, parsers lenientes, timeout inactividad) | 79 → 80 **solo** si campaña nueva pre-registrada ≥ 0,80 tras mejora determinista de edición | **Campaña pre-registrada #4 (n≥30) con mejoras ya en subagent_executor.rs** |
| 5 | Tool calling | 86 | ≥ 90 | Nativa qwen3:8b 81,0 % efectiva (reasoning_effort:none), 100 % args; selección sigue por debajo de pipeline texto | Un modelo/perfil; fixture solo lectura | 86 → 87 si selección ≥ pipeline texto en escritura/shell real | **Medir selección nativa vs texto en tareas escritura real (n≥30, 2 modelos)** |
| 6 | Edición/parches | 80 | ≥ 90 | Batería determinista n=30 OK; **piloto exploratorio 11/30, H9 confirmatorio 8/30 accepted/oracle** | Modelo limita calidad; H9 ≥24/30 fallado | 80 → 81 si H9-reintento con mejoras deterministas ≥ 24/30 | **write_file whole-file + tree-sitter pre-check + replace_lines guidance + budget; H10 pre-registrado** |
| 7 | Verificación determinista | 87 | ≥ 90 | Mutación + oráculo independiente en puerta; fail-closed; 27 tests; **rama verify-clean aislada**; sin campaña mutación amplia/externo | Falta integración e2e verify-clean en auto + campaña mutación repetida | 87 → 88 si verify-clean en main + campaña mutación n≥50 kill rate | **Merge feat/oracle-integrity-auto + campaña mutación real con oráculo congelado** |
| 8 | Auto-reparación/rollback | 85 | ≥ 90 | cmd_repair live; registro en CAMBIOS; tests | Limitada a fallos locales/modelo disponible | 85 → 86 si n≥30 reparaciones con tasa éxito/regresiones/tiempo | **Campaña reparación n≥30 (sintaxis, tests, tipos) con modelo real** |
| 9 | Estancamiento/recuperación | 78 | ≥ 80 | Batería guionizada OK; **H7 real n=30: 0/30 detecciones, 11 FN no-tamper, 19 tamper** | Detector no ve agotamiento sin parche válido; tests manipulados = tamper | 78 → 79 si detector determinista no-progreso/agotamiento tool calls + campaña confirmatoria | **Pre-registro H8: detector errores herramienta repetidos + tool calls sin edición + presupuesto; campaña real n≥30** |
| 10 | Contexto/tokens | 83 | ≥ 90 | Refactor exacto + batería n=96 superficies: full −17 %, lazy −32 %, bash −0,8 %; **sin calidad con modelo** (lane ocupado) | Un tokenizer; superficies fijas; sin contexto proyecto/historial | 83 → 84 si A/B pre-registrado calidad compacto vs extenso con modelo local | **Pre-registro A/B calidad: full/lazy vs texto extenso, contexto proyecto, tareas bug/largas, lane GPU libre** |
| 11 | Memoria episódica | 83 | ≥ 90 | A/B real multiarchivo H6 n=30: ON 30/30 vs OFF 0/30, p=1,86e-9 | 2 archivos, 1 modelo 7b, temp 0; OFF falla por valores solo en memoria | 83 → 84 si ampliar archivos/familias/modelos + recuperación semántica abierta | **Pre-registro H7: ≥4 archivos, ≥2 modelos, retención/invalidación, OFF inferencia parcial** |
| 12 | Routing/selección modelo | 70 | ≥ 80 | H4 criterio puntual OK (1.5b vs 3b extracción); **H5 multilingüe NEGATIVA**: 1.7b 0,500/0,033 vs 7b 0.967/1.000; compuerta opt-in. **Investigación completa: Qwen3-1.7B reasoning mode mejor candidato** | Pequeño falla en multilingüe/extracción; compuerta no se activa por defecto | 70 → 71 si ≤3B mejora multilingüe/extracción medido **antes** de enrutar por defecto | **Medir H5b/H5c/H5e con qwen3:1.7b (reasoning mode) + qwen3:4b vs 7b** |
| 15 | Inferencia activa/EIG | 83 | ≥ 90 | H3 27 tools: mecanismo 108/108, baseline 107/108=0,991 vs EIG 0,991 (techo); consultas sintéticas | Techo/saturación; clasificador DeBERTa 16→27 labels pendiente; sin tool calling | 83 → 84 si consultas reales + ambiguas sin techo + medir tool calling LLM | **Pre-registro H4: logs/sesiones reales + consultas ambiguas; alinear clasificador 27 labels** |
| 16 | Planificación jerárquica | 75 | ≥ 80 | E2E guionizado OK; **H8 1 hoja 7b GPU: success=false, 0/1, hoja agota 8 tool calls sin editar** | Cuello: protocolo edición hoja (quema tool calls sin parche válido), no CPU/tamaño | 75 → 76 si mejora determinista edición + campaña real pre-registrada oráculo congelado | **Mismo camino que #4/#6: write_file whole-file + tree-sitter + parser leniente + budget tool calls/hoja; H9 pre-registrado** |
| 17 | Sandbox/aislamiento | 87 | ≥ 90 | Linux bwrap 7/7 + Landlock L3 11/11 PASS; **Win/macOS no ejecutados** | Solo Linux ABI 8; opt-in; un host/kernel | 87 → 88 si matriz real Win/macOS (Docker/Seatbelt) fallo-cerrado + red bloqueada | **Ejecutar tests sandbox_real_e2e en Windows (Docker Desktop) y macOS (Seatbelt/VM)** |
| 18 | Verificación formal | 89 | ≥ 90 | 52 invocaciones reales (Z3/cvc5/Dafny/TLC) 0/0/0; **Crown/Marabou/ERAN ausentes**; TLC ignora timeout | Falta instalar Crown/Marabou/ERAN + timeout real TLC + benchmarks externos | 89 → 90 si Crown/Marabou/ERAN instalados + campaña benchmarks formales externos | **Instalar Crown/Marabou/ERAN + fix timeout TLC + campaña SV-COMP/benchmarks reales** |
| 19 | Observabilidad/telemetría | 89 | ≥ 90 | OTLP batch + correlación determinista; ACP streaming; **colector mock local, sin cliente ACP externo** | IDs deterministas FNV (colisión teórica); batch SDK defaults; feature opt-in | 89 → 90 si colector OTel/Jaeger real + cliente ACP externo + IDs únicos proceso | **Test con OTel Collector/Jaeger real + cliente ACP externo + exportación periódica** |
| 20 | Interop/salud/trazabilidad | 89 | ≥ 90 | Ruff 0 errores; auditoría completa 331 deps (0 vuln, 7 info); OSV real 0 vuln; SBOM 331 | 7 informativos sin reemplazar; sin refresco programado local; tests live ignorados | 89 → 90 si reemplazar deps informativos + refresco cron local RustSec/OSV + CI local tests live | **Actualizar atty/chrono/difference/lru/paste; cron refresco RustSec/OSV; cubrir tests live en CI local** |

---

## Priorización (camino más corto → mayor impacto)

### Bloque 1: Cuello común edición → impacta #3, #4, #6, #16 — **PROGRESO: prompt subagente actualizado**
**Una sola mejora determinista desbloquea 4 categorías.**
- `write_file` whole-file + tree-sitter pre-check (syntax, no function/class loss, shrink ≥75%) — **ya existe en tools.rs**
- Parsers lenientes (recover de `edit`/`replace_lines` sin `path`, comillas Windows) — **ya existe en tools.rs**
- Budget tool calls/hoja + timeout inactividad + **nudges de presupuesto implementados en subagent_executor.rs**
- **Prompt subagente actualizado** con estrategia edición recomendada + presupuesto tool calls
- **Validación offline** → **Campañas pre-registradas #4 (n≥30), #6 (H10 n≥30), #16 (H9 n≥1 hoja), #3 (H3-real n≥20)**

### Bloque 2: Routing #12 — investigación externa **COMPLETADA** + **H5 multilingual RESULTADO NEGATIVO** (2026-12-30)
- **Hallazgo previo**: Qwen3-1.7B (reasoning mode) = mejor candidato ≤3B multilingüe+código (MMMLU 63.27, HumanEval 85.4% thinking). Qwen3-4B para mayor calidad (128K ctx).
- **Resultado H5 multilingual REAL** (routing_benchmark.py, n=30/clase):
  - classification_multilingual: qwen3:1.7b **0.500 (15/30)** IC95=[0.332,0.668] | qwen2.5-coder:7b **0.967 (29/30)** IC95=[0.833,0.994]
  - extraction_multilingual: qwen3:1.7b **0.000 (0/30)** IC95=[0.000,0.114] | qwen2.5-coder:7b **1.000 (30/30)** IC95=[0.886,1.000]
  - routed_by_class selecciona correctamente 7b para ambas clases (acc=0.983)
- **Conclusión**: ≤3B (qwen3:1.7b) **NO cierra gap multilingüe**; compuerta `LAI_ROUTE_SMALL=1` **permanece opt-in**; escalada local medida a 7b (Regla 26) es la selección válida, no cloud.

### Bloque 3: Estancamiento #9 — nuevo detector pre-registrado
- Detector determinista: tool calls repetidos sin edición + errores herramienta repetidos + presupuesto agotado
- Campaña real confirmatoria n≥30

### Bloque 4: Categorías 87-89 → 90 (validación externa/repetida)
- #17: Win/macOS real (Docker/Seatbelt)
- #18: Crown/Marabou/ERAN + benchmarks externos
- #19: OTel Collector/Jaeger real + cliente ACP externo
- #20: Reemplazar 7 deps informativos + cron local + CI local tests live

### Bloque 5: #1, #2, #5, #10, #11, #15 — pre-registros de medición calidad
- **#1 investigación completa**: BGE-small GGUF validado, implementación pendiente
- **#2, #5, #10, #11, #15**: Requieren lane GPU libre para medición con modelo real
- Pre-registros listos o por escribir

---

## Investigación externa realizada (Regla 17/25) — 2026-12-30

| Tema | Hallazgos clave | Fuentes verificadas | Modelo recomendado |
|---|---|---|---|
| **Embeddings locales para localizador línea/hunk** | BGE-small (33M params, 384 dim) = mejor balance velocidad/calidad. 98% rendimiento de bge-large, 8x más rápido. GGUF disponible para llama.cpp/Ollama. sqlite-vec + FTS5 híbrido (RRF) supera ColBERTv2 (110M) con BGE-small fine-tuned. | ArXiv:2604.15484 (vstash), BAAI/bge-small-en-v1.5, CompendiumLabs GGUF (816K descargas), benchmarks MTEB 53.86 | **BGE-small GGUF (Q4_K_M ~24MB)** via Ollama/llama.cpp |
| **Modelos ≤3B multilingües código + razonamiento** | Qwen3-1.7B: MMMLU 63.27 (multilingüe), HumanEval 85.4% (thinking), dual-mode. Qwen3-4B: 128K ctx, mejor calidad. Gemma-2-2B: multilingüe pero coding débil (HumanEval ~17%). SmolLM2-1.7B: rápido pero sensible a formato prompt. Phi-3-mini: 3.8B (excede 3B). Gap H5: qwen3:1.7b 0.500/0.033 vs 7b 0.967/1.000 en classification/extraction. | ArXiv:2505.09388 (Qwen3), Artificial Analysis, Noometry, efficient-llm repo, ArXiv:2612.47034 (LoRA SLMs) | **Qwen3-1.7B (reasoning mode)** + **Qwen3-4B** para medir H5b/H5c/H5e |
| **LoRA/QLoRA especialización transferencia SWE** | Fine-tuning SLMs (Qwen2.5-1.5B, Gemma-2-2B, SmolLM2-1.7B, Llama-3.2-1B) con LoRA mejora vulnerability detection: Gemma-2-2B-it accuracy 71.36% (FT) vs 57.14% (base). Transferencia a SWE no medida directamente. | ArXiv:2612.47034 (ICSE 2025), LoRA fine-tuning 4 SLMs sub-2B | **Gemma-2-2B-it** o **Qwen2.5-1.5B** como base LoRA |
| **Verificación formal benchmarks** | SV-COMP, SMT-LIB, TLA+ examples disponibles. TLC real medido (52 invocaciones 0/0/0). Crown/Marabou/ERAN pendientes instalación. | lai_rust/tests/tlc_real_battery.rs, formal_verifier_battery.rs | Instalar Crown/Marabou/ERAN + campaña SV-COMP |
| **Active Inference en agentes** | vstash: hybrid retrieval (vector + keyword) con RRF adaptativo, fine-tuned BGE-small. Self-supervised embedding fine-tuning da señal gratuita sin labels humanos. | ArXiv:2604.15484, Friston active inference literature | Alinear clasificador DeBERTa 16→27 labels + medir tool calling real |

---

## Cronograma estimado (gradual, paralelo donde sea posible)

| Semana | Foco | Entregable |
|---|---|---|
| 1 | **Bloque 1**: mejoras deterministas edición + validación offline | write_file whole-file + tree-sitter pre-check + parsers lenientes + budget; tests unitarios |
| 1-2 | **Bloque 2**: investigación ≤3B multilingüe + medición H5 | Tabla comparativa ≥5 modelos ≤3B; decisión medir/mejorar/escalar |
| 2 | **Bloque 1**: campaña #4 pre-registrada (n≥30) | Resultado campaña; si ≥0,80 → #4=80 |
| 2-3 | **Bloque 1**: campañas #6 (H10), #16 (H9), #3 (H3-real) | Resultados; subidas parciales |
| 2 | **Bloque 3**: detector estancamiento H8 + campaña | Resultado; si detecta → #9=79 |
| 3 | **Bloque 4**: Win/macOS sandbox, Crown/Marabou/ERAN, OTel real, deps | Matriz resultados; subidas #17-20 |
| 3-4 | **Bloque 5**: pre-registros calidad #1, #2, #5, #10, #11, #15 | Ejecución cuando lane GPU libre |

---

## Riesgos y mitigaciones

| Riesgo | Mitigación |
|---|---|
| Lane GPU ocupado por productor (bloquea mediciones calidad) | Programar ventanas; mediciones CPU-only donde posible (routing, localizador); cola de experimentos |
| Campañas reales lentas (2-3h c/u) | Paralelizar en máquinas distintas; fixtures pre-generados; n mínimo pre-registrado |
| Modelos ≤3B no alcanzan calidad multilingüe | Escalada local medida a 7b (Regla 26) — ya validado 28/32 tasks_v1; no cloud |
| Pre-registro H3/H8/H9/H10 fallan | Documentar negativo (Regla 18/31); no re-correr mismo set; nueva hipótesis pre-registrada |
| Windows/macOS tests requieren infra | Docker Desktop en Windows; VM/Seatbelt en macOS; documentar limitación si no disponible |

---

## Métricas de avance (checkpoint semanal)

| Métrica | Target semana 1 | Target semana 2 | Target semana 3 | Target semana 4 |
|---|---|---|---|---|
| #3 Planificación | 75 | 76 | 78 | ≥ 80 |
| #4 Bucle autónomo | 79 | 80 | 80 | ≥ 80 |
| #6 Edición | 80 | 81 | 83 | ≥ 85 |
| #9 Estancamiento | 78 | 79 | 80 | ≥ 80 |
| #12 Routing | 70 | 71 | 75 | ≥ 80 |
| #16 Jerárquica | 75 | 76 | 78 | ≥ 80 |
| #17 Sandbox | 87 | 88 | 88 | ≥ 90 |
| #18 Formal | 89 | 89 | 90 | ≥ 90 |
| #19 Obs | 89 | 89 | 90 | ≥ 90 |
| #20 Salud | 89 | 89 | 90 | ≥ 90 |
| #1,2,5,10,11,15 | Sin cambio | +1 c/u | +2 c/u | ≥ 90 |

---

**Próximo paso inmediato:** Iniciar Bloque 1 (mejoras deterministas de edición) — es el cuello común de 4 categorías y no requiere GPU.