# Cambio 2026-12-23 — Programa de investigación avanzada para automejora

**Reglas:** Primera, 10, 17, 18, 21, 22, 24, 25, 27, 28, 31, 32.
**Requisitos:** REQ-054, REQ-060, REQ-062.
**Alcance:** infraestructura local de investigación; no cambia notas por sí sola.

## Antes

- `scripts/research_miner.py` proponía hipótesis **solo para el servicio de
  especialización** (knobs de entrenamiento) y su cola se agotó.
- `scripts/progress_review.py` auditaba el tablero y el Roadmap, pero no había un
  registro transversal de hipótesis con pre-registro y evidencia.
- Los experimentos vivían en documentos sueltos; no había una validación
  determinista de que un resultado tuviera pre-registro y evidencia existente.

## Después

- **`scripts/research_program.py`**: programa local con
  `--status`, `--next`, `--register`, `--result`, `--check` y `--report`.
- **`experiments/research/registry.jsonl`**: registro **append-only** de eventos
  `registered`/`result`; sin resultado antes del registro, sin resultado final
  sin evidencia y sin `score_change` sin estado `confirmed`.
- **Priorización** de brechas del tablero (<80) + lecciones de metodología;
  salida JSON y informe markdown.
- **Integración**: `make research-status`, `make research-report` y
  `make research-check`; este último entra en `make check`.
- **Documentación**: `DOCS/INVESTIGACION_AVANZADA_AUTOMEJORA.md` y
  `experiments/research/README.md`.
- **Tests**: `tests/test_research_program.py` (6 pruebas: registro, evidencia,
  score_change, IDs, priorización).

## Evidencia ejecutada

| Comando | Resultado |
|---|---|
| `python3 -m pytest tests/test_research_program.py -q` | **6 passed** |
| `python3 scripts/research_program.py --check` | **OK (1 evento)** |
| `python3 scripts/research_program.py --status` | 20 categorías, 7 brechas <80, RP-2026-001 abierto |
| `python3 scripts/check_metarules.py` | **OK (128 comprobaciones)** |
| `python3 scripts/check_docs_index.py` | **OK** tras indexar los 5 documentos pendientes |

## Registro inicial

`RP-2026-001` — categoría 13, currículo inicial de conocimiento avanzado de IA
(12 familias, 96 tareas retenidas, pre-registro
`DOCS/PREREGISTRO_IA_AVANZADA_2026-12-23.md`, estado `running`).

## Límites

- El programa **no cambia notas automáticamente**: exige resultado, evidencia y
  decisión humana registrada.
- No sustituye la revisión de cambios irreversibles ni la validación externa.
- Los experimentos siguen siendo locales y acotados; un resultado sintético no
  se extrapola a SWE ni a capacidad general.
- Sin cloud obligatorio, API keys ni datos personales (Regla 0).

## Fuentes

Reglas 17/18/21/22/24/25/27/28/31/32; metodología de pre-registro y falsación
(`DOCS/METODOLOGIA_INVESTIGACION_AGENTES_2026-12-17.md`); McNemar (1947)
DOI:10.1007/BF02295996 para comparaciones pareadas; LoRA (arXiv:2106.09685) y
QLoRA (arXiv:2305.18403) como contexto de los experimentos de especialización.

Assisted-by: DeepSeek V4.1 Flash (opencode)
Revisado-por: pendiente de revisión humana
