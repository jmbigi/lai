# Verificación de referencias, estudios y arquitectura — 2026-12-08

**Propósito.** Comprobar con evidencia ejecutada (P0.1) que las referencias
citadas existen y que la arquitectura descrita en la documentación corresponde
al código real. No introduce cambios de comportamiento: es un acta de
verificación.

**Método.**

- Referencias: consulta a la API oficial de arXiv
  (`https://export.arxiv.org/api/query?id_list=…`) el 2026-12-08; se comparó el
  título devuelto con el citado en `DOCS/ARQUITECTURA_SLM_JERARQUICA.md`.
- Arquitectura: existencia y tamaño de cada módulo en `lai_rust/src/`.
- Medición: lectura de `swebench/data/registry.jsonl` y de `DOCS/REGISTRO_SWE.md`
  (generado, Regla 13).
- Artefactos de especialización: `ls`/`readlink` sobre `models/`.

---

## 1. Referencias y estudios (10/10 verificadas)

| arXiv | Fecha | Título devuelto por la API | Uso en la arquitectura |
|---|---|---|---|
| `2606.22606` | 2026-06-21 | Sub-Billion, Super-Frontier: Small Language Models Rival Zero-Shot Frontier LLMs… | SLM competitivo (Christou & Tsoumakas) |
| `2602.01848` | 2026-02-02 | ROMA: Recursive Open Meta-Agent Framework for Long-Horizon Multi-Agent Systems | árboles de subtareas |
| `2510.23822` | 2025-10-27 | ReCAP: Recursive Context-Aware Reasoning and Planning for LLM Agents | descomposición con contexto |
| `2605.06639` | 2026-05-07 | Recursive Agent Optimization | agente recursivo entrenado |
| `2512.24601` | 2025-12-31 | Recursive Language Models | prompts como objetos recursivos |
| `2510.03847` | 2025-10-04 | Small Language Models for Agentic Systems: A Survey… | SLM-default |
| `2205.10625` | 2022-05-21 | Least-to-Most Prompting Enables Complex Reasoning in LLMs | descomposición por niveles |
| `2305.04091` | 2023-05-06 | Plan-and-Solve Prompting | planificación explícita |
| `2203.14465` | 2022-03-28 | STaR: Bootstrapping Reasoning With Reasoning | rejection sampling |
| `2306.11644` | 2023-06-20 | Textbooks Are All You Need (phi-1) | datos sintéticos verificados |

**Conclusión:** las diez referencias existen y el título coincide con la
atribución del documento. No se detectaron identificadores inventados.

> Estas referencias son **diseño**, no resultados de lai. Ninguna cifra de esos
> papers se presenta aquí como medida del proyecto (Regla 12/17).

---

## 2. Arquitectura frente al código

Módulos citados en `AGENTS.md` / `DOCS/ARQUITECTURA_SLM_JERARQUICA.md` y su
presencia real en `lai_rust/src/`:

| Módulo | Líneas | Presente |
|---|---:|---|
| `routing.rs` | 1070 | ✓ |
| `hierarchy.rs` | 1166 | ✓ |
| `estimate.rs` | 619 | ✓ |
| `session_budget.rs` | 606 | ✓ |
| `landlock_guard.rs` | 390 | ✓ |
| `write_scope.rs` | 487 | ✓ |
| `stagnation.rs` | 414 | ✓ |
| `verify_clean.rs` | 881 | ✓ |
| `test_manifest.rs` | 218 | ✓ |
| `verify_signing.rs` | 193 | ✓ |
| `acceptance.rs` | 378 | ✓ |
| `repair_router.rs` | 207 | ✓ |
| `sandbox.rs` | 724 | ✓ |
| `contracts.rs` | 244 | ✓ |
| `contract.rs` | 1242 | ✓ |
| `specialist_data.rs` | 866 | ✓ |
| `token_budget.rs` | 177 | ✓ |
| `token_audit.rs` | 495 | ✓ |
| `best_of_n.rs` | 248 | ✓ |
| `context_budget.rs` | 990 | ✓ |
| `decomposition.rs` | 810 | ✓ |
| `training.rs` | 549 | ✓ |

**22/22 módulos existen.** Conteos globales: **62** `pub mod` en `lib.rs`,
**37** subcomandos, **27** herramientas del agente, **654** tests
(`#[test]`/`#[tokio::test]`).

---

## 3. Estado de medición (Regla 12/13)

`swebench/data/registry.jsonl` contiene **9 corridas** de 4 modelos;
`DOCS/REGISTRO_SWE.md` está generado desde ese registro (no editado a mano).

