# Medición — OOD y transferencia del currículo IA (2026-12-23)

**Reglas:** 12, 15, 18, 22, 24. **Pre-registro:**
`DOCS/PREREGISTRO_CURRICULUM_OOD_2026-12-23.md`. **Requisito:** REQ-062.
**Estado:** ejecutado; **H_ood confirmada**, **H_transfer falsada** (se publica).

## 1. Diseño

- 60 tareas retenidas nuevas (`ood_tasks.json`), semillas independientes:
  - **40 OOD** de las 4 familias entrenadas (10/familia), con formas/valores
    fuera de train (linear 5–7→3–5; relu 8–12; sgd 6–10 con gradientes con
    signo y lr 0–1; **MLP 3–5 entradas, 3–5 ocultas, 1–3 salidas**; train solo
    vio 2–2–1).
  - **20 transfer** de 2 familias nunca vistas (`softmax`,
    `layernorm_forward`, 10/familia).
- Checks ocultos (3/tarea) con tipo lista, longitud exacta y tolerancia
  1e-9 (entrenadas) / 1e-6 (nuevas). 60/60 referencias pasan; 60/60 stubs fallan.
- Brazos: base 1.5B 4-bit NF4 vs adaptador del currículo sobre base 4-bit
  NF4; greedy 220 tokens; mismo evaluador.

## 2. Resultado

| Grupo / familia | Base 4-bit | Adaptador 4-bit |
|---|---:|---:|
| linear_forward OOD | 0/10 | **10/10** |
| relu_backward OOD | 5/10 | **10/10** |
| sgd_step OOD | 10/10 | 10/10 |
| mlp_forward OOD (formas nuevas) | 1/10 | **10/10** |
| **OOD familias entrenadas** | **16/40** | **40/40** |
| softmax (familia nueva) | **8/10** | 0/10 |
| layernorm_forward (familia nueva) | 0/10 | 0/10 |
| **Transfer familias nuevas** | **8/20** | **0/20** |
| **Total** | **24/60** | **40/60** |

- **H_ood confirmada:** +24 tareas; McNemar exacto base-only 0, adaptador-only
  24, **p = 1,19e-7**. El adaptador aprendió el **algoritmo** (incluido MLP con
  formas nunca vistas), no solo las formas de train.
- **H_transfer falsada:** la base gana 8/20 a 0/20; McNemar base-only 8,
  adaptador-only 0, **p = 0,0078**. El adaptador olvidó/estrechó `softmax`:
  genera `[float(ex) for ex in x]` sin `exp`, y no implementa `layernorm`.
- **Lectura:** la especialización estrecha crea capacidad sólida **dentro de
  las familias entrenadas** (incluso OOD de formas) pero **degrada** funciones
  nuevas que la base resolvía; no es capacidad general.

## 3. Implicación para la estrategia

- Incluir en el currículo las familias que se quieren conservar (p. ej.
  `softmax`, `layernorm_forward`) y ampliar familias; medir en un **OOD-B con
  semilla nueva** (no reutilizar OOD-A para confirmar).
- Mantener evaluación en 4-bit emparejada y checks con longitud/tipo.
- Documentar el compromiso: más familias y datos reducen el olvido, pero
  aumentan coste; el test OOD debe ser independiente.

### Seguimiento (misma fecha)

El currículo v2 de 6 familias se midió en OOD-B: base **24/60** → v1 **40/60**
→ **v2 60/60**; `softmax` 0→10 y `layernorm` 0→10, sin regresión en las 4
familias originales. McNemar v2 vs v1 **p=1,91e-6**. Ver
`DOCS/MEDICION_CURRICULUM_V2_2026-12-23.md`.

## 4. Límites

Un modelo 1.5B, un seed, n=40 OOD + 20 transfer; checks deterministas; no mide
SWE ni funciones arbitrarias. Sin cloud.

## 5. Artefactos

`experiments/ai_curriculum/{generate_ood.py,ood_tasks.json,eval_curriculum.py,results/{base,adapter}_ood_4bit.json}`.

Assisted-by: DeepSeek V4.1 Flash (opencode)
Revisado-por: pendiente de revisión humana
