# Diseño: escalera de dificultad calibrada (~50 %) para la categoría 14 (2026-12-24)

**Reglas:** 0, 12, 15, 17, 18, 21, 22, 24, 25, 26, 34, 35.
**Estado:** banco en construcción; mediciones pendientes.
**No sube la nota por sí solo.** 14 sigue en **45/100**.

## 1. Problema que resuelve

Con el arnés actual (Agentless block, una respuesta, ~60 líneas de contexto) **nadie
resuelve**: 4 modelos locales ≤3B dan 0/5 y un modelo cloud free genera 5/5
parches y resuelve 0/5. Ese protocolo está **descalibrado** (Regla 35): no mide
capacidad, mide un defecto de formato. Sin un banco de dificultad **intermedia**
no hay forma de saber si un cambio mejora algo.

## 2. Fundamento (Reglas 17 y 25)

- **Localización primero en ≤3B.** *How Do Small Coding Agents Use Code Graphs
  and Embeddings?* (`arXiv:2610.33958`, preprint): con modelos 0,6B–32B, las
  herramientas de grafo/embeddings mejoran la localización **sobre todo entre
  1,7B y 4B**, y **un salto extra de grafo reduce a la mitad** la probabilidad de
  localizar. Implicación: el presupuesto debe gastarse en localización exacta,
  no en más contexto.
- **Dificultad informativa en 30–70 %.** *Efficient Benchmarking of AI Agents*
  (`arXiv:2603.23749`, preprint): conservar tareas con tasa de acierto 30–70 %
  maximiza la información sobre la habilidad latente (IRT); cerca del 50 % la
  tarea discrimina más.
- **El andamiaje pesa.** Análisis secundarios de 2026 atribuyen hasta ~28 puntos
  de diferencia al *scaffold* con el mismo modelo; son fuentes secundarias, se
  citan como contexto, no como medición.
- **Oráculo.** `arXiv:2310.06770` (SWE-bench): el denominador y el oráculo
  ejecutable son parte del método, no un detalle.

**Limitación declarada (Regla 25):** las fuentes son preprints de Europa/EE. UU.;
no hay evidencia local de la curva 0,6B–32B y no se presenta ninguna cifra
externa como resultado de lai.

## 3. Diseño del banco

Banco de **desarrollo**, no la puerta SWE:

| Elemento | Decisión |
|---|---|
| Corpus | Código público del propio proyecto (`scripts/`, `swebench/`) con **tests públicos** |
| Generación | Mutación determinista de la función objetivo (operadores: `==/!=`, `<=/<`, `and/or`, `True/False`, literal ±1) |
| Validez | Se conserva la tarea solo si el original pasa y el mutante **rompe** el test (test con capacidad de detección) |
| Niveles | L1 = 1 mutación + mensaje de fallo; L2 = 2 + test público; L3 = 3 + cabecera del módulo |
| Puntuación | `pytest` del test público tras sustituir la función (AST, `scoped_repair.replace_function`) |
| Aislamiento | Copia mínima (`scripts/`, `tests/`, `swebench/`, `pyproject.toml`) en temporal |
| Prohibido | Tests ocultos, `FAIL_TO_PASS`, parche gold en el prompt, ajuste tras ver el resultado |

Comandos:

```bash
python3 experiments/calibration_ladder/build_tasks.py
python3 experiments/calibration_ladder/run_ladder.py --tasks experiments/calibration_ladder/tasks.jsonl \
  --provider openrouter --model deepseek/deepseek-v4.1-flash-1214 --out ref-deepseek.jsonl
python3 experiments/calibration_ladder/run_ladder.py --provider ollama \
  --model lai-v10-3b-chat:latest --out local-3b.jsonl
```

## 4. Criterio de calibración (Regla 35)

1. Medir la referencia en L1–L3.
2. Conservar como **banco calibrado** los niveles con tasa en **30–70 %**.
3. Si ningún nivel cae en la banda, se ajusta el contexto (más o menos
   información), **no** el modelo.
4. Ese banco es el umbral legítimo para el 3B local: `T ≤ R` con `R` medida.
5. **No** sustituye la puerta de 29: la nota 14 sigue exigiendo SWE real pareado
   (Reglas 12/21/22).

## 5. Resultados

### 5.1 Banco L1–L3 (n=20: L1 9, L2 7, L3 4)

| Modelo | L1 | L2 | L3 | Total | En banda 30–70 % |
|---|---:|---:|---:|---:|---|
| `deepseek-v4.1-flash-fast` (ancla, refuseless) | **9/9 = 100 %** [70–100] | **5/7 = 71 %** [36–92] | **2/4 = 50 %** [15–85] | **16/20 = 80 %** [58–92] | L3 (50 %), L2 borde |
| `openrouter/free` (control) | 6/9 = 67 % [35–88] | 1/7 = 14 % [3–51] | 2/4 = 50 % [15–85] | 9/20 = 45 % [26–66] | L1, L3 |
| `lai-v10-3b-chat` (local ≤3B) | **5/9 = 56 %** [27–81] | 1/7 = 14 % [3–51] | **0/4 = 0 %** [0–49] | 6/20 = 30 % [15–52] | L1 |

Intervalos de Wilson 95 %.

**Lectura (Regla 18, predicciones pre-registradas):**

- **H1 (monotonía): no falsada en el ancla** (100 ≥ 71 ≥ 50). En
  `openrouter/free` sí se rompe (L2 14 % < L3 50 %), atribuible al router
  variable y a respuestas truncadas.
- **H2 (banda 30–70 %): confirmada.** El ancla cae en **50 %** (L3) y el 3B en
  **56 %** (L1): existen niveles informativos.
- **H3 (brecha de tamaño): confirmada.** El 3B queda por debajo del ancla en
  **todos** los niveles; la mayor diferencia está en L3 (**0 % vs 50 %**) y en el
  total (**30 % vs 80 %**).
- **Hallazgo accionable:** el 3B **sí** repara un defecto único (56 % en L1),
  pero **colapsa con 3 defectos simultáneos** (0 % en L3). El cuello no es
  "no sabe programar", es **no sostener múltiples correcciones a la vez**.
- **Limitación:** L2 (n=7) y L3 (n=4) tienen IC anchos; se necesita n≥8 por
  nivel antes de fijar umbral definitivo.

**Consecuencia (Regla 35):** existe un protocolo donde la referencia acierta
~50 %, así que **sí hay un umbral legítimo** para medir al 3B. El `0/29` del
protocolo de bloque sigue **descalibrado** para rechazar.

### 5.2 Corridas del ancla en SWE-bench (29)

| Corrida | Estado | Resueltas |
|---|---|---|
| `anchor29-20261224` (`deepseek-v4.1-flash-1214` vía OpenRouter) | **inválida**: HTTP 402 sin créditos desde la tarea ~6 | no computa |
| `anchor29ref-20261224` (`deepseek-v4.1-flash-fast`, refuseless) | en curso | pendiente |
| `anchor29free-20261224` (`openrouter/free`) | en curso | pendiente |

## 6. Qué decisión habilita

- **Si la referencia cae en 30–70 % en algún nivel:** existe un umbral honesto;
  se mide el 3B ahí y se obtiene la primera señal discriminativa para decidir si
  el camino es datos, arnés o modelo.
- **Si ningún nivel cae en la banda:** el banco no discrimina y se declara; se
  ajusta el diseño (contexto/operadores) antes de gastar más GPU.

Assisted-by: DeepSeek V4.1 Flash (opencode)
Revisado-por: pendiente de revisión humana
