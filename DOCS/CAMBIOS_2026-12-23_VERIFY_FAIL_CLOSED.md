# Cambio 2026-12-23 — `auto --verify` fail-closed y parche del working tree

**Reglas:** 10, 15, 17, 22, 24. **Requisitos:** REQ-036 (verificación
multi-nivel), REQ-005 (revisión).
**Estado:** implementado y verificado con test unitario; **sin** e2e (se
declara).

## 1. Problema

La ruta fuerte `auto --verify` fallaba en abierto:

- el parche se generaba con `git diff --binary <base> HEAD`, que **ignora**
  cambios sin commitear (por ejemplo, ediciones de `bash`/`run_python`);
- un diff vacío solo imprimía `⚠ No changes to verify` y el proceso seguía con
  éxito;
- si no se detectaba framework de tests, si `verify-clean` no se podía lanzar
  o si `git diff` fallaba, también solo avisaba;
- sin `base_commit` solo avisaba.

Resultado: con `--verify` se podía terminar en éxito **sin ninguna verificación
independiente**.

## 2. Antes

```text
⚠ No changes to verify (empty diff)          → exit 0
⚠ Could not run verify-clean: …              → exit 0
⚠ no se detectó framework de tests           → exit 0
```

## 3. Decisión

- Generar el parche contra el **working tree** (`git diff --binary <base>`, sin
  `HEAD`), para incluir ediciones sin commitear.
- Extraer `verify_gate_error(diff_ok, diff_empty, edits_made,
  framework_detected)` y usarlo antes de ejecutar: devuelve rechazo si no se
  pudo generar el parche, si el diff está vacío **con ediciones**, o si no hay
  framework de tests.
- Cualquier fallo al escribir el parche, lanzar `verify-clean`, ejecutarlo o
  quedarse sin `base_commit` termina con `exit(1)` y `TaskEnd` de fallo.
- Un diff vacío **sin ediciones** no es fallo: no hay nada que verificar.

La firma del test es explícita: antes del cambio, `verify_gate_error(true, true,
1, true)` no existía y el código seguía con éxito; el test fija el rechazo.

## 4. Investigación externa (Regla 17)

- Saltzer & Schroeder (1975), *The Protection of Information in Computer
  Systems*: fail-safe defaults — la decisión por defecto es denegar; no poder
  verificar no equivale a verificar
  <https://web.mit.edu/saltzer/www/publications/protection/Basic.html>.
- SWE-bench, *The Harness*: el parche se aplica y luego se ejecutan los tests;
  una evaluación sin aplicar el parche no es evidencia
  <https://www.swebench.com/SWE-bench/reference/harness/>.
- Barr et al. (2015), *The Oracle Problem in Software Testing*, IEEE TSE
  41(5):507–525, DOI 10.1109/TSE.2014.2372785 — el veredicto depende del
  oráculo; omitir la verificación no produce evidencia.
- Git, *git-diff* (diff contra working tree sin `HEAD`):
  <https://git-scm.com/docs/git-diff>.

## 5. Después

- `lai_rust/src/commands.rs`: `verify_gate_error` + reescritura del bloque
  `--verify` (parche working tree, rechazos con `exit(1)` y telemetría).
- Test `verify_gate_is_fail_closed` (5 casos: diff fallido, diff vacío con
  ediciones, sin framework, camino correcto, no-op sin ediciones).
- `DOCS/REVISION_SEGURIDAD_ORACULO_2026-12-23.md`: C3 pasa a corregido.
- `DOCS/README.md`, `DOCS/AVANCES.md`, lección `L-2026-208`.

## 6. Verificación (salida real, 2026-12-23)

| Comando | Resultado |
|---|---|
| `cargo fmt --check` | OK |
| `cargo clippy --all-targets -- -D warnings` | OK, 0 warnings |
| `cargo test --lib verify_gate_is_fail_closed` | 1 passed |
| `make check` | EXIT 0 (Rust + Python + docs + metarreglas + autonomía + vulnerabilidades + progreso CUMPLE) |

## 7. Riesgos y límites

- Los archivos **untracked** no aparecen en `git diff`; si solo hay untracked y
  `edits_made > 0`, la puerta rechaza (fail-closed) en vez de verificarlos. Añadir
  `git add -N` o un manifiesto de untracked es el siguiente paso.
- No se ejecutó un `auto --verify` end-to-end en este cambio; el test cubre la
  función de decisión. Declarado como no verificado e2e.
- `protect_tests` sigue desactivado por defecto en `auto` simple (A1 abierto);
  este cambio endurece la ruta `--verify`, no la política de escritura.

## 8. Coste de reversión

Bajo. Revertir `commands.rs` y el test restaura el comportamiento anterior; sin
migraciones ni API. El coste de no revertir es un fail-open de la verificación.

## 9. Autoría y uso de IA

Assisted-by: DeepSeek V4.1 Flash (opencode)
Revisado-por: pendiente de revisión humana
