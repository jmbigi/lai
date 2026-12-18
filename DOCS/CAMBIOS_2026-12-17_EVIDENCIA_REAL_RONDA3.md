# CAMBIOS_2026-12-17_EVIDENCIA_REAL_RONDA3

**Fecha:** 2026-12-17
**Reglas:** 0, 6, 10, 12, 15, 17, 18, 21, 22
**Estado:** implementado y verificado; sin cambio de notas del tablero

---

## Antes

- Categoría 11 (memoria, 65): sin A/B de `auto` con LLM real.
- Categoría 12 (routing, 65): sin medición real n≥30 por clase ni comparación
  coste/calidad con modelos locales.
- Categoría 16 (jerárquico, 75): solo e2e guionizado; sin corrida real
  registrada.
- No había scripts reproducibles para estas mediciones reales.

## Después

- **Routing real (`scripts/routing_benchmark.py`) n=30 por clase**, 0.5b vs 3b
  en Ollama local CPU: Classification 3/30 vs 21/30; CodeReview 15/30 vs 26/30;
  Extraction (H2 disjunta) 19/30 vs 30/30. H1 y H2 **refutadas**: el modelo
  pequeño no iguala calidad al 3b; sin ganancia coste/calidad. Nota 12 **sin
  cambio (65)**. `DOCS/MEDICION_ROUTING_REAL_2026-12-17.md`.
- **Piloto A/B de memoria en `auto` (`scripts/memory_auto_ab.py`)**: 0.5b y
  1.5b activan el mecanismo de memoria (ON 2/2, OFF 0/2) pero ambos fallan el
  tool-calling (`replace_lines` sin `path`); aceptación 0/1 en cada brazo; no
  se ejecutó el n=30 oficial. Nota 11 **sin cambio (65)**.
  `DOCS/MEDICION_MEMORIA_AUTO_PILOTO_2026-12-17.md`.
- **Corrida jerárquica real (`scripts/hierarchy_real_run.py`)**: v1 y v2
  fallaron por configuración del arnés (`max_output_tokens` 256/1024 < 2048 que
  pide SPEC/PLAN); v3 (2048) activó `Routing SPEC/PLAN` y
  `🌳 Ejecutando el árbol jerárquico` con 10 nodos/5 hojas, pero a 285,86 s
  seguía sin completar (archivo placeholder `path/to/your/file.rs`, `app.py`
  sin cambio, tests rojos, sin `PLAN_STATUS:`). Nota 16 **sin cambio (75)**.
  `DOCS/MEDICION_JERARQUICO_REAL_2026-12-17.md`.
- Nuevos pre-registros: `PREREGISTRO_ROUTING_REAL_2026-12-17.md`,
  `PREREGISTRO_ROUTING_EXTRACCION_2026-12-17.md`,
  `PREREGISTRO_MEMORIA_AUTO_REAL_2026-12-17.md`,
  `PREREGISTRO_JERARQUICO_REAL_{,V2_,V3_}2026-12-17.md`.
- Actualizados tablero (evidencia y secciones 3–5), pendientes, avances e
  índice de docs. Ollama detenido y temporales limpiados.

## Verificación

- `cargo fmt --check`: OK.
- `cargo clippy --all-targets -- -D warnings`: OK.
- `cargo test --quiet`: OK (exit 0).
- `python -m pytest tests/ -q`: 168 passed, 9 skipped.
- `python -m ruff check .`: All checks passed.
- `python scripts/check_metarules.py`: OK (125 comprobaciones).
- `python scripts/check_docs_index.py`: OK (258 documentos indexados).
- `python scripts/check_docs_stats.py`: OK (42 subcomandos, 27 herramientas).
- `python scripts/check_tests.py` y `check_autonomy_scores.py`: OK.

## Referencias

RouteLLM arXiv:2406.18665; FrugalGPT arXiv:2305.05176; Generative Agents
arXiv:2304.03442; LongMemEval arXiv:2410.10813; LLMCompiler arXiv:2312.04511;
ReCAP arXiv:2510.23822; ROMA arXiv:2602.01848.

Assisted-by: Command Code (commandcode.ai)
Revisado-por: pendiente (operador).
