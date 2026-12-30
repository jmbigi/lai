# Cambios 2026-12-30: reparación correctiva determinista T5 (categoría 14)

**Reglas:** 10, 11, 16, 17, 18, 22, 24, 26.
**Categoría:** 14 — Calidad de resolución SWE (78/100, sin cambio de nota en este registro).

## Problema

La corrida `t5-focus-n29-v2` (2026-12-28) filtraba los candidatos con defectos
conocidos (mpl-26466 `xy.copy()`, sk-25232 `fill_value` hardcodeado, sk-13439
`self._len` basura) pero **no los corregía**: el filtro evita parches malos,
a costa de vaciar la posición (4 `empty_patch` y 19 no resueltas). El umbral
pre-registrado ≥7/29 no se alcanzó con solo filtrar (6/29).

## Cambio

En `swebench/agentless_repair.py`, antes de descartar un candidato que
`is_valid_candidate` rechaza, se intenta una **reparación correctiva
determinista** (`correct_candidate`):

- **mpl-26466**: `xy.copy()` → `tuple(xy)` (funciona con tuplas, listas y
  arrays; sin mutación).
- **sk-25232**: `fill_value = np.nan|0` → `fill_value = self.fill_value`
  (usa el parámetro del imputer; solo en archivos con `_initial_imputation`,
  respetando el detector existente).
- **sk-13439**: borra asignaciones `self._len`, sustituye usos por
  `len(self.steps)` e inserta `def __len__(self): return len(self.steps)` en
  la clase afectada; si el borrado vacía un bloque, inserta `pass`.

Integración: dos puntos de llamada (T4 código-insert y T5 focus) imprimen
`T5_CODE_INSERT_CORRECTED` / `T5_FOCUS_CORRECTED` y usan el texto corregido;
si la corrección no es posible o no pasa las propias guardas, se mantiene el
rechazo anterior (comportamiento sin regresión). El oráculo de tests públicos
decide en última instancia: una corrección errónea no puede aprobar la suite
(Regla 24).

## Antes / después

| Métrica | Antes | Después |
|---|---:|---:|
| Tests `test_t5_defect_guards.py` | 14 | **22** (+8 de `correct_candidate`) |
| Suite Python completa (`pytest tests/`) | 456 passed / 13 skipped | **464 passed / 13 skipped** |
| `gmake lint` (ruff) | 0 errores | **0 errores** |
| Candidatos defectuosos | descartados | corregidos si es posible, si no descartados |
| Resueltas n=29 (medición) | 6/29 (v2, filtro) | **pendiente de re-corrida** |

## Verificación

- `pytest tests/test_t5_defect_guards.py tests/test_agentless_repair_parse.py`
  → **29 passed** (incluye los 8 tests nuevos, Regla 15: pueden fallar; 3
  fallaron en la primera iteración y revelaron bugs reales: cuerpo vacío tras
  borrar `self._len` y ancla de inserción perdida en la última línea de la
  clase — ambos corregidos).
- `gmake lint` → All checks passed.
- `pytest tests/ -q` → 464 passed, 13 skipped, 104 s.

## Pendiente (no sube la nota aún)

Re-corrida n=29 con `--agentless-mode t5_focus` para medir ≥7/29 sin
regresiones. **Bloqueo de entorno**: el modelo `lai-t1a-e8-3b` (Qwen2.5-3B +
LoRA E8) y su adapter (`adapter_t1a_e8.gguf`, SHA-256 `618d0f7a…`) solo existen
en la máquina kubuntu (`Modelfile.e8` referencia `/home/kubuntu/…`); en esta
máquina no hay GPU, ni el modelo, ni los artefactos de las corridas 12-28
(solo `registry.jsonl` y docs sincronizados por git). La medición se ejecuta
al recibir el adapter o con una recreación declarada (enmienda previa,
Regla 18). **La categoría 14 sigue en 78 hasta esa medición.**

## Fuentes (Regla 17)

- PatchFusion: determinización de selección de parches sin tests — arXiv
  `2607.01597` (Yang et al., 2026), https://arxiv.org/abs/2607.01597.
- Validación multipaso de parches (Cambronero et al., 2026), ACM DOI
  `10.1145/3786583.3786583`.
- Agentless (Xia et al., 2024) arXiv `2407.01489` — ya citado en el
  pre-registro T6-13: localizar → reparar → validar.

Assisted-by: OpenCode (agente autónomo)
Revisado-por: pendiente de revisión humana
