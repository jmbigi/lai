# Documento de cambio: benchmarks reales (A1) y CLI SWE-bench (A2) + docs (B)

**Fecha:** 2026-12-04
**Autor:** agente lai
**Regla 10:** registro Antes/Después con evidencia.
**Assisted-by:** Nemotron 3 Ultra (NVIDIA)

---

## Resumen

Se cierran los dos huecos funcionales que quedaban (benchmark real y CLI
SWE-bench) y se actualiza la documentación de estado.

- **A1** — `lai bench` deja de usar `MockBenchmarkAdapter`: nuevo adaptador real
  `LocalLlmAdapter` que mide latencia, tokens y tokens/s contra un servidor
  [OI]/llama.cpp. Los benchmarks sin adaptador real se **omiten explícitamente**
  (no se simulan).
- **A2** — `lai bench-swe` deja de ser un stub: orquesta los scripts reales de
  `swebench/` (`run_eval.py`, `evaluate.py`, `registry.py`), lee el registro
  append-only y compara reportes.
- **B** — Se marcan evidencias verificadas en REQ-001…009 y REQ-012, y el
  diagrama del plan refleja Fase 5 completada.

---

## Antes

| Componente | Problema |
|------------|----------|
| `cmd_bench` | Usaba `MockBenchmarkAdapter` (sleep 10 ms, `Passed` fijo); la salida avisaba "NO miden nada (Regla 6)". |
| `AggregateMetrics` | No exponía tokens/s; `IterationResult` no llevaba tokens. |
| `lai bench-swe` | En `main.rs` solo imprimía "Run with: cargo test"; no invocaba el harness Python ni leía el registro. |
| Docs | Diagrama del plan con Fase 5 ⏳; checkboxes de evidencia sin marcar en REQ-001…009/012. |

---

## Después

### A1 — Benchmark real

| Archivo | Cambio |
|---------|--------|
| `lai_rust/src/benchmark/llm_adapter.rs` (**nuevo**) | `LocalLlmAdapter` implementa `CapabilityAdapter`: `execute` mide latencia real y tokens (`usage`) vía `LlmClient`; `health_check` contra `/models`; hash SHA-256 estable del contrato; `real_adapter_for()` resuelve solo `lai.llm.inference`. 4 tests. |
| `lai_rust/src/llm.rs` | Nuevo `chat_with_native_tools_max_tokens()` y `chat_with_max_tokens()` (sin cambiar la firma existente). |
| `lai_rust/src/benchmark/framework.rs` | `IterationResult.tokens`; `TestCaseResult.tokens_used` suma tokens reales; `AggregateMetrics.tokens_per_second`; latencias agregadas incluyen iteraciones con latencia > 0. Benchmark estándar `local_llm_inference_benchmark()` (2 casos, 3 iteraciones, umbrales laxos declarados). |
| `lai_rust/src/commands.rs` | `cmd_bench` usa `real_adapter_for()`; omite capabilities sin adaptador; `print_benchmark_result()` muestra latencia/p50/p95/p99/tokens/tok·s⁻¹. Se elimina `MockBenchmarkAdapter`. |

### A2 — CLI SWE-bench

| Archivo | Cambio |
|---------|--------|
| `lai_rust/src/swebench_cli.rs` (**nuevo**) | `SweBenchOptions` + `run()`: ejecuta `run_eval.py` (--predict), `evaluate.py` (--evaluate, autodetecta `--predictions` desde el modelo), `registry.py --register/--table`; compara el último reporte del modelo con uno de referencia (delta en puntos, aviso PRELIMINAR n<30). 5 tests. |
| `lai_rust/src/main.rs` | `BenchSwe` amplía flags: `--predict/--evaluate/--register/--table/--limit/--instance/--profile/--context-window/--max-iterations/--dry-run/--python/--run-id/--predictions`. |

### B — Documentación

| Archivo | Cambio |
|---------|--------|
| `REQ-001…009`, `REQ-012` | Evidencias `[x]` verificadas; REQ-007/008 actualizan la fila de `cargo test`. |
| `DOCS/PLAN_2026-12-03_SLM_JERARQUICO.md` | Diagrama con Fase 5 ✅. |

---

## Verificación ejecutada

```bash
cd lai_rust
cargo fmt --check                          # OK
cargo clippy --all-targets -- -D warnings  # OK (0 warnings)
cargo test                                 # OK (357 tests)
cd ..
python3 scripts/check_metarules.py         # OK (103 comprobaciones)
```

