# Pre-registro — Localizador H3: ventana de contexto de líneas en holdout nuevo — 2026-12-19

**Categoría:** 1 — Comprensión del repositorio y contexto (84).
**Reglas:** 10, 12, 15, 17, 18, 22, 24.
**Antecedente:** `DOCS/MEDICION_LOCALIZADOR_N40_2026-12-19.md` (n=40, 5 repos
ya usados: pytest, pylint, requests, seaborn, flask): archivo hit@5 0,725;
línea/hunk débil: `line_hit@5` 5/40=0,125, `hunk_hit@5` 9/40=0,225,
`line_recall` 0,038.

## Holdout nuevo (no usado en n=30 ni n=40)

- Instancias SWE-bench de **dos repos nunca usados en las mediciones previas**:
  `pydata/xarray` y `sphinx-doc/sphinx`; selección por orden del JSONL,
  `--max-instances 40`. Descarga real 2026-12-19:
  **40/40 descargadas, 0 fallos** (xarray 22, sphinx 18; ~168 s); manifiesto
  local no versionado.
- Evaluador: `scripts/evaluate_localizer.py` con `lai locate --json`
  (binario debug actual) y las métricas ya existentes (archivo: hit@1/3/5,
  MRR; línea/hunk: `line_hit@1/@5`, `hunk_hit@5`, `line_recall`).
- Holdout congelado antes de implementar la intervención; no se ajustan
  umbrales tras ver los resultados.

## Intervención H3 (única variable)

`localizer.rs::line_hits`: mantener la puntuación léxica y el ranking de
archivos intactos; para el archivo candidato, además de sus líneas léxicas
top (`MAX_HITS_PER_FILE = 4`), devolver una **ventana de contexto ±2 líneas**
alrededor de cada línea léxica (misma vista previa truncada a
`MAX_LINE_CHARS = 160`), deduplicada y acotada a **12 líneas por archivo**,
preservando primero las líneas léxicas top y luego sus vecinas. El ranking de
archivos y `hit@1/3/5/MRR` no cambian por construcción; `format_for_prompt`
sigue respetando su `max_chars`.

## Predicciones pre-registradas (holdout n=40)

| # | Hipótesis / métrica | Umbral de éxito | Predicción |
|---|---|---|---|
| H3a | `hunk_hit@5` (intervención − baseline) | ≥ +0,075 absoluto (≥ +3/40) y ≥ 0,30 absoluto | +0,08–+0,15 |
| H3b | `line_hit@5` (intervención − baseline) | ≥ +0,05 absoluto (≥ +2/40) | +0,05–+0,10 |
| H3c | `line_recall` (intervención − baseline) | ≥ +0,02 absoluto | +0,02–+0,05 |
| H3d | Métricas de archivo (`hit@1/3/5`, `MRR`, `rank` por instancia) | idénticas al baseline | idénticas |
| H3e | Integridad | n=40, `complete=40/40`, 0 errores | cumple |
| H3f | Coste de prompt | `format_for_prompt` ≤ `max_chars`; ≤12 líneas/archivo | cumple |

Regla de decisión (Regla 18): si H3a **o** H3b **o** H3c falla, se **revierte**
la intervención en `localizer.rs` y se publica el resultado negativo sin
subir la nota (no se re-ajusta la ventana sobre el mismo holdout). Si todas
pasan y H3d–H3f se cumplen, se conserva el cambio, se añade test de
regresión y se actualiza la nota con evidencia.

## Límites previstos

- Holdout de 2 repos (n=40) y un solo ejecución determinista; sin embeddings;
  corpus descargado no versionado; el ground truth de línea/hunk son las
  líneas `+` del patch (estricto) y los rangos de hunk; el prompt del
  localizador puede crecer en líneas (acotado) y `max_chars` puede truncar;
  sin modelo ni medición de calidad de tarea.

## Fuentes

- ISO/IEC/IEEE 29148 no aplica; `REQ-055`, Reglas 12/15/18/22/24 y mediciones
  `DOCS/MEDICION_LOCALIZADOR_N30_2026-12-17.md`,
  `DOCS/MEDICION_LOCALIZADOR_N40_2026-12-19.md`.
