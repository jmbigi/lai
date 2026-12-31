# Cambio 2026-12-23 — Oráculo: `run_python` y archivos borrados entran en la foto

**Reglas:** 10, 15, 17, 22, 24. **Requisitos:** REQ-005 (revisión), REQ-036
(verificación multi-nivel).
**Estado:** implementado y verificado con tests unitarios; **no** se reprodujo
un exploit end-to-end (se declara).

---

## 1. Problema (revisión de seguridad)

La puerta de integridad del oráculo en `auto` decide con `session_edited`. Esa
lista se llenaba con:

- herramientas de edición (`write_file`, `edit`, `replace_lines`, `apply_patch`);
- cambios de `bash`/`run_command` detectados por mtime.

Dos huecos:

1. **`run_python` no tomaba foto**: un agente podía reescribir
   `tests/test_app.py` o crear un `conftest.py` con `run_python` y esa edición
   no entraba en `session_edited`.
2. **Borrados invisibles**: `changed_source_files` solo compara mtimes de
   archivos **presentes**; borrar `tests/test_x.py` no aparecía como cambio y
   el suite quedaba verde por ausencia.

## 2. Antes

- `matches!(name_str, "bash" | "run_command")` para las fotos; `run_python`
  quedaba fuera.
- `changed_source_files` no incluía rutas eliminadas.
- Tests: ninguno cubría `run_python` ni borrados.

## 3. Decisión

- Añadir `tool_can_edit_files(name)` (`bash`, `run_command`, `run_python`) y
  usarlo para las dos fotos (fuentes y archivos genéricos).
- Añadir `removed_files(before)`: rutas de la foto anterior que ya no existen.
  Se registran en `session_edited` junto con las modificadas y cuentan como
  edición (`edits_made`), sin pasarlas a `validate_syntax` (el archivo ya no
  existe).
- En la foto genérica, un borrado también cuenta como cambio aunque no sea
  fuente.

## 4. Investigación externa (Regla 17)

- Barr, Harman, McMinn, Shahbaz & Yoo (2015), *The Oracle Problem in Software
  Testing: A Survey*, IEEE TSE 41(5):507–525,
  DOI 10.1109/TSE.2014.2372785 — el oráculo es el mecanismo que decide si el
  comportamiento es correcto; si el agente puede alterarlo, el veredicto deja
  de ser evidencia.
- SWE-bench, *The Harness*: el parche del modelo se aplica y después se
  ejecutan los tests; el protocolo oficial **resetea/aplica el test patch**
  para que el agente no pueda ganar editando tests
  <https://www.swebench.com/SWE-bench/reference/harness/>.
- SWE-bench issues #538 y #600: un parche puede crear un archivo con la misma
  ruta que el `test_patch` posterior y producir un falso positivo; de ahí que
  haya que vigilar **adiciones y borrados**, no solo modificaciones
  <https://github.com/SWE-bench/SWE-bench/issues/538>,
  <https://github.com/SWE-bench/SWE-bench/issues/600>.
- Saltzer & Schroeder (1975), *The Protection of Information in Computer
  Systems*: «fail-safe defaults» — la decisión por defecto debe ser denegar,
  no permitir; si no se puede probar que el oráculo está intacto, no se acepta
  <https://web.mit.edu/saltzer/www/publications/protection/Basic.html>.

## 5. Después

Archivos modificados:

- `lai_rust/src/commands.rs`: `tool_can_edit_files`, `removed_files`, registro
  de borrados en `session_edited`, conteo de ediciones, fotos para
  `run_python`.
- `lai_rust/src/commands.rs` (tests): `run_python_is_a_snapshot_tool` y
  `removed_files_include_deleted_test_oracle`.
- `DOCS/REVISION_SEGURIDAD_ORACULO_2026-12-23.md`: estado de C2/A4 actualizado
  a parcial (entrada corregida; falta verificación desde estado real).
- `DOCS/README.md`, `DOCS/AVANCES.md`, lección `L-2026-207`.

## 6. Verificación (salida real, 2026-12-23)

| Comando | Resultado |
|---|---|
| `cargo fmt` | OK |
| `cargo test --lib run_python_is_a_snapshot_tool` | 1 passed |
| `cargo test --lib removed_files_include_deleted_test_oracle` | 1 passed |
| `make check` | EXIT 0 (Rust + Python + docs + metarreglas + autonomía + vulnerabilidades + progreso CUMPLE) |

## 7. Riesgos y límites

- **C3/A1 siguen abiertos:** en `--verify`, el parche se calcula con
  `git diff <base> HEAD`; ediciones no commiteadas (incluido `run_python`) no
  entran, y un diff vacío solo avisa. Este cambio mejora la **entrada** del
  gate simple, no la ruta fuerte.
- La lista de oráculos sigue siendo una heurística (`write_scope`); la
  alternativa robusta es comparar el estado real contra un manifiesto base
  (siguiente paso).
- No se ejecutó un `auto` real con un test borrado por `run_python`: los tests
  cubren los helpers que alimentan la decisión. Declarado como no verificado
  end-to-end.

## 8. Coste de reversión

Bajo. Revertir `commands.rs` y los tests restaura el comportamiento anterior;
sin migraciones ni API. El coste de no revertir es un fail-open del oráculo.

## 9. Autoría y uso de IA

Assisted-by: DeepSeek V4.1 Flash (opencode)
Revisado-por: pendiente de revisión humana
