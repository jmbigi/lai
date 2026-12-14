# CAMBIOS_2026-12-14_AUTO_TOOLCALL_FALLBACK_GATE

**Fecha:** 2026-12-14
**Reglas aplicables:** 6, 7, 10, 15, 16, 17, 18 · REQ-002
**Estado:** implementado y verificado; pendiente de commit

---

## Cómo arreglarlo según el régimen (guía derivada del diagnóstico)

| Síntoma | Causa | Solución (sin tocar código) |
|---|---|---|
| `auto` con `minimal` no crea archivos | El perfil no tiene herramienta de escritura | Usar `full`/`lazy` (o `bash` si el modelo emite tool calls nativos) |
| Modelo 1.5b no llama herramientas con 27 schemas | Capacidad del modelo pequeño ante catálogo grande (Regla 14) | Perfil menor (`bash`/`lazy`) o modelo ≥7b con tool calling; medir antes de recomendar (Regla 11) |
| Sin `tool_calls` en llama.cpp | Servidor sin `--jinja` o plantilla no tool-aware | Levantar con `--jinja` (ya hace `scripts/start-llama.sh`) y verificar `chat_template_tool_use` en `/props` |
| `ncm-instruct-725m` no carga en llama.cpp | GGUF exportado con `general.architecture` inválido | No usar esos GGUF con este llama-server; usar blobs de Ollama o re-exportar (deuda ya documentada) |
| Modo texto emite JSON bonito y no ejecuta | **Era defecto de lai** (parser solo por línea) | Corregido en este cambio (pasada multilínea) |

---

## Antes (evidencia ejecutada, 2026-12-14)

Diagnóstico del fallo de `lai auto` (crear `hello.txt`) por régimen:

| Régimen | Resultado |
|---|---|
| qwen2.5:1.5b + perfil `minimal` (sin `write_file`) | `read_file` sobre directorio ×3; gate rechaza exit 1 |
| qwen2.5:1.5b + perfil `bash` | El modelo emite el comando como **texto**, no como tool call nativo; gate rechaza, no escribe nada |
| qwen3:8b + perfil `minimal` vía Ollama `/v1` | «No tool call emitted» ×3; gate rechaza |
| qwen3:8b + `--no-native-tools` | Emite JSON multilínea `{"tool":"write_file",...}` correcto, pero **ningún parser lo acepta** |
| qwen2.5:1.5b + perfil `full` (27 tools) | Emite JSON desnudo alucinado (`replace_lines` sin `path`); la herramienta rechaza con error honesto |
| qwen3:8b + perfil `full` vía Ollama `/v1` | **Sí ejecuta**: tool call nativo `bash` crea `hello.txt`; pero el gate declara «ninguna edición» (0) y la iteración 2 alucina `replace_lines` sobre `example.py` inexistente |
| curl directo Ollama `/v1` y `/api/chat`, 1 tool (`write_file`) | `finish_reason: tool_calls` con argumentos correctos en ambos endpoints |
| curl directo llama.cpp `--jinja` `:8080`, 1 tool | `tool_calls` nativo correcto |
| `lai auto` completo contra llama.cpp `--jinja` (perfil full) | ✅ Aceptación verificada; `hello.txt` creado (4m40s con Ollama también cargado) |

Causas raíz separadas:

1. **Régimen inválido de mi prueba** (Regla 18 §1): `minimal` no contiene
   herramienta de escritura; exigirle crear un archivo no ejercita el
   mecanismo. No es un fallo de lai ni del modelo.
2. **Capacidad del modelo pequeño** (1.5b con 27 schemas): emite texto
   o JSON inválido; el parser de texto lo rescata parcialmente y la
   herramienta lo rechaza sin escribir. Comportamiento honesto.
3. **Defecto de lai — parser multilínea**: `parse_bare_json_tool_calls`
   solo acepta líneas que empiezan y terminan en `{}` en la misma línea;
   el JSON indentado/multilínea que emite el modelo en modo texto no se
   reconoce aunque `parse_tool_call_json` sí acepta la clave `"tool"`.
