# Medición — localizador BM25 offline n=30 — 2026-12-17

**Reglas:** 12, 16, 17, 18, 22. **Requisito:** REQ-055 (categoría 1, 78→80).

## Corpus y comando

- 30 instancias de `swebench/data/instances.jsonl` de repos pequeños
  (pytest-dev/pytest, psf/requests, mwaskom/seaborn, pallets/flask), descargadas
  con `scripts/fetch_localizer_corpus.py` desde GitHub archive en `base_commit`
  (público, sin API keys; 30/30 descargadas, 0 fallos).
- Evaluación: `python scripts/evaluate_localizer.py --repos-dir <dir> --json-out ...`.

## Resultado (comando real)

```
Instancias evaluadas: 30 (PRELIMINAR: n<30? no; n=30)
hit@1 = 0.233 (7/30)
hit@3 = 0.633 (19/30)
hit@5 = 0.733 (22/30)  IC95 Wilson [0.556, 0.858]
MRR   = 0.433
complete_true = 30/30; indexed_files entre 34 y 236; 0 errores
```

`localizer::tests::prompt_block_caps_at_auto_budget_3500` verifica el cap de
3.500 caracteres (`cargo test --lib localizer`: 7/7 en esta ronda).

## Predicción pre-registrada

| Métrica | Predicción | Observado | Veredicto |
|---|---:|---:|---|
| hit@5 | ≥0,60 | 0,733 (22/30) | cumple |
| MRR | ≥0,40 | 0,433 | cumple |
| Prompt cap | 100% ≤3.500 | test dedicado OK | cumple |
| complete | 100% | 30/30 | cumple |

No se tuneó el localizador con esta muestra. La nota sube 78→80 por evidencia
e2e local reproducible con límites documentados.

## Límites

- 30 instancias de 4 repos pequeños: muestra de disponibilidad, no aleatoria de
  SWE-bench Verified (500).
- Localización a nivel archivo top-5, no de línea ni resolución SWE.
- Sin embeddings ni modelo; BM25 léxico + prior de ruta.

## Fuentes

SWE-bench Verified <https://www.swebench.com/verified.html>; SWE-bench
arXiv:2310.06770; Agentless arXiv:2407.01489.
