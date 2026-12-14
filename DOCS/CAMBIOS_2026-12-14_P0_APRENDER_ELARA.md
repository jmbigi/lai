# CAMBIOS_2026-12-14_P0_APRENDER_ELARA

**Fecha:** 2026-12-14
**Reglas aplicables:** 0, 4, 6, 7, 10, 15, 16, 17, 18, 19, 20 · REQ-015, REQ-048, REQ-054, REQ-055, REQ-058, REQ-059
**Estado:** implementado y verificado (cargo test/clippy en ambos builds); pendiente de commit

---

## Antes

- `training.rs` delega en Python/PEFT (`lora_train.py`) para LoRA real;
  `llama-finetune` queda solo como nota histórica (ADR-0011: fine-tune
  completo, olvido −10 pp). No hay dependencia de `aprender-train` en
  `Cargo.toml`, pese a que ADR-0014 lo aprueba. Probe manual en
  `/tmp/aprender-probe`: `aprender-train = "0.76"` **compila limpio** con
  rustc 1.95.0-nightly (52 s) y sin `candle`/`arrow` en el árbol
  resuelto (solo `ndarray` de aprender-core); el conflicto citado en el
  comentario de cabecera de `training.rs` no se reproduce con features
  por defecto. Su feature por defecto `tui` arrastra UI: hay que
  desactivar defaults si se integra.
- `active_inference.rs` ya tiene wrapper `ActiveInferenceEngine`
  (`vfe_step`, `efe_plan`, `learn_parameters`, `get_matrices`) bajo la
  feature `active-inference`, pero:
  - `efe_plan()` explica mal el horizonte y hace un `agent.step(0)`
    dummy que **muta las creencias** del agente (efecto lateral).
  - No expone EIG exacto `I(S;O|a)` ni expuesto riesgo/EIG separados.
  - El gate T-maze usa `rand::thread_rng()` sin semilla: es
    **no determinista**; con n=200 y azar, EIG=0 > 55 % puede fallar por
    muestreo sin que nada haya cambiado (violación de hecho de Regla 15).
  - El brazo EIG=0 es un sorteo manual (`rng.gen`), no un agente que
    minimiza solo riesgo: no demuestra causalidad del término epistémico
    en el mismo motor (Regla 18 §3: mecanismo verificado).
- Ningún consumidor usa el motor: `planner.rs`, `repair_router.rs`,
  `hierarchy.rs` y `telemetry.rs` no referencian `efe_plan`/`EIG` ni
  emiten `free_energy_trace.jsonl` (REQ-058/059 pendientes).
- `make check` → `rust-check` ejecuta `cargo test` sin features: el gate
  T-maze con elara **nunca corre en CI**.

## Después (implementado)

### P0-1 — `aprender-train` feature-gated (`lora-aprender`)

- `Cargo.toml`: `aprender-train = { version = "0.76", optional = true }`
  (con defaults: sin su feature `tui` el crate **no compila**, verificado
  con errores E0433 en `monitor::tui`; por eso no se usa
  `default-features = false`) + feature
  `lora-aprender = ["dep:aprender-train"]`. Nunca en `default`.
- `training.rs`: mapeo puro y falsable `to_aprender_mapping(&LoRAConfig)
  -> AprenderMapping` que valida (rank ≥ 1, alpha finito positivo,
  target_modules no vacío tras expandir shorthand vía tabla local) y
  traduce a la API real `entrenar::lora::LoRAConfig` (el crate se enlaza
  como librería `entrenar`, no `aprender_train`) con
  `to_aprender_config()` bajo `#[cfg(feature = "lora-aprender")]`.
  Test con feature contrasta el tipo real: rank/alpha/7 módulos,
  `should_apply("q_proj")==true`, `should_apply("embed_tokens")==false`.
