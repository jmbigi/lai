# CAMBIOS_2026-12-17_OTLP_STREAMING

**Fecha:** 2026-12-17
**Reglas aplicables:** 0, 6, 10, 14, 15, 16, 17, 21, 22 · REQ-042
**Estado:** implementado y verificado

---

## Antes

- `otel.rs` no tenía exportador: solo creaba un `SdkTracerProvider` local sin
  OTLP y el comentario de `main.rs` decía que la feature estaba desactivada.
- `lai auto` no tenía streaming real: el bucle usaba `chat_with_native_tools`
  (no-streaming) y emitía el contenido en un único delta; el método
  `chat_with_native_tools_stream` devolvía la respuesta cruda sin parsear SSE
  ni registrar `LlmCall`.
- El tablero (categoría 19, nota 80) declaraba como límites: «Sin exportación
  OTLP; el camino de streaming no emite `LlmCall`; sin correlación de trazas
  distribuidas».

## Después

### P7 — Exportador OTLP/HTTP JSON de `gen_ai.*` (feature `otel`)

- `Cargo.toml`: `opentelemetry-otlp` con feature `http-json`.
- `otel.rs`:
  - `otlp_traces_endpoint()` lee `OTEL_EXPORTER_OTLP_TRACES_ENDPOINT` o
    `OTEL_EXPORTER_OTLP_ENDPOINT` (+ `/v1/traces`).
  - `init_otel()` construye `SpanExporter` HTTP JSON y lo conecta al
    `SdkTracerProvider` global (solo si hay endpoint); `init_otlp_exporter()`
    permite inicializarlo explícitamente en tests.
  - `record_llm_span()` emite un span cliente `chat <modelo>` con
    `gen_ai.operation.name`, `gen_ai.request.model`, `gen_ai.response.model`,
    `gen_ai.usage.input_tokens`, `gen_ai.usage.output_tokens`, `lai.task_id` y
    estado de error si falla; usa duración real como `start_time`.
- `telemetry::record_llm_call` llama a `otel::record_llm_span` bajo la feature.
- `main.rs` inicializa OTel de forma opt-in cuando `LAI_OTEL_ENABLED` o un
  endpoint OTLP está presente.
- Test `tests/otlp_export.rs` (requiere `--features otel`): colector HTTP mock
  en `127.0.0.1` recibe `POST /v1/traces` con `Content-Type: application/json`
  y body OTLP JSON; verifica nombre de span y atributos `gen_ai.*`.

### P6 — Streaming SSE real en `auto` y telemetría `LlmCall`

- `llm.rs`: nuevo `chat_with_native_tools_streaming(messages, tools,
  tool_choice, on_content_delta)`:
  - envía `stream: true` a `/chat/completions`;
  - parsea eventos SSE `data: {...}` (con buffer para chunks partidos),
    acumula `content` y `tool_calls` incrementales por `index`;
  - invoca el callback con cada delta de contenido;
  - registra `LlmCall` al terminar, con `prompt_tokens`/`completion_tokens` si
    el servidor envía `usage`, o `None` si no; registra fallos HTTP/stream con
    `success=false` y error;
  - conserva `finish_reason` (p. ej. `length` sigue siendo truncado).
- `commands.rs`: `lai auto` usa el método streaming cuando `--streaming` y el
  modelo soporta tool calling nativo; los deltas se emiten como `ContentDelta`
  durante la recepción y no se duplican al final. Si el modelo no soporta tools
  nativas, cae a no-streaming y emite el contenido ensamblado una vez.
- `main.rs`: flag `lai auto --streaming`.
- Tests:
  - `tests/streaming_telemetry.rs`: servidor SSE mock con chunks partidos;
    verifica deltas, ensamblado de `tool_calls`, `usage` y evento `LlmCall`
    con tokens reales en `telemetry.jsonl`.
  - `tests/streaming_auto_test.rs`: ejecuta el binario real
    `lai auto --streaming` contra mock SSE (tool call `write_file` + cierre);
    verifica `stream:true`, edición de `app.py`, aceptación y ≥2 `LlmCall` con
    usage en telemetría.

## Verificación

- `cargo test --features otel --test otlp_export`: 1 passed.
- `cargo test --test streaming_telemetry --test streaming_auto_test`: 2 passed.
- `cargo fmt --check` default y con `--features otel`: OK.
- `cargo clippy --all-targets -- -D warnings` y con `--features otel`: OK.
- Suite completa `cargo test --quiet`, `pytest`, `ruff`, `check_metarules`,
  `check_docs_index`, `check_docs_stats`, `check_tests`,
  `check_autonomy_scores`: OK (registrado en el cierre de la ronda).

## Límites que permanecen

- ACP no emite streaming SSE (solo `auto`).
- El exportador OTLP usa procesador simple síncrono (determinista y adecuado
  para CLI cortas); no hay correlación de trazas distribuidas ni exportación
  batch.
- El test OTLP valida contra un colector local mock, no contra un colector
  OpenTelemetry externo.
- El streaming usa `usage` del último chunk si el servidor lo envía; si no,
  los tokens quedan documentados como desconocidos (`None`), no estimados.

## Referencias

- OpenTelemetry GenAI semantic conventions: <https://opentelemetry.io/docs/specs/semconv/gen-ai/>
- OTLP specification: <https://opentelemetry.io/docs/specs/otlp/>
- WHATWG HTML Server-sent events: <https://html.spec.whatwg.org/multipage/server-sent-events.html>
- `opentelemetry-otlp` 0.33.1 (API local verificada en el registro de cargo).

Assisted-by: Command Code (commandcode.ai)
Revisado-por: pendiente (operador).
