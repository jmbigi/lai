# Cambios 2026-12-06 — Fase 3: integridad del oráculo y autoridad

**Regla 10** — registro antes/después de la fase de verificación independiente.

## Antes

- El verificador comprobaba el SHA-256 del parche y dejaba el repositorio
  original intacto, pero no comparaba el **contenido** de los tests/oráculos.
  Un parche podía modificar `tests/` y el verificador seguía ejecutando el
  oráculo alterado.
- La aceptación era un mensaje informativo: ningún componente comprobaba
  formalmente hash, commit base, política, perfil, estado, violaciones y
  manifiesto.
- No había firma criptográfica del artefacto; solo hashes.

## Después

- **`test_manifest.rs`**: captura SHA-256 de tests, lockfiles y scripts del
  evaluador en el commit base y lo compara con el árbol parchado. Un test
  modificado/eliminado es violación y fuerza `Failed`; un test añadido se
  declara como cambio y la política decide si lo permite.
- **`acceptance.rs`**: puerta de aceptación que consume el `VerificationResult`
  y comprueba hash del parche, commit base, versión de política, perfil,
  `patch_applied`, repositorio original intacto, compilación, tests,
  violaciones y manifiesto. No acepta `Inconclusive` ni cambios de oráculo por
  defecto.
- **`verify_signing.rs`**: firma Ed25519 opcional del artefacto con `ring`.
  La clave privada se lee de `LAI_VERIFIER_SIGNING_KEY`; nunca se genera una
  clave nueva por ejecución. La firma prueba integridad/procedencia, no
  corrección.
- **`lai verify-clean`** aplica la puerta de aceptación al final y sale con
  código distinto de cero si rechaza. Si `LAI_REQUIRE_SIGNATURE=1`, exige una
  firma válida.
- Referencias técnicas consultadas: documentación del kernel de Landlock y
  seccomp, README de bubblewrap, métricas de Ollama, aviso de OpenAI sobre
  SWE-bench Verified y el artículo *On Randomness in Agentic Evals*
  (arXiv:2602.07150).

## Verificación

| Comando | Resultado |
|---|---|
| `cargo fmt --check` | OK |
| `cargo clippy --all-targets -- -D warnings` | OK |
| `cargo test` | 468 lib + integración/doc-tests, 0 failed, 21 ignored |
| `pytest swebench/test_bestof_metrics.py` | 17 passed |
| `python3 scripts/check_metarules.py` | OK (103) |
| `lai verify-clean` (repo temporal) | parche aplicado, repo intacto, aceptación OK |

## Límites declarados

- La firma Ed25519 usa una clave local; la custodia fuera del alcance del
  worker depende de permisos del sistema y de `LAI_VERIFIER_SIGNING_KEY`.
- La aceptación se ejecuta en el CLI `verify-clean`; integrarla en
  `plan execute` como paso obligatorio es el siguiente cambio.
- El presupuesto de CPU-seconds y la campaña E0–E8 no se ejecutaron.
- No se afirma mejora de capacidad SWE.

Assisted-by: DeepSeek V4.1 Flash (opencode)
Revisado-por: pendiente de revisión humana
