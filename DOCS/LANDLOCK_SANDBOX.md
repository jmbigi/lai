# Sandbox y Landlock

**Módulos:** `lai_rust/src/sandbox.rs`, `lai_rust/src/landlock.rs`,
`lai_rust/src/landlock_guard.rs`, `lai_rust/src/sandbox_crossplatform.rs`
**Vigente desde:** 2026-12-06

Este documento describe las capas de aislamiento que LAI ofrece al ejecutar
comandos y cómo se degradan cuando el sistema no las soporta.

---

## 1. Capas

| Capa | Mecanismo | Qué impide | Activación |
|---|---|---|---|
| L1 | `PolicyEngine` | Rutas fuera del workspace, rutas protegidas, manifiestos | Siempre en `auto` |
| L2 | Validación de parche | Cambios fuera de `allowed_paths`, tests protegidos | `write_scope.rs` |
| L3 | Landlock en el hijo | Escrituras fuera de las rutas permitidas, aunque el comando intente `../` o symlink | `LAI_LANDLOCK=1` |
| L3' | Bubblewrap | Namespaces, sin red por defecto, `/tmp` propio | `"sandbox": true` |
| L4 | `verify-clean` | Verificación en worktree limpio e independiente | `lai verify-clean` |

L1 y L2 viven en el proceso del agente. **No son confinamiento**: si el agente
puede lanzar `shell`, solo L3/L3' impiden escrituras arbitrarias.

---

## 2. Landlock (`landlock_guard.rs`)

Diseño:

- Se aplica en `pre_exec`, justo antes del `exec` del hijo; el proceso del
  agente nunca queda restringido.
- Solo se **gestionan** derechos de escritura: crear, borrar, renombrar,
  truncar. Leer y ejecutar no se restringen para no romper compiladores.
- Rutas permitidas: el workspace, el temporal y `LAI_LANDLOCK_EXTRA_WRITE`.
  Los archivos (p. ej. `/dev/null`) reciben solo derechos de archivo; si no, el
  kernel devuelve `EINVAL`.
- Si el kernel no soporta Landlock, `new()` devuelve `Ok(None)`.

### 2.1. Variables

| Variable | Efecto |
|---|---|
| `LAI_LANDLOCK=1` | Activa Landlock para `run_command`, `bash` y `run_python` sin bubblewrap |
| `LAI_REQUIRE_LANDLOCK=1` | Falla cerrado si el kernel no lo soporta (no ejecuta sin aislamiento) |
| `LAI_LANDLOCK_EXTRA_WRITE` | Rutas extra separadas por `:` (cachés de toolchain) |

### 2.2. Prueba adversarial

Con `LAI_LANDLOCK=1`, un comando que intenta escribir fuera del workspace
recibe `EPERM` del kernel. El test también comprueba que el proceso padre
**no** queda restringido y que un escape por symlink se deniega.

---

## 3. Bubblewrap (`sandbox.rs`)

`run_command` acepta `"sandbox": true`. El workspace se monta en
lectura/escritura, `/tmp` es temporal, no hay red salvo
`LAI_SANDBOX_ALLOW_NET=1`, y se aplica `--cap-drop ALL`.

- `LAI_REQUIRE_SANDBOX=1` o `lai --sandbox …`: el sandbox es obligatorio y
  falla cerrado si `bwrap` no está disponible.
- Por defecto sigue **desactivado** para no romper flujos existentes.

---

## 4. Interacción con `write_scope`

Si `shell` está habilitado y no hay L3 activo, `write_scope` se degrada a
`audit_only`: puede detectar escrituras fuera de ruta *después*, pero no
impedirlas. En ese caso el veredicto máximo es `SuccessWithDeclaredGaps`; nunca
`Success`.

---

## 5. Límites declarados

- Landlock restringe escrituras, **no** red ni visibilidad del sistema de
  archivos. No sustituye a bubblewrap.
- Un proceso con el mismo usuario y sin L3 puede leer archivos que el
  `PolicyEngine` considera protegidos; la protección de lectura es L1, no L3.
- Windows y macOS tienen stubs en `sandbox_crossplatform.rs`; no se declaran
  como aislamiento verificado.

---

## 6. Tests

- `landlock_guard`: escritura fuera del workspace denegada por el kernel,
  escape por symlink denegado, padre no restringido, `LAI_REQUIRE_LANDLOCK`
  falla cerrado.
- `sandbox`: *preflight* de `bwrap`, construcción de argumentos y
  comportamiento fail-closed.
- `tools`: `run_command`/`run_python` respetan `LAI_LANDLOCK` y el sandbox.

---

## 7. Referencias

- https://www.kernel.org/doc/html/latest/userspace-api/landlock.html
- https://github.com/containers/bubblewrap
- https://www.kernel.org/doc/html/latest/userspace-api/seccomp_filter.html
