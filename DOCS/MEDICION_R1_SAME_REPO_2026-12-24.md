# Medición R1 — contexto de código del mismo repositorio (2026-12-24)

**Reglas:** 0, 12, 15, 17, 18, 22, 24, 26.
**Categoría:** 14. **La nota no cambia.**
**Run:** `r1-related-v10-20261224`.
**Estado:** brazo **exploratorio**, no pre-registrado formalmente antes de la
corrida; se documenta como negativo y **no** se usa para subir la nota.

## 1. Qué se probó

- Modelo base `lai-v10-3b-chat:latest`, Agentless block, 29 tareas S0-válidas.
- `LAI_AGENTLESS_RELATED=1`: antes de pedir el bloque corregido, se añaden
  fragmentos de **otras funciones/archivos del mismo repositorio**,
  seleccionados por el localizador léxico determinista (`locate_hint`), sin
  tests, sin parches de otros repos y sin tocar archivos de test.
- Objetivo: comprobar si el contexto del propio repo ayuda a la corrección.

## 2. Resultado

| Brazo | Con parche | Vacíos | Evaluadas | Resueltas | Infra |
|---|---:|---:|---:|---:|---:|
| Control base + block | 18 | 11 | 18 | **0** | 0 |
| **R1 same-repo** | **11** | **18** | 11 | **0** | 0 |

- **0/29 resueltas**; 11 parches evaluados, 18 vacíos, 0 infra.
- **0 ganancias y 0 regresiones** frente al control; McNemar p=1,0.
- R1 generó **7 parches menos** que el control. El contexto recuperado no
  ayudó y aumentó los vacíos.
- Los 11 parches evaluados no resuelven ningún `FAIL_TO_PASS`.

## 3. Lectura

- La recuperación same-repo **sí encuentra archivos relacionados** (F1:
  same_file@5 0,973/0,751), pero **eso no se traduce en corrección**.
- El contexto adicional puede distraer al 3B o empujarlo a copiar código
  irrelevante; el cuello sigue siendo semántico.
- R1 se cierra como negativo. No se repite el mismo contexto con otro prompt.
- R2 cross-repo ya había fallado G1; no se ejecuta.

## 4. Límites y honestidad

- **No hubo pre-registro formal de R1 antes de ejecutarlo**; por tanto es
  exploratorio y no puede sostener una subida de nota. Se registra para no
  ocultar el resultado.
- Una sola corrida, un modelo, un prompt y una selección léxica; no se probaron
  embeddings en el prompt ni otras ventanas.
- La muestra es n=29; 0/29 no prueba ausencia absoluta de capacidad.

## 5. Decisión

- **R1: negativo.**
- **R2 cross-repo: no se ejecuta** (G1 falló).
- **Categoría 14: 45/100.**
- No se insiste con el mismo RAG; si se continúa, hace falta un ingrediente
  nuevo (datos/trayectorias verificadas o un cambio de modelo local ≤3B), no
  otro prompt.

## 6. Evidencia

- `swebench/data/evaluation/r1-related-v10-20261224/report.{json,md}`
- `swebench/data/predictions/r1-related-v10-20261224.{jsonl,meta.json,config.json}`
- `swebench/agentless_repair.py` (`related_context`, `LAI_AGENTLESS_RELATED`)
- `swebench/test_agentless_repair.py` (test de contexto same-repo)
- `experiments/swe_rag/`

Assisted-by: DeepSeek V4.1 Flash (opencode)
Revisado-por: pendiente de revisión humana
