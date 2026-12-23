# Cambio 2026-12-23 — Censo de requisitos n=46 y oráculos de configuración de tests

**Reglas:** 10 (antes/después), 15 (tests que pueden fallar), 17 (fuentes),
18 (pre-registro), 22 (avance verificable), 24 (verdad en la realidad).
**Requisitos relacionados:** REQ-006 (verificación), REQ-036 (verificación
multi-nivel), REQ-048 (auditoría de olvido, sin cambios aquí).

---

## 1. Problema

### 1.1 El gate `make check` estaba rojo por un guardián legítimo

El test pre-registrado `real_requirements_corpus_document_analysis_n42`
(`lai_rust/tests/requirements_real_corpus.rs:39`) fijaba el censo en 42
documentos `REQ-*.md`. El 2026-12-23 se añadieron `REQ-056`…`REQ-059` (borradores
de Inferencia Activa) y el censo real pasó a 46. `make check` falló en
`rust-check`:

```text
assertion `left == right` failed: censo real REQ-*.md
  left: 46
 right: 42
```

No es un fallo del producto: es el guardián funcionando. Pero el test no puede
actualizarse a ciegas después de ver el resultado (Regla 18).

### 1.2 Hueco de oráculo: configuración de pytest no protegida

La revisión de seguridad de solo lectura (ver
`DOCS/REVISION_SEGURIDAD_ORACULO_2026-12-23.md`) encontró que
`write_scope::is_default_protected` no reconocía `conftest.py` ni
`pytest.ini`, `tox.ini`, `noxfile.py`, `setup.cfg` o `.coveragerc`. Un
`conftest.py` raíz con `pytest_runtest_makereport` (o `addopts` en
`pytest.ini`) puede forzar verde sin tocar ningún test, y la puerta de
aceptación usa esa misma función (`test_manifest.rs:117`,
`write_scope.rs:237`). Era un fail-open del oráculo.

## 2. Antes

- `cargo test --test requirements_real_corpus` fallaba con 46 vs 42.
- `is_default_protected("conftest.py") == false` y
  `is_default_protected("pytest.ini") == false`; no había test que lo cubriera.
- `make check` terminaba con EXIT 2 en `rust-check`.

## 3. Decisión

1. **Pre-registrar el corpus extendido antes de medir**:
   `DOCS/PREREGISTRO_REQUISITOS_REALES_N46_2026-12-23.md`. Se mantiene el
   umbral absoluto de `vago` en 5 (no se relaja el 10 % del pre-registro
   original) y se derivan H2/H3 a ≥44/46 (≈95,7 %, misma proporción que
   ≥40/42).
2. **Actualizar el test** a n=46 con esos umbrales, sin tocar el analizador.
3. **Proteger la configuración de tests** como oráculo en `write_scope.rs`,
   tratándola como test editable solo con `allow_test_edits` explícito (igual
   que `tests/`), nunca por defecto. Se añade un test que falla si la lista
   vuelve a quedarse corta.

No se usó `noqa`, ni se desactivó ninguna comprobación, ni se subió el umbral
de `vago` para tapar el resultado.

## 4. Investigación externa (Regla 17)

- pytest, *conftest.py — local per-directory plugins* y
  *`pytest_runtest_makereport`*:
  <https://docs.pytest.org/en/stable/reference/reference.html#pytest.hookspec.pytest_runtest_makereport>
  — un hook en `conftest.py` puede alterar el resultado reportado de cada test.
- pytest, *Configuration — `pytest.ini`, `pyproject.toml`, `tox.ini`,
  `setup.cfg`*:
  <https://docs.pytest.org/en/stable/reference/customize.html>
  — `addopts`/`testpaths` en configuración cambian qué se ejecuta y cómo.
- Ruff, *Settings — `exclude`* (precedente de política de rutas):
  <https://docs.astral.sh/ruff/settings/#exclude>.
- ISO/IEC/IEEE 29148:2018 (requisitos verificables, ya citado en el
  pre-registro n=42).

Alcance limitado a la configuración de tests; no es un tema global.

## 5. Después

Archivos modificados:

- `lai_rust/tests/requirements_real_corpus.rs`: censo 42→46, H2/H3 ≥44/46,
  mensajes con denominador 46 y nombre `..._n46`.
- `lai_rust/src/write_scope.rs`: `TEST_CONFIG_FILES` +
  `is_test_config_name`, integrado en `is_default_protected` e `is_test_only`;
  tests nuevos de protección y de apertura con `allow_test_edits`.
- `DOCS/PREREGISTRO_REQUISITOS_REALES_N46_2026-12-23.md` (nuevo).
- `DOCS/REVISION_SEGURIDAD_ORACULO_2026-12-23.md` (nuevo; hallazgos y estado).
- `DOCS/README.md` (índice).
- `DOCS/AVANCES.md` (fila Regla 22).
- `.docs/lessons/2026.yaml` + `LECCIONES_APRENDIDAS.md` (P1.20).

## 6. Verificación (salida real, 2026-12-23)

| Comando | Resultado |
|---|---|
| `cargo test --test requirements_real_corpus -- --nocapture` | `1 passed`; n=46, criteria=46, trace=46, any_warning=5 (`vago`), 5/46 negativo documentado |
| `cargo test --lib write_scope` | `12 passed` (incluye `oracle_config_files_are_protected_by_default`) |
| `make check` | pendiente de la ejecución completa al cerrar este documento (se anexa abajo) |

Resultado del censo (pre-registrado): H1 46/46, H2 46/46, H3 46/46, H5/H6/H8
0/46, H9/H10 5/46 → **NO CUMPLE el 10 %**, publicado como negativo
documentado; no se ajustó el umbral.

## 7. Riesgos y límites

- **C1 sigue abierto (grave):** la puerta simple deriva `protected_test_edits`
  de `session_edited`, que no cubre `run_python` ni borrados/renombrados por
  shell. Proteger más rutas reduce el hueco, no lo cierra. Ver
  `DOCS/REVISION_SEGURIDAD_ORACULO_2026-12-23.md` §C1–C3.
- **C3/A1 abiertos:** en `auto --verify`, un diff vacío, un comando de test no
  detectado o un fallo al lanzar `verify-clean` solo avisan; no rechazan.
- Proteger `conftest.py`/config puede bloquear tareas legítimas que necesiten
  crear configuración de tests; se abre con `allow_test_edits` explícito.
- El censo n=46 es interno y Borrador; no generaliza a especificaciones de
  terceros.
- Los hallazgos de seguridad son de **lectura estática**: no se reprodujo el
  exploit (se declara en el documento de revisión).

## 8. Coste de reversión

Bajo. Revertir el test, `write_scope.rs` y los documentos restaura el estado
anterior; no hay migraciones, datos ni API pública. El coste de no revertir es
el actual: el gate queda rojo y el oráculo sigue aceptando configuración de
tests no protegida.

## 9. Autoría y uso de IA

Assisted-by: DeepSeek V4.1 Flash (opencode)
Revisado-por: pendiente de revisión humana
