# Cambio 2026-12-21 — `--grammar` / `--json-schema` no se aplicaban (fallback silencioso)

**Regla 10:** registro antes/después.
**Regla 15:** tests que pueden fallar.
**Regla 16:** cambio con propósito medible (no cosmético).
**Regla 17:** fuentes externas + falsación local.
**Regla 24:** verificado en la realidad contra Ollama real.
**Requisito:** REQ-051 (tool calling) · P1.19 / P1.26 (sin fallbacks silenciosos).
**Estado:** implementado y verificado.

---

## 1. Problema (antes)

En `lai auto`, `--grammar` y `--json-schema` se aceptaban en la CLI y se
guardaban en `LlmClient`, pero:

1. `with_grammar` / `with_json_schema` **no** escribían un campo dedicado:
   metían un marcador en `draft_model`
   (`__GRAMMAR__{...}` / `__JSON_SCHEMA__{...}`), que viaja como **modelo
   borrador**.
2. Ninguna de las rutas del bucle de agente (`chat_with_native_tools`,
   `chat_with_native_tools_max_tokens`, `chat_with_native_tools_streaming`)
   leía `self.grammar` ni `self.json_schema`: todas fijaban `None`.
3. En Ollama, el campo suelto `json_schema` **se ignora** y `grammar` **no
   existe** como API.

Resultado: la opción no hacía nada y no avisaba. Es exactamente el patrón que
P1.19/P1.26 prohíben.

### Falsación local (2026-12-21, Ollama 0.32.14, `qwen2.5:1.5b`)

Prompt: «Responde exactamente con la palabra banana y nada más».

| Petición | Salida real | Veredicto |
|---|---|---|
| sin restricción | `Banana` | referencia |
| campo suelto `json_schema` (lo que enviaba lai) | `Banana` | **ignorado** |
| `response_format: {type: json_schema, ...}` | `{ "ok": true }` | **aplicado** |
| campo `grammar` (GBNF) | texto libre | **ignorado** |
| `draft_model: "__GRAMMAR__root ::= \"HOLA\""` | `Holas! ¿Cómo estás?` | **ignorado** |

## 2. Cambio (después)

- `StructuredOutput` + `plan_structured_output(backend, grammar, schema)`:
  función pura que decide el transporte por backend.
  - Ollama + esquema → `response_format` (el único que aplica).
  - llama.cpp + esquema → campo `json_schema`.
  - `grammar` en Ollama → **error accionable** (no silencio).
  - `grammar` + `json_schema` a la vez → error (son excluyentes).
- `LlmClient` gana campos reales `grammar` y `json_schema`; se elimina el hack
  de `draft_model`.
- `ChatRequest::single_prompt` centraliza el mapeo plan → payload; así no puede
  volver a haber un campo «decorativo».
- `ChatRequest` y `NativeChatRequest` ganan `response_format`.
- `chat_with_native_tools_max_tokens` **falla** si se combinan `tools` con salida
  restringida (invariante explícito, no coincidencia entre dos funciones).
- `cmd_auto` valida antes del bucle y sale con código 2 y mensaje claro.

## 3. Verificación

```
cargo fmt --check                      -> OK
cargo clippy --all-targets -- -D warnings -> OK
cargo test                             -> 829 passed, 0 failed
cargo test --test structured_output_e2e -- --ignored
  json_schema_actually_constrains_output_on_ollama ... ok
  grammar_fails_loudly_on_ollama_instead_of_being_ignored ... ok
  tools_and_structured_output_are_rejected_together ... ok
```

Prueba en la realidad con el binario:

```
lai auto "di hola" --json-schema '{"type":"object"}'      -> exit 2, mensaje de combinación
lai auto "di hola" --grammar 'root ::= "HOLA"'            -> exit 2, mensaje Ollama+GBNF
```

## 4. Lo que este cambio NO hace

- No añade la ruta `/api/chat`: el cliente sigue hablando el shim OpenAI.
- No cambia el modelo ni el `0/105` nativo (ver
  `DOCS/MEDICION_TOOLCALL_ATRIBUCION_2026-12-21.md`).
- No toca el tablero: no hay mejora de categoría sin medición pre-registrada.

## 5. Fuentes (Regla 17)

- llama.cpp #12034 (merged 2025-03-05): «Cannot use custom grammar constraints
  with tools»; lazy grammar con triggers.
- ollama #18944, #20531, #13750: `tools` + `format` suprime tool calls.
- ollama #19779 / #12174: `qwen2.5-coder` no emite `tool_calls` nativos.
- PEFT #4130: `<tool_call>` sin entrenar en los checkpoints Coder.
- Ollama v0.32.14 release notes (2026-08-15).

Medido localmente además: `logprobs` ya existe en 0.32.14; ver
`DOCS/MEDICION_TOOLCALL_ATRIBUCION_2026-12-21.md`.

**Assisted-by:** DeepSeek V4.1 Flash Fast (refuseless)

## 6. Enmienda 2 (misma fecha) — streaming ya no ignora la restricción

El cambio original dejó un fallback silencioso residual: las rutas de streaming
fijaban `grammar: None, json_schema: None, response_format: None` y **no aplicaban**
la restricción pedida. Ignorarla es P1.19.

Ahora `LlmClient::check_streaming_supports_structured` falla con mensaje
accionable en `chat_with_native_tools_streaming` y
`chat_with_native_tools_stream` cuando el cliente lleva `grammar`/`json_schema`.
`cmd_auto` lo detecta antes del bucle y sale con código 2 sin gastar presupuesto.

Verificado:

```
cargo test --test streaming_no_structured_output   -> 6 passed
lai auto "di hola" --streaming --json-schema '...' -> exit 2, mensaje accionable
```

Test renombrado a `streaming_route_fails_loudly_if_client_has_structured_output`
(antes comprobaba que se ignoraba; ahora que falla).
