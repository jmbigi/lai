# Gobernanza de harnesses y modelos — registro inicial 2026-12-20

**Propósito:** cumplir la instrucción de revisar commits y dejar trazabilidad de qué arnés, modelo y tipo de evidencia produjeron cada cambio o avance. Este registro no sustituye las mediciones crudas ni el `DOCS/PUNTAJES_PROGRAMACION_AUTONOMA.md`; las enlaza y resume.

**Regla asociada:** Regla 33 de `DOCUMENTACION_REGLAS.md`.

---

## 1. Cómo leer este registro

- **Confirmatorio:** corrida preregistrada, n y criterio congelados antes de medir; resultado válido aunque sea negativo.
- **Exploratorio:** sirve para diseñar harness o hipótesis; no decide nota por sí solo.
- **Inválido por infraestructura:** contención GPU/CPU, caída de endpoint o timeout sistémico; no se usa como conclusión de capacidad del modelo.
- Los incrementos de puntaje solo se aceptan con medición local, denominador, intervalo/Wilson cuando aplica y artefacto crudo o documento de medición. Los negativos se documentan y no se reajustan umbrales post-hoc.

## 2. Campañas con modelo local (24 h recientes)

| Fecha | Harness / campaña | Modelo alumno / profesor | Tareas y resultado medido | Artefacto / medición | Validez y decisión |
|---|---|---|---|---|---|
| 2026-12-19 | Memoria episódica multiarchivo H6 (`memory_auto_ab.py --fixture multifile`) | `qwen2.5-coder:7b` local | 30 pares ON/OFF; ON 30/30 vs OFF 0/30; McNemar `p=1,86e-9`; 0 tamper/timeouts | `DOCS/MEDICION_MEMORIA_MULTIFILE_H6_2026-12-19.md`, `PREREGISTRO_MEMORIA_MULTIFILE_2026-12-19.md`, JSON scratch `memory_multifile_2026-12-19.*` | Confirmatorio; mecanismo y oráculo dinámico. **#11 75→83**. Límite: OFF falla por diseño de valores solo en memoria; tareas sintéticas de 2 archivos. |
| 2026-12-19 | Bucle autónomo N30 independiente (`real_auto_campaign_independent.py`) | `qwen2.5-coder:7b` local | 6/30 true success; 17 tamper de tests; 8 timeouts; 0/6 paradas limpias; `false_positives=0` | `DOCS/MEDICION_BUCLE_REAL_N30_2026-12-19.md`, `PREREGISTRO_BUCLE_REAL_N30_INDEPENDIENTE_2026-12-19.md`, JSON `real_auto_ind30_2026-12-19.json` | Negativo confirmatorio; umbral ≥0,80 y paradas no cumplidos. **#4 sigue 79**. |
| 2026-12-19 | Estancamiento H7 (`stagnation_real_campaign.py`) | `qwen2.5-coder:7b` local | 0/30 detecciones; 11 FN no-tamper; 19 tamper; 0 accepted; 0 infra | `DOCS/MEDICION_ESTANCAMIENTO_REAL_N30_2026-12-19.md`, `PREREGISTRO_ESTANCAMIENTO_REAL_N30_2026-12-19.md`, JSON `stagnation_real30_2026-12-19.*` | Negativo confirmatorio; el detector no cubre bypass por tests manipulados ni salidas sin marcador. **#9 sigue 78**. |
| 2026-12-19 | Routing multilingüe H5 (`routing_benchmark.py --suite multilingual`) | `qwen3:1.7b` vs `qwen2.5-coder:7b`; Ollama local | 1.7b: 15/30 clasificación, 1/30 extracción; 7b: 29/30 y 30/30; routing siempre elige 7b; sin ahorro medido | `DOCS/MEDICION_ROUTING_MULTILINGUAL_H5_2026-12-19.md`, `PREREGISTRO_ROUTING_MULTILINGUAL_2026-12-19.md`, JSON `routing_multilingual_2026-12-19.json` | Negativo confirmatorio para cascada con ese pequeño; `think:false` corrigió thinking starvation. **#12 sigue 70**. |
| 2026-12-19 | Jerárquico H8 1 hoja (`hierarchy_single_leaf_run.py`, `plan execute --decompose`) | `qwen2.5-coder:7b` local | 0/1; hoja agotó 8 tool calls sin editar `app.py`; sin timeout/tamper; oráculo/host rojos | `DOCS/MEDICION_JERARQUICO_1HOJA_REAL_2026-12-19.md`, `PREREGISTRO_JERARQUICO_1HOJA_2026-12-19.md`, JSON `h16_real_2026-12-19.json` | Negativo confirmatorio; cuello de mecanismo/subagente, no tamaño. **#16 sigue 75**. |
| 2026-12-19/20 | Edición multiarchivo exploratoria y H9 con test visible (`edit_multifile_real_campaign.py`) | `qwen2.5-coder:7b` local | Piloto max4: 11/30 accepted, config 30/30, service dinámico 11/30, 0 timeouts. H9 max8/test visible: 8/30 accepted, 10/30 HIDDEN_OK, 12 timeouts, 0 tamper | `DOCS/MEDICION_EDICION_MULTIARCHIVO_EXPLORATORIA_2026-12-19.md`, `DOCS/MEDICION_EDICION_MULTIARCHIVO_H9_2026-12-20.md`, `PREREGISTRO_EDICION_MULTIARCHIVO_H9_2026-12-20.md`, JSON/logs `edit_multifile_*`, `edit_h9_real30_*` | Piloto exploratorio sin gate; H9 confirmatorio negativo para ≥24/30. **#6 sigue 80**. No repetir sin H10/fallo accionable. |
| 2026-12-19/20 | Especialización LoRA v10 0.5B y semillas L2 (`agentic_ab.py`, flywheel/local; profesor `qwen2.5-coder:7b`) | alumno LoRA 0.5B v10 seeds 42/43/44; base llama.cpp `:18080`, adaptado `:18082`; profesor Ollama 7B | L2: base 0/96 vs v10 15/96 (`p=6,1e-5`); 2/96 vs 17/96 (`p=2,7e-4`); 2/96 vs 12/96 (`p=0,0129`); ID 3/32 vs 11/32 (`p=0,0078`); 0 FP; mutaciones válidas adaptadas ~50–62% vs base ~21–31% | `DOCS/MEDICION_V10_ESTILOS_2026-12-19.md`, `DOCS/REPRODUCIR_V10_2026-12-19.md`, `experiments/agentic_ab/runs/L1-*`, `L2-*`, `ID-tasks*`, `flywheel_v10*` | Confirmatorio OOD familias+estilos y replicación de semilla; una tarea atómica, no SWE. **#13 50→60**; #14 sigue 45. Run L1 seed43 con 54/60 timeouts por contención GPU declarado inválido y no entra en cálculo. |
| 2026-12-20 | Comparativo 1.5B base vs LoRA 1.5B (`agentic_ab.py --only-arm`, brazos separados + merge) | `lai-base-15b` vs `lai-v10-15b` por Ollama; LoRA GGUF en brazo adaptado | 22/96 vs 24/96; +2,1 pp; McNemar `p=0,86`; IC incluye 0 y +10 pp; MDE 15,6 pp; mutaciones válidas base 89,2% vs adaptado 71,1% | `DOCS/MEDICION_TAMANOS_2026-12-20.md`, `PREREGISTRO_TAMANOS_2026-12-20.md`, `L2-15b-*.json`, `L2-base15-vs-v10_15.json` | No concluyente: sin ganancia grande del adaptador sobre base más fuerte y test sin potencia para efecto pequeño; no declarar “no escala”. Backend/quantización declarados; 3B QLoRA con OOM/desviación. #13 se mantiene 60. |
| 2026-12-20 | Recuperación fail→fix (`recovery_flywheel.py`) | estudiante `svc-best`/v10 0.5B en `:18083`; profesor local `qwen2.5-coder:7b` Ollama | 60 tareas: 19 ya pasaban, 13 correcciones fallidas del profesor, 28 filas de recuperación verificadas; 0 timeouts de generación | `DOCS/PREREGISTRO_RECUPERACION_2026-12-20.md`, `scripts/recovery_flywheel.py`, `experiments/especializacion/data/recovery_v11.jsonl`, `recovery_v11_stats.json` | Datos reales para v11; **no hay entrenamiento ni evaluación v11 todavía**. No sube #13/#14; no usar L1/L2 para generar recuperación. |

