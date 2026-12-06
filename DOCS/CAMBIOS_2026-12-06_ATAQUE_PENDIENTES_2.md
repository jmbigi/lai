# Cambios 2026-12-06 — Ataque de pendientes (2.ª ronda)

**Regla 10** — registro antes/después. Segunda pasada sobre la tabla de
pendientes, sin excusas: cada punto se implementa o se declara bloqueado con su
razón.

## Resueltos

| # | Antes | Después | Prueba |
|---|---|---|---|
| A3 | Solo métricas `bestof_metrics.py`; sin generador/selector | `best_of_n.rs`: selector determinista (contrato), `pass@N` vs `best@N`, brecha de selección | 5 tests |
| A4 | Un candidato debía pasar **todos** los casos | `synthesize_decomposed` + `--decompose`: prueba cada `SubGoal` cuando la tarea completa falla; escribe `subgoals.jsonl` y tasa por sub-objetivo | 2 tests (recupera parcial, no actúa si ya funciona) |
| B1 | Solo Python | `!cmd == código`: contrato de comando, independiente del lenguaje | 3 tests |
| B3 | `python3` del sistema | `python_interpreter_for`: `LAI_PYTHON` → `.venv` → `venv` → `python3` | cableado en `auto`, síntesis y pasos de plan |
| B4 | Casos ocultos inexistentes | Campo `hidden`: se evalúa sobre lo aceptado **sin filtrar**; `holdout_checked/passed` en el manifiesto | 2 tests |
| C1 | Solo estimación | `lai tokens --exact` consulta `/tokenize` | ejecutado contra el runtime |
| C3 | Perfil solo por ventana | `classify_task` + `suggest_profile_for_task`; `auto` lo usa | 5 tests |
| D2 | Sin comprobar la clave | `check_key_custody`: rechaza modo ≠ 600 y no-archivos | 2 tests |
| D3 | Opt-in | Activo por defecto; `LAI_DURABLE_BUDGET=0` lo apaga | — |
| D4 | Solo por sesión | `workspace_total` + `LAI_WORKSPACE_MAX_TOKENS` | 2 tests |
| D6 | Solo en `verify-clean` | `decide_auto` al terminar `auto` | 1 test |
| E1 | Sin aceptación parcial | Test E2E con dos servidores; **destapó un bug real** (ver abajo) | 4 tests Go |
| F1 | Fragmento muerto versionado | `lai_fixed.py` eliminado (`_run_quality_cycle` no existe en `lai.py`) | — |
| F3 | Docs obsoletos sin marcar | Banner «Histórico» en los 4 documentos anteriores | — |

## Bug real encontrado por el test nuevo (E1)

`VerifyDraftTokens` comparaba `targetLogProbs[i]` (la probabilidad del token que
generó el **objetivo**) con `draftTokens[i]` (otro token distinto), y usaba un
umbral fijo en vez de `min(1, p_target/p_draft)`.

Corrección:

- `targetLogProbFor()` busca el logprob del **token del borrador** dentro de
  `top_logprobs` del objetivo; si no aparece, se rechaza.
- `shouldAccept()` aplica `min(1, p_t/p_d)` con muestreo de Bernoulli; el RNG se
  inyecta para que el test sea determinista y se usa bajo el lock.
- Sin distribución del objetivo para una posición: se rechaza (antes se
  aceptaba).

## Parciales (con motivo)

| # | Estado | Qué falta |
|---|---|---|
| B2 | `idempotent` y `deterministic` funcionan | Terminación, complejidad y efectos secundarios |
| C2 | `cache_reuse_ratio` + flags | Leer las cifras automáticamente de la corrida |
| D1 | Se **declara** `authority_model`; `LAI_REQUIRE_SEPARATE_AUTHORITY` lo exige | Separación real de privilegios requiere root (P0.5) |
| D5 | `cpu_time_ms()` con `getrusage` (medido) | Que además bloquee |
| E2 | Test real escrito; `make tests-rapl` | `energy_uj` exige root en este equipo |

## Pendientes con bloqueo declarado

| # | Razón |
|---|---|
| A1 | Horas de cómputo; el registro SWE no debe recibir corridas parciales |
| A2 | Depende de A1; en CPU 1.7B tarda ~2 min por candidato |
| A5 | Necesita los datos de A2 para tener una regla |
| F2 | `llama-finetune` no está instalado (verificado con `which`); el fallo ya es explícito y probado |

## Verificación

| Comando | Resultado |
|---|---|
| `cargo test` | **581 passed, 35 ignored, 0 failed** |
| `cargo clippy --all-targets -- -D warnings` | OK |
| `cargo fmt --check` | OK |
| `go test -race ./...` (gateway) | ok |
| `python3 scripts/check_tests.py` | OK (0 tests vacíos) |
| `python3 scripts/check_metarules.py` | OK (103) |
| `make tests-privileged` | 12 passed |

Assisted-by: DeepSeek V4.1 Flash (opencode)
Revisado-por: pendiente de revisión humana
