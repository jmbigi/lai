# Cambios 2026-12-09 — init, chat interactivo, versión y flags de diagnóstico

**Base:** `DOCUMENTACION_REGLAS.md` (Regla 10: registro antes/después) y
`DOCS/REGLAS_METAPROYECTOS.md` (P0.1 evidencia, P1.1 verificación, P1.19 sin
fallbacks silenciosos, P1.20 lecciones).

## Contexto

Un usuario reportó, en una sola sesión:

1. `lai init` fallaba siempre con `Error descargando modelo: exit status: 1`.
2. `lai chat` no conectaba (apuntaba a llama.cpp en `8080`, parado; Ollama
   estaba en `11434`).
3. `lai init --debug` no existía (`unexpected argument`).
4. `lai --version` decía `0.1.0` pero `--help` anunciaba `v5.0`.

## Antes

- `init_wizard.rs` recomendaba tags inexistentes en Ollama:
  `qwen3:1.5b-q4`, `qwen2.5-coder:7b-q4`, `qwen2.5-coder:7b-q8`,
  `qwen2.5-coder:14b-q4`, `deepseek-coder-v2:16b-q4`,
  `qwen2.5-coder:32b-q4`, `gemma-2-27b-q4`. `ollama pull` devuelve
  `pull model manifest: file does not exist` (exit 1).
- `download_model` (modo interactivo) lanzaba `ollama pull` con
  `stdout`/`stderr` en pipe y **nunca los drenaba**: el mensaje real de Ollama se
  perdía (y una salida grande podía bloquear el proceso).
- El bucle interactivo de `cmd_chat` solo ejecutaba `msg.tool_calls` nativas. Un
  modelo que emite la llamada como JSON desnudo en texto imprimía
  `{"name": "todo", "arguments": {...}}` y el bucle terminaba.
- `--help` usaba `about = "... v5.0"` (hardcodeado) mientras `-V` mostraba
  `CARGO_PKG_VERSION` (`0.1.0`).
- No existían `--debug` ni `--verbose`.

## Después

- Catálogo con tags reales, verificados con
  `registry.ollama.ai/v2/library/<repo>/manifests/<tag>` (HTTP 200):
  `qwen3:1.7b`, `qwen2.5-coder:1.5b`, `qwen2.5-coder:7b`,
  `qwen2.5-coder:7b-instruct-q8_0`, `qwen2.5-coder:14b`,
  `deepseek-coder-v2:16b`, `qwen2.5-coder:32b`, `qwen3-coder:30b`,
  `qwen3-coder:480b`, `gemma2:27b`.
- `detect_hardware` usa `bytes_to_mb` (`sys.total_memory() / 1024²`). `AGENTS.md`
  generado en un equipo de 16 GB muestra ahora `15.0 GB RAM` (antes `15398.9 GB`).
- `download_model*` usan `.output()` y muestran el `stderr` de Ollama en el
  error. Se elimina la barra de progreso simulada (ficticia).
- `detect_hardware` convierte la RAM de bytes a MB con `bytes_to_mb`
  (`÷ 1024²`); antes dividía solo por 1024 y `AGENTS.md`/TUI mostraban
  «15398.9 GB» en un equipo de 16 GB.
