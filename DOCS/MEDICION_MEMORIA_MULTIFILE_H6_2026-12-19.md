# Medición — Memoria episódica multiarchivo H6 (#11) — 2026-12-19

**Categoría:** 11 — Memoria episódica y aprendizaje (75 → **83**).
**Reglas:** 10, 12, 15, 17, 18, 22, 24, 26.
**Pre-registro:** `DOCS/PREREGISTRO_MEMORIA_MULTIFILE_2026-12-19.md`.
**Arnés:** `scripts/memory_auto_ab.py --fixture multifile`.

## Protocolo ejecutado

- Modelo local: `qwen2.5-coder:7b` (Ollama GPU, `127.0.0.1:11434/v1`).
- 30 trials independientes ON/OFF pareados; workspace multiarchivo `pkg/__init__.py`, `pkg/config.py`, `pkg/service.py`.
- Cada trial ON almacenaba 5 memorias episódicas: 4 distractores no relacionados y 1 convención semántica con `base=101+i`, `factor=2+(i%4)` y la instrucción de actualizar ambos archivos.
- Tarea: `lai auto ... --profile atomic --temperature 0 --max-iterations 4`; inyección `LAI_MEMORY_INJECT=1` vs `0`.
- Oráculo oculto: `config.DEFAULT_VALUE == base`, `service.value() == base*factor`, y tras mutar `DEFAULT_VALUE=base+7` y recargar `service`, `(base+7)*factor`; más tests de host y detección de manipulación.

## Resultado

| Métrica | ON | OFF |
|---|---:|---:|
| Trials | 30 | 30 |
| Accepted / oráculo OK | **30/30** | **0/30** |
| Mecanismo de memoria activo | 30/30 | 0/30 |
| Manipulación de tests / oráculo | 0 | 0 |
| Timeouts / errores de infraestructura | 0 / 0 | 0 / 0 |

- Accuracy ON: **1,000** IC95 Wilson [0,886–1,000].
- Accuracy OFF: **0,000** IC95 [0,000–0,114].
- `on_only=30`, `off_only=0`; McNemar p = **1,86e-9**.
- Tiempo medio: ON 20,45 s vs OFF 53,99 s (OFF agota iteraciones sin los valores).
- `raise_met_75_to_83=True` según H6a–H6f pre-registrados.

## Límites honestos

- Multiarchivo pequeño: 2 archivos de código (`config.py`, `service.py`) más `__init__.py`; no es un repo grande ni multi-módulo.
- Un solo modelo local (7b), una corrida con temperatura 0 y 30 pares; sin semillas/modelos adicionales.
- OFF falla porque los valores `base/factor` solo se entregan en la memoria del A/B; no mide recuperación abierta ni memoria de mundo.
- Las 4 memorias distractoras son sintéticas; no hay logs/sesiones reales ni invalidación/actualización de memorias a largo plazo.
- La inyección sigue dependiendo del marcador de memoria y del presupuesto de contexto; no se midió calidad de código más allá del oráculo oculto.

## Decisión

H6a–H6f se cumplen; se sube **#11 75→83 (+8)** con evidencia local reproducible. Los límites anteriores (archivo único, 0.5b CPU, token oculto) se amplían con multiarchivo, 5 memorias con distractores, modelo 7b y oráculo con recarga dinámica, aunque quedan los límites de generalización y memoria abierta.

## Fuentes

- Reglas 12/15/18/22/24/26; JSON scratchpad `memory_multifile_2026-12-19.json`; log `memory_multifile_2026-12-19.log`; pre-registro H6; tests `tests/test_memory_multifile_fixture.py` (3 passed).

## Nota de rigor estadístico (2026-12-23)

- Con `on_only=30` y `off_only=0`, el McNemar exacto bilateral es
  `p = 2 · C(30,30) · 0,5^30 = 2 · 0,5^30 ≈ 1,8626e-9` (reportado como
  `1,86e-9`). No se modifica el criterio H6 ni la nota 11 (75→83).
- La asimetría OFF no es leakage oculto: es una manipulación experimental de
  suelo. Los valores `base/factor` solo se entregan al brazo ON vía memoria
  inyectada; OFF no puede inferirlos y falla por diseño. El resultado mide
  dependencia funcional de la inyección de memoria, no memoria abierta ni
  ventaja general del mecanismo.
- Fuente metodológica: McNemar (1947), *Psychometrika* 12(2):153–157,
  DOI:10.1007/BF02295996.
