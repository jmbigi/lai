# Agenda de investigación y aportes (2026-12-08)

**Pregunta:** ¿qué investigación y qué aportes concretos acercan a lai a los
objetivos de su plan maestro?

**Método:** cada línea parte de una **brecha medida** en el propio repositorio,
cita **referencias verificadas**, declara **factibilidad** en el hardware real y
formula una **predicción falsable** (Regla 18.4). Nada se propone «porque suena
bien» (Regla 17).

**Nota de vigencia.** `ROADMAP.md` es histórico: describe un stack
`docker-compose` que «no forma parte del lai actual» (aviso del propio archivo).
El roadmap vigente es `DOCS/PLAN_MAESTRO_ESTADO.md`, cuya hipótesis central es:
*en hardware de gama baja la capacidad efectiva viene de la descomposición en
niveles + especialización + orquestación determinista, no del número de
parámetros.*

---

## Estado medido (punto de partida honesto)

| Pilar | Evidencia | Estado |
|---|---|---|
| SWE-bench Qwen3-8B | 8/62 = 12,9 % (PRELIMINAR, Regla 12) | único modelo medido |
| Varianza del arnés | sd 11,5 pp (clásico) / 23,1 pp (jerárquico) | ✅ medido 2026-12-08 |
| A/B jerárquico | IC solapados (30,1–75,2 vs 11,7–54,6) | sin conclusión |
| Especialista 0.5B | pipeline train→quantize→validate, acc=1.00 (n=3) | sin experimento controlado |
| Modo jerárquico | 2 bugs corregidos hoy (sin framework, panic en parser) | mecanismo no medido aún |

---

## Línea 1 — Completar el diseño jerárquico (prioridad máxima)

**Brecha medida.** Revisión de hoy (`DOCS/REVISION_DISENO_JERARQUICO_2026-12-08.md`):
lai tiene Planner + Executor + verificación por paso, pero **le faltan tres
piezas que las referencias señalan como constitutivas**:

| Pieza | Evidencia de ausencia | Referencia |
|---|---|---|
| **Atomizer** (decidir *si* descomponer) | `grep should_decompose` → 0 resultados; medido: 5 pasos para una tarea de 1 archivo (1 trabajo + 4 verificaciones) | ROMA, arXiv:2602.01848 |
| **Refine remainder** (re-planificar) | `grep replan\|refine_remainder` → 0 resultados; el plan es estático | ReCAP, arXiv:2510.23822 |
| **Aggregator cableado** | `aggregation.rs` existe (REQ-011) pero no se referencia en el camino del plan | ROMA |

**Aportes concretos:**

1. **Atomizer determinista** (barato, sin LLM): si la tarea menciona un solo
   archivo o el workspace no tiene código → no descomponer. Con LLM solo si la
   heurística no decide.
2. **Re-planificación acotada**: al fallar un paso, regenerar solo los pasos
   restantes con el error observado (el bucle de reparación ya existe; falta
   aplicarlo *dentro* del plan).
3. **Cablear `aggregation.rs`** entre pasos.

**Predicción falsable:** con Atomizer, las tareas de un archivo bajan su latencia
≥40 % sin perder tasa de resolución. Si no baja, el Atomizer no aporta y se
descarta.

---

## Línea 2 — El experimento que la hipótesis necesita: 0.5B especializado vs 8B

**Brecha medida.** El plan maestro lo declara pendiente: «Experimento
especializado 0.5B vs 8B generalista sobre la misma muestra». El pipeline existe
(`experiments/especializacion/`) y el modelo ajustado está en disco (1,9 GB ft +
380 MB q4_k_m), pero **nunca se comparó**.

**Por qué es la línea de mayor valor:** es la única que pone a prueba la tesis
central del proyecto (especialización > tamaño) con una medición local y
reproducible.

**Referencias (verificadas, externas, no reproducidas):** phi-1
(arXiv:2306.11644) y la encuesta de SLM para sistemas agénticos
(arXiv:2510.03847) sostienen que modelos pequeños con datos curados y
restricciones de esquema pueden ser suficientes en tareas acotadas.

**Aporte:** ejecutar el A/B con el mismo arnés y la misma muestra, con n derivado
de la varianza medida (no un 30 genérico), y publicar el resultado sea cual sea.

**Predicción falsable:** el 0.5B especializado no supera al 8B generalista en
tasa bruta, pero lo iguala o supera en las tareas de su distribución con menor
latencia. Si no lo iguala en ninguna, la especialización no compensa.

---

## Línea 3 — Reducir el ruido antes de ampliar muestras

**Brecha medida.** sd de 11,5–23,1 pp entre corridas idénticas: la dispersión es
del orden de la diferencia buscada. El pre-registro ya exige fijar temperatura y
separar timeouts.

**Aportes:**

