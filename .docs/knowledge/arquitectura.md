# Arquitectura de lai

## Flujo principal

```text
Usuario
  │
  ▼
lai CLI (Rust, lai_rust/) ──────────────▶ llama.cpp :8080
  │                                         ▲
  └──▶ gateway-go :8081 ────────────────────┘
  │
  └──▶ Ollama :11434 (fallback)
```

Todo el tráfico por defecto es loopback. `llm.rs::is_local_url()` y
`LlmClient::check_endpoint()` bloquean endpoints no locales salvo
`--allow-remote` explícito.

## Componentes Rust

| Módulo | Responsabilidad |
|---|---|
| `main.rs` | CLI clap y subcomandos. |
| `commands.rs` | Implementación de `chat`, `code`, `auto`, `verify`, `repair`, etc. |
| `llm.rs` | Cliente HTTP local, guarda de la Regla 4. |
| `tools.rs` | Registro de herramientas y esquemas JSON. |
| `context_budget.rs` | Presupuesto de contexto y elisión. |
| `planner.rs` | Planificador DAG y `SPEC.md`. |
| `change_engine.rs` | Cambios controlados, diff/patch, checkpoints y rollback. |
| `verification_engine.rs` | Verificación multinivel y veredictos acotados. |
| `diagnostic_engine.rs` | Localización de fallos y causa raíz. |
| `repair_engine.rs` | Reparación con validación y rollback. |
| `sandbox.rs` | Bubblewrap opt-in y fail-closed. |
| `memory_store.rs` | Memoria en cuatro niveles con procedencia. |
| `tui.rs` | Interfaz de terminal. |
| `mcp_server.rs` | Servidor MCP JSON-RPC 2.0. |

## Límites

- Rust es la implementación principal; Python es legado y no tiene paridad.
- El gateway Go es opcional para el agente.
- El sandbox no está activo por defecto; en repositorios no confiables usar
  `--sandbox` o `LAI_REQUIRE_SANDBOX=1`.
- La inferencia local es el camino por defecto; cloud solo con decisión
  explícita y documentada.

## Referencias

- `AGENTS.md` — arquitectura y comandos.
- `DOCS/REVISION_2026.md` — revisión técnica.
- `DOCS/ADR-0001-rama-fase-0-1-harness.md` — decisión histórica.
