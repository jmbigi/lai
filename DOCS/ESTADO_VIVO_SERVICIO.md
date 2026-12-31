# Estado vivo del servicio de especialización

**Reglas:** 10, 22, 24, 30. **Requisito:** REQ-054.
**Fuente:** `experiments/especializacion/service/state.json` y `kpis.json`.
**Comprobación:** `python3 scripts/render_live_status.py --check` (incluido en
`make docs-check`).

Este bloque se genera con `python3 scripts/render_live_status.py --write`. No
editar a mano: si `state.json` o `kpis.json` cambian, `--check` falla y exige
regenerarlo y revisar el diff. El snapshot histórico de un cambio anterior no
se reescribe; este documento refleja el estado local actual.

<!-- BEGIN AUTO: service-status -->
**Generado desde** `experiments/especializacion/service/state.json` (`updated_at=2026-12-23T12:09:56.110265+00:00`) y `kpis.json` (`generated_at=2026-12-23T12:00:43.398241+00:00`). No editar a mano.

| Campo | Valor |
|---|---|
| `phase` | stopped |
| `mode` | train |
| `cycle` | 30 |
| `wait_reason` | — |
| `accepted` / `rejected` | 2 / 19 |
| `stagnant_cycles` | 3 |
| `best` | ciclo 9; guard `{"family": 8, "family_b": 10, "id": 15, "ood": 0, "style": 0}` |
| `last_error` | `'NoneType' object has no attribute 'get'` |
| `kpis.cycles` | 21 |
| `kpis.accepted` / `rejected` | 2 / 19 |
| `kpis.acceptance_rate` | 0.095 |
| `kpis.errors` / `errors_24h` | 7 / 4 |
| `kpis.dataset_rows` | 1603 |
| `kpis.pending_hypotheses` | 0 |
| `kpis.last_accepted_cycle` | 9 |
<!-- END AUTO: service-status -->

## Lectura

- `phase="stopped"` o `phase="error"` significa que el servicio **no está
  entrenando ni promoviendo** en este snapshot. No se interpreta como éxito.
- `accepted`/`rejected` son contadores acumulados del estado vivo; `kpis.json`
  puede cubrir un número distinto de ciclos y se muestra aparte, sin inventar
  causalidad para la diferencia.
- Cualquier promoción exige el guardián y la política v3; este documento no
  promueve ni cambia umbrales.
- El servicio no se arranca con systemd/cron sin permiso explícito (Regla 30).
