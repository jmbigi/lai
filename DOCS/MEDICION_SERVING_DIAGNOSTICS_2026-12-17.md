# Medición: diagnóstico estructurado de serving/tool calling (L4, fase 1)

**Fecha:** 2026-12-17
**Reglas:** 6, 12, 15, 17, 18, 21, 24, 25
**Estado:** implementado con tests unitarios; sin cambio de notas del tablero.

---

## 1. Problema

Las corridas reales con Ollama (`qwen2.5-coder:0.5b/1.5b/3b`) mostraron que una parte de lo que parecía “fallo del modelo” era diagnóstico de la pila de inferencia o del harness:

- Ollama/llama.cpp pueden devolver llamadas a herramientas como JSON en `content` en vez de `tool_calls` nativas; los parsers de texto las recuperan, pero no había un campo estructurado que separara `native` vs `text_candidate` vs `none`.
- Modelos pequeños omiten argumentos requeridos (`path`) o usan nombres alternativos (`new_string` en vez de `new_content`); el bucle reintenta y consume iteraciones.
- Errores HTTP 400 de plantilla/tools, errores de transporte y `finish_reason=length` se mezclaban con errores de capacidad del modelo en el mismo `LlmCall`.

La metodología propuesta lo describe como **L4: diagnóstico de serving**; esta fase implementa la capa mínima no sensible, sin registrar prompts ni respuestas completas.

## 2. Cambio implementado

- Nuevo evento de telemetría `TelemetryEventKind::ServingDiagnostic` y función
  `telemetry::record_serving_diagnostic(task_id, model, diagnostics)`.
- Metadatos registrados en `data`/JSONL:
  - `serving_backend`: `ollama`, `llama.cpp`, `local`, `unknown`.
  - `native_tools_supported`: configuración efectiva del cliente.
  - `tool_call_format`: `native`, `text_candidate`, `none`.
  - `finish_reason` cuando el servidor lo devuelve.
  - `http_status` en errores HTTP.
  - `retry_exhausted`: reservado; en esta fase las reintentos del lado del cliente se registran como `false` en cada petición individual; el agotamiento del bucle de `auto` sigue visible por iteraciones/errores de herramienta.
  - `parse_error_class`: `template_or_tools_unsupported`, `endpoint_or_model_not_found`, `rate_limited`, `server_error`, `http_other`, `transport`.
- Clasificadores puros en `llm.rs`:
  - `infer_serving_backend(base_url)` por endpoint local/conocido.
  - `classify_tool_call_format(&Message)` sin ejecutar herramientas.
  - `classify_http_error(status, body)` sin copiar cuerpo sensible al evento.
- Llamadas de diagnóstico en rutas de éxito no-streaming, error HTTP y error de transporte. El contenido del error completo sigue en `LlmCall.error`; el diagnóstico no añade cuerpo del servidor.

## 3. Evidencia y tests

- `cargo test --lib llm::`: 17 passed; incluye
  `serving_backend_and_tool_format_are_classified` (backend, native/text/none,
  clase HTTP).
- `cargo clippy --all-targets -- -D warnings`: OK tras el ajuste del bloque de
  streaming SSE.
- Pilotos reales previos (no n=30): `DOCS/MEDICION_MEMORIA_AUTO_PILOTO_2026-12-17.md`,
  `DOCS/MEDICION_MEMORIA_AUTO_V2_2026-12-17.md` y logs de memoria A/B; muestran
  `path` ausente, `new_string`/`new_content`, texto JSON y reparación
  determinista posterior. La tasa de éxito de serving no se recalcula aquí.

## 4. Límites y trabajo pendiente

- No se añadieron aún campos obligatorios al schema de `swebench/registry.py`
  (`template_flag`, `retry_exhausted`, `enforcement_level`, `evidence_origin`,
  `manifest_sha`, `commit_sha`, `discordance_rate`, `verdict`); esta fase solo
  cubre telemetría local. El registro SWE inmutable tiene su propio schema y
  requiere una propuesta de migración/validación hacia atrás.
- `logprobs`/confidence-gated routing (SecondThought) queda bloqueado hasta
  verificar soporte real de Ollama/llama.cpp y fuente primaria; la referencia
  externa no se pudo verificar por cuota de búsqueda (HTTP 429) y no se adopta
  umbral 30% ni AUROC como hecho.
- `template_flag` y `retry_exhausted` finos deben integrarse cuando el parser
  de `auto` conozca el resultado final de reintentos; hoy se infiere clase HTTP
  y formato de respuesta, no el ciclo completo de reintentos.
- No cambian notas del tablero: 13/14 siguen en 45; 11=75 y 12=70 con límites
  ya documentados.

## 5. Referencias

- Qwen2.5 Technical Report, arXiv:2412.15115 (contexto de modelos locales de código).
- SWE-agent/ACI, arXiv:2405.15793 (interfaz agente-herramientas y errores de formato).
- `DOCS/FUENTES_GLOBALES_2026-12-17.md` (Regla 25; fuentes globales verificadas).
- Reglas 17, 18, 21, 24 y 25 de `DOCUMENTACION_REGLAS.md`.

Assisted-by: Command Code (commandcode.ai)
Revisado-por: pendiente (operador).