- Nuevo `extract_tool_calls(msg)` que combina canal nativo + fallbacks
  (bloques ```json, XML, JSON desnudo). Lo usan **ambos** bucles de `cmd_chat`.
- `about` deja de hardcodear la versión; `v5.0` queda como etiqueta de
  arquitectura en `long_about`. `-V`/banner usan `Cargo.toml` (`0.1.0`).
- Flags globales `--verbose`/`-v` y `--debug` (posicionales libres), que fijan
  `LAI_VERBOSE=1`/`LAI_DEBUG=1`.
- El CLI resuelve `model`/`base_url` desde `~/.config/lai/config.yaml` cuando no
  se pasan `--model`/`--base-url` (detección con `ValueSource::CommandLine`). El
  `config.yaml` generado por `init` apunta a Ollama directo
  (`http://127.0.0.1:11434/v1`) para funcionar sin gateway.
- `detect_hardware` calcula GHz con `mhz_to_ghz` (MHz ÷ 1000). Antes dividía por
  1e6 (~0.002 GHz), forzaba el tier más bajo y recomendaba `qwen2.5-coder:1.5b`
  en vez de `qwen2.5-coder:7b` en un equipo de 16 GB/RTX 3070.
- `parse_tool_call_json` normaliza `"arguments"` como string crudo para
  `bash`/`run_command` (`{"command": s}`) y `run_python` (`{"code": s}`).
- `auto`: las ediciones vía `bash` cuentan como edición (se detectan con
  `changed_source_files`), y la puerta de aceptación (`acceptance::decide_auto`)
  añade `tests_applicable` para no tratar "sin framework" como "tests fallidos".
- `auto` (perfil `Full` por defecto): el prompt prohíbe `todo` para tareas de
  un solo paso y, si el modelo llama `todo` sin haber editado, se le empuja a
  `write_file`/`edit` en el siguiente turno. Verificado sin `--profile`.
- `auto`: se rechaza escribir el mensaje de estado de una tool como contenido
  (`status_echo_as_content`) y la puerta de aceptación valida la sintaxis del
  estado final de los archivos tocados. Sin esto, `auto` podía decir "OK" con
  `hola.py` roto.

## Evidencia (comandos ejecutados)

```
$ ollama pull qwen2.5-coder:7b-q4
Error: pull model manifest: file does not exist      # exit 1 (bug reproducido)

$ curl -s -o /dev/null -w "%{http_code}" https://registry.ollama.ai/v2/library/qwen2.5-coder/manifests/7b
200

$ ./target/debug/lai --version
lai 0.1.0
$ ./target/debug/lai --help | grep -i "Local AI"
lai - Local AI Code Assistant
$ ./target/debug/lai init --debug --help   # parsea sin "unexpected argument"

$ cargo fmt --check        # OK
$ cargo clippy --all-targets -- -D warnings   # OK
$ cargo test --lib         # 680 passed; 0 failed; 14 ignored
$ python3 scripts/check_tests.py     # OK
$ python3 scripts/check_metarules.py # OK (110 comprobaciones)
$ lai init --auto --model qwen2.5-coder:7b   # exit 0; AGENTS.md: "15.0GB RAM"
$ XDG_CONFIG_HOME=<tmp> lai --debug chat "Responde solo: OK"
[debug] model=qwen2.5-coder:7b base_url=http://127.0.0.1:11434/v1
OK                                            # conecta a Ollama sin flags
$ XDG_CONFIG_HOME=<tmp> lai --debug --base-url http://127.0.0.1:11434/v1 --model qwen2.5-coder:7b status
[debug] model=qwen2.5-coder:7b base_url=http://127.0.0.1:11434/v1   # flags mandan
$ XDG_CONFIG_HOME=<vacío> lai --debug status
[debug] model=qwen3-8b base_url=http://localhost:8080/v1            # default
$ lai auto "Crea hola.py que imprima: hola desde lai" --profile bash
✅ Aceptación de `auto`: edición verificada y sintaxis validada
$ python3 hola.py
hola desde lai
```

## Trazabilidad

- REQ-045 (`init_wizard.rs`): catálogo de modelos, descarga y conversión de RAM.
- REQ-002 (`commands.rs::extract_tool_calls`): bucle de tool calling.
- Tests: `init_wizard::tests::recommended_models_use_real_ollama_tags`,
  `init_wizard::tests::bytes_to_mb_uses_mebibytes`,
  `init_wizard::tests::mhz_to_ghz_uses_mhz_input`,
  `init_wizard::tests::parses_model_and_base_url_from_config`,
  `init_wizard::tests::config_without_known_keys_is_empty`,
  `commands::bare_json_tests::extract_detects_bare_json_from_message`,
  `commands::bare_json_tests::extract_ignores_plain_text`.

## Resuelto (antes pendiente)

La carga de `~/.config/lai/config.yaml` ya está implementada: `init` escribe el
config y el CLI lo aplica por defecto (respetando `--model`/`--base-url`
explícitos). Verificado de extremo a extremo con Ollama local.

---
Assisted-by: DeepSeek V4.1 Flash Fast (refuseless)
Revisado-por: pendiente de revisión humana
