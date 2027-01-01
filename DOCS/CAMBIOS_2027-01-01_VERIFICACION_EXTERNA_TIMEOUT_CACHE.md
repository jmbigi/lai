# Cambio 2027-01-01 — Verificación externa: timeout real, router SMT y caché local conservadora

- **Reglas**: 0 (local, sin nube), 10 (antes/después), 14 (disciplina de
  tokens/contexto), 16/22 (mejora con evidencia), 17 (fuentes), 24 (fidelidad),
  25 (alcance de fuentes), 38 (anti-regresión).
- **Fecha**: 2027-01-01
- **Rama**: `windows`
- **Origen de la idea (reimplementación limpia, sin copiar código)**: DeepPilot
  (`verification/solver_router.py` y `verification/cache.py`; licencia
  propietaria). Se adoptó únicamente el principio de diseño: cadena de solvers
  con fallback y caché de verificación ligada a la identidad del probador; todo
  el código Rust es nuevo.

## Problema

Al revisar `lai_rust/src/external_verifiers.rs` antes de este cambio:

1. Los seis adaptadores (`DafnyVerifier`, `TlaPlusVerifier`, `CrownVerifier`,
   `MarabouVerifier`, `EranVerifier`, `SmtVerifier`) recibían
   `timeout_secs` pero lo ignoraban (`_timeout_secs`) y ejecutaban
   `Command::output()` sin límite de tiempo: un probador colgado podía bloquear
   el proceso indefinidamente.
2. No había router de solvers: un `unknown`/timeout de Z3 sobre SMT-LIB no
   intentaba CVC5.
3. No existía caché de verificación: los mismos artefactos se re-verificaban
   una y otra vez.
4. `run_external_verification` mapeaba el veredicto con `to_verdict(true)`
   ignorando el parámetro `required` recibido.

## Antes → Después

| Aspecto | Antes | Después |
|---|---|---|
| Timeout de adaptadores | `Command::output()` sin timeout; `timeout_secs` sin usar | `run_bounded_command`: pipes en hilos, sondeo `try_wait` cada 20 ms, muerte del árbol de procesos al expirar, `ExternalVerifierError::Timeout(secs)` |
| Sondeos de disponibilidad/versión | podían colgarse | acotados a 3 s |
| SMT-LIB (`z3`/`cvc5`) | un solo binario | ruta `z3 ↔ cvc5` con timeout escalonado (`base * (intento+1)`, tope 600 s) |
| Fallback | inexistente | solo tras ejecutar el candidato principal y obtener `Unknown` o timeout; error de sintaxis/entrada inválida corta la cadena; el principal ausente falla cerrado |
| Caché | inexistente | SQLite local `~/.lai/verification_cache.sqlite` (override/disable con `LAI_VERIFICATION_CACHE`) |
| `required` | ignorado (siempre `true`) | se propaga a `to_verdict(required)` |

## Cambios por archivo

1. **`lai_rust/src/external_verifiers.rs`**
   - Ejecución acotada real (`run_bounded_command`, `kill_command_tree`,
     `map_bounded_error`) usada por los seis adaptadores y por los sondeos.
   - Router `solver_route()` / `attempt_timeout_secs()` y ejecución
     `run_external_verification_with_cache()`.
   - `ExternalVerificationResult.cached` (`#[serde(default)]`) para declarar
     honestamente un acierto de caché (`duration_ms = 0`).
   - Identidad de verificador (`verifier_identity`), argumentos semánticos
     (`cache_arguments`), artefactos (jar de TLA+) y dependencias:
     - Dafny: `include "..."` recursivos, con detección de ciclos y marcador
       `missing` para archivos ausentes.
     - SMT-LIB con `(include "...")`: **no se cachea** (la directiva no es
       estándar y su resolución de rutas depende del solver/versión); el SMT sin
       includes sí se cachea.
     - TLC: `.cfg` compañero (o su ausencia) y todos los `.tla` hermanos del
       directorio de trabajo (conservador).
   - `cache_enabled() = false` para Crown, Marabou y ERAN porque sus
     dependencias externas (redes ONNX, configs) no se capturan en la clave.
   - `run_external_verification()` mantiene su firma pública; abre la caché
     local, ejecuta el router y respeta `required`.
   - Tests permanentes nuevos en `external_verifiers::tests` (ver Evidencia).

2. **`lai_rust/src/verification_cache.rs`** (nuevo módulo)
   - SQLite local con `rusqlite` (bundled), sin red ni servicios externos
     (Regla 0). Timeout de bloqueo 2 s.
   - Clave SHA-256 (`build_verification_cache_key`) con:
     versión del esquema (`VERIFICATION_CACHE_VERSION = 1`), ruta ordenada de
     candidatos, verificador efectivo, identidad del ejecutable/versión/
     artefactos, argumentos ordenados, fuente normalizada y dependencias
     etiquetadas ordenadas.
   - Normalización mínima: quita BOM UTF-8 inicial y unifica `CRLF`/`CR` a
     `LF`. **No** elimina comentarios ni espacios (podrían tener semántica).
   - Solo acepta veredictos concluyentes `Safe`/`Unsafe`; `Unknown` y
     `Timeout` nunca se guardan ni se devuelven desde la caché.
   - `lookup` valida versión de esquema, verificador, veredicto almacenado y
     JSON; una fila corrupta o incoherente se ignora. Si la caché no se puede
     abrir o fallar, la verificación continúa sin caché.

3. **`lai_rust/src/lib.rs`**: declara `pub mod verification_cache;`.

