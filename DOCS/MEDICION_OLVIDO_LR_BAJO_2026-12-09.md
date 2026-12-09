# Resultado: LR 20× menor no evita el olvido (2026-12-09)

**Pre-registro:** `DOCS/PREREGISTRO_OLVIDO_LR_BAJO_2026-12-09.md` (escrito antes
de medir, no editado después).
**Reglas:** 18 (falsación honesta), 12 (n y McNemar), 17 (evidencia).

---

## 1. Hipótesis y criterio (recordatorio del pre-registro)

**H1:** el olvido de −10 pp venía del tamaño de paso; con `lr=1e-5` (20× menor)
la pérdida sería ≤ 5 pp.

- Se **confirma** si pérdida ≤ 5 pp.
- Se **rechaza** si pérdida ≥ 5 pp.
- **Inconcluyente** si falla la corrida o si el control nulo > 5 pp.

## 2. Protocolo ejecutado

| Elemento | Valor |
|---|---|
| Modelo base | `scratch_r3/models/q15-f16.gguf` (md5 `9c0b4c0e…`) |
| Datos | los mismos `train.jsonl` (20 ejemplos) |
| Épocas | 1 |
| **LR** | **1e-5** (única variable) |
| Rango / alpha | 8 / 16 |
| Contexto | 256 |
| Duración | ~21 min en CPU |
| Salida | `/tmp/adapter-q15-lr1e5.gguf` (3.094.291.424 B, md5 `5bbb0a1d…`) |
| Auditoría | 200 ítems de `control-3200.jsonl` |
| Control nulo | medido en este experimento |

## 3. Resultados

### Control nulo (mismo modelo en ambos papeles)

| Métrica | Valor |
|---|---|
| «base» | 36,00 % |
| «adaptado» | 32,50 % |
| Delta | **−3,50 pp** |
| McNemar | p = 0,2100 |

El ruido de este experimento fue **3,5 pp** (más alto que los 1,0 pp de la
corrida anterior). Por eso el umbral efectivo subió a 3,5 pp: sin el control
nulo, 3,5 pp de ruido se habrían contado como olvido.

### Modelo entrenado con lr=1e-5 vs base

| Métrica | Valor |
|---|---|
| Exactitud base | 30,50 % |
| Exactitud entrenado | 19,00 % |
| Delta | **−11,50 pp** |
| Pares discordantes | 37 (7 rescates, 30 daños) |
| McNemar exacto | **p = 0,000191** |
| MDE con n=200 | 9,90 pp |
| Umbral aplicado | 3,50 pp (control nulo) |
| **Veredicto** | **RECHAZADO** (exit 2) |

## 4. Falsación de H1

**H1 se rechaza.** La pérdida es 11,50 pp ≥ 5 pp, incluso *mayor* que la de
lr=2e-4 (10,00 pp). Reducir el paso 20× **no** evitó el daño.

Comparación de las dos corridas (mismo dataset, mismas épocas):

| Corrida | LR | Delta | McNemar | Ruido del control nulo |
|---|---:|---:|---:|---:|
| 1 | 2e-4 | −10,00 pp | 0,000821 | 1,00 pp |
| 2 | 1e-5 | **−11,50 pp** | 0,000191 | 3,50 pp |

La diferencia entre −10,00 y −11,50 pp **no es interpretable**: ambos efectos
superan el MDE (9,9 pp) y los intervalos se solapan. Lo que sí se puede afirmar
es que **ninguno de los dos pasó el umbral**.

## 5. Qué significa (y qué no)

**Significa:**

- El olvido no se explica por el tamaño de paso. Con 20 ejemplos y 1 época,
  incluso un LR pequeño desplaza el modelo lejos.
- `llama-finetune` hace un **fine-tune completo** del modelo (no LoRA con
  backbone congelado), aunque se pasen `--rank`/`--alpha`: por eso actualiza
  todos los pesos y destruye capacidades.
- La auditoría funciona: distingue el efecto real (11,5 pp) del ruido (3,5 pp).

**No significa:**

- Que QLoRA bien configurado también falle. El protocolo del roadmap (r=16,
  batch efectivo ≥8, backbone congelado) es otra cosa y sigue siendo REQ-053.
- Que el dataset sea malo. No se evaluó la mejora en dominio.
- Nada sobre olvido de 2–3 pp: con n=200 el MDE es 9,9 pp.

## 6. Siguiente hipótesis (para otro pre-registro)

El resultado apunta a que **el problema es el alcance del fine-tune**, no el LR.
Antes de otra corrida hay que verificar si `llama-finetune` de este build aplica
realmente LoRA (congelando el backbone) o si ignora `--rank`. Si lo ignora,
entrenar aquí **siempre** degradará y la vía correcta es otro entrenador.

Eso es una decisión de herramienta, no de hiperparámetro, y requiere un ADR.