## 3. Harnesses deterministas / offline sin LLM de generación

| Harness / guardián | Qué mide o ejecuta | Modelo | Resultado verificado | Decisión |
|---|---|---|---|---|
| Landlock e2e (`landlock_real_e2e.rs`, `run_command` con `LAI_LANDLOCK=1`) | Aislamiento de escritura, symlink, rename, rutas extra | Sin LLM; kernel Landlock ABI 8 | 11/11 escenarios reales en ~17 ms; integración 1/1; tests lib/ignored | #17 84→87; límites Linux/escritura y opt-in documentados. |
| TLC/TLA+ y batería formal (`tlc_real_battery.rs`, `formal_verifier_battery.rs`) | Verificación formal Safe/Unsafe/Unknown y parseo de errores | Java/TLC; sin LLM | TLC 5 Safe + 5 Unsafe; batería 42/0/0; 0 falsos rechazos/aceptaciones; errores de parseo → Unknown | #18 86→89; Crown/Marabou/ERAN siguen ausentes. |
| OTLP batch/correlación (`otlp_export.rs`) | Exportación de trazas y IDs por sesión | Colector mock local; sin LLM | 3 spans en 1 lote, trace/parent correlacionados; tests serializados por Mutex | #19 87→89; límite colector mock, no Jaeger/OTel externo. |
| OSV/RustSec (`osv_audit.py`, `check_vulns.py`, `rustsec_audit.py`) | Vulnerabilidades y avisos de dependencias | Red OSV/RustSec local; sin LLM | 330 paquetes crates.io; 0 vulnerabilidades activas, 7 informativos; cruce 7/7; exit 0/1/2 | #20 86→89; auditoría opcional, no en `make check` con red. |
| Superficies de prompt/tokens (`evaluate_prompt_tokens.py`, `prompt_surfaces`) | Coste fijo de perfiles y tokenizer local | Tokenizer Qwen; sin generación de calidad | 96 superficies; full −17,0%, lazy −32,2%, bash −0,8%; nativo más barato 96/96 | #10 80→83; calidad con modelo no medida en ese incremento. |
| Localizador BM25 + holdout (`evaluate_localizer.py`, `fetch_localizer_corpus.py`) | Hit@5/MRR/líneas en corpus SWE-bench | Determinista BM25; sin LLM | N40: hit@5 29/40; holdout xarray/sphinx 17/40; H3 ±2 líneas falló y se revirtió | #1 sigue 84; negativo documentado. |
| EIG/tool RAG (`active_inference_h3.rs`, `tool_rag.rs`) | Selección epistémica y cobertura de herramientas | DeBERTa local + determinista; sin LLM generativo | 108/108 mecanismo; 27/27 herramientas; sin superioridad EIG por techo; H2 no-regresión | #15 80→83; consultas sintéticas. |

## 4. Reglas de actualización

1. Toda fila nueva debe enlazar a documento de medición, preregistro, commit o JSON crudo local.
2. Si una corrida es inválida por contención de infraestructura, se marca como tal y no se usa para afirmar capacidad del modelo.
3. Los negativos se registran; no se borran ni se reemplazan por umbrales post-hoc.
4. El mejor harness no es el que tiene más claims, sino el que produce éxito verificado con oráculo/congelado, menor tasa de timeouts/tamper y reproducibilidad local. Hoy: memoria episódica H6 y el pipeline v10/L2 tienen la evidencia positiva más fuerte; edición multiarchivo, bucle N30, estancamiento, routing 1.7b y jerárquico H8 tienen negativos o límites claros.
5. Este registro no edita puntajes por sí solo; `DOCS/PUNTAJES_PROGRAMACION_AUTONOMA.md` solo cambia con medición nueva válida.