4. **Defecto de lai — gate de edición por shell**: `edits_made` por shell
   solo cuenta cambios en archivos de código fuente
   (`changed_source_files`, extensiones py/rs/js/...). Crear `hello.txt`
   vía `bash` no cuenta ⇒ `auto` se auto-rechaza aunque el archivo existe
   y es correcto. El comentario del código ya anticipaba este riesgo
   para fuentes; faltaba el caso no-fuente.

## Después

- `parse_bare_json_tool_calls`: nueva pasada que extrae objetos JSON
  multilínea con balanceo de llaves (respetando strings) y los pasa por
  `parse_tool_call_json`; la pasada por línea se conserva. Solo se
  aceptan objetos con nombre de herramienta válido y argumentos objeto:
  no se inventan llamadas. Tests: JSON multilínea indentado aceptado;
  JSON sin `tool`/`arguments` rechazado; texto plano sin cambios.
- Gate de edición: nueva foto `snapshot_changed_files` (mismos directorios
  omitidos, presupuesto 2000, cualquier extensión) comparada antes/después
  de comandos `bash`/`run_command` exitosos; si hay archivos nuevos o con
  mtime distinto, cuenta 1 edición (además del conteo por fuentes, sin
  doble conteo si ya contó). La validación de sintaxis sigue solo para
  fuentes. Tests: archivo `.txt` creado ⇒ detectado; sin cambios ⇒ vacío;
  `.lai/` ignorado.
- Sin cambios de comportamiento por defecto en modelos/regímenes válidos:
  los parsers nuevos solo actúan cuando no hubo tool calls nativos ni
  de los formatos existentes.

## Archivos

- `lai_rust/src/commands.rs` (`parse_bare_json_tool_calls`,
  `snapshot_changed_files`/`changed_files`/`collect_changed_mtimes`,
  cableado en el bucle `auto`, tests)

## Verificación ejecutada (2026-12-14)

| Comando | Resultado |
|---|---|
| `cargo fmt --check` (tras `cargo fmt`) | limpio |
| `cargo clippy --all-targets -- -D warnings` | limpio |
| `cargo test` | 714 lib passed + resto, 0 failed (14 ignored) |
| Tests nuevos | `parses_multiline_indented_json_tool_call`, `multiline_without_tool_fields_is_ignored`, `detects_non_source_files_created_by_shell` — ok |
| `lai auto --no-native-tools` (qwen3:8b, Ollama, perfil minimal) | ✅ Aceptación verificada; `hello.txt` creado (antes: JSON correcto sin ejecutar) |
| `lai auto` perfil full (qwen3:8b, Ollama) | ✅ Aceptación verificada; `hello.txt` creado vía bash (antes: gate 0 ediciones) |
| `lai auto` completo vs llama.cpp `--jinja` `:8080` | ✅ Aceptación verificada (medido antes del arreglo; 4m40s con Ollama copresente) |

## Referencias (Regla 17) — consultadas 2026-12-14, antes del cambio

1. **Ollama docs — Tool calling** (https://docs.ollama.com/capabilities/tool-calling):
   `/api/chat` con campo `tools` devuelve `message.tool_calls`; loop
   multi-turno documentado. Verificado además con curl local (arriba).
2. **Ollama docs — OpenAI compatibility** (https://docs.ollama.com/api/openai-compatibility):
   `/v1/chat/completions` soporta `tools`. Verificado con curl local.
3. **llama.cpp — docs/function-calling.md** (https://raw.githubusercontent.com/ggml-org/llama.cpp/master/docs/function-calling.md):
   function calling nativo requiere `llama-server --jinja` con plantilla
   tool-aware; Qwen2.5/Qwen2.5-Coder con handler Hermes 2 Pro.
   `scripts/start-llama.sh` ya pasa `--jinja` si el binario lo soporta.
4. **Plantilla qwen3:8b en Ollama** (`ollama show`, local): capabilities
   `['completion','tools','thinking']`; la plantilla inyecta `<tools>`
   y pide `<tool_call>{"name":..., "arguments":...}</tool_call>`.
5. **Mediciones locales propias** (curl + `lai auto` en 5 regímenes,
   tabla arriba): evidencia primaria de este repo, no de terceros.

Assisted-by: Muse Spark (cloud) — código propio de lai (Regla 5).
Revisado-por: pendiente (operador).
