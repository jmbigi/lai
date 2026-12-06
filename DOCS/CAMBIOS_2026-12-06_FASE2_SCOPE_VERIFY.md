# Cambios 2026-12-06 — Fase 2: scope de escritura y verificación limpia

**Regla 10** — registro antes/después de la segunda fase del plan de mejora.

## Antes

- `PolicyEngine` validaba workspace y rutas protegidas, pero no tenía un
  **scope de escritura por nodo**: un paso de plan podía editar cualquier
  archivo del workspace.
- Los tests no estaban protegidos por defecto en ejecución acotada, así que un
  worker podía cambiar el oráculo que decide si acertó.
- La verificación se ejecutaba sobre el árbol de trabajo del propio agente; no
  existía un verificador que aplicara el parche a un commit base limpio y
  emitiera un artefacto con SHA-256.
- El presupuesto de sesión vivía solo en memoria y no había huella normalizada
  de fallos para detectar estancamiento.

## Después

- `PolicyConfig` incorpora `allowed_write_paths`, `protect_tests` y
  `require_sandbox_for_commands`. `PolicyEngine::set_write_scope` acota las
  escrituras; `set_protect_tests` protege `tests/`, `test/`, `*_test.rs`,
  `test_*.py`, etc. Los tests protegen además lockfiles y `swebench/`.
- `ToolRegistry::set_write_scope` / `set_protect_tests` permiten que
  `plan execute` y los subagentes apliquen el scope por paso antes de llamar a
  la herramienta. El checkpoint de rollback sigue siendo acotado a esos paths.
- Nuevo `lai verify-clean`: exporta el diff a un archivo, calcula su SHA-256,
  crea un worktree temporal en el commit base, aplica el parche y ejecuta el
  perfil de verificación; devuelve un artefacto JSON con estado explícito
  (`Success`, `Failed`, `Inconclusive`), hash del parche y del entorno.
- Nuevos módulos `write_scope.rs` (validación L1/L2, symlinks, `..`, diff),
  `stagnation.rs` (huella normalizada y decisión de rama), `budget_store.rs`
  (persistencia del presupuesto) y `verify_clean.rs`.
- `LAI_DURABLE_BUDGET=1` activa el almacén durable en `auto`: reserva antes de
  la llamada, reconcilia con el consumo real y libera si la llamada falla. Si
  el almacén no se puede abrir, se avisa y se sigue con el guard en memoria.
- `scripts/check_docs_stats.py --fix` actualiza README/AGENTS a **34**
  subcomandos y **27** herramientas.

## Verificación

| Comando | Resultado |
|---|---|
| `cargo fmt --check` | OK |
| `cargo clippy --all-targets -- -D warnings` | OK |
| `cargo test` | 441 lib + integración/doc-tests, 0 failed, 21 ignored |
| `python3 scripts/check_docs_stats.py` | OK: 34 subcomandos, 27 herramientas |
| `python3 scripts/check_metarules.py` | OK (103 comprobaciones) |

## Límites declarados

- `verify-clean` no firma con Ed25519 ni usa un usuario/espacio de nombres
  distinto; la frontera de autoridad completa (componente G) sigue pendiente.
- El scope de escritura se aplica a las herramientas de archivo. Un comando de
  shell puede escribir dentro del workspace que monta el sandbox; el
  confinamiento por path dentro del shell (L3) no está implementado todavía.
- `stagnation.rs` y `budget_store.rs` tienen implementación y tests, pero su
  integración en el bucle de `auto` (decisión de parar/ramificar) es el
  siguiente paso, no un hecho consumado.

Assisted-by: DeepSeek V4.1 Flash (opencode)
Revisado-por: pendiente de revisión humana
