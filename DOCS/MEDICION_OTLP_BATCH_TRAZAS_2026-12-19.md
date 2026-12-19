# Medición — OTLP batch + correlación de trazas por sesión — 2026-12-19

**Categoría:** 19 — Observabilidad y telemetría (87→89).
**Reglas:** 10, 12, 15, 16, 17, 18, 22, 24.
**Alcance:** `lai_rust/src/otel.rs` (feature `otel`) y
`lai_rust/tests/otlp_export.rs` con colector HTTP mock local; sin modelo ni
cloud. La feature `otel` sigue opt-in (`--features otel`).

## Cambio realizado

1. **Exportación batch**: `build_tracer_provider` usa
   `with_batch_exporter(exporter)` (procesador batch del SDK con hilo propio)
   en lugar de `with_simple_exporter`. `OtelGuard::drop` llama
   `provider.shutdown()`, que hace flush determinista de los spans pendientes.
2. **Correlación de trazas por sesión/tarea**:
   - `trace_id_for_scope(scope)` → `TraceId` determinista de 128 bits
     (FNV-1a, dos mitades, no-cero) por `task_id` (en ACP `task_id = sessionId`).
   - `parent_span_id_for_scope(scope)` → `SpanId` determinista de 64 bits
     (no-cero) como padre sintético de la sesión.
   - `record_llm_span` construye `SpanContext` remoto
     (`Context::new().with_remote_span_context(...)`) y crea el span con
     `start_with_context(&tracer, &parent_cx)`: todos los spans de una sesión
     comparten `traceId` y `parentSpanId`; cada llamada mantiene su propio
     `spanId` generado por el SDK.
3. **Tests**: nuevo
   `otlp_batch_exports_correlated_trace_and_parent_span_ids` (colector mock
   multi-conexión) + test unitario
   `trace_and_parent_ids_are_stable_valid_and_distinct`.

## Resultado real (2026-12-19)

- `cargo test --features otel --test otlp_export` → **2 passed** (0,16 s),
  repetido **3/3** veces sin flake:
  - test existente `otlp_http_json_exports_gen_ai_span_attributes` sigue
    pasando ahora con procesador batch;
  - test nuevo: 3 llamadas `record_llm_call` (session-A ×2, session-B ×1)
    → **exactamente 1 petición POST `/v1/traces` batch con 3 spans**;
    - session-A: mismo `traceId` (32 hex) y mismo `parentSpanId` (16 hex),
      `spanId` distinto por llamada;
    - session-B: `traceId` y `parentSpanId` distintos de session-A;
    - los IDs exportados coinciden con `trace_id_for_scope("session-A")` y
      `parent_span_id_for_scope("session-A")`.
- `cargo test --features otel --lib otel::tests` → **1 passed**: IDs estables,
  válidos (hex 32/16, no cero), distintos por scope, y scope vacío no nulo.
- `cargo clippy --all-targets --features otel -- -D warnings` → OK;
  `cargo fmt --check` → OK.

## Hallazgo honesto: carrera entre tests

Con los dos tests ejecutándose en paralelo (`cargo test` usa varios hilos),
ambos inicializan el tracer global y su propio colector; una corrida dio
**1 span en el batch en vez de 3** (el primer intento había pasado por azar de
scheduling). No era un fallo del batch: era la global state de OTel. Se
serializaron ambos tests con un `Mutex` estático (`serial_guard()`), y la
suite pasó 3/3 corridas seguidas.

## Límites honestos (por qué #19 sube 87→89, no a 90)

- Colector **mock HTTP local** (servidor TCP en el test), no un colector
  OpenTelemetry/Jaeger externo real; sin prueba con clientes ACP externos.
- Procesador batch con defaults del SDK (delay programado 5 s, lote 512);
  el flush depende de `OtelGuard::drop`/`shutdown()` (procesos que no dropean
  el guard podrían no volcar los últimos spans).
- IDs deterministas FNV-1a por scope (`task_id`/sesión): misma traza entre
  llamadas y reproducible, pero no aleatorios globalmente (colisión teórica
  entre dos scopes distintos; el test comprueba dos sesiones).
- Feature `otel` opt-in; tokens de streaming siguen desconocidos si el
  servidor no envía `usage`; un solo host/proceso; sin validación externa ni
  medición repetida multi-host → 90 no alcanzado.

## Decisión

**#19 87→89 (+2)**: exportación batch real verificada (3 spans en 1 petición),
correlación `traceId`/`parentSpanId` por sesión y test de integración
repetido 3/3; límites declarados.

## Archivos

- `lai_rust/src/otel.rs` (batch, `trace_id_for_scope`,
  `parent_span_id_for_scope`, `start_with_context`, test unitario)
- `lai_rust/tests/otlp_export.rs` (colector multi, test batch/correlación,
  serialización de tests)
- `DOCS/PUNTAJES_PROGRAMACION_AUTONOMA.md` (#19 87→89 + historial)
- `DOCS/CAMBIOS_2026-12-18_REGLA26_MODELO_PEQUENO_INTELIGENTE.md` (Addendum 14)
- `DOCS/README.md` (índice)
