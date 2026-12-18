---
id: REQ-055
titulo: Localización determinista evaluable offline con prior de ruta
estado: Implementado
prioridad: P1
version: 1.0
fecha_creacion: 2026-12-17
responsable: Operador de lai
---

# REQ-055 — Localización determinista evaluable offline con prior de ruta

## Contexto

`lai locate` (BM25 determinista) se añadió en 2026-12-15 sin medición de
recall de archivos gold; el pendiente P2 pedía un evaluador offline. Además,
los archivos de test dominaban el ranking en la muestra piloto y la
recolección con tope `max_files` dependía del orden del sistema de archivos.

## Requisito

El localizador debe ser determinista al alcanzar el tope de archivos, tener un
evaluador offline reproducible sobre instancias SWE-bench (recall@k/MRR por
archivo gold) y aplicar un prior de ruta que penalice archivos de test sin
excluirlos, con evidencia piloto pre-registrada.

## Criterios de aceptación

- [x] `collect_source_files` ordena entradas por nombre antes de aplicar
      `max_files`; el subconjunto indexado es determinista.
- [x] `scripts/evaluate_localizer.py` ejecuta `lai locate --json` y calcula
      hit@1/3/5, MRR e IC95 de Wilson para hit@5; marca `PRELIMINAR` si n<30.
- [x] El evaluador tiene tests que pueden fallar (ranking, gold, error).
- [x] Prior de ruta 0.5 para `tests/`, `test/`, `testing/`, `test_*`,
      `*_test.py`, `conftest.py`, sin excluir archivos.
- [x] Pre-registro H2 y medición n=5 PRELIMINAR documentados.
- [x] `make check` verde.

## Trazabilidad

- `lai_rust/src/localizer.rs` — `path_prior`, orden determinista (`REQ-055`).
- `scripts/evaluate_localizer.py` — evaluador offline (`REQ-055`).
- `tests/test_evaluate_localizer.py` — tests del evaluador.
- `DOCS/PREREGISTRO_LOCALIZADOR_OFFLINE_2026-12-17.md` — protocolo y H2.
- `DOCS/MEDICION_LOCALIZADOR_OFFLINE_2026-12-17.md` — resultados n=5.
- `DOCS/CAMBIOS_2026-12-17_INTEGRACION_WINDOWS.md` — cambio antes/después.

## Evidencia

| Fecha | Comando | Resultado |
|---|---|---|
| 2026-12-17 | `cargo test --lib localizer` | 6 passed, 0 failed |
| 2026-12-17 | `python -m pytest tests/test_evaluate_localizer.py -q` | 8 passed |
| 2026-12-17 | `python scripts/evaluate_localizer.py --repos-dir <5 repos>` | n=5 PRELIMINAR: hit@1 0,2→0,4; hit@5 0,6→0,8; MRR 0,367→0,507 |

## Notas

El piloto n=5 no permite afirmar una mejora general (Regla 12); es evidencia
preliminar con mecanismo activo en 5/5 y falsación pre-registrada.
