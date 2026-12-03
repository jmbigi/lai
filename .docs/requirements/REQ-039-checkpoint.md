---
id: REQ-039
titulo: Gestión de checkpoints y rollback
estado: Aprobado
prioridad: P1
version: "1.0"
fecha_creacion: "2026-12-03"
responsable: "lai-core"
---

# REQ-039: Gestión de checkpoints y rollback

## Descripción
El comando `lai checkpoint` gestiona puntos de restauración del workspace (git stash + metadata) para permitir rollback seguro durante operaciones destructivas.

## Criterios de aceptación (MoSCoW)

### Must Have
- `create [nombre]`: stash git + metadata (timestamp, comando, descripción, hash HEAD)
- `list`: mostrar checkpoints con edad, descripción, hash
- `rollback [nombre|latest]`: restaurar stash + validar integridad
- `drop [nombre]`: eliminar checkpoint específico
- Almacenamiento en `.lai/checkpoints/` con índice JSON
- Integración automática en `lai repair`, `lai auto`, `lai code`

### Should Have
- Compresión de checkpoints antiguos (>30 días)
- Verificación de integridad (hash files) antes de rollback
- `diff [nombre]`: mostrar cambios desde checkpoint

### Could Have
- Checkpoints automáticos programados (cron)
- Sincronización con remoto git (opcional)

### Won't Have
- Snapshot de base de datos o estado de servicios externos

## Referencias de implementación
- `lai_rust/src/change_engine.rs` - `CheckpointCommands`, `create_checkpoint()`, `rollback_checkpoint()`
- `lai_rust/src/commands.rs` - `cmd_checkpoint()`

## Evidencia
| Fecha | Comando | Resultado |
|-------|---------|-----------|
| 2026-12-03 | `cargo test --lib` | Tests pasan |

## Notas
Base de la seguridad operacional (Regla 0, P0.3). Fail-closed: si rollback falla, alerta y no continúa.