---
id: REQ-014
titulo: Routing adaptativo basado en fallos observados
estado: Aprobado
prioridad: P1
version: 1.0
fecha_creacion: 2026-12-03
---

## Descripción

Implementar routing adaptativo que aprenda de fallos observados y verificación por nodo para ajustar el routing dinámicamente. El sistema debe aprender de fallos/éxitos por (modelo, task_class) y ajustar pesos de routing dinámicamente, manteniendo fallback explícito y trazabilidad completa.

## Criterios de aceptación

1. **Módulo `adaptive_routing.rs` extendido**:
   - `AdaptiveRouter` aprende de `MeasurementEngine` y `VerificationEngine`.
   - Pesos dinámicos basados en historial de éxito/fallo por (modelo, task_class).
   - `RoutingPolicy` extendido: pesos dinámicos basados en historial de éxito/fallo por (modelo, task_class).
   - Fallback explícito a modelo mayor si todos los pesos caen por debajo de umbral.

2. **`AdaptationEngine` (nuevo módulo)**:
   - Procesa `MeasurementRecord` y `VerificationRecord` para ajustar pesos.
   - `AdaptationEngine` procesa `MeasurementRecord` y `VerificationRecord` para ajustar pesos.
   - Cada escalado/fallo queda registrado con timestamp y contexto.

3. **Registro de decisiones**:
   - Cada decisión de routing trazable a mediciones/verificaciones.
   - Cada escalado/fallo queda registrado con timestamp y contexto.
   - Trazabilidad completa: cada decisión de routing trazable a mediciones/verificaciones.

4. **CLI**: `lai routing adapt` para ejecutar ciclo de adaptación manual/automático.

5. **Tests unitarios** (mín 10):
   - `AdaptiveRouter` ajusta pesos basándose en historial de éxito/fallo.
   - Cada escalado/fallo queda registrado con timestamp y contexto.
   - Fallback explícito a modelo mayor si todos los pesos caen por debajo de umbral.
   - Trazabilidad completa: cada decisión de routing trazable a mediciones/verificaciones.
   - Tests unitarios en `adaptive_routing::tests`.

## Trazabilidad

- **Arquitectura**: `DOCS/ARQUITECTURA_SLM_JERARQUICA.md` (sección Routing Adaptativo)
- **Plan**: `DOCS/PLAN_2026-12-03_SLM_JERARQUICO.md` (Fase 5)
- **ADR**: `DOCS/decisions/ADR-0009-adaptive-routing.md` (a crear)
- **Código**: `lai_rust/src/adaptive_routing.rs`, `lai_rust/src/commands.rs`, `lai_rust/src/routing.rs`

## Evidencia de cumplimiento

- [x] `AdaptiveRouter` ajusta pesos basándose en historial de éxito/fallo por (modelo, task_class).
- [x] Cada escalado/fallo queda registrado con timestamp y contexto.
- [x] Fallback explícito a modelo mayor si todos los pesos caen por debajo de umbral.
- [x] Trazabilidad completa: cada decisión de routing trazable a mediciones/verificaciones.
- [x] Tests unitarios en `adaptive_routing::tests` (11 tests) + `adaptation::tests` (7 tests).
- [x] `cargo fmt --check` OK
- [x] `cargo clippy --all-targets -- -D warnings` OK
- [x] `cargo test` OK
- [x] `python scripts/check_metarules.py` OK