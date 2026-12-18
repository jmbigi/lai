# CAMBIOS_2026-12-17_ROUTING_CALIDAD_MEDIDA

**Fecha:** 2026-12-17
**Reglas:** 0, 6, 10, 12, 16, 17, 18, 21, 22, 24, 25
**Requisito:** REQ-007 · categoría 12 del tablero (65→70)
**Estado:** implementado y verificado

---

## Antes

- `measured_small_substitute` solo exigía `measured: true`, parámetro menor y
  tarea acotada; no miraba `measured_success_rate`. Un perfil pequeño medido
  con calidad baja (p. ej. 0.5b con 3/30=0.10 en H1) o sin tasa registrada
  podía ser elegido solo por ser más pequeño/barato.
- H1/H2/H3 de routing quedaron refutadas con muestras reales n=30; la categoría
  12 seguía en 65.
- La justificación se apoyaba solo en literatura occidental (RouteLLM,
  FrugalGPT).

## Después

- **H4 pre-registrada y confirmada** (`PREREGISTRO_ROUTING_H4_2026-12-17.md`):
  muestra nueva `P-8001..P-8030` (n=30), `qwen2.5-coder:1.5b` vs `3b`:
  - 1.5b: 29/30 = 0,967 [0,833–0,994], 0,90 s;
  - 3b: 30/30 = 1,000 [0,886–1,000], 2,08 s;
  - diferencia de calidad 0,033 ≤ 0,05; latencia 0,433× ≤ 0,65× (umbral
    pre-registrado). Otra corrida de la misma muestra dio 0,577×, también
    dentro del umbral; se reporta la variabilidad CPU.
- **Compuerta de calidad medida** en `routing.rs`:
  - `DEFAULT_MIN_MEASURED_SUCCESS_RATE = 0.60`;
  - `measured_small_substitute` delega en
    `measured_small_substitute_with_min_success(..., 0.60)` y rechaza perfiles
    con `measured_success_rate=None` o `< mínimo`;
  - `commands.rs` lee `LAI_ROUTE_MIN_SUCCESS_RATE` (0..1, default 0.60) y
    muestra la tasa medida elegida y el umbral.
- Tests nuevos en `routing::tests`:
  `small_substitute_rejects_low_measured_success_rate` (0.5b con 0.10
  excluido; 1.5b con 0.967 elegido; mínimo 1.01 rechazado) y
  `small_substitute_requires_known_success_rate_when_measured`.
  Suite `cargo test --lib routing::tests`: 35 passed.
- Categoría 12 del tablero: **65 → 70**, con límites documentados (una clase
  sintética, dos modelos locales en CPU, compuerta opt-in bajo
  `LAI_ROUTE_SMALL=1`).
- Fuentes globales verificadas que motivan medir calidad por dominio/idioma y
  no asumir que un tamaño menor basta: Qwen2.5/Qwen3 (China), Falcon-H1 (EAU),
  InkubaLM (África), Sarvam-M/Mantra-14B (India), Swallow (Japón), SEA-LION
  (Sudeste Asiático), Latam-GPT (Latinoamérica), en
  `DOCS/FUENTES_GLOBALES_2026-12-17.md` (Regla 25).

## Verificación

- `cargo test --lib routing::tests`: 35 passed.
- `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings`,
  `cargo test --quiet`: OK.
- `python -m pytest tests/ -q`: 168 passed, 9 skipped.
- `python -m ruff check .`, `check_metarules.py` (incluye Regla 25),
  `check_docs_index.py`, `check_docs_stats.py`, `check_tests.py`,
  `check_autonomy_scores.py`: OK.

Assisted-by: Command Code (commandcode.ai)
Revisado-por: pendiente (operador).
