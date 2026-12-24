# Medición — Especialista local de parches sintéticos (S4, 2026-12-23)

**Reglas:** 12, 15, 18, 21, 22, 24, 28. **Requisitos:** REQ-013, REQ-060, REQ-062.
**Pre-registro:** `DOCS/PREREGISTRO_SWE_EDIT_2026-12-23.md`.
**Categoría:** 14 (componente; **la nota no sube con este test**).
**Estado:** H1 cumplida en el régimen sintético.

## 1. Datos

- 6 familias: `off_by_one`, `wrong_operator`, `wrong_return`,
  `wrong_condition`, `missing_guard`, `wrong_index`.
- **240 train / 36 val / 60 test / 12 dev**.
- Prompt: issue + `module.py` con bug + test que falla.
- Completion: diff unified (`--- a/module.py`, `+++ b/module.py`).
- Evaluación: aplicar con `patch -p1` + 3 tests ocultos. **60/60 diffs de
  referencia aplican y pasan**; el test no está saturado en la base.

## 2. Entrenamiento

- Base local **`Qwen2.5-3B-Instruct`** (enmienda: la descarga de
  `Qwen2.5-Coder-3B-Instruct` quedó estancada; Coder queda como base futura).
- QLoRA NF4 r16/α32, lr 2e-5, 3 épocas, `max_seq_len` 384,
  `eval_batch_size` 1, seed 42, GPU.
- 240/240 muestras, **0 truncadas**; `train_loss` 0,00901.
- `eval_loss`: 4,74e-4 → 4,30e-5 → **3,88e-5**.

## 3. Resultado

| Brazo | Pass@1 | Tasa | IC 95 % Wilson |
|---|---:|---:|---|
| Base 3B 4-bit | **8/60** | 13,3 % | — |
| Adaptador 4-bit | **60/60** | **100 %** | [0,940, 1,000] |

- **Δ = +86,7 pp**; McNemar exacto: base-only **0**, adaptador-only **52**,
  **p = 4,44e-16**.
- Por familia: todas pasan de 0–6/10 a **10/10**; `wrong_operator` 6→10,
  `wrong_return` 2→10, el resto 0→10.
- **H1 cumplida** en el régimen sintético.

## 4. Lectura

- El adaptador aprende a producir **diffs aplicables y semánticamente
  correctos** en funciones pequeñas; no es solo formato.
- **No es SWE real:** no mide repositorios grandes, issues ambiguos,
  multiarchivo, tests oficiales ni contaminación. El test está **saturado
  (60/60)**.
- **La nota 14 sigue en 45.** El componente solo cuenta si mejora el arnés SWE
  real n≥30 con Δ≥10 pp, McNemar p<0,05 y oráculo íntegro.

## 5. Integración en SWE real (2026-12-23)

- El adaptador se convirtió a GGUF y se sirvió como `swe-edit-3b` (Qwen2.5-3B
  + LoRA S4), y se probó en `django__django-15814` con Agentless diff.
- Resultado: **no_patch** en 221 s, `AGENTLESS_DIFF_FAILED error: unrecognized
  input`; el diff del modelo no fue aplicable.
- **Lectura:** el éxito sintético **no transfiere** todavía a SWE real; el
  componente queda confirmado solo en su régimen. No se sube la nota 14.
- Siguiente: currículo con contextos reales más largos o edición por líneas
  verificada, y campaña n=30 pareada.

## 6. Siguiente paso

1. Convertir el adaptador a GGUF y servirlo como modelo local entrenado.
2. Integrarlo en Agentless diff sobre SWE real (S1/S2), empezando por una
   instancia de validación.
3. Medir base vs especialista en n=30, incluyendo coste y fallos.
4. Si no mejora SWE real, publicar el negativo y mantener 14 en 45.

## 6. Artefactos

`experiments/swe_edit_specialist/{generate.py,eval_patch.py,train.jsonl,val.jsonl,test_tasks.jsonl,dev_tasks.jsonl,adapter/,results/{base_test_qwen2.5_3b,adapter_test}.json}`,
`DOCS/PREREGISTRO_SWE_EDIT_2026-12-23.md`.

Assisted-by: DeepSeek V4.1 Flash (opencode)
Revisado-por: pendiente de revisión humana
