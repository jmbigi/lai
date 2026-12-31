# Revisión de seguridad — puerta de aceptación e integridad de oráculo (2026-12-23)

**Reglas:** 0, 10, 15, 17, 22, 24. **Alcance:** `acceptance.rs`,
`commands.rs` (flujo `auto`), `test_manifest.rs`, `write_scope.rs`,
`verify_clean.rs` y `scripts/check_docs_stats.py`.
**Modo:** revisión de solo lectura; **no** se reprodujeron exploits. Los
hallazgos son estáticos y se declaran como tales (P0.1/P0.2). No se leyeron
secretos ni se modificó código durante la revisión.

## Resumen

La puerta fuerte (`decide`) valida estado, hashes, commit base, política,
compilación, tests, firma Ed25519 y manifiesto. La ruta simple de `auto` y la
ruta `--verify` tienen huecos que pueden aceptar un verde manipulado. Estado de
cada hallazgo:

| ID | Severidad | Hallazgo | Estado 2026-12-23 |
|---|---|---|---|
| C1 | Crítica | `conftest.py`, `pytest.ini`, `tox.ini`, `noxfile.py`, `setup.cfg`, `.coveragerc` no eran oráculo protegido; permiten forzar verde | **Corregido** en `write_scope.rs` + test que falla sin la lista |
| C2 | Crítica | `run_python`, borrados y renombrados por shell no entran en `session_edited`; la puerta simple no los ve | **Parcial (2026-12-23)**: `run_python` toma foto y los borrados se registran; falta derivar del estado real/manifiesto y cubrir renombrados e2e |
| C3 | Crítica | `auto --verify` falla en abierto: diff vacío, comando no detectado o fallo al lanzar `verify-clean` solo avisan | **Corregido (2026-12-23)**: parche contra working tree y rechazo (`exit 1`) si no se puede verificar; test `verify_gate_is_fail_closed`; falta e2e |
| A1 | Alta | `protect_tests=false` por defecto en `auto` simple; la única barrera es la puerta con C1/C2 | **Abierto** |
| A2 | Alta | Dos definiciones divergentes de “test protegido”: `policy.rs::is_test_path` vs `write_scope::is_default_protected` | **Parcial** (se amplió la lista débil; falta unificar) |
| A3 | Alta | `oracle_integrity_ok=None` se acepta; si la verificación fuerte se salta, no queda barrera | **Abierto** |
| A4 | Alta | Borrado de un test protegido no se detecta en la ruta simple (solo archivos presentes) | **Parcial (2026-12-23)**: `removed_files` registra el borrado en `session_edited`; falta prueba e2e de `auto` |
| M1 | Media | `oracle_integrity_ok=None` no distingue “sin framework” de “diferido a verify-clean” | **Abierto** |
| M2 | Media | “Final tests passed!” no actualiza `last_tests_passed`, que es lo que decide | **Abierto** |
| M3 | Media | Memoria episódica registra éxito antes de `verify-clean` | **Abierto** |
| M4 | Media | `check_docs_stats.py` ejecuta `LAI_BIN` arbitrario y `cargo run` (P0.8 en CI no confiable) | **Abierto** |
| M5 | Media | “No se pudo medir” no devuelve el exit 2 documentado | **Abierto** |
| M6 | Media | `acceptance.rs`/`test_manifest.rs` no citan un REQ de la puerta de oráculo | **Abierto** |
| L1 | Baja | `make docs-check` aislado puede medir un binario obsoleto | **Abierto** |
| L2 | Baja | `verify-clean` con `allow_new_tests=true` permite añadir oráculos | **Abierto** |

## Evidencia y límites

- Rutas citadas: `commands.rs:4281-4306` (cálculo de la señal),
  `commands.rs:3433-3441` (`edited_file_paths`), `commands.rs:3542-3554` y
  `3887-3893` (snapshots solo `bash`/`run_command`), `acceptance.rs:277-284`
  (solo `Some(false)` bloquea), `verify_clean.rs:355-406`,
  `test_manifest.rs:117-151`, `policy.rs:688-710`.
- La corrección C1 añade `TEST_CONFIG_FILES` a `write_scope.rs` y tests en
  `write_scope::tests` (12/12). Un `conftest.py` raíz sigue siendo **editable**
  con `allow_test_edits` explícito, igual que `tests/`.
- **No verificado en ejecución:** no se creó un `conftest.py` malicioso ni se
  ejecutó `auto` para reproducir C2/C3/A4; hacerlo requiere un cambio de código
  con tests de integración y un entorno controlado (REQ-005/REQ-036).

## Prioridad de corrección

1. **C2/C3/A4:** derivar la señal del estado real del repo (manifiesto base vs
   actual, incluyendo `Added`/`Removed` y `run_python`), y hacer que cualquier
   imposibilidad de verificar en `--verify` sea rechazo (`exit != 0`).
2. **A1/A3:** activar `protect_tests` en `auto` simple y distinguir
   “sin framework” de “diferido”; no aceptar `None` si la puerta fuerte no se
   ejecutó.
3. **A2:** una única fuente de verdad para “oráculo protegido”, con test de
   paridad entre `policy.rs` y `write_scope.rs`.
4. **M2/M3:** mover el registro de éxito tras todas las puertas; actualizar
   `last_tests_passed` en la verificación final.
5. **M4/M5/L1:** validar `LAI_BIN`, exit 2 en “no medible”, y detectar binario
   obsoleto en `docs-check`.

Cada corrección debe traer un test que **falle hoy** y pase después (Regla 15),
con documento de cambio (Regla 10) y sin afirmar reproducción dinámica mientras
no se ejecute.

## Fuentes

- pytest, hooks y configuración (`conftest.py`, `pytest.ini`, `addopts`):
  <https://docs.pytest.org/en/stable/reference/reference.html> y
  <https://docs.pytest.org/en/stable/reference/customize.html>.
- `DOCS/REGLAS_METAPROYECTOS.md` P0.1/P0.8/P0.13 y Regla 24.
- `CHECKLIST_ENTREGA.md` §5 y §9.

Assisted-by: DeepSeek V4.1 Flash (opencode)
Revisado-por: pendiente de revisión humana