4. **`AGENTS.md`** y **`DOCS/README.md`**: documentan el módulo nuevo y este
   cambio (requisito de `scripts/check_docs_index.py`).

## Límites de sonidez y alcance

- La caché es **local, conservadora y de mejor esfuerzo**: si el entorno del
  probador cambia de forma no capturada (por ejemplo, opciones inyectadas por
  variables de entorno del solver), la clave no lo detecta. La identidad usa
  ruta/tamaño/mtime del binario y hash de la salida de `--version`, no un hash
  completo del binario (coste). Los verificadores neuronales quedan fuera de la
  caché por esta razón.
- No se cachean `Unknown`/`Timeout` para evitar convertir una falta de prueba
  en un resultado concluyente.
- La cadena de fallback SMT solo aplica a `.smt2`/`.smt`; un error de
  parseo/sintaxis de la entrada no se escala a otro solver.
- El verificador pedido explícitamente debe estar disponible; si falta, se
  devuelve error (fail-closed) en lugar de responder con otro solver.
- No se modificó el tablero de puntajes (Reglas 21/32): no hay campaña medida
  que justifique cambiar notas.

## Evidencia local (2027-01-01, Windows)

Comandos ejecutados en `lai_rust/`:

| Comando | Resultado real |
|---|---|
| `cargo test --lib external_verifiers` | `26 passed, 857 filtered out` |
| `cargo test --lib verification_cache` | `10 passed, 873 filtered out` |
| `cargo clippy --lib -- -D warnings` | `No issues found` |
| `cargo check --all-targets` | OK, 0 errores y 0 avisos |
| `cargo fmt --check` | sin diferencias tras `cargo fmt` |
| `python scripts/check_docs_index.py` | `RESULTADO: OK`: 558 documentos indexados, 73 módulos mencionados, 613 documentos sin enlaces rotos |

La compilación es local (`cargo`, `rusqlite` bundled) y no usa red ni claves
(Regla 0). Los tests de timeout usan un proceso dormido real (5–10 s) y
verifican que el corte ocurre en menos de 5 s con `timeout_secs = 1` o 250 ms.
La batería de integración `formal_verifier_battery` no pudo enlazarse en esta
pasada porque `target/debug/lai.exe` estaba en uso por otro proceso concurrente
(`Acceso denegado`); los tests unitarios de los módulos tocados sí se
ejecutaron y pasaron. No se ejecutó una campaña de medición de capacidad ni se
cambió el tablero (Reglas 12/21/22/32).

## Fuentes (Reglas 17 y 25)

- **Origen de la idea (limpia, sin copia)**: DeepPilot local
  `deeppilot/verification/solver_router.py` y
  `deeppilot/verification/cache.py`; `README.md`/`LICENSE` declaran licencia
  propietaria. Solo se tomó el concepto de router y caché con identidad de
  probador.
- **Documentación primaria**:
  - Z3 SMT-LIB: <https://microsoft.github.io/z3guide/> y guía Z3.
  - CVC5: <https://cvc5.github.io/docs/latest/>.
  - Dafny Reference Manual (directiva `include` y CLI `verify`):
    <https://dafny.org/dafny/DafnyRef/>.
  - TLA+ / TLC: <https://lamport.azurewebsites.net/tla/book.html> y
    <https://github.com/tlaplus/tlaplus>.
  - SQLite: <https://www.sqlite.org/lang_replace.html> y
    <https://www.sqlite.org/atomiccommit.html>.
- **Fuentes locales del proyecto**: `lai_rust/src/external_verifiers.rs`,
  `lai_rust/src/contracts.rs` (`to_verdict`), `lai_rust/src/cache.rs` (patrón
  de caché local existente), `lai_rust/tests/formal_verifier_battery.rs`.
- **Regla 25**: este cambio no hace afirmaciones empíricas comparativas entre
  regiones; las fuentes citadas son documentación técnica primaria de
  herramientas y mediciones locales propias del host Windows. No se presentan
  cifras externas como resultados de LAI.

## Reversibilidad

Cambio aditivo y local. Rollback = revert del commit y, opcionalmente, borrar
`~/.lai/verification_cache.sqlite` o definir `LAI_VERIFICATION_CACHE=off`. No
se modifican presupuestos, red, ni el comportamiento sin caché (si la caché se
desactiva, el router y los timeouts siguen activos).

## Relación con Regla 38 (anti-regresión)

Los tests nuevos quedan permanentes en `cargo test --lib`:

- `bounded_command_enforces_wall_timeout` y
  `adapters_enforce_real_timeout_and_do_not_cache_timeout` detectan la vuelta a
  ejecuciones sin timeout (el código anterior usaba `Command::output()` sin
  leer `timeout_secs`; el test exige `Timeout` en menos de 4 s con un comando
  de 5 s).
- `missing_primary_is_fail_closed_without_solver_fallback` protege el
  fail-closed del verificador pedido.
- `cache_reuses_conclusive_result_and_invalidates_on_source_change`,
  `router_falls_back_to_second_smt_solver_on_unknown`,
  `router_stops_on_smt_input_error_instead_of_falling_back` y los tests de
  `verification_cache` protegen caché/router.
- `run_external_verification_honors_required_flag` protege el mapeo de
  `required` (`Blocked` vs `Failed`).

La versión anterior no se ejecutó en un checkout separado; la evidencia de
falla-antes es la inspección del código de `HEAD` (`git show
HEAD:lai_rust/src/external_verifiers.rs`): los adaptadores ignoraban
`timeout_secs` y usaban `.output()`, por lo que el caso de 1 s habría tardado
~5 s y no habría devuelto `Timeout`.
