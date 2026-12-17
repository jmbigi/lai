# Medición offline del localizador BM25 — 2026-12-17

**Reglas:** 12, 13 (no aplica registro SWE: no es corrida de resolución), 16,
17, 18.
**Requisito:** REQ-055.
**Estado:** piloto n=5 **PRELIMINAR**; baseline + H2 pre-registrado.

---

## 1. Protocolo

- 5 instancias ready de `swebench/data/instances.jsonl` con imagen Docker
  local: `django__django-12209`, `pytest-dev__pytest-5809`,
  `scikit-learn__scikit-learn-14141`, `sphinx-doc__sphinx-8595`,
  `sympy__sympy-20916`.
- Repositorios base extraídos de `/testbed` con `docker cp` (sin modificar).
- Gold = rutas del campo `patch` (parche de solución; no `test_patch`).
- Comando por instancia:
  `lai locate --query-file <problem_statement> --root <repo> --limit 5 --json`.
- Evaluador: `scripts/evaluate_localizer.py` (tests: 8/8).
- Métricas: `hit@k` = alguna ruta gold en top-k; `MRR` = 1/rango del primer
  acierto. `n=5` → PRELIMINAR (Regla 12).

## 2. Baseline (sin cambios en el localizador)

| Instancia | Rango gold | hit@1 | hit@3 | hit@5 | Top-1 |
|---|---:|:---:|:---:|:---:|---|
| django__django-12209 | 2 | 0 | 1 | 1 | `tests/basic/tests.py` |
| pytest-dev__pytest-5809 | 1 | 1 | 1 | 1 | `src/_pytest/pastebin.py` |
| scikit-learn__scikit-learn-14141 | 3 | 0 | 1 | 1 | `doc/conf.py` |
| sphinx-doc__sphinx-8595 | — | 0 | 0 | 0 | `tests/test_ext_autodoc.py` |
| sympy__sympy-20916 | — | 0 | 0 | 0 | `sympy/printing/pretty/pretty_symbology.py` |

Agregado: **hit@1 = 1/5 = 0,200; hit@3 = 3/5 = 0,600; hit@5 = 3/5 = 0,600**
(IC95 Wilson [0,231, 0,882]); **MRR = 0,367**.

## 3. H1 (no evaluada por activación insuficiente)

H1 (ponderar términos en backticks/bloques de código) solo podía activarse en
2/5 enunciados (pytest y sphinx), por debajo del 4/5 pre-registrado. Se declaró
no evaluable (Regla 18) y no se implementó.

## 4. H2: prior de ruta para tests (`0.5`, sin excluir)

Cambio en `localizer.rs::path_prior`: penaliza `tests/`, `test/`, `testing/`,
`test_*`, `*_test.py` y `conftest.py` multiplicando el score BM25 por 0.5. No
se excluyen: un test con evidencia fuerte sigue siendo recuperable.

| Instancia | Rango gold base → H2 | hit@1 base → H2 | hit@5 base → H2 |
|---|---:|---:|---:|
| django__django-12209 | 2 → **1** | 0 → **1** | 1 → 1 |
| pytest-dev__pytest-5809 | 1 → 1 | 1 → 1 | 1 → 1 |
| scikit-learn__scikit-learn-14141 | 3 → 3 | 0 → 0 | 1 → 1 |
| sphinx-doc__sphinx-8595 | — → **5** | 0 → 0 | 0 → **1** |
| sympy__sympy-20916 | — → — | 0 → 0 | 0 → 0 |

| Métrica | Baseline | H2 | Predicción H2 | Veredicto |
|---|---:|---:|---|---|
| hit@1 | 0,200 (1/5) | **0,400 (2/5)** | — | mejora |
| hit@3 | 0,600 (3/5) | 0,600 (3/5) | ≥ 0,600 | cumple |
| hit@5 | 0,600 (3/5) | **0,800 (4/5)** | — | mejora |
| MRR | 0,367 | **0,507** | > 0,367 | cumple |
| IC95 hit@5 | [0,231, 0,882] | [0,376, 0,964] | — | — |

**Veredicto H2:** predicción cumplida (MRR 0,367 → 0,507; hit@3 igual = 0,600;
mecanismo activo en 5/5 porque todos los repos tienen archivos de test). Se
mantiene el cambio **como piloto PRELIMINAR**; no se afirma mejora general con
n=5 ni se sube la nota del tablero por esta medición.

## 5. Determinismo del tope `max_files`

Se corrigió `collect_source_files` para ordenar las entradas por nombre antes
de aplicar `max_files` (antes el subconjunto dependía del orden del sistema de
archivos). Test nuevo:
`localizer::tests::file_cap_is_deterministic_by_sorted_name` (6/6 en localizer).

## 6. Límites

- n=5 repos de 5 proyectos; muestra de disponibilidad, no aleatoria.
- Gold a nivel de archivo, no de línea/hunk.
- Una sola hipótesis evaluable (H2); H1 no tuvo activación justa.
- Sin embeddings ni reranker; BM25 + prior de ruta determinista.
- El IC95 de Wilson con n=5 es ancho: no sustenta afirmaciones generales.

## 7. Reproducir

```bash
# extraer repos de las imágenes (requiere Docker)
for id_img in ...; do ... docker cp ... ; done
python scripts/evaluate_localizer.py \
  --repos-dir <dir-con-instance_id-por-repo> \
  --json-out localizer.json
```

Salida esperada con la muestra actual: n=5, hit@1 0,400, hit@3 0,600,
hit@5 0,800, MRR 0,507.

## 8. Referencias (Regla 17)

- SWE-bench: Jimenez et al., arXiv:2310.06770 — separación entre `patch` y
  `test_patch`.
- Agentless: Xia et al., arXiv:2407.01489 — localización determinista previa.
- Repository-level Code Search: Gandhi et al., arXiv:2502.07067 — BM25 como
  primera etapa de recuperación de archivos.
- BM25: Robertson & Zaragoza (2009) — función de ranking y priors de campo.
- Wilson (1927) — intervalo de confianza para proporciones.
