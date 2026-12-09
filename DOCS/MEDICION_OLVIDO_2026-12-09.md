# Medición de olvido — conjunto de control y ruido del mismo modelo (2026-12-09)

**Propósito:** desbloquear R1 (conjunto de control) y medir, con evidencia
ejecutada, si la auditoría de olvido funciona de punta a punta.
**Reglas:** 12 (toda cifra con denominador e IC), 13 (registro), 17 (evidencia),
18 (equidad: se mide el control nulo antes de concluir nada).

---

## 1. Conjunto de control

| Campo | Valor |
|---|---|
| Fichero | `experiments/forgetting/control.jsonl` |
| Ítems | **400** |
| SHA-256 | `bbf69e7da315fe4a641c8e3bc9b080a24b8cf702fb6f309ac4cb2aa51baeeb33` |
| Generador | `scripts/make_control_set.py --n 400 --seed 20261209` |
| MDE (80 % potencia) | **≈7,0 pp** |
| Ítems para 2,5 pp | ≈3.136 |
| ¿Alcanza el objetivo? | **No** — solo detecta olvido severo |

Composición: 100 aritmética, 100 cadenas, 100 orden, 100 semántica de código
(`range`, indexado, slicing, `len`). Las respuestas se **calculan**, no se citan.

**Límite declarado, no disimulado:** este conjunto mide capacidades básicas, no
conocimiento del mundo. No sustituye a C-Eval/CMMLU. Su ventaja es que es
imposible que esté memorizado sin resolver la tarea, y es reproducible byte a
byte desde la semilla.

Validación:

```bash
lai forgetting-baseline experiments/forgetting/control.jsonl --write-manifest
# → 400 ítems válidos, SHA-256 …, MDE ≈7,0 pp, manifiesto escrito
```

El validador rechaza: id duplicado, pregunta duplicada (normalizada), número de
opciones distinto de 4, opción vacía y letra fuera de A–D. Cada rechazo indica la
línea. 9 tests en `forgetting_control`.

## 2. Ejecución real contra un modelo local

```bash
lai forgetting-run experiments/forgetting/control.jsonl \
  --base qwen2.5:1.5b --adapted qwen2.5:1.5b --limit 40 \
  --out experiments/forgetting/null-run-1.jsonl
```

Se usó **el mismo modelo en los dos papeles**: es un **control nulo**, no una
evaluación de adaptador. Objetivo: medir el ruido del arnés antes de atribuir
cualquier diferencia a un adaptador (Regla 18).

| Corrida | Base | «Adaptado» | Delta |
|---|---:|---:|---:|
| `null-run-1` | 27,50 % | 22,50 % | **−5,00 pp** |
| `null-run-2` | 22,50 % | 22,50 % | 0,00 pp |

Comparación ítem a ítem de las dos corridas del mismo modelo:

| Métrica | Valor |
|---|---|
| Ítems comparados | 40 |
| Discrepancias | **4 (10,0 %)** |
| McNemar de `null-run-1` | p = 0,6875 |
| MDE con n=40 | 22,1 pp |

## 3. Hallazgo principal: el modelo no es determinista

Con `temperature=0`, `qwen2.5:1.5b` respondió distinto en **4 de 40** ítems entre
dos corridas idénticas. La causa no se ha determinado (kernels, batching de
Ollama, orden de reducción); se declara como no verificada.

**Consecuencia para REQ-048:** un umbral fijo de 1 pp **rechaza adaptadores
correctos por puro ruido**. En `null-run-1` el mismo modelo «perdió» 5 pp.

Corrección implementada: `lai forgetting-audit --null-control <outcomes>` eleva
el umbral efectivo a `max(max_loss_pp, |delta del control nulo|)`.

```bash
# Sin control nulo: RECHAZADO por 5 pp de ruido
lai forgetting-audit experiments/forgetting/null-run-1.jsonl
# → RECHAZADO, umbral 1,0 pp

# Con control nulo: umbral 5,0 pp, veredicto coherente
lai forgetting-audit experiments/forgetting/null-run-2.jsonl \
  --null-control experiments/forgetting/null-run-1.jsonl
# → DESPLEGABLE, umbral 5,0 pp
```

El campo `effective_threshold_pp` queda en el informe (texto y JSON) para que
nadie lea «1,0 pp» cuando se aplicó otro umbral.

## 4. Qué NO demuestra esto

- **No** hay ningún adaptador evaluado. No se puede afirmar nada sobre QLoRA
  (REQ-053).
- **No** se detecta olvido de 2–3 pp: con n=40 el MDE es 22 pp y con el conjunto
  completo (400) sería 7 pp.
- La precisión de 27,5 % de `qwen2.5:1.5b` en este conjunto es una observación
  con n=40; el IC de Wilson es ancho y no se interpreta como capacidad del modelo.
- El ruido del 10 % es de **este** modelo y **este** runtime; no se generaliza.

## 5. Qué desbloquea

| Antes | Ahora |
|---|---|
| R1: «no existe conjunto de control» | Conjunto de 400 ítems, validado, con hash y manifiesto; generador reproducible |
| REQ-048: mecanismo sin datos | Mecanismo + datos + corrida real de control nulo |
| Riesgo de falso rechazo | Detectado y corregido con `--null-control` |

## 6. Ampliación a 3.200 ítems (misma sesión)

Tras la primera revisión se generó el conjunto ampliado:

| Campo | Valor |
|---|---|
| Fichero | `experiments/forgetting/control-3200.jsonl` |
| Ítems | **3.200** |
| SHA-256 | `5add1c1b8614d4dda49e14cd356a336c8a4a60c07be13d5d07be990e1e01aef6` |
| Generador | `scripts/make_control_set.py --n 3200 --seed 20261209` |
| MDE (80 % potencia) | **≈2,47 pp** |
| ¿Alcanza el objetivo? | **Sí** (2,47 ≤ 2,5) |
| Validación | `lai forgetting-baseline … --write-manifest` → 3.200 válidos, manifiesto escrito |

Con esto, R1 deja de estar bloqueado por tamaño: la auditoría puede detectar
2,5 pp **si** el conjunto mide lo que se quiere medir. El límite declarado sigue
siendo que mide capacidades básicas, no conocimiento del mundo.

## 7. Siguiente paso honesto

Para detectar 2,5 pp hacen falta ≈3.136 ítems de conocimiento real. Opciones,
todas con decisión del operador:

1. Ampliar el conjunto sintético a 3.200 ítems (barato, pero sigue midiendo
   capacidades básicas, no conocimiento).
2. Incorporar C-Eval/CMMLU desde una copia local (requiere descarga: decisión de
   Regla 0).
3. Aceptar que la auditoría detecta solo olvido severo y declararlo así en cada
   informe (lo que hace hoy).
