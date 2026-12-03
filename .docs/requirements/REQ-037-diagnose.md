---
id: REQ-037
titulo: Diagnóstico automático de errores
estado: Aprobado
prioridad: P1
version: "1.0"
fecha_creacion: "2026-12-03"
responsable: "lai-core"
---

# REQ-037: Diagnóstico automático de errores

## Descripción
El comando `lai diagnose` analiza mensajes de error (compilador, runtime, tests) y propone causas raíz y estrategias de reparación usando el LLM local.

## Criterios de aceptación (MoSCoW)

### Must Have
- Aceptar error como texto, archivo o stdin
- Extraer: tipo de error, ubicación (archivo:línea), mensaje
- Clasificar: syntax, type, borrow, lifetime, trait, macro, link, runtime
- Proponer 1-3 hipótesis de causa raíz ordenadas por probabilidad
- Sugerir comando `lai repair` o fix manual específico

### Should Have
- Contexto automático: leer archivo afectado + imports relevantes
- Buscar patrones conocidos en base de conocimiento local
- Output JSON estructurado para piping

### Could Have
- Aprendizaje: registrar diagnóstico exitoso para mejorar futuros
- Integración con `lai auto` para auto-reparación en bucle

### Won't Have
- Ejecución automática de fix sin confirmación humana

## Referencias de implementación
- `lai_rust/src/diagnostic_engine.rs` - `DiagnosticEngine::diagnose()`
- `lai_rust/src/commands.rs` - `cmd_diagnose()`

## Evidencia
| Fecha | Comando | Resultado |
|-------|---------|-----------|
| 2026-12-03 | `cargo test --lib` | Tests pasan |

## Notas
Comando principal para "error-driven development" con IA local.