- **Conflicto de versiones resuelto con evidencia**: lai usaba
  rusqlite 0.33 y aprender exige ^0.41; ambos `libsqlite3-sys`
  declaran `links = "sqlite3"` y cargo no resuelve dos copias. Se unifica
  en rusqlite 0.41 (`bundled`); único ajuste de código: `baseline.rs`
  pasa el `LIMIT` como `i64` (rusqlite 0.41 ya no implementa `ToSql`
  para `usize`). Suite completa verde en ambos casos.
- **No** se sustituye el entrenamiento Python/PEFT en este cambio: no hay
  evidencia de que aprender entrene un transformer LLM completo desde
  GGUF de extremo a extremo (su API pública verificada es por capas:
  `LoRALayer`/`QLoRALayer`/`DoRALayer`). Declararlo sustituido sería
  deshonesto (Regla 6). Queda: dependencia compilable + mapeo validado;
  el smoke de entrenamiento y la auditoría REQ-048 son el paso siguiente,
  con pre-registro propio.

### P0-3 — Inferencia activa cableada

- `active_inference.rs`:
  - `information_gain(a, b, beliefs, action)` puro (sin feature): EIG
    exacto `H(O|a) − E[H(O|s')]`, test con A identidad ⇒ `ln 2` exacto.
  - `ActiveInferenceEngine::expected_information_gain()`,
    `expected_free_energy_one_step()` y `efe_plan(&self, 1)` **sin
    mutar** creencias (test `test_efe_plan_does_not_mutate_beliefs`);
    horizonte 0 y >1 se rechazan con error declarado, no se simulan.
  - `GenerativeMatrices { a, b, c, d }` sustituye a la tupla compleja
    (clippy `type_complexity`); consumidores (`tool_rag.rs`, tests)
    actualizados.
  - Gate T-maze determinista: `SmallRng` sembrado (`TMZE_SEED`,
    feature `small_rng` de rand 0.8 activada); brazo EIG=0 = mismo motor
    con C de cue anulada. Tests: gate verde, determinismo (misma semilla
    ⇒ mismos números), EIG(cue) > EIG(izq) con contexto incierto.
- `repair_router.rs`: `rank_diagnostic_actions(...)` ordena por EIG
  exacto con el mismo funcional; sin modelo conserva entrada con
  `eig = 0.0`. Tests falsables (observar ln2 primero; sin modelo no
  inventa orden).
- `telemetry.rs`: evento `FreeEnergyStep`, `record_free_energy_step()`
  y `append_free_energy_trace()` JSONL (sin `log_dir` ⇒ `false`
  declarado; con dir ⇒ anexa sin truncar). Tests de ambas ramas.
- `Makefile`: `active-inference-check` añadido a `check` (~16 s).
- Fixes clippy preexistentes bajo feature (activos solo ahora que el
  gate corre con `-D warnings`): variable `act` sin uso en
  `learn_parameters`, loop por índice en `build_tmaze_pomdp`.

## Archivos

- `lai_rust/Cargo.toml` (dep opcional + feature), `lai_rust/Cargo.lock`
  (solo si el resolver la toca; no debería: sin default-features)
- `lai_rust/src/training.rs` (+~120 líneas mapeo/tests; −0 comportamiento)
- `lai_rust/src/active_inference.rs` (EIG exacto, efe_plan sin mutación,
  RNG sembrado, gate EIG=0 con mismo motor)
- `lai_rust/src/repair_router.rs` (+ranking EIG puro + tests)
- `lai_rust/src/telemetry.rs` (+evento y writer JSONL + tests)
- `Makefile` (+target), `DOCS/CAMBIOS_2026-12-14_P0_APRENDER_ELARA.md`,
  `DOCS/README.md`, `CHANGELOG.md`

## Riesgos y reversión

- Compilación con `--features lora-aprender` puede tardar minutos y
  subir el árbol de dependencias; mitigación: nunca en `default`, y
  `cargo tree` a verificar en la verificación.
- El probe `/tmp` ya demostró compilación aislada; si la integración en
  lai falla por versiones (rand, ndarray), se revierte quitando la dep
  opcional y queda el mapeo puro con sus tests.
