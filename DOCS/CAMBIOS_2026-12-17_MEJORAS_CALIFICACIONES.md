# CAMBIOS_2026-12-17 — Mejoras de calificaciones bajas (Regla 21)

**Fecha:** 2026-12-17
**Reglas aplicables:** 0, 4, 10, 12, 15, 16, 17, 18, 22
**Requisito:** REQ-054 (y REQ-040/055 en los módulos tocados)
**Estado:** implementado, medido y verificado

---

## Antes

- 12 categorías del tablero estaban <80; varias sin medición reproducible:
  requisitos (75), parches multiarchivo (78), inferencia activa (78),
  localizador sin n≥30 (78), bucle autónomo sin batería de duraciones (78),
  memoria (60) con sesgo de candidatos SQL, jerárquico (70) sin e2e completo.
- `PolicyConfig::max_writes_per_file = 3` bloqueaba la 4ª edición legítima al
  mismo archivo en una tarea de horizonte largo (medido en WP5).
- `MemoryStore::search` cortaba candidatos por confianza antes de puntuar
  (Recall@3 0/32 en la batería WP6).
- No existía documento de metodología de investigación ni pre-registros por
  hipótesis para esta ronda.

## Después

- **WP1 (cat. 2, 75→80):** `analyze_requirement_text` y
  `Spec::requirement_warnings` + sección en `SPEC.md` + aviso CLI. Batería
  n=32: recall 16/16, FP 0/16, accuracy 1,000. E2E CLI verificado.
- **WP2 (cat. 6, 78→80):** batería multiarchivo n=30 (2–5 archivos; write_file,
  edit, replace_lines, apply_patch, manifiesto) con tests y rollback SHA-256:
  30/30 en 15,17 s. `set_workspace_root` en PolicyEngine/ToolRegistry para
  ejecutores aislados.
- **WP3 (cat. 15, sin cambio de nota):** A/B EIG vs baseline léxico n=80
  pre-registrado. H1 **falsada** (tratamiento 47/80=0,588 vs baseline
  59/80=0,738; mecanismo activo 80/80). No se ajustó umbral ni se subió nota.
- **WP4 (cat. 1, 78→80):** localizador evaluado sobre 30 snapshots reales
  (4 repos pequeños): hit@5 22/30=0,733 [0,556–0,858], MRR 0,433, complete
  30/30; cap de prompt 3.500 verificado con test.
- **WP5 (cat. 4, 78→79):** batería e2e 20 tareas (16 resolubles 1–5 ediciones,
  4 no resolubles): 16/16 verdes y 4/4 paradas limpias en 208,7 s. Bug real
  `max_writes_per_file` 3→10 con test; techo 79 por modelo guionizado.
- **WP6 (cat. 11, 60→65):** reproducido bug SQL (Recall@3 0/32), corregido
  (32/32, MRR 1,000) con test de invalidadas; sin LLM real queda <70.
- **WP7 (cat. 16, 70→75):** e2e jerárquico n=10 sin fallback y hoja fallida
  sin falso éxito ni corrupción; 83 peticiones, 30,9 s.
- **Estabilidad de tests:** `tests/stagnation_battery.rs` normaliza el socket
  aceptado a bloqueante (`set_nonblocking(false)`) y tolera errores transitorios
  de `accept`; eliminaba un fallo intermitente del mock en Windows al correr
  toda la suite en paralelo.
- **WP7b / cat. 3 (70→75):** A/B pre-registrado DAG plano vs jerárquico n=30
  con presupuesto fijo: 30/30 en ambos; plano 60 peticiones, jerárquico 240;
  0 fallbacks; 206,8 s (`DOCS/MEDICION_PLANIFICACION_AB_2026-12-17.md`).
- **H2 / cat. 15 (78→80):** política EIG top-5 por
  `U = relevancia + 0,25·EIG` en `tool_rag.rs`; holdout n=80: 75/80 (0,938)
  vs baseline 73/80 (0,912), tamaño medio 8,43 vs 8,75, mecanismo activo
  80/80 (`DOCS/MEDICION_EIG_H2_2026-12-17.md`). H1 queda documentada como
  falsada en desarrollo.
- **Fase B real:** Ollama local iniciado con modelos instalados; smoke con
  `qwen2.5-coder:1.5b` tardó 89,2 s y falló una tarea simple; no se completó
  campaña n≥30 ni se cambió nota de 9/11/12/13/14/16-real por modelos.
- **Docs:** metodología, pre-registros, mediciones, lecciones, arquitectura,
  tablero y AVANCES actualizados.

## Verificación

- `cargo fmt --check` OK; `cargo clippy --all-targets -- -D warnings` OK.
- `cargo test` (lib + integración) OK; ver `DOCS/ESTADO_2026-12-17.md`.
- `python -m pytest tests/ -q` OK; `ruff check .` OK.
- `check_metarules.py`, `check_docs_index.py`, `check_docs_stats.py`,
  `check_tests.py`, `check_autonomy_scores.py` OK.

## Referencias externas (Regla 17)

- ISO/IEC/IEEE 29148:2018 — requisitos no ambiguos/verificables.
- SWE-bench arXiv:2310.06770; SWE-bench Verified
  <https://www.swebench.com/verified.html>; Multi-SWE-bench arXiv:2504.02605.
- Agentless arXiv:2407.01489; Repository-level Code Search arXiv:2502.07067.
- Generative Agents arXiv:2304.03442; LongMemEval arXiv:2410.10813.
- Active Inference: Friston et al. 2017 DOI:10.1162/NECO_a_00912; Da Costa et
  al. 2020 DOI:10.1016/j.jmp.2020.102447.
- ReCAP arXiv:2510.23822; LLMCompiler arXiv:2312.04511; ProD arXiv:2610.19439.

Assisted-by: Command Code — código propio de lai (Regla 5).
Revisado-por: pendiente (operador).
