# Revisión de diseño del modo jerárquico frente a la literatura (2026-12-08)

**Pregunta:** ¿está bien diseñado el modo jerárquico de lai?

**Método:** contraste de la implementación con los requisitos explícitos de dos
referencias verificadas, más una medición local. No se opina desde la intuición
del modelo (Regla 17); cada afirmación tiene código o medición detrás.

**Estado:** revisión de diseño. **No** es una medición de eficacia; esa queda
pre-registrada en `DOCS/PREREGISTRO_JERARQUICO_2026-12-08.md`.

---

## 1. Qué exigen las referencias (verificadas)

### ReCAP — NeurIPS 2025, arXiv:2510.23822

Del abstract (consultado en arxiv.org el 2026-12-08), tres mecanismos
constitutivos:

1. **plan-ahead decomposition**: «generates a full subtask list, executes the
   first item, and **refines the remainder**» → planificación *dinámica*.
2. **structured re-injection of parent plans**: «maintaining consistent
   multi-level context during recursive return» → continuidad entre niveles.
3. **memory-efficient execution**: «bounding the active prompt so costs scale
   **linearly with task depth**».

Y una advertencia literal: «hierarchical prompting methods often weaken
cross-level continuity or **incur substantial runtime overhead**».

### ROMA — arXiv:2602.01848

Del abstract, cuatro roles modulares obligatorios:

1. **Atomizer** — «which **decides whether a task should be decomposed**».
2. **Planner**.
3. **Executor**.
4. **Aggregator** — «compresses and **validates** intermediate results to control
   context growth».

Además: árboles de subtareas con dependencias, ejecución en paralelo y
trazabilidad jerárquica transparente.

---

## 2. Qué implementa lai

| Requisito de la referencia | Estado en lai | Evidencia |
|---|---|---|
| Planner (DAG) | ✅ | `planner.rs`, `PLAN.json` con pasos y dependencias |
| Executor determinista | ✅ | `execute_plan_steps` ejecuta `step.tool` + `step.arguments` (`commands.rs:1199`) |
| Verificación por paso | ✅ | `verification_engine` en cada paso (`commands.rs:~1358`) |
| **Atomizer** (decidir si descomponer) | ❌ **ausente** | `grep -rn "should_decompose\|atomize\|needs_decomposition"` → sin resultados |
| **Refine remainder** (re-planificar) | ❌ **ausente** | `grep -rn "replan\|refine_remainder"` → sin resultados |
| **Aggregator** cableado | ⚠️ existe pero **no se usa** | `aggregation.rs` (REQ-011) no se referencia en `commands.rs`/`planner.rs`/`hierarchy.rs` |
| Contexto acotado por profundidad | ⚠️ parcial | pasos son llamadas a herramientas, no turnos de LLM: el contexto no crece por paso, pero tampoco hay re-inyección de plan padre |

---

## 3. Medición: sobre-descomposición confirmada

Tarea `t1_merge` («crea `merge_intervals.py` con una función»), un solo archivo,
sin dependencias:

```
✅ Plan generated: 5 steps
 - Create merge_intervals.py   | tool: write_file
 - Validate syntax             | tool: run_command
 - Run linter                  | tool: run_command
 - Type checking               | tool: run_command
 - Run unit tests              | tool: run_command
```

**1 paso de trabajo + 4 de verificación.** No es descomposición de complejidad:
es un paso útil con cuatro comprobaciones alrededor. En una tarea de un archivo
no hay nada que descomponer, así que el planificador rellena con verificación.

Es exactamente el caso que el **Atomizer** de ROMA existe para evitar: decidir
que la tarea *no* debe descomponerse.

---

## 4. Bug corregido en esta revisión (bloqueaba el mecanismo)

**Síntoma:** el camino jerárquico fallaba en 4 de 5 tareas del conjunto actual.

**Causa** (`commands.rs`, puerta de tests): tras completar el plan se exigía un
framework de tests, y sin él se devolvía `Err`:

| Situación | Bucle clásico | Jerárquico (antes) |
|---|---|---|
| Sin framework de tests | «verificación omitida» (info) | **`Err` → fallo** |
| Tests fallan | aviso | `Err` → fallo |