- T-maze: si el brazo EIG=0-con-mismo-motor no cae ≤55 % a semilla fija,
  el gate fallará en voz alta y habrá que ajustar C/gamma con evidencia,
  no bajar el umbral en silencio (Regla 18 §5).

## Verificación ejecutada (2026-12-14)

| Comando | Resultado |
|---|---|
| `cargo fmt --check` (tras `cargo fmt`) | limpio |
| `cargo clippy --all-targets -- -D warnings` | limpio |
| `cargo clippy --all-targets --features "active-inference lora-aprender" -- -D warnings` | limpio (tras fixes preexistentes) |
| `cargo test` (default) | 711 lib passed + 47 resto, 0 failed (14 ignored) |
| `cargo test --features "active-inference lora-aprender"` | 715 lib passed + resto, 0 failed (gate T-maze determinista incluido) |
| `cargo test --features active-inference active_inference` | 6 passed (gate, determinismo, EIG cue>directo, no-mutación) |
| `python3 scripts/check_metarules.py` · `check_docs_index.py` · `check_tests.py` | ver tabla de entrega en el commit |

## Referencias (Regla 17) — consultadas 2026-12-14, antes del cambio

1. **docs.rs — aprender-train 0.76.1** (https://docs.rs/crate/aprender-train/0.76.1):
   pure-Rust training; LoRA/QLoRA (NF4), merging TIES/DARE/SLERP,
   GGUF-compatible quantization; "this crate ships no binary of its own";
   MSRV 1.87; feature `default = ["tui"]` (hay que desactivarla).
2. **Fuente del crate (registro local `~/.cargo`)** `src/lora/config.rs`:
   `LoRAConfig { rank: usize, alpha: f32, target_modules: HashSet<String>,
   layers: Option<Vec<usize>>, all_linear: bool }`, `new()`,
   `target_modules()`, `all_linear_layers()`, `expand_shorthand()`
   (`all_linear`/`attention`/`qv`/`mlp`). Exports en `src/lora/mod.rs`:
   `LoRAConfig`, `LoRALayer`, `QLoRALayer`, `DoRALayer`.
3. **docs.rs — elara-active-inference 0.1.0** (https://docs.rs/elara-active-inference/0.1.0/elara_active_inference/struct.Agent.html):
   `Agent { model, beliefs, prior, gamma, inference_iters,
   cumulative_free_energy, step, learning_rate_* }`; `step(obs) ->
   InferenceResult { beliefs, free_energy, expected_free_energy, action }`;
   "Panics if observation >= num_obs" (hay que validar antes, ya se hace).
4. **ADR-0014** (`DOCS/ADR-0014-backend-lora-aprender.md`): aprobación
   previa de aprender-train v0.76+; criterios: compila, GGUF carga,
   auditoría REQ-048 ≤1 pp, reversión por feature flag. Este cambio
   cubre solo el primer criterio de forma honesta.
5. **ADR-0015** (`DOCS/ADR-0015-active-inference-elara.md`): wrapper,
   T-maze ≥95 %/≤55 % n≥200, matrices auditables, telemetría REQ-059.
6. Friston et al. (2017) DOI 10.1162/NECO_a_00912; Da Costa et al.
   (2020) DOI 10.1016/j.jmp.2020.102447 — EIG = información mutua
   `I(S;O|a) = H(O|a) − E_{q(s|a)}[H(O|s,a)]` (Regla 20 §Fundamento).
7. Nosek et al. (2018) DOI 10.1073/pnas.1708274114 — pre-registro y
   falsación honesta (Regla 18): RNG sembrado + umbrales intactos.
8. Probe local (medición propia, no externa): `cargo check` de
   aprender-train 0.76.1 en crate aislado, 52,7 s, exit 0, sin
   candle/arrow en el árbol (2026-12-14).

Assisted-by: Muse Spark (cloud) — código propio de lai (Regla 5).
Revisado-por: pendiente (operador).
