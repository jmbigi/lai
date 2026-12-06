# Cambios 2026-12-06 — Quick wins de documentación y configuración

**Regla 10** — registro antes/después de los *quick wins* del cierre de
pendientes.

## Antes

- Faltaban los cinco documentos de infraestructura declarados en
  `DOCS/ESTADO_2026-12-06.md` §4.4.
- `DOCS/ESTADO_2026-12-06.md` atribuía `SpeculativeDecoder` al crate Rust; el
  código está en `gateway-go/main.go`.
- `HybridRagBudget` fijaba `dim=256` y `num_hashes=4`; no había forma de
  ajustarlos.
- `RaplMonitor` solo leía `/sys/class/powercap` y no permitía filtrar dominios,
  lo que impedía probarlo sin hardware RAPL.
- `gateway-go` construía las URLs del borrador con
  `fmt.Sprintf("http://localhost:808%d/...", 8081+i)`, que produce
  `localhost:8088081`; no había forma de apuntar a un servidor de pruebas.
- `gateway-go/config.yaml` no tenía sección `speculative`.

## Después

- Nuevos documentos, derivados del código real:
  `DOCS/HYBRID_RAG.md`, `DOCS/SPECULATIVE_DECODING.md`,
  `DOCS/RAPL_MONITORING.md`, `DOCS/TREE_SITTER_REPOMAP.md`,
  `DOCS/LANDLOCK_SANDBOX.md`.
- `ESTADO_2026-12-06.md` corrige la atribución de `SpeculativeDecoder` y marca
  con precisión qué está cubierto y qué sigue pendiente.
- `HybridRagBudget::with_hashes(dim, num_hashes)` y `from_env()`
  (`LAI_RAG_DIM`, `LAI_RAG_HASHES`); los valores cero o inválidos conservan el
  default.
- `RaplConfig` + `RaplMonitor::with_config` / `from_base_path`;
  `LAI_RAPL_PATH` cambia la raíz y `LAI_RAPL_ZONES` filtra `package`/`dram`.
  Una lista sin zonas válidas conserva ambas.
- `speculativeDraftURLs(n)`: `localhost:8081+i` correcto y
  `LAI_SPECULATIVE_DRAFT_URLS` como override. Se documenta que
  `GenerateDraftTokens` usa `draftURLs[0]`.
- Sección `speculative` documentada y desactivada por defecto en
  `gateway-go/config.yaml`.

## Verificación

| Comando | Resultado |
|---|---|
| `cargo fmt --check` | OK |
| `cargo clippy --all-targets -- -D warnings` | OK |
| `cargo test` | 468 lib + integración, 0 failed |
| `cd gateway-go && go build` | OK |
| `python3 scripts/check_metarules.py` | OK (103) |
| `python3 scripts/check_docs_stats.py` | OK |

## Límites declarados

- Los documentos describen el código; no afirman ganancias medidas de
  speculative decoding ni de energía.
- Los tests de `HybridRagBudget`, `RaplMonitor`, `RepoMap` y del decodificador
  Go se añaden en el siguiente cambio, no en este.

Assisted-by: DeepSeek V4.1 Flash (opencode)
Revisado-por: pendiente de revisión humana
