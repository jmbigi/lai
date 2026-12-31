# Medición — S5a parches con contexto realista (2026-12-23)

**Reglas:** 12, 15, 18, 21, 22, 24, 28. **Requisitos:** REQ-013/060/062.
**Pre-registro base:** `DOCS/PREREGISTRO_SWE_EDIT_2026-12-23.md`.
**Categoría:** 14 (componente; **la nota no sube con este test**).

## 1. Datos

- 6 familias × 40 = **240 train**, **24 val**, **60 test**, **12 dev**.
- `module.py` con docstring, imports y 3 funciones distractoras; el issue y el
  test señalan la función a corregir.
- Completion: diff unified. **60/60 diffs de referencia aplican y pasan tests**.
- Longitud máxima real 358 tokens; `max_seq_len` 384 (0 truncadas).

## 2. Entrenamiento

- Base local `Qwen2.5-3B-Instruct`, QLoRA NF4 r16/α32, lr 2e-5, 3 épocas,
  eval batch 1, seed 42.
- 240/240, 0 truncadas; `train_loss` 0,0155.
- `eval_loss`: 1,57e-2 → 1,82e-4 → **1,54e-4**.

## 3. Resultado

| Brazo | Pass@1 | Tasa | IC 95 % Wilson |
|---|---:|---:|---|
| Base 3B 4-bit | **5/60** | 8,3 % | — |
| Adaptador 4-bit | **60/60** | **100 %** | [0,940, 1,000] |

- Δ **+91,7 pp**; McNemar exacto: base-only **0**, adaptador-only **55**,
  **p=5,55e-17**.
- Por familia: todas 10/10; base 0–3/10.

## 4. Lectura

- El adaptador aprende diffs aplicables/correctos **incluso con distractores**
  en el archivo; no es solo una función aislada.
- **No es SWE real:** un archivo de ~30 líneas, bugs de una línea, tests
  generados; el test está saturado (60/60).
- La integración real `swe-edit-s5a` + Agentless diff se está probando; el
  resultado real manda. **La nota 14 sigue 45.**

## 5. Integración real (2026-12-23)

- `swe-edit-s5a` (GGUF) + Agentless diff sobre `django-15814`: **no_patch**
  (`unrecognized input`) en 56,7 s. El componente sintético tampoco transfiere
  directamente al diff real.
- Se añadió instrumentación de la salida cruda para distinguir formato
  (`raw`/`text`) y decidir si es reparable; no se sube ninguna nota.
- **Causa raíz:** con el archivo real completo, el modelo entrenado responde
  con **prosa** (análisis del código), no con un diff. Se cambió Agentless diff
  para enviar solo una **ventana de ±60 líneas** alrededor de la línea
  localizada y exigir que la respuesta empiece por `--- a/`; nueva corrida de
  validación en curso.
- **Resultado con prompt de entrenamiento S5a:** el modelo **sí emitió un
  diff unified válido** en `django/db/models/sql/query.py` (línea 745), pero el
  cambio semántico era incorrecto y el segundo hunk no aplicó
  (`patch failed ...:763`). **Transfiere formato, no corrección.**
- **Lectura:** el siguiente salto requiere repositorios reales, multiarchivo y
  feedback de tests; no basta con más contexto sintético. La nota 14 sigue 45.

## 6. Artefactos

`experiments/swe_train_s5/{generate.py,train.jsonl,val.jsonl,test_tasks.jsonl,dev_tasks.jsonl,adapter/,results/}`,
`experiments/swe_edit_specialist/eval_patch.py`.

Assisted-by: DeepSeek V4.1 Flash (opencode)
Revisado-por: pendiente de revisión humana
