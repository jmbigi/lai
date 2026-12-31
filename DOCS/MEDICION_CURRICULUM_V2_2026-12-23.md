# Medición — Currículo v2 (6 familias) y OOD-B (2026-12-23)

**Reglas:** 12, 15, 18, 22, 24. **Pre-registro:**
`DOCS/PREREGISTRO_CURRICULUM_V2_2026-12-23.md`. **Requisito:** REQ-062.
**Estado:** ejecutado; **H_v2 confirmada** en el régimen probado.

## 1. Enmienda de protocolo (antes de ver OOD-B)

Con `max_seq_len=384`, `layernorm_forward` tenía prompts de hasta 411 tokens:
9 filas omitidas y 31 parcialmente truncadas. Antes de evaluar OOD-B se amplió
`max_seq_len` a **512** y se re-entrenó v2 con la misma receta; **240/240
muestras, 0 truncadas**. No se cambió ninguna otra variable ni el test.

## 2. Entrenamiento v2

- Qwen2.5-1.5B-Instruct, QLoRA NF4 r16/α32, dropout 0,05, lr 2e-5, 3 épocas,
  `max_seq_len` 512, seed 42, GPU; 240 train + 12 val (2/familia), early stop
  patience 1.
- train_loss 0,0215; eval_loss 1,66e-4 → 9,04e-5; 240/240 usadas,
  0 truncadas; runtime 1033 s.

## 3. OOD-B

- 60 tareas nuevas (`ood_b_tasks.json`), 10/familia, semillas `oodb`; 0
  solapamiento de checks con OOD-A; 60/60 referencias pasan; 60/60 stubs fallan.
- 6 familias: las 4 originales + `softmax` + `layernorm_forward`, con formas
  amplias y checks de tipo/longitud/valor.
- Evaluación 4-bit NF4 emparejada; greedy 220 tokens.

## 4. Resultado

| Familia | Base | v1 (4 familias) | **v2 (6 familias)** |
|---|---:|---:|---:|
| linear_forward | 0/10 | 10/10 | **10/10** |
| relu_backward | 4/10 | 10/10 | **10/10** |
| sgd_step | 10/10 | 10/10 | **10/10** |
| mlp_forward | 0/10 | 10/10 | **10/10** |
| softmax | 10/10 | **0/10** | **10/10** |
| layernorm_forward | 0/10 | 0/10 | **10/10** |
| **Total** | **24/60** | **40/60** | **60/60** |

- **H_v2 confirmada:** v2 vs v1: v1-only 0, v2-only 20, McNemar exacto
  **p = 1,91e-6**. v2 vs base: base-only 0, v2-only 36, **p = 2,91e-11**.
- **Sin regresión** en las 4 familias originales (10/10 en todas) y
  **corrige el negativo de transferencia**: `softmax` 0→10, `layernorm` 0→10.
- v1 vs base en OOD-B: v1-only 26, base-only 10, p=0,0113; la base aún ganaba
  en las familias nuevas, que es exactamente lo que v2 corrige.
- IC 95 % Wilson para 60/60: aproximadamente [0,939, 1,000].

## 5. Lectura

- **Ampliar el currículo a las funciones que se quieren conservar** elimina el
  olvido/estrechez observado en v1, sin perder capacidad en las familias
  originales. La estrategia (muchas instancias por familia + checks ocultos +
  validación + precisión emparejada) se sostiene.
- El OOD-B queda **saturado** (60/60): la siguiente medición debe ser más
  difícil (formas/valores y familias nuevas) y con **3 semillas**, no reutilizar
  este test para afirmar capacidad general.
- Sigue siendo capacidad de implementar funciones de este currículo; no es
  SWE ni generalización arbitraria.

## 6. Próximos pasos

1. **OOD-C** más difícil (formas mayores, casos límite) con semilla nueva.
2. **3 semillas** de v2 y McNemar/IC; n≥30 por familia.
3. Ampliar a 8–12 familias; medir coste/beneficio y olvido.
4. Mantener evaluación 4-bit emparejada y checks con tipo/longitud.

## 7. Artefactos

`experiments/ai_curriculum/{generate_v2.py,generate_ood.py,train_v2.jsonl,val_v2.jsonl,ood_b_tasks.json,eval_curriculum.py,results/{base,v1,v2}_oodb_4bit.json}`,
adaptador local `adapter_v2/` (no publicado).

Assisted-by: DeepSeek V4.1 Flash (opencode)
Revisado-por: pendiente de revisión humana
