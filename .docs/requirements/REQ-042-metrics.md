---
id: REQ-042
titulo: Métricas y observabilidad del workspace
estado: Aprobado
prioridad: P1
version: "1.0"
fecha_creacion: "2026-12-03"
responsable: "lai-core"
---

# REQ-042: Métricas y observabilidad del workspace

## Descripción
El comando `lai metrics` reporta métricas del proyecto (archivos, símbolos, líneas, complejidad) y de la sesión actual (peticiones, tool calls, errores, uptime).

## Criterios de aceptación (MoSCoW)

### Must Have
- Métricas estáticas: archivos por lenguaje, símbolos totales, líneas de código, complejidad ciclomática media/max
- Métricas de sesión: peticiones LLM, tool calls, LLM calls, errores, uptime
- Output tabla legible + opcional JSON
- Integración con `lai verify` y `lai baseline`

### Should Have
- Historial de métricas por sesión (últimas 10)
- Comparación contra baseline anterior
- Export Prometheus/OpenTelemetry (cuando feature `otel` esté lista)

### Could Have
- Dashboard TUI en tiempo real
- Alertas por umbrales (complejidad > X, cobertura < Y%)

### Won't Have
- Métricas de runtime de servicios externos

## Referencias de implementación
- `lai_rust/src/commands.rs` - `cmd_metrics()`, `workspace_metrics()`
- `lai_rust/src/telemetry.rs` - `Telemetry::metrics()`

## Evidencia
| Fecha | Comando | Resultado |
|-------|---------|-----------|
| 2026-12-03 | `cargo test --lib` | Tests pasan |

## Notas
Base para gobernanza cuantitativa y toma de decisiones basada en datos.