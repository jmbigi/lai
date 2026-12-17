# CAMBIOS_2026-12-17_FUENTES_GLOBALES_REGLA25

**Fecha:** 2026-12-17
**Reglas:** 0, 6, 10, 17, 21, 22, 24, 25
**Estado:** implementado y verificado

---

## Antes

- La Regla 17 exigía investigación externa verificable, pero no obligaba a
  diversidad geográfica; el protocolo y los ejemplos citados eran
  predominantemente occidentales (ISO, SWE-bench, RouteLLM, FrugalGPT, etc.).
- No existía un catálogo versionado de fuentes primarias de Asia, Oriente
  Medio, África y Latinoamérica.

## Después

- **Regla 25 — Diversidad geográfica y rigor de fuentes en la investigación**
  añadida a `DOCUMENTACION_REGLAS.md` (numeración 1–25, estado de
  cumplimiento y documentos relacionados): obliga a contrastar fuentes
  primarias verificables de Asia (China, India, Japón, Corea, Sudeste
  Asiático), Oriente Medio, África y Latinoamérica además de Europa/EE. UU.;
  exige declarar región, autores, fecha, tipo de fuente y URL/DOI; distinguir
  peer-review de preprint/comunicación oficial; no inventar citas ni presentar
  cifras externas como propias; traducir la evidencia a mediciones locales.
- Resumen y aplicación en `AGENTS.md`, `README.md`, `CHECKLIST_ENTREGA.md`,
  `.docs/knowledge/reglas.md` y `DOCS/METODOLOGIA_INVESTIGACION_AGENTES_2026-12-17.md`.
- `scripts/check_metarules.py` exige la Regla 25 en los documentos de
  gobernanza y la presencia del catálogo global con cobertura regional.
- Nuevo catálogo verificado `DOCS/FUENTES_GLOBALES_2026-12-17.md`:
  - China: Qwen2.5 Technical Report (arXiv:2412.15115) y Qwen3 Technical
    Report (arXiv:2505.09388), Qwen Team/Alibaba.
  - India: Sarvam-M (blog técnico oficial, 2025-05-23) y Mantra-14B
    (arXiv:2504.09753).
  - Oriente Medio (EAU): Falcon-H1 (TII, arXiv:2507.22448).
  - África: InkubaLM (arXiv:2408.17024, Lelapa AI y colaboradores).
  - Asia (Japón): Swallow (Fujii et al., arXiv:2404.17790).
  - Asia (Sudeste Asiático): SEA-LION (arXiv:2504.05747, IJCNLP-AACL 2025).
  - Latinoamérica: LatamGPT (sitio oficial latamgpt.org; comunicación de
    proyecto, no benchmark revisado por pares).
  - Complemento Europa/EE. UU./internacional: RouteLLM, FrugalGPT,
    OpenTelemetry OTLP/GenAI semconv, WHATWG SSE, ISO/IEC/IEEE 29148.
- Las fuentes se verificaron el 2026-12-17 mediante búsqueda y descarga de los
  resúmenes/páginas oficiales; las cifras de terceros quedan marcadas como
  contexto externo (Reglas 6, 12, 21).
- Aplicación a la ronda: fundamenta medir localmente calidad y latencia por
  modelo/tarea (H1–H4 de routing) y no asumir que un modelo pequeño o de una
  región concreta es suficiente sin evidencia local.

## Verificación

- `python scripts/check_metarules.py`: OK (126 comprobaciones; incluye
  Regla 25 y el catálogo global).
- `python scripts/check_docs_index.py`, `check_docs_stats.py`,
  `check_tests.py`, `check_autonomy_scores.py`: OK.
- `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings`,
  `cargo test`, `pytest`, `ruff check .`: OK.

## Fuentes globales

Ver tabla completa, fechas, autores, URLs y tipo de fuente en
`DOCS/FUENTES_GLOBALES_2026-12-17.md`. Se descargaron y verificaron:
<https://arxiv.org/abs/2412.15115>,
<https://arxiv.org/abs/2505.09388>,
<https://www.sarvam.ai/blogs/sarvam-m>,
<https://arxiv.org/abs/2504.09753>,
<https://arxiv.org/abs/2507.22448>,
<https://arxiv.org/abs/2408.17024>,
<https://arxiv.org/abs/2404.17790>,
<https://arxiv.org/abs/2504.05747>,
<https://www.latamgpt.org/en>.

Assisted-by: Command Code (commandcode.ai)
Revisado-por: pendiente (operador).