| run_id | modelo | resueltas |
|---|---|---:|
| `qwen3-8b-n62-ctx16384` | qwen3-8b | 8 |
| `qwen3-8b-n62-fixes` | qwen3-8b | 8 |
| `qwen3-8b-n62-clean` | qwen3-8b | 7 |
| `qwen3-8b-n62-editproto` | qwen3-8b | 7 |
| `qwen3-8b-final` | qwen3-8b | 2 |
| `qwen3-8b-20261128-local` | qwen3-8b | 1 |
| `gptoss-20b-pilot10` | gpt-oss:20b | 1 |
| `20261207-2200-qwen3-1.7b-tier0` | qwen3:1.7b | 1 |
| `20261207-020730-qwen2.5-0.5b` | qwen2.5-0.5b | 0 |

Todas son PRELIMINAR (n < 30). Ninguna se presenta como superioridad.

---

## 4. Artefactos de especialización

| Archivo | Tamaño real | Nota |
|---|---|---|
| `models/qwen2.5-0.5b-ft-20261207.gguf` | 1.9 GB | modelo ajustado (LoRA fusionado) |
| `models/qwen2.5-0.5b-ft-20261207-q4_k_m.gguf` | 380 MB | cuantizado |
| `models/qwen2.5-0.5b-fp32.gguf` | 1.9 GB | **symlink** a un directorio externo de modelos |

El symlink resuelve a un archivo real de 1.9 GB (`readlink -f`). `models/` está
en `.gitignore`, así que no se versiona.

---

## 5. Discrepancias detectadas (no corregidas)

Se reportan en lugar de modificarse en silencio (P1.10):

1. **«13 tests privilegiados»** (`DOCS/PLAN_MAESTRO_ESTADO.md:19`) frente a
   **36** atributos `#[ignore]` en el árbol actual
   (`tests/infrastructure.rs` 11, `tests/integration_services.rs` 10,
   `src/tools.rs` 9, `src/landlock_guard.rs` 3, `src/budget_store.rs` 2,
   `src/benchmark/rapl.rs` 1). La cifra del documento está desactualizada.
2. **«13 tests que verifican el parseo y el estadístico»**
   (`DOCS/PLAN_MAESTRO_ESTADO.md:123`) frente a **18** tests en `estimate.rs`.
   Probablemente el conteo es anterior a tests añadidos después.

Propuesta (requiere decisión del operador): sustituir ambas cifras por una
referencia al comando que las cuenta, o regenerarlas, para que no vuelvan a
quedar obsoletas.

---

## 6. Qué falta (estado real)

| Falta | Por qué | Herramienta lista |
|---|---|---|
| **Varianza del arnés** | Dos A/B idénticos dieron 4/5 vs 2/5 y 2/5 vs 3/5: la varianza domina | `experiments/varianza/measure_variance.py` — **corrida en curso** (5 tareas × 2 variantes × 3 reps, `qwen3:8b`) |
| Experimento controlado 0.5B especializado vs 8B generalista | Requiere GPU libre para sintetizar/evaluar | `experiments/especializacion/{tasks.jsonl,evaluate.py}` |
| A/B con n ≥ 30 | Único modo de afirmar algo (Regla 12) | `scripts/ablate.py` + `LAI_STRUCTURED_PLANNING=1` |
| `swebench/evaluate.py` | Falta puntuar parches (`FAIL_TO_PASS`/`PASS_TO_PASS`) | harness por etapas 1–3 completo |

---

## Antes / Después

- **Antes:** las referencias y la arquitectura estaban citadas en la
  documentación, pero no existía un acta que las contrastara con la fuente
  original ni con el código.
- **Después:** 10/10 referencias verificadas contra la API de arXiv; 22/22
  módulos confirmados; 2 discrepancias de conteo documentadas; estado de
  medición y pendientes explicitados.

## Evidencia ejecutada

```text
curl https://export.arxiv.org/api/query?id_list=...   -> 10 entries, títulos coincidentes
grep -c "pub mod" lai_rust/src/lib.rs                 -> 62
subcomandos (enum Commands)                           -> 37
register_tool("...") en tools.rs                      -> 27
#[test] / #[tokio::test]                              -> 654
wc -l swebench/data/registry.jsonl                    -> 9
python3 scripts/check_metarules.py                    -> OK (107 comprobaciones)
```

Assisted-by: DeepSeek V4.1 Flash Fast (refuseless)
