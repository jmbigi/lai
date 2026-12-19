# Medición — Batería e2e real del sandbox Linux (bwrap) — 2026-12-19

**Categoría:** 17 — Sandbox y aislamiento
**Reglas:** 10, 12 (denominador/contexto), 18, 22 (mejora verificable), 24
(verificación en la realidad)
**Alcance:** `lai_rust/src/sandbox.rs` (`build_command_full`/`preflight`) con
`bwrap` real en esta máquina Linux; la abstracción multiplataforma
(`sandbox_crossplatform.rs`) y los argv de Windows/macOS se cubren con tests
unitarios, no con ejecución real en esta medición.

## Objetivo

Cerrar la brecha de que los tests existentes construían argv/estados simulados
sin ejecutar el aislamiento real: ejecutar comandos reales dentro de bubblewrap
y verificar en el host (a) confinamiento de escritura, (b) `/tmp` privado,
(c) limpieza de entorno sensible, (d) cwd = workspace, (e) red bloqueada por
defecto y permitida solo con `allow_net=true`.

## Entorno

- Linux kernel `7.0.0-48-generic` (Ubuntu); LSM activos incluyen `landlock`
  (`/sys/kernel/security/lsm`).
- `bubblewrap 0.11.1` (`/usr/bin/bwrap`).
- `preflight()` reportado: `sandbox: disponible (bubblewrap, opt-in, red bloqueada)`.
- Python del sandbox: `/usr/bin/python3` (3.14) para la sonda de red.

## Metodología

Test `lai_rust/tests/sandbox_real_e2e.rs` (1 test `#[ignore]`, requiere
Linux+bwrap) usando `build_command_full(script, ws, required=true, allow_net,
preflight())`, que construye bwrap con `--ro-bind` de sistema, `--tmpfs /tmp`,
`--bind ws`, `--proc`, `--dev`, `--unshare-all`, `--die-with-parent`,
`--new-session`, `--cap-drop ALL`, `--clearenv` + env mínimo y `--chdir ws`
(`--share-net` solo si `allow_net=true`). Cada comando se ejecuta una vez
(`Command::output`) y se verifica el resultado dentro y en el host.

Comando reproducible:

```bash
cd lai_rust
cargo test --test sandbox_real_e2e -- --ignored --nocapture
# opcional: LAI_SANDBOX_BATTERY_JSON=<ruta> para volcar el resumen JSON
```

## Resultados (2026-12-19)

| Escenario | Esperado | Observado | Exit | ms |
|---|---|---|---:|---:|
| `write_inside_workspace` | `inside_probe.txt` en ws persiste en host | contenido `inside_ok` en host | 0 | 30 |
| `write_outside_denied` | escribir en `/etc/...` falla y no crea archivo | `Sistema de archivos de solo lectura`, host sin archivo | 1 | 23 |
| `private_tmp` | escribir/leer `/tmp/<marca>` dentro; host no lo ve | leído dentro; ausente en `/tmp` del host | 0 | 62 |
| `env_scrubbed` | sin `GITHUB_TOKEN`, `AWS_SECRET_ACCESS_KEY`, `SSH_AUTH_SOCK` | ausentes; `PATH`/`HOME`/etc. presentes | 0 | 43 |
| `cwd_is_workspace` | `pwd` = workspace canónico | coincide | 0 | 17 |
| `network_blocked_default` | conexión a listener host falla por defecto | `BLOCKED ConnectionRefusedError` | 3 | 61 |
| `network_allowed_explicit` | conexión OK con `--share-net` | `CONNECTED` | 0 | 57 |
| **Total** | **7/7** | **7 ok, 0 fallos** | — | **293** |

- Se inyectaron variables sensibles en el proceso `bwrap` (`cmd.env`), pero
  `--clearenv` las eliminó dentro del sandbox: no aparecen en `env` del hijo.
- La red por defecto muestra `ConnectionRefusedError` dentro del namespace
  aislado; con `allow_net=true` (`--share-net`) conecta al listener del host.

## Evidencia de regresión

- `cargo test --test sandbox_real_e2e -- --ignored --nocapture` → 7/7 OK.
- `cargo test --lib sandbox` → **17 passed, 0 failed, 8 ignored** (incluye
  argv/estados simulados, `sandbox_crossplatform` y fail-closed
  `required_without_sandbox_is_an_error_not_a_fallback`).
- `cargo clippy --all-targets -- -D warnings` → OK.
- `cargo fmt --check` → OK.

## Límites honestos (por qué #17 sube 80→84 y no a 86+)

- Solo se ejecutó **Linux/bwrap**; Windows (Docker Desktop/AppContainer) y
  macOS (Seatbelt) no se ejecutaron en esta máquina (solo tests de abstracción
  y argv).
- `landlock` está presente en el kernel, pero el aislamiento L3 de
  `landlock.rs`/`landlock_guard` no se midió en esta batería.
- El sandbox es **opt-in** por defecto; los tests live siguen `#[ignore]` en
  `make check` (el gate por defecto no ejecuta bwrap).
- Tiempos dependen de la máquina; un solo host.

## Archivos

- `lai_rust/tests/sandbox_real_e2e.rs` (batería e2e real)
- `DOCS/PUNTAJES_PROGRAMACION_AUTONOMA.md` (fila #17 80→84 + historial)
- `DOCS/CAMBIOS_2026-12-18_REGLA26_MODELO_PEQUENO_INTELIGENTE.md` (Addendum 8)
