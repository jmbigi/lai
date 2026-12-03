---
id: REQ-047
titulo: Servidor MCP para exposición de herramientas
estado: Aprobado
prioridad: P1
version: "1.0"
fecha_creacion: "2026-12-03"
responsable: "lai-core"
---

# REQ-047: Servidor MCP para exposición de herramientas

## Descripción
El comando `lai mcp` expone las herramientas de lai (read_file, write_file, edit, bash, grep, repo_map, etc.) via Model Context Protocol (JSON-RPC 2.0) para integración con Cursor, Cline, Claude Code y otros clientes MCP.

## Criterios de aceptación (MoSCoW)

### Must Have
- Transporte: stdio (para Claude Code) y TCP (puerto configurable, default 8083)
- Herramientas expuestas: todas las 17 herramientas del `ToolRegistry` con schemas JSON Schema
- Recursos: `file://` para lectura de archivos del workspace
- Autenticación: solo loopback (127.0.0.1), sin auth por defecto (Regla 0)
- Validación de paths: rechazar accesos fuera del workspace
- Compatibilidad: MCP 2024-11-05, JSON-RPC 2.0

### Should Have
- Rate limiting por herramienta
- Logging de requests/responses (auditoría)
- Capability negotiation (tools, resources, prompts)

### Could Have
- Prompts predefinidos (code review, refactor, test generation)
- Sampling support (delegar LLM calls al cliente)

### Won't Have
- Exposición en red pública (violenta Regla 0)
- Almacenamiento de credenciales del cliente

## Referencias de implementación
- `lai_rust/src/mcp_server.rs` - `McpServer`, `cmd_mcp()`, tool handlers
- `lai_rust/src/commands.rs` - `cmd_mcp()`

## Evidencia
| Fecha | Comando | Resultado |
|-------|---------|-----------|
| 2026-12-03 | `cargo test --lib` | Tests pasan |

## Notas
Permite usar lai como backend de herramientas para editores IA. Seguridad: solo loopback, validación de paths, sandbox opcional.