1. `LAI_TEMPERATURE=0` declarado y fijo en todos los experimentos (la ablación
   `temp0` midió 2/3 igual que base pero +58 % de latencia: es una decisión de
   coste, no de precisión).
2. Semilla fija donde el runtime lo permita.
3. Separar `TIMEOUT` de `FALLO` (ya hecho en el arnés) y reportar éxito por
   minuto.

**Predicción falsable:** con temperatura 0 y timeouts separados, la sd baja de
23 pp a <10 pp. Si no baja, la fuente de ruido es otra y hay que buscarla.

---

## Línea 4 — Inferencia más barata en hardware de gama baja

**Brecha medida.** `lai tokens audit` sobre ventana de 32768: perfil `full` =
4195 tok (12,8 %) de coste fijo; `lazy` = 6,8 %; `bash` = 0,8 %. Y la
documentación ya reconoce que la decodificación especulativa y la cuantización
de KV no se explotan del todo.

**Referencias:** la propia documentación del proyecto
(`DOCS/SPECULATIVE_DECODING.md`) y la de llama.cpp; las cifras externas de
aceleración (EAGLE-3, MTP) **no están reproducidas por lai** y se citan como
diseño, no como resultado.

**Aportes medibles (sin salir de local):**

1. Medir `LAI_KV_CACHE_TYPE=q8_0` vs `fp16`: contexto efectivo y velocidad, con
   el mismo arnés. Ya existe la variable en `services.rs`.
2. Medir `--profile lazy` vs `full` en las mismas tareas: cuánto contexto se
   ahorra y si baja la tasa.
3. Medir decodificación especulativa si hay un borrador disponible localmente.

**Predicción falsable:** `q8_0` duplica el contexto efectivo con <5 % de pérdida
de tasa en las tareas actuales. Si la pérdida es mayor, no compensa.

---

## Línea 5 — Verificación como señal de primera clase

**Brecha medida.** El modo clásico ya corre tests, pero el resultado de tests
**no se usa para enrutar ni para elegir especialista**; solo informa. Y hoy
mismo, la puerta de tests del jerárquico era más estricta que la del clásico y
bloqueaba el mecanismo (bug corregido).

**Referencia:** el pre-registro y la Regla 18; la literatura de
verificación-ejecutable se cita en `DOCS/PROPUESTAS_MEJORA_2026-12-08.md`
(sugerencia 9) como dirección, **sin cifras reproducidas por lai**.

**Aporte:** registrar por corrida `tests_run`, `tests_passed`, `patch_aplicado`
y usarlo como etiqueta de éxito en el registry (Regla 13), de modo que la
reparabilidad se pueda estimar empíricamente.

---

## Línea 6 — Energía local reproducible

**Brecha medida.** La documentación etiqueta honestamente «no hay medición de
energía, solo estimaciones», aunque `DOCS/PLAN_MAESTRO_ESTADO.md` registra que
RAPL ya es legible y un test mide energía real (`real_rapl_energy`).

**Aporte:** exponer `--energy-backend rapl` en la medición y reportar joules por
token con su contexto (hardware, cuantización, longitud de contexto, frío/caliente).

---

## Orden recomendado (coste/beneficio)

| # | Línea | Coste | Valor |
|---|---|---|---|
| 1 | Línea 1 (Atomizer + refine + aggregator) | medio | desbloquea la hipótesis central |
| 2 | Línea 2 (0.5B vs 8B) | alto (GPU) | prueba la tesis del proyecto |
| 3 | Línea 3 (reducir ruido) | bajo | hace que las demás sean concluyentes |
| 4 | Línea 4 (inferencia) | bajo-medio | viabilidad en gama baja |
| 5 | Línea 5 (verificación como señal) | bajo | trazabilidad |
| 6 | Línea 6 (energía) | bajo | honestidad de la narrativa |

---

## Reglas que gobiernan esta agenda

- **Regla 12:** toda cifra con `n`, intervalo y contexto.
- **Regla 16:** ningún cambio sin diagnóstico y sin medición posterior.
- **Regla 17:** cada propuesta cita fuente verificable; las cifras externas se
  marcan como no reproducidas.
- **Regla 18:** pre-registro antes de medir; falsación honesta; sin fallback
  silencioso.

## Referencias verificadas (arxiv.org, 2026-12-08)

- ReCAP — arXiv:2510.23822 (NeurIPS 2025).
- ROMA — arXiv:2602.01848.
- SLM for agentic systems — arXiv:2510.03847.
- phi-1 (Textbooks Are All You Need) — arXiv:2306.11644.
- Least-to-Most — arXiv:2205.10625; Plan-and-Solve — arXiv:2305.04091;
  STaR — arXiv:2203.14465.
- Pre-registro: DOI 10.1073/pnas.1708274114; DOI 10.1177/0956797611417632.

Todas son **diseño externo**, no resultados de lai.

Assisted-by: DeepSeek V4.1 Flash Fast (refuseless)
