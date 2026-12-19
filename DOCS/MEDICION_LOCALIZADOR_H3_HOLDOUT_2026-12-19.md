# Medición — Localizador H3 (ventana de contexto) en holdout nuevo — NEGATIVO y revertido — 2026-12-19

**Categoría:** 1 — Comprensión del repositorio y contexto (84, sin cambio).
**Reglas:** 10, 12, 15, 17, 18, 22, 24.
**Pre-registro:** `DOCS/PREREGISTRO_LOCALIZADOR_H3_HOLDOUT_2026-12-19.md`.
**Alcance:** `localizer.rs::line_hits` + holdout SWE-bench nuevo (xarray+sphinx,
n=40) + evaluador offline existente; sin modelo ni cloud.

## Holdout nuevo (repos no usados en n=30 ni n=40)

- `pydata/xarray` 22 + `sphinx-doc/sphinx` 18 = **40 instancias**;
  `fetch_localizer_corpus.py --repos pydata/xarray sphinx-doc/sphinx
  --max-instances 40` → **40/40 descargadas, 0 fallos** (~168 s); corpus y
  manifiesto locales no versionados.
- Baseline con binario debug actual (`lai locate --json`), 35 s:

| Métrica | Baseline | H3 (contexto ±2, cap 12) | Delta | Umbral pre-reg | Veredicto |
|---|---:|---:|---:|---|---|
| hit@1 | 0,125 (5/40) | 0,125 (5/40) | 0 | idéntico | H3d CUMPLE |
| hit@3 | 0,275 (11/40) | 0,275 (11/40) | 0 | idéntico | H3d CUMPLE |
| hit@5 | 0,425 (17/40) [0,285–0,578] | 0,425 (17/40) [0,285–0,578] | 0 | idéntico | H3d CUMPLE |
| MRR | 0,217 | 0,217 | 0 | idéntico | H3d CUMPLE |
| line_hit@1 | 0,025 (1/40) | 0,025 (1/40) | 0 | — | — |
| **line_hit@5** | **0,050 (2/40)** [0,014–0,165] | **0,075 (3/40)** [0,026–0,199] | **+0,025** | ≥ +0,05 | **H3b FALLA** |
| **hunk_hit@5** | **0,075 (3/40)** | **0,100 (4/40)** | **+0,025** | ≥ +0,075 y ≥ 0,30 | **H3a FALLA** |
| **line_recall** | **0,026** | **0,030** | **+0,004** | ≥ +0,02 | **H3c FALLA** |

- Integridad H3e: n=40, `complete=40/40`, 0 errores — CUMPLE.
- Coste H3f: `candidate_lines_count` máximo por instancia 20 → 60
  (=5 archivos × 12 líneas, dentro del tope); `format_for_prompt` respeta
  `max_chars` (tests); — CUMPLE.
- Cambios por instancia: +1 hunk (`pydata__xarray-3095`), +1 line_hit
  (`sphinx-doc__sphinx-10673`), 0 pérdidas.

## Decisión (según pre-registro)

H3a, H3b y H3c **fallan**. La regla de decisión pre-registrada manda
**revertir** la intervención y publicar el negativo sin subir la nota:
- `lai_rust/src/localizer.rs` revertido a main (`git checkout --`), sin
  cambios de código en este incremento;
- `cargo test --lib localizer` → **7 passed** tras revertir (con H3 eran 8
  passed, incluido el test nuevo); binario debug reconstruido y `cargo fmt
  --check` OK.
- **#1 permanece en 84.**

## Hallazgo adicional honesto

El holdout de repos más grandes muestra una **brecha de generalización** del
localizador: archivo hit@5 **17/40 = 0,425** [0,285–0,578] y MRR 0,217 frente
a 0,725 / 0,455 en los 5 repos pequeños previos; línea/hunk es aún más débil
(`line_hit@5` 0,050, `hunk_hit@5` 0,075, recall 0,026). La ventana ±2 alrededor
de líneas léxicas solo añadió +1 instancia en línea/hunk: la cercanía léxica
no basta.

## Límites

- Un holdout de 2 repos (n=40), una corrida determinista; corpus no
  versionado; sin embeddings ni modelo; ground truth de línea = líneas `+`
  del patch y hunk = rangos nuevos (estricto).
- El cap de 12 líneas/archivo puede truncar vecinos de hits 3–4; la ventana
  ±2 es una heurística local, no semántica.
- El resultado negativo no prueba que toda mejora línea/hunk sea imposible:
  solo falsa esta intervención con estos umbrales en este holdout (Regla 18).

## Siguiente idea (no ejecutada)

Señales semánticas/estructurales locales (embeddings locales, diff/test
context, vecindad de definiciones) validadas en un holdout nuevo y
pre-registrado, además de ampliar a los 500 de SWE-bench / repos grandes.

## Archivos

- `DOCS/PREREGISTRO_LOCALIZADOR_H3_HOLDOUT_2026-12-19.md`
- `DOCS/PUNTAJES_PROGRAMACION_AUTONOMA.md` (nota #1 sin cambio, límites y
  historial del negativo)
- `DOCS/CAMBIOS_2026-12-18_REGLA26_MODELO_PEQUENO_INTELIGENTE.md` (Addendum 16)
- `DOCS/README.md` (índice)
