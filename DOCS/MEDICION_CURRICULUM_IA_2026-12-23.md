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

## 3. Resultado

| Familia | Base | Adaptado |
|---|---:|---:|
| linear_forward | 0/10 | **10/10** |
| relu_backward | 0/10 | **10/10** |
| sgd_step | 10/10 | 10/10 |
| mlp_forward | 5/10 | **1/10** |
| **Total** | **15/40** | **31/40** |

- **+16 tareas (+40 pp)**; McNemar exacto: base-only 4, adaptado-only 20,
  **p = 0,00154**.
- La mejora es real en dos familias que la base no resolvía.
- **Regresión en `mlp_forward` (5→1)**: el adaptador sobreajustó esa familia o
  el formato cambió; se publica, no se oculta.

## 4. Lectura

- **La estrategia importa**: repetir una familia con muchas instancias y
  checks ocultos **sí crea capacidad** de implementación; los 24 ejemplos
  mezclados no lo hicieron.
- El resultado es **dentro de las mismas familias** (nuevas instancias/valores),
  no generalización a funciones nunca vistas. Es capacidad de implementar, no
  de inventar arquitecturas.
- `mlp_forward` muestra que el currículo necesita balance/validación por
  familia, no solo volumen.

## 5. Próximos pasos (pre-registrables)

1. **Retener una familia completa** (p. ej. conv/attention) para medir
   generalización a funciones nuevas.
2. **Balancear**: cap por familia, validación por familia y early stop; corregir
   la regresión de `mlp_forward`.
3. Ampliar a 8–12 familias y 100+ instancias por familia; test n≥30 por familia.
4. Repetir con 3 semillas y McNemar; publicar IC.
5. No reajustar sobre este test; usar semillas nuevas.

## 6. Límites

Tareas generadas de 4 familias, un modelo 1.5B, un seed; checks deterministas;
no mide funciones nuevas ni SWE. Sin cloud. El resultado no autoriza a declarar
capacidad general.

## 7. Artefactos

`experiments/ai_curriculum/{generate.py,train.jsonl,test_tasks.json,eval_curriculum.py,results/}`,
adaptador local `adapter/` (no publicado).

Assisted-by: DeepSeek V4.1 Flash (opencode)
Revisado-por: pendiente de revisión humana
