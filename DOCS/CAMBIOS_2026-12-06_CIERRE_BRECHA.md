# Cambios 2026-12-06 — Cierre de las brechas del plan 2.0

**Regla 10** — registro antes/después de las mejoras que cerraban los huecos
señalados en el análisis del plan.

## Antes

- **L3 ausente.** `landlock.rs` existía pero no se conectaba a la ejecución:
  `run_command`/`bash`/`run_python` sin sandbox podían escribir cualquier
  archivo del sistema. El criterio «Bloqueo real» del plan no se cumplía.
- **Concurrencia no probada.** El presupuesto durable tenía un test con dos
  conexiones *secuenciales*, no con procesos simultáneos.
- **Verificador sin aislamiento.** `verify-clean` ejecutaba los comandos en el
  host; un parche podía modificar el entorno de verificación.
- **Contexto en caracteres.** `MAX_TOOL_OUTPUT_CHARS=6000` y
  `MAX_PROJECT_CONTEXT_CHARS=8000` eran fijos, sin relación con la ventana.
- **Sin `Best@k`/`pass^k`.** `compare.py` solo tenía McNemar e IC; no se podía
  distinguir el oráculo del selector, que es lo que decide si Best-of-N sirve.
- **Estancamiento desconectado.** `stagnation.rs` existía pero `auto` no lo usaba.

## Después

- **`landlock_guard.rs`** — Landlock L3 aplicado en el hijo vía `pre_exec`:
  - Solo gestiona derechos de escritura (crear/borrar/renombrar/truncar); leer
    y ejecutar no se restringen para no romper compiladores.
  - Permite el workspace, el temporal y `LAI_LANDLOCK_EXTRA_WRITE`; los archivos
    (p. ej. `/dev/null`) reciben solo derechos de archivo (si no, EINVAL).
  - Activación `LAI_LANDLOCK=1`; `LAI_REQUIRE_LANDLOCK=1` falla cerrado.
  - Tests adversariales: escritura fuera del workspace denegada por el kernel,
    escape por symlink denegado, y el proceso padre **no** queda restringido.
  - Cableado a `run_command`, `bash` y `run_python` cuando no hay bubblewrap.
- **Presupuesto: concurrencia real.** Nuevo test que lanza 4 procesos y
  comprueba que como mucho uno reserva 600 sobre 1000.
- **`verify-clean` con aislamiento.** `require_isolation`/`LAI_VERIFY_SANDBOX=1`
  ejecuta los comandos en bubblewrap; el artefacto incluye `isolated`, y sin el
  aislamiento exigido el estado es `Inconclusive`, nunca `Success`.
- **`token_budget.rs`** — presupuesto por tokens
  (`C − sistema − tools − respuesta − margen`), instalado en `auto` desde la
  ventana real; los topes de salida de herramientas y de contexto de proyecto
  se derivan de él (con topes absolutos como red de seguridad).
- **`swebench/bestof_metrics.py`** — `pass@k`, `best@k`, `pass^k` y la brecha de
  selección, con 17 tests de valores calculados a mano.
- **Firma Ed25519 + puerta de aceptación.** `verify-clean --output` escribe un
  sidecar `<salida>.sig.json` si el operador define `LAI_VERIFIER_SIGNING_KEY`
  (sin clave se declara «sin firmar», no se genera una nueva). `acceptance.rs`
  aplica la política G.1: hash del parche, commit base, política, perfil,
  manifiesto de tests y, con `LAI_REQUIRE_SIGNATURE=1`, firma válida.
- **Estancamiento conectado a `auto`.** Cuando los tests fallan, se calcula la
  huella del fallo y el hash del lote de tool calls; mismo fallo + mismo parche
  detiene la rama, y un fallo repetido sin progreso también.

## Verificación

| Comando | Resultado |
|---|---|
| `cargo fmt --check` | OK |
| `cargo clippy --all-targets -- -D warnings` | OK |
| `cargo test` | **511 passed, 21 ignored, 0 failed** |
| `pytest swebench/test_bestof_metrics.py` | 17 passed |
| `lai verify-clean` con `LAI_VERIFY_SANDBOX=1` | `isolated: true`, `status: success` |
| `lai verify-clean --output` | artefacto + puerta de aceptación «ACEPTADO» |
| Escritura fuera del workspace con `LAI_LANDLOCK=1` | denegada por el kernel |

## Límites declarados

- Landlock restringe **escrituras**, no red ni visibilidad del sistema de
  archivos; no sustituye a bubblewrap.
- El presupuesto durable sigue siendo opt-in y por sesión; no hay límite
  agregado por workspace.
- No se ejecutó ninguna campaña SWE (E0–E8): no se afirma mejora de capacidad.

Assisted-by: DeepSeek V4.1 Flash (opencode)
Revisado-por: pendiente de revisión humana