Evidencia real de los benchmarks (llama.cpp b12567, Qwen2.5-0.5B Q4_K_M):

```text
# A1 con servidor arriba
$ LAI_BENCH_MODEL=qwen05 lai bench run lai.llm.inference --iterations 3
✅ Local LLM Inference Benchmark — éxito: true
   tests: 2/2 | latencia media 237 ms | p50 316 ms | p95 316 ms | p99 316 ms
   tokens: 711 totales | 355.5/test | 499.30 tok/s
   - short_answer: PASSED | 158 ms (media) | 258 tokens totales | 542.02 tok/s
   - code_snippet: PASSED | 316 ms (media) | 453 tokens totales | 477.85 tok/s
   - short_answer: PASSED | 152 ms | 258 tokens
   - code_snippet: PASSED | 310 ms | 453 tokens

# A1 con servidor caído (falla honesta, no simula)
$ LAI_LLAMA_ENDPOINT=http://127.0.0.1:59999/v1 lai bench run lai.llm.inference --iterations 1
❌ Benchmark failed: Execution failed: error sending request for url (...)

# A2 tabla del registro real (Regla 13)
$ lai bench-swe --model qwen3-8b --table
| 2026-11-28 | `qwen3-8b` | ctx 16384, ngl 99, full, Q4_K_M | 62 | 8 | 12.9 % | ... |
...

# A2 evaluación dry-run (valida dataset/Docker sin ejecutar)
$ lai bench-swe --model qwen3-8b --evaluate --dry-run --limit 1
▶ python3 swebench/evaluate.py --predictions .../qwen3-8b.jsonl --limit 1 --dry-run
  astropy__astropy-14096 ... F2P=1 P2P=426

# A2 comparación contra reporte previo
$ lai bench-swe --model qwen3-8b --compare swebench/data/evaluation/qwen3-8b-20261127-10/report.json
   Referencia: 2/10 (20.0%)
   Actual:     7/62 (11.3%)
   Delta:      -8.7 puntos porcentuales
   n = 62 (reportable); comparar con IC, no solo con el punto
```

---

## Límites declarados

- **A1** mide latencia/tokens reales; **no** mide memoria del proceso ni energía
  (requiere RAPL). Los benchmarks `hybrid/cpg/hypothesis` siguen sin adaptador
  real y se omiten (no se simulan).
- **A2** no ejecuta Docker por sí mismo en esta entrega: `--evaluate` requiere
  Docker/imágenes del harness; `--dry-run` valida sin ejecutar. El registro se
  lee tal cual (Regla 13), nunca se reescribe a mano.
- Los umbrales del benchmark LLM son laxos y explícitos para CPU; una regresión
  es visible pero no se "aprueba" artificialmente.

---

## Revisión posterior (2026-12-04, mismas 48 h)

Al revisar y probar estos cambios se detectaron y corrigieron cuatro defectos:

| Defecto | Corrección |
|---------|------------|
| `tokens_per_second` dividía tokens **sumados por iteración** entre latencias **promediadas por test**, inflando el valor (~1539 tok/s falso). | Nueva `compute_tokens_per_second()` que divide tokens / latencias **por iteración**. Valor real: **~499 tok/s**. Test dedicado (`test_compute_tokens_per_second_uses_iterations`). |
| `LocalLlamaServer::ensure` mutaba `LAI_LLAMA_ENDPOINT` globalmente; tras el pipeline quedaba apuntando a un servidor muerto y afectaba a `lai bench`/`validate` posteriores. | `ensure` devuelve `(guard, endpoint)` y la validación usa `validate_at(endpoint)`; ya no se toca el entorno. |
| `--calib-path`/`calib_samples` se aceptaban y se ignoraban en silencio. | Aviso explícito: `llama-quantize` no usa dataset de calibración; la calibración real es `llama-imatrix` (`--imatrix` vía `LAI_QUANTIZE_EXTRA_ARGS`). |
| `lai bench compare` era un stub ("to be implemented"). | Carga `BenchmarkBaseline` desde JSON, ejecuta el adaptador real y muestra delta de latencia/éxito + recomendación; errores explícitos si falta el archivo o es inválido. |

Re-verificación tras las correcciones:

```bash
cargo fmt --check / clippy -D warnings / cargo test   # 359 tests
python3 scripts/check_metarules.py                    # 103 OK
python3 -m pytest swebench -q                         # 217 passed
# pipeline real tras refactor: train→quantize(5.14x)→validate(acc 1.00), exit=0
# benchmark real: ~237 ms media, ~499 tok/s
```