Con 4 de 5 tareas sin `test_*.py` (verificado: solo `t4_fixbug` tiene
`test_stats.py`), el jerárquico **siempre** caía al bucle de reparación gastando
el presupuesto. El mecanismo nunca llegaba a evaluarse.

**Corrección:** «sin framework» ya no es fallo. Se informa y el juez externo
(`--verify` o el arnés) decide, igual que en el bucle clásico. Los tests que
fallan siguen siendo fallo.

**Resultado medido tras el arreglo** (`t1_merge`, mismo modelo y parámetros):

```
ℹ Plan completado sin tests de proyecto que lo verifiquen; verificación interna omitida
PLAN_STATUS:completed_no_tests
✅ Plan estructurado completado: 5 pasos
```

`verify.sh` del arnés → **`ok`**, código de salida 0. **El jerárquico resuelve la
tarea correctamente.** Antes, con el mismo binario, esta misma tarea caía al
bucle de reparación.

Se añade además `PLAN_STATUS:<estado>` para que el arnés registre qué mecanismo
se ejecutó realmente (Regla 18.3).

---

## 5. Veredicto de diseño

**El jerárquico no está mal diseñado, pero está incompleto respecto a la
literatura que lo inspira.** Tiene planner, executor y verificación por paso;
le faltan las tres piezas que las referencias señalan como constitutivas:

| Falta | Consecuencia medible | Referencia |
|---|---|---|
| Atomizer | Sobre-descomposición en tareas simples (5 pasos para 1 archivo) | ROMA |
| Refine remainder | El plan es estático: si un paso falla no se re-planifica, se aborta al fallback | ReCAP (i) |
| Aggregator cableado | Sin compresión/validación de resultados intermedios entre pasos | ROMA (4) |

Y dos problemas de integración ya documentados en el pre-registro: presupuesto de
iteraciones compartido (`commands.rs:1493-1503`) y timeout idéntico pese a ~2×
llamadas.

---

## 6. Correcciones propuestas (ordenadas por impacto)

1. **Atomizer** (alta): antes de planificar, decidir si la tarea requiere
   descomposición. Heurística barata y determinista: si la tarea menciona un solo
   archivo o no hay archivos en el workspace → no descomponer. Con LLM solo si la
   heurística no decide. Evita el coste del plan en el régimen donde no aplica.
2. **Refine remainder** (alta): tras cada paso, si falla, re-planificar los pasos
   restantes con el error observado (ya existe el bucle de reparación; falta
   aplicarlo *dentro* del plan, no solo como fallback completo).
3. **Aggregator** (media): cablear `aggregation.rs` entre pasos para validar y
   comprimir resultados intermedios.
4. **Presupuesto separado** (media): `--plan-budget` y `--repair-budget`.
5. **Timeout por variante** (baja, ya previsto en el pre-registro).

Ninguna de estas correcciones se aplica sin medir después (Regla 16), y el
criterio de éxito es el pre-registrado (Regla 18.4).

---

## 7. Lo que esta revisión NO afirma

- No afirma que el jerárquico sea mejor que el clásico. No hay medición que lo
  sostenga todavía.
- No afirma que las referencias «demuestren» que lai debe implementar estos
  roles: son diseños de terceros en otros dominios (agentes multi-paso,
  Robotouille, SEAL-0), no reproducidos por lai (Regla 17).
- El único resultado medido aquí es que **una tarea que antes fallaba ahora se
  resuelve**, y que el planificador genera 5 pasos para una tarea de 1 archivo.

## 8. Referencias (verificadas vía arxiv.org el 2026-12-08)

- Zhang, Chen, Xu, Pentland & Pei (2025). *ReCAP: Recursive Context-Aware
  Reasoning and Planning for Large Language Model Agents*. NeurIPS 2025.
  arXiv:2510.23822.
- Alzu'bi, Nama, Kaz, Eswaran, Chen, Khetan, Bala, Vu & Oh (2026). *ROMA:
  Recursive Open Meta-Agent Framework for Long-Horizon Multi-Agent Systems*.
  arXiv:2602.01848.
- Nosek et al. (2018), DOI 10.1073/pnas.1708274114; Simmons et al. (2011), DOI
  10.1177/0956797611417632 — para el pre-registro (Regla 18).

Assisted-by: DeepSeek V4.1 Flash Fast (refuseless)
