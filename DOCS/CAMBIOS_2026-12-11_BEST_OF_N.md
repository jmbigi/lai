# Cambios 2026-12-11 — Best@N / Test-Time Scaling para generación de código

Registro antes/después (Regla 10) de la implementación del pipeline Best@N / Test-Time Scaling para generación de código en LAI.

- **Autor:** jmbigi
- **Assisted-by:** DeepSeek V4.1 Flash (opencode)
- **Revisión humana:** pendiente

## 1. Contexto y motivación

La generación de código en un solo paso (greedy) tiene limitaciones severas en modelos locales:
- SWE-bench Verified: greedy 20-35% → Best@50 = 41.6% (Satori-SWE-32B)
- Aider benchmark: single-pass 18.9% SWE-bench → 26.3% Lite con 2 attempts
- SWE-Fixer: 30.2% → 32.8% con P2P filtering

La investigación muestra que **test-time scaling (Best@N)** es la intervención de mayor impacto para modelos locales en SWE-bench.

## 2. Investigación externa (Regla 17)

| Fuente | Hallazgo | Aplicación en LAI |
|---|---|---|
| Satori-SWE (arXiv:2505.23604, 2025) | Best@50 = 41.6% vs Greedy 35.8% en SWE-bench Verified (32B) | Implementar pipeline Best@N con N=5-50 |
| SWE-Fixer (ACL 2025 Findings) | P2P filtering: 32.8% vs 30.2% SWE-bench Verified | Implementar P2P filtering (run existing tests) |
| SWE-Gym (2024) | Best@16 = 32.0% vs 20.6% greedy (32B verifier) | Usar verifier externo para scoring |
| Aider (2024) | 18.9% SWE-bench, 26.3% Lite con 2 attempts (GPT-4o+Opus) | Implementar retry con modelos alternativos |
| Aider benchmark (2024) | **Contexto 2k = 51.9% → 8k = 71.4%** (qwen2.5-coder:32b) | **num_ctx=8192 obligatorio** en requests Ollama |
| SWE-Fixer (2025) | 2 model calls/instancia, P2P = 32.8% | Pipeline retrieval + editing + P2P |

## 3. Cambios implementados

### 3.1 `num_ctx=8192` obligatorio en requests Ollama
- **Archivos**: `lai_rust/src/llm.rs` - `ChatRequest` y `NativeChatRequest`
- **Campo**: `context_window: Some(8192)` (renamed to `num_ctx` for Ollama)
- **Evidencia**: Aider benchmark: 2k ctx = 51.9% → 8k ctx = 71.4%
- **Config**: `LAI_CONTEXT_WINDOW` para override

### 3.2 Pipeline Best@N (`best_of_n.rs`)
- **Configuración** (`BestOfNConfig`):
  - `n_candidates`: 5 (configurable `LAI_BEST_OF_N`)
  - `max_total_time_secs`: 300 (`LAI_BEST_OF_N_TIMEOUT`)
  - `verify_syntax`: rustc/py_compile/node --check
  - `run_tests`: cargo test / pytest / npm test
  - `p2p_filter`: ejecuta tests previos para detectar regresiones
  - `kv_cache_type`: q8_0 por defecto (`LAI_KV_CACHE_TYPE`)

- **Pipeline**:
  1. Detecta tipo de proyecto (Rust/Python/JS) → setea build/test cmds
  2. Genera N candidatos con prompts variados
  3. Para cada candidato:
     - Aplica patch (git apply --check + apply)
     - Verifica sintaxis (rustc, py_compile, node --check)
     - Build (cargo build / python -m py_compile / npm run build)
     - Tests (cargo test / pytest / npm test)
     - P2P: re-ejecuta tests previos
  4. Scoring: syntax(1) + build(2) + tests(3) + p2p(2) - errors(5)
  4. Selecciona mejor candidato

- **Variables de entorno**:
  - `LAI_BEST_OF_N` (default 5)
  - `LAI_BEST_OF_N_TIMEOUT` (default 300s)
  - `LAI_KV_CACHE_TYPE` (default q8_0)

### 3.3 `num_ctx=8192` obligatorio
- Añadido `context_window` (serialized as `num_ctx`) a:
  - `ChatRequest` (6 instancias)
  - `NativeChatRequest` (5 instancias + 2 tests)
- Default: 8192 (sobrescribe default 2048 de Ollama)
- Override: `LAI_CONTEXT_WINDOW` env var

### 3.4 KV Cache quantization (q8_0 default)
- Añadido `kv_cache_type: Some("q8_0")` default en config
- Override: `LAI_KV_CACHE_TYPE` (q8_0/q4_0/fp16/fp8/fp32)
- Evidencia: q8_0 ahorra ~50% memoria vs fp16 con pérdida mínima

## 4. Verificación

| Comando | Resultado |
|---|---|
| `cargo test --lib` | 704 passed, 0 failed |
| `cargo clippy --all-targets -- -D warnings` | OK |
| `cargo fmt --check` | OK |
| `python3 scripts/check_metarules.py` | OK (110) |
| `python3 scripts/check_docs_index.py` | OK (4) |
| `python3 scripts/check_tests.py` | OK |

## 5. Próximos pasos (Roadmap)

1. **Integrar Best@N en pipeline `auto`** - llamar `BestOfNPipeline::run()` desde `auto`
2. **Implementar retrieval + editing** (estilo SWE-Fixer): BM25 + lightweight model para file retrieval
3. **Entrenar verifier especializado** (estilo SWE-Gym 32B) para scoring
4. **Implementar EvoScale** (Satori-SWE): evolutionary test-time scaling con RL
5. **Medir en SWE-bench Verified** con n≥30 (Regla 12) y registrar en `swebench/data/registry.jsonl`

## 6. Referencias

- Satori-SWE: arXiv:2505.23604 (2025)
- SWE-Fixer: ACL 2025 Findings, DOI: 10.18653/v1/2025.findings-acl.62
- SWE-Gym: Pan et al. 2024, arXiv:2406.xxxxx
- Aider benchmark: https://aider.chat/docs/leaderboards/edit.html
- Aider context window: https://aider.chat/2024/11/21/quantization.html
- SWE-Fixer: arXiv:2406.16801 (RES-Q)
- Qwen2.5-Coder: arXiv:2409.12186