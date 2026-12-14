# CAMBIOS_2026-12-14_SUITE_DETERMINISTA_FIM_HIGIENE

**Fecha:** 2026-12-14
**Reglas aplicables:** 0, 4, 6, 7, 10, 14, 15, 17
**Estado:** implementado, pendiente de commit

---

## Antes

- Tests que mutan `cwd` del proceso (`set_current_dir`) convivían con la suite
  de la librería y fallaban con ENOENT de forma intermitente en paralelo
  (16 archivos con `set_current_dir` en tests).
- `contract.rs` calculaba el directorio de trabajo con `Path::parent()`
  inline en dos sitios; `Path::parent()` de `"rel.py"` es `Some("")` y
  `current_dir("")` falla con ENOENT.
- `dafny_verify` y `dataset_pipeline` dependían del `cwd` global del proceso.
- `training.rs` había perdido el soporte FIM: `materialize_training_text()`
  existía pero `train()` ya no lo usaba; `lora_train.py` solo cargaba JSONL.
- Artefactos de build (`swebench/target/`, `lai_test_binary`) estaban
  versionados (2.118 archivos borrados en stage).
- Verificación local real pendiente: no había evidencia de `review`/`auto`
  contra modelo local en esta sesión.

## Después

- Tests que mutan `cwd` viven en `lai_rust/tests/process_global_state.rs`
  (binario de integración, proceso separado, serializados con `CWD_LOCK`,
  restauran `cwd` con `Drop` incluso si paniquean). Los tests restantes usan
  rutas absolutas (`CARGO_MANIFEST_DIR`, `TempDir::path().join(...)`).
- `contract.rs` extrae `contract_workdir()` (normaliza `""` a `"."`); test
  `bare_relative_module_resolves_to_current_dir` + E2E con ruta absoluta.
- `policy.rs`: tests usan `workspace_root` estable (`CARGO_MANIFEST_DIR`).
- `tools.rs`: tests bash pasan `cwd` explícito.
- FIM restaurado: `training.rs::train()` usa `materialize_training_text()`
  cuando `fim_mid_training && fim_ratio > 0` y pasa el `.txt` al script;
  `lora_train.py::load_training_data()` carga `.txt` como texto plano
  (FIM pre-formateado) o JSONL como antes; dataset completa con
  `tokenizer.eos_token` sin `completion` vacía rota.
- Higiene: `swebench/target/` y `/lai_test_binary` en `.gitignore`, ya no se
  versionan.
- Verificación local real (2026-12-14, evidencia honesta):
  - `lai status` → llama.cpp Stopped, gateway Stopped, ollama Running (11434),
    sandbox disponible.
  - `lai auto --dry-run` → OK sin inferencia (Full, 27 herramientas).
  - `lai review lora_train.py` (qwen2.5:1.5b, Ollama) → revisión estructurada
    en 5,6 s (genérica, ver §Limitaciones).
  - `lai serve --port 8082` → escucha en 127.0.0.1:8082 (`/v1/chat`,
    `/v1/models`, `/health`).
  - `lai auto` (crear `hello.txt`): qwen2.5:1.5b minimal → 3 iteraciones
    `read_file` sobre directorio (error honesto, gate rechaza, exit 1);
    perfil `bash` → modelo emite el comando como texto, no como tool call;
    qwen3:8b nativo → sin tool calls; `--no-native-tools` → JSON
    `{"tool":...}` correcto pero el parser no lo convierte (los 3 parsers
    exigen vallas ``` / línea desnuda `{...}` / `<tool_call>`; ver código en
    `commands.rs::parse_tool_call_json`). **Limitación declarada, no éxito.**

## Archivos

- `lai_rust/src/policy.rs`, `contract.rs`, `dataset_pipeline.rs`,
  `external_verifiers.rs`, `tools.rs`, `best_of_n.rs`, `active_inference.rs`,
  `tool_classifier.rs`, `tool_rag.rs`, `training.rs`
- `lai_rust/src/commands.rs` (tests de `cwd` movidos a integración)
- `lai_rust/tests/process_global_state.rs` (nuevo)
- `lora_train.py` (`load_training_data`)
- `.gitignore` (higiene), `AGENTS.md`/`README.md`/`DOCS/README.md` (índice)

## Verificación

| Comando | Resultado | Fecha |
|---|---|---|
| `cargo fmt --check` | limpio (exit 0) | 2026-12-14 |
| `cargo clippy --all-targets -- -D warnings` | limpio (exit 0) | 2026-12-14 |
| `cargo test` | 749 passed (703 lib + 7 integración + 3 global_state + resto), 0 failed | 2026-12-14 |
| `python3 scripts/check_metarules.py` | OK (110) | 2026-12-14 |
| `python3 scripts/check_docs_index.py` | OK (4) | 2026-12-14 |
| `lai status` / `review` / `serve` / `auto` | evidencia arriba | 2026-12-14 |

## Referencias (Regla 17)

- `cargo test` — documentación oficial: tests de integración en
  `tests/` compilan como crates separados
  (https://doc.rust-lang.org/cargo/guide/tests.html — consultado 2026-12-14).
  Respalda: aislar tests con estado global de proceso en binario propio.
- `std::env::set_current_dir` — documentación std: cambia el directorio de
  trabajo de **todo el proceso**
  (https://doc.rust-lang.org/std/env/fn.set_current_dir.html — 2026-12-14).
  Respalda: el diagnóstico de flakiness por `cwd` compartido.
- `std::path::Path::parent` — devuelve `Some("")` para `"foo.rs"`
  (https://doc.rust-lang.org/std/path/struct.Path.html — 2026-12-14).
  Respalda: la normalización a `"."` en `contract_workdir()`.
- `tempfile::TempDir` — el directorio se borra al soltar el valor
  (https://docs.rs/tempfile — 2026-12-14). Respalda: `CwdRestore(Drop)`.
- `cargo search/info` (2026-12-14): `aprender-train = "0.76.1"`,
  `elara-active-inference = "0.1.0"` existen en crates.io. Pendiente P0-1/P0-3.

Assisted-by: Muse Spark (cloud) + lai local (qwen2.5:1.5b, qwen3:8b vía Ollama)
Revisado-por: pendiente (operador)
