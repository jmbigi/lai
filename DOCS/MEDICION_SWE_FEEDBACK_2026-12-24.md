# Medición P2 — reintento greedy con feedback estructurado (2026-12-24)

**Reglas:** 12, 15, 17, 18, 21, 22, 24, 26, 28. **Categoría:** 14 (componente;
**la nota no cambia**). **Pre-registro:** `DOCS/PREREGISTRO_SWE_FEEDBACK_2026-12-24.md`
(creado antes de la corrida; inscrito tardíamente en `research_program.py`
como **RP-2026-009 / inconclusive**).

## 1. Diseño ejecutado

- Modelo: `Qwen2.5-3B-Instruct` 4-bit NF4, sin adaptador, `max_new_tokens`
  400, decodificación greedy (1 muestra por ronda, temperatura 0).
- Tareas: mismas 20 held-out (`heldout_s6b.jsonl` + `heldout_s6c.jsonl`),
  contexto compacto y edición AST de la función objetivo.
- Brazo `retry --feedback structured`: primera propuesta greedy idéntica a
  `single`; si falla, una segunda propuesta greedy tras un resumen
  estructurado del fallo de pytest (tests fallidos, aserción, esperado/obtenido;
  hasta 3 casos y ~1.100 caracteres).
- Control pareado: `single` con contexto compacto (`compact_base_s6b.json` +
  `compact_base_s6c.json`).

## 2. Resultado (n=20, PRELIMINAR)

| Brazo | Pass@1 | Wilson 95 % |
|---|---:|---|
| Base `single` compacto | **5/20** (25 %) | [0,112; 0,469] |
| `retry` + feedback estructurado | **7/20** (35 %) | [0,181; 0,567] |

- Δ = **+2 tareas (+10 pp)**; ganancias: `bestof_metrics-007` y
  `locate_hint-002`; **0 regresiones**.
- Discordancias: 2 ganadas, 0 perdidas → McNemar exacto bilateral **p=0,5**.
- Por familia: `bestof_metrics` 3/10 → 4/10; `locate_hint` 2/10 → 3/10.
- Primera ronda: las mismas 5 tareas que `single`; de 15 fallos iniciales, el
  reintento con feedback estructurado resolvió 2 (13 siguen fallando).
- **Puerta pre-registrada (≥8/20 y 0 regresiones): NO cumplida** (7/20).
  No se adoptó el brazo y no se ejecutó el control con feedback crudo previsto
  si la puerta se superaba.

## 3. Confusión y límites (corrección metodológica 2026-12-24)

1. **Acceso a tests/oráculo:** en este banco sintético el archivo de tests es a
   la vez la suite de retroalimentación y el oráculo de evaluación. `single`
   es de una pasada sin tests; `retry` es multi-turno con feedback de tests y
   una segunda propuesta. Por tanto, la diferencia 7/20 vs 5/20 mide el efecto
   conjunto de *acceso a tests + reintento + resumen estructurado*, **no** el
   efecto aislado del formato estructurado. Sin control con feedback crudo no
   se atribuye causalidad al formato.
2. **No es SWE real:** no hay PASS_TO_PASS/FAIL_TO_PASS ocultos ni entorno
   oficial de SWE-bench; no mueve la nota 14.
3. **Potencia:** n=20, un modelo, un seed; +2 tareas con p=0,5 es
   **no concluyente**, no prueba de ausencia de efecto. Con 0 regresiones y
   +3 tareas el p mínimo sería 0,25, así que la puerta ≥8/20 era de cribado,
   no de significancia.
4. **Metadatos del JSON crudo:** los archivos `compact_retry_struct_*.json`
   guardan `"samples": 4` por el valor por defecto del CLI; el presupuesto real
   fue 1 muestra greedy por ronda (2 rondas). Se corrigió `repair_search.py`
   para registrar el presupuesto efectivo en corridas futuras; los JSON crudos
   de esta corrida no se alteraron.
5. **Registro:** el pre-registro existe como archivo fechado antes de los
   resultados (09:28; resultados 09:34–09:39), pero no se inscribió en
   `experiments/research/registry.jsonl` antes de correr. Se declara como
   limitación de trazabilidad.

## 4. Decisión

- P2 **no supera la puerta** y **no se adopta**; la categoría 14 sigue en **45**.
- No se encadena P1 automáticamente. Cualquier intervención futura debe
  pre-registrar paridad de información/feedback entre brazos, prohibir feedback
  del oráculo oculto y corregir comparaciones múltiples.

## 5. Artefactos

- `experiments/swe_train_s6/results/compact_retry_struct_s6b.json`
- `experiments/swe_train_s6/results/compact_retry_struct_s6c.json`
- `experiments/swe_train_s6/results/compact_base_s6b.json`
- `experiments/swe_train_s6/results/compact_base_s6c.json`
- `swebench/scoped_repair.py` (`structured_feedback`, `feedback_mode`)
- `experiments/swe_train_s6/repair_search.py` (`--mode retry --feedback structured`)

Assisted-by: DeepSeek V4.1 Flash (opencode)
Revisado-por: pendiente de revisión humana
