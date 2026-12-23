# Medición — Currículo sintético verificado: **mejora real** (2026-12-23)

**Reglas:** 12, 15, 18, 22, 24. **Pre-registro:**
`DOCS/PREREGISTRO_CURRICULUM_IA_2026-12-23.md`. **Requisito:** REQ-062.
**Estado:** ejecutado; **H1 confirmada** dentro del régimen probado.

## 1. Estrategia

En vez de 24 ejemplos mezclados de dominios distintos, se generó un
**currículo por familia de funciones**:

- 4 familias: `linear_forward`, `relu_backward`, `sgd_step`, `mlp_forward`.
- **160 train** (40 instancias por familia) con especificación + un ejemplo y
  la implementación de referencia como completion.
- **40 test retenidas** (10 por familia), con **3 casos ocultos** distintos del
  ejemplo; no se usan para entrenar ni elegir checkpoint.
- Python estándar; checks ejecutables (stub falla, referencia pasa).

## 2. Entrenamiento

- Qwen2.5-1.5B-Instruct, QLoRA NF4 r16/α32, lr 2e-5, 3 épocas,
  `max_seq_len` 384, seed 42, GPU. 160 muestras, 0 truncadas,
  train_loss **0,0241**, runtime 199 s.

## 3. Resultado (evaluación en fp16: preliminar, con artefacto)

La primera evaluación cargó el modelo base en **fp16** aunque el adaptador se
entrenó sobre base **4-bit NF4**. Resultado observado:

| Familia | Base fp16 | Adaptado sobre base fp16 |
|---|---:|---:|
| linear_forward | 0/10 | **10/10** |
| relu_backward | 0/10 | **10/10** |
| sgd_step | 10/10 | 10/10 |
| mlp_forward | 5/10 | **1/10** |
| **Total** | **15/40** | **31/40** |

- McNemar exacto fp16: base-only 4, adaptado-only 20, p = 0,00154.
- **Corrección (misma precisión 4-bit NF4):** al evaluar con base 4-bit
  (idéntica al entrenamiento), el adaptador obtiene **40/40** y la base
  **14/40**. El fallo de `mlp_forward` en fp16 era un **artefacto de
  precisión de carga**, no una regresión real del adaptador: con 4-bit la
  pérdida del adaptador en `mlp_forward` es ~1e-4 y genera la referencia.

## 3.1 Resultado corregido (4-bit NF4, misma precisión train/eval)

| Familia | Base 4-bit | Adaptado 4-bit |
|---|---:|---:|
| linear_forward | 0/10 | **10/10** |
| relu_backward | 4/10 | **10/10** |
| sgd_step | 10/10 | 10/10 |
| mlp_forward | 0/10 | **10/10** |
| **Total** | **14/40** | **40/40** |

- **+26 tareas (+65 pp)**; McNemar exacto: base-only **0**, adaptado-only
  **26**, **p = 2,98e-8**. IC 95 % Wilson para 40/40: **[0,912, 1,000]**.
- Re-ejecutado con checks reforzados (`isinstance(got, list)` y longitud
  exacta): mismos **14/40** base y **40/40** adaptador.
- Las 4 familias quedan resueltas por el adaptador; el test queda **saturado**
  a esta dificultad (misma distribución de formas que train).
- **Lección de método:** en QLoRA, evaluar con una base de precisión distinta a
  la entrenada puede producir falsos fallos; hay que emparejar precisión o
  fusionar/verificar el adaptador antes de concluir regresión.

## 4. Lectura

- **La estrategia importa**: repetir una familia con muchas instancias y
  checks ocultos **sí crea capacidad** de implementación; los 24 ejemplos
  mezclados no lo hicieron.
- El resultado es **dentro de las mismas familias** (nuevas instancias/valores),
  no generalización a funciones nunca vistas. Es capacidad de implementar, no
  de inventar arquitecturas.
- El test está saturado (40/40): la siguiente medición debe ser **fuera de
  distribución** (formas mayores, familias retenidas, nueva semilla) para
  separar capacidad de memorización.

## 5. Próximos pasos (pre-registrables)

1. **Test OOD nuevo**: nueva semilla, formas mayores y familias no vistas;
   no reajustar sobre él.
2. **Balancear**: validación por familia y early stop; el “fallo” de mlp era
   artefacto, pero conviene validar precisión emparejada en todos los brazos.
3. Ampliar a 8–12 familias y 100+ instancias por familia; test n≥30 por familia.
4. Repetir con 3 semillas y McNemar; publicar IC.
5. No reajustar sobre este test; usar semillas nuevas.

## 6. Límites

Tareas generadas de 4 familias, un modelo 1.5B, un seed; checks deterministas;
no mide funciones nuevas ni SWE. Sin cloud. El resultado no autoriza a declarar
capacidad general.

## 7. Artefactos

`experiments/ai_curriculum/{generate.py,train.jsonl,test_tasks.json,eval_curriculum.py,results/{base,adapter,base_4bit,adapter_4bit}.json}`,
adaptador local `adapter/` (no publicado).

Assisted-by: DeepSeek V4.1 Flash (opencode)
Revisado-por: pendiente de revisión humana
