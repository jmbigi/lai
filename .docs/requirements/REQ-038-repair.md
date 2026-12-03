---
id: REQ-038
titulo: Reparación automática multi-estrategia
estado: Aprobado
prioridad: P0
version: "1.0"
fecha_creacion: "2026-12-03"
responsable: "lai-core"
---

# REQ-038: Reparación automática multi-estrategia

## Descripción
El comando `lai repair` aplica estrategias de reparación iterativas (syntax fix, type inference, borrow fix, test generation) con validación y rollback automático.

## Criterios de aceptación (MoSCoW)

### Must Have
- Estrategias: syntax (clippy fix), types (inference), borrow (lifetime elision), tests (generación)
- Bucle: diagnose → propose → apply → verify → repeat (max 3 intentos por defecto)
- Checkpoint automático antes de cada intento (`lai checkpoint create`)
- Rollback automático si verify falla (`lai checkpoint rollback`)
- Validación final con `lai verify` (nivel configurable)
- Reporte: intentos, estrategia ganadora, diff final, veredicto

### Should Have
- Modo `--dry-run` para previsualizar cambios
- Estrategia personalizada via prompt template
- Límite de tokens/costo por reparación

### Could Have
- Aprendizaje: registrar reparaciones exitosas por patrón de error
- Paralelización de estrategias independientes

### Won't Have
- Reparación de lógica de negocio (requiere especificación humana)
- Modificación de dependencias externas (Cargo.toml solo con confirmación)

## Referencias de implementación
- `lai_rust/src/repair_engine.rs` - `RepairEngine::repair()`
- `lai_rust/src/commands.rs` - `cmd_repair()`
- `lai_rust/src/change_engine.rs` - Checkpoints y rollback

## Evidencia
| Fecha | Comando | Resultado |
|-------|---------|-----------|
| 2026-12-03 | `cargo test --lib` | Tests pasan |

## Notas
Comando crítico para autonomía controlada. Integrado en `lai auto` loop.