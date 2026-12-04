---
id: REQ-004
titulo: Guardarraíles deterministas y sandbox fail-closed
estado: Aprobado
prioridad: P0
version: 1.0
fecha_creacion: 2026-12-03
responsable: Operador de lai
---

# REQ-004 — Guardarraíles deterministas y sandbox fail-closed

## Contexto

Las reglas de texto no son una frontera de seguridad (P0.13/P1.9). Hacen falta
reglas deterministas que bloqueen destrucción, secretos y comandos peligrosos,
y un sandbox que no caiga en silencio a ejecución sin aislamiento.

## Requisito

lai debe tener guardarraíles deterministas en `opencode.json` (deny/ask/allow)
y un sandbox opt-in/fail-closed para `run_command` y `run_python`.

## Criterios de aceptación

- [x] `opencode.json` usa el esquema V2 (`permissions`, no `permission`).
- [x] Hay `deny` para `rm *`, `git reset --hard`, `git clean -fdx`,
      `sudo`, pipes a shells, `DROP`/`TRUNCATE` y lectura de secretos.
- [x] Hay `ask` para comandos de alto impacto no prohibidos.
- [x] `external_directory` y `webfetch`/`websearch` están en `ask`.
- [x] El sandbox con `LAI_REQUIRE_SANDBOX=1` falla si bwrap no está disponible.
- [x] `scripts/check_metarules.py` valida la configuración.

## Trazabilidad

- `lai_rust/src/sandbox.rs` — `SandboxStatus` (`REQ-004`).
- `opencode.json` — guardarraíles deterministas.
- `.opencode/agents/security-auditor.md` y `code-reviewer.md` — solo lectura.
- `DOCS/REGLAS_METAPROYECTOS.md` — P0.3–P0.5, P1.9.

## Evidencia

| Fecha | Comando | Resultado |
|---|---|---|
| 2026-12-03 | `python scripts/check_metarules.py` | OK: `opencode.json` V2 con 139 reglas, denies críticos y agentes de solo lectura verificados. |
| 2026-12-03 | `cargo test --lib` | 258 tests pasaron; 3 tests de `sandbox` fallan en Windows porque bubblewrap es Linux-only (no por el cambio); además hay 2 fallos platform-specific de `tools` y 1 de `hierarchy` del trabajo SLM en curso. |

## Notas

El sandbox está desactivado por defecto para no romper flujos existentes. En
repositorios no confiables, usar `lai --sandbox` o `LAI_REQUIRE_SANDBOX=1`.
