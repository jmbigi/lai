# LAI — Roadmap para hardware de gama extremadamente baja: inferencia frugal y entrenamiento viable

**Versión:** 2026-12-09 (integrada en el repositorio)
**Estado:** propuesta para revisión del operador. **No aprobada, no implementada.**
**Origen:** documento del operador (2026-12-09), corregido tras verificar sus
referencias una a una (`DOCS/VERIFICACION_REFERENCIAS_2026-12-09.md`).
**Ámbito:** agentes locales de programación, modelos compactos (1.5B–8B),
refinamiento de parches, inferencia frugal y adaptación/entrenamiento ligero en
equipos con 4–8 GB de RAM/VRAM compartida.

> **Reglas aplicables.** Regla 0 (soberanía local: sin dependencia obligatoria
> de cloud, API keys ni cuentas externas), Regla 4 (generación con modelo
> local), Regla 12 (toda cifra de capacidad es una estimación medida con
> denominador, IC de Wilson y n), Regla 13 (todo SWE run se registra en
> `swebench/data/registry.jsonl`), Regla 17 (cambios basados en evidencia
> trazable) y Regla 18 (equidad de hipótesis y pre-registro).

---

## 0. Cómo leer este documento

Este roadmap mezcla tres tipos de afirmación y **no se deben confundir**:

| Etiqueta | Significado |
|---|---|
| **MEDIDO (lai)** | Obtenido en este repositorio, reproducible con el comando citado. |
| **TERCEROS** | Cifra de un paper o blog, verificada como existente y atribuida correctamente, pero **no medida en lai**. |
| **NO VERIFICADO** | No se pudo confirmar la fuente o el dato. Se mantiene solo como hipótesis a comprobar. |

Ninguna cifra de terceros se presenta aquí como resultado del proyecto
(Reglas 12 y 17). Las probabilidades de éxito de la sección 5 son estimaciones
del autor del roadmap, no medidas.

---

## 1. Principios rectores

La conclusión central se mantiene: **en 4–8 GB, la arquitectura del agente y la
verificación determinista aportan más rendimiento efectivo que escalar el
modelo, y el entrenamiento solo es defendible como intervención de bajo coste
marginal, alta reversibilidad y medición inmediata.**

### 1.1 Tres correcciones epistemológicas

1. **Viabilidad técnica ≠ conveniencia estratégica.** Que un 7B con QLoRA de
   4 bits quepa en 8 GB (mínimo de 5 GB que reporta Unsloth, **TERCEROS**) no
   significa que entrenar sea la mejor inversión de tiempo frente a RECAP, KV
   `q8_0` o la calibración del router.
2. **El riesgo dominante en ajuste fino de gama baja es el olvido catastrófico,
   no el sobreajuste al dominio.** Zhang et al. (2026) miden −2,43 a −3,75 pp
   en preguntas objetivas con seis adaptadores encadenados (r=8, batch efectivo
   1), con caídas de hasta −12,3 pp en un subdominio (**TERCEROS, verificado**).
   La mitigación es **auditar con pruebas objetivas antes de desplegar**.
3. **Destilación y ajuste fino comparten el cuello de botella de memoria.**
   Un estudiante de 1.5B cabe con QLoRA en 4 GB de VRAM (Aryan, 2024/2025,
   **TERCEROS, verificado**); el profesor de 7B–14B no cabe en FP16 en el mismo
   equipo.

### 1.2 Reglas operativas de ingeniería frugal

- **Entrenar solo después de agotar inferencia y refinamiento.** RECAP, KV
  `q8_0` y la especulación medida tienen mejor relación impacto/esfuerzo.
- **Auditoría de olvido obligatoria antes de desplegar cualquier adaptador**
  (ver §2.4, con la corrección de potencia estadística).
- **Presupuesto acotado por diseño:** 4 horas de GPU por ciclo es una decisión
  de diseño del roadmap, **no un resultado medido**; se adopta como límite
  operativo y se revisará con la primera medición local.

---

## 2. Fundamento científico (con estado de verificación)

### 2.1 RECAP como refinador post-generación — **P0**

Luo et al. (2026), *Refine After Generation* (`arXiv:2608.13292`):
**TERCEROS, verificado**. Reduce los cambios totales medios de **+242,14 % a
+4,24 %** y los cambios netos de +348,24 % a −39,75 % respecto del parche del
desarrollador, preservando o mejorando hasta **42 instancias resueltas** en
cuatro sistemas anfitrión sobre SWE-bench Verified. Los baselines de prompting
y minimalidad reducen tamaño **a costa de perder 49–217 instancias**.

Regla de aceptación determinista (sin cambios respecto del documento original):

```text
p_final = p'  si  (P ⊕ p') ⊨ T
              ∧ Alcance(p') ⊆ Alcance_autorizado
              ∧ J(p', p) ≥ 0
          p   en caso contrario
```

**Salvaguardas no negociables:** prohibido modificar o debilitar pruebas;
prohibido alterar firmas públicas; conservar siempre `p` para reversión atómica.

> **Corrección de integración:** el roadmap original dice que el adaptador de
> RECAP «se entrena una vez en infraestructura externa». Eso es un uso de cloud
> para una pieza que se ejecuta en el flujo de `lai`, y **choca con la Regla 0**.
> Alternativas locales: (a) entrenar el refinador con `lai specialist` sobre
> datos propios; (b) usar primero un refinador **determinista** (limpieza de
> diffs, deduplicación de hunks, eliminación de cambios fuera de alcance) que no
> necesita modelo; (c) si se decide usar un adaptador de terceros, documentar la
> excepción y su procedencia. Ver REQ-049.

### 2.2 QLoRA de 4 bits en 4–8 GB

Evidencia **TERCEROS, verificada** en sus fuentes:

- Unsloth documenta **5 GB** como mínimo para QLoRA de 4 bits en 7B (Aquanode,
  2026); en la práctica, una comparación con contexto 1024 y batch 1 mide
  **11 GB / 3.400 tok/s** para Unsloth, 16 GB / 1.500 para Axolotl y 17 GB /
  1.400 para LLaMA-Factory (local-llm.net, 2026; cifras del autor del blog).
- Qwen2-1.5B se adaptó con QLoRA en **4 GB de VRAM** (Aryan,
  `arXiv:2412.17548`; capítulo Springer 2025).
- Un motor QLoRA nativo para DeepSeek-R1-Distill-Qwen-1.5B completó un
  diagnóstico de 40 pasos en una RTX 3060 Ti con perfil de 768 tokens sin OOM
  (Blanco, Zenodo `10.5281/zenodo.21134677`, 2026). El propio trabajo reporta
  deltas **positivos pero estadísticamente inciertos** en pass@1.

Protocolo mínimo propuesto para 8 GB (3B–7B):

| Parámetro | Valor | Justificación (fuente) |
|---|---|---|
| Cuantización base | 4-bit NF4 con doble cuantización | Reduce el 7B a ~3,5 GB (QLoRA, TERCEROS) |
| Rango LoRA (`r`) | 16 (nunca >16) | r=16 con batch efectivo 8 elimina el olvido que r=8/batch 1 provoca (Zhang et al.) |
| Batch efectivo | ≥8 por acumulación de gradientes | Ídem |
| Longitud de contexto | 512–768 tokens | 1024 ya implica 11 GB en 7B (TERCEROS) |
| `gradient_checkpointing` | Activado | Reduce activaciones (~20–30 % más tiempo) |
| Precisión de cómputo | bfloat16 | Estabilidad/memoria en GPU consumer |

Técnicas complementarias:

- **GaLore:** reduce estados del optimizador hasta **65,5 %** (`arXiv:2403.03507`,
  2024 — **TERCEROS, verificado**; el roadmap lo citaba como «GaLore AdamW,
  PyPI 2026»). El ahorro «8–32×» del documento original **NO VERIFICADO**. No
  reduce pesos ni activaciones: no sustituye a QLoRA, se combina.
- **ReLoRA:** validado en 60M–1,3B, no en 3B–7B. **No se recomienda** como
  intervención primaria.
- **Destilación:** vía P2; requiere decidir cómo se sirve el profesor (ver §8,
  Regla 0).

### 2.3 IFIM / FIM mínimo — **corrección de alcance**

Sun et al., *Extending Fill-In-the-Middle with Instructions for Steerable Code
Completion* (`arXiv:2509.24637`, Findings EMNLP 2026) — **TERCEROS,
verificado**. IFIM añade una sección de instrucción estructuralmente separada al
FIM; las ganancias se mantienen «across model scales from 1.5B to 7B» y con
«modest training cost», medidas sobre **un benchmark de 100 instrucciones
escritas por desarrolladores reales** y con foco en **adherencia a la intención
en autocompletado**.

> **Corrección:** el documento original extrapola esas ganancias al «benchmark
> privado de tareas de programación» del agente. IFIM **no mide** calidad de
> parches ni resolución de issues. Un piloto de IFIM debe evaluarse con su
> propia métrica (adherencia a instrucción / infilling), no con el benchmark SWE
> privado; usar este último sería un cambio de tarea no soportado por la fuente.

El corpus completo de 2,6B tokens de FIM mid-training (Wang et al.,
`arXiv:2607.12463`, **TERCEROS, verificado**; +2,8/+3,0 pp en 7B/14B y +3,2 pp en
Qwen3-8B sobre SWE-bench Verified) sigue siendo **prohibitivo** en 4–8 GB.

### 2.4 Auditoría de olvido: la corrección más importante

Zhang et al. (2026, `arXiv:2611.37140`) — **TERCEROS, verificado**:

- Seis adaptadores encadenados (r=8, batch efectivo 1) pierden **−2,43 a
  −3,75 pp** sobre **1.359** preguntas objetivas no contaminadas de C-Eval y
  CMMLU (McNemar exacto, p ≤ 0,039), con hasta −12,3 pp en Computer Networks y
  hasta −14,9 pp de deriva en formato.
- Reentrenar desde el base con **r=16 y batch efectivo 8** elimina el olvido
  (70,79 % vs 70,86 %, p=1,000) y mejora +2,87 pp sobre el modelo desplegado
  (p=0,0084).
- Un juez LLM de 144 ítems devuelve **61:61** y rechaza el modelo Pareto-superior.
- El análisis de potencia explica por qué: con N=144, el MDE al 80 % de potencia
  es **13,1–13,7 pp**; ganancias realistas de +5 pp requieren **N≈983**.

> **Corrección cuantitativa:** el documento original propone un conjunto de
> control de **100–200 preguntas** y afirma que será «lo suficientemente grande
> como para detectar una caída de ~2–3 pp». **No lo es.** El propio paper
> necesitó 1.359 ítems para detectar 2,4–3,75 pp con p ≤ 0,039; con 144 el MDE
> es ~13 pp. Un conjunto de 100–200 solo detecta caídas grandes y dará falsos
> negativos con las pequeñas.
>
> **Segunda corrección, calculada en `forgetting_audit::items_needed_for_pp`
> (2026-12-09):** la versión anterior de este documento decía «≥1.000 ítems» para
> 2–3 pp. También era optimista. Con la aproximación conservadora al 80 % de
> potencia: **1.000 ítems → MDE ≈4,0 pp**; para 2,5 pp hacen falta **≈3.136**;
> para 1 pp, **≈19.600**. Consecuencia operativa: el conjunto debe dimensionarse
> según el efecto que se quiera detectar, y el informe debe declarar su MDE en
> lugar de dar por hecho que detecta «lo pequeño».

Reglas derivadas:

- **Nunca decidir solo con un juez LLM.**
- **Comparar con McNemar exacto sobre ítems emparejados**, no solo exactitud
  agregada.
- **Rechazar** un adaptador que mejore en dominio pero pierda >1 pp en control
  (umbral del roadmap; con n pequeño se reporta también el IC).

Para el benchmark privado de programación se mantiene **n=15 como PRELIMINAR**
con Wilson agrupado (Regla 12), sin bloquear fases por esperar n=30.

### 2.5 Router de reparabilidad

Karim & Jamshidi (2026) — **TERCEROS, verificado**: póster de **workshop**
(ML for Systems, NeurIPS 2026), no artículo de conferencia principal. AUROC de
las features de incertidumbre para predecir reparabilidad: **0,531–0,569** en
GPT (mejor en Qwen: 0,644/0,679 en dos de cuatro datasets). Conclusión: la
reparabilidad es **específica del despliegue**.

Wang et al. (2026), *Signed Rescue Routing* (`arXiv:2609.07786`) —
**TERCEROS, verificado en el texto completo**: AUACC **0,6811** frente a
0,6716 del predictor de error y **0,6659** de entropía (Qwen3-4B→8B, 5.165
ejemplos de MMLU/HellaSwag/ARC-C). Predice rescate y daño por separado.

**Precaución adicional (válida):** un adaptador QLoRA puede cambiar la
distribución de reparabilidad del modelo base, así que **el router debe
recalibrarse tras cada adaptador desplegado**.

---

## 3. Plan de ejecución

### 3.1 Presupuestos anti-bucle

- **Reparación:** 2 intentos locales + 1 escalado condicional por tarea.
- **Entrenamiento:** 1 ciclo de QLoRA; **una sola repetición** si falla la
  auditoría de olvido. Sin barridos extensos en 4–8 GB.
- **Timeout:** 4 h de GPU por ciclo; si se excede, abortar y reevaluar.

### 3.2 Fases (con estado real en el repositorio)

| Fase | Prioridad | Objetivo | Entregable | Criterio de aceptación | Estado en lai (2026-12-09) |
|---|---|---|---|---|---|
| **0. Línea base, telemetría y auditoría de olvido** | **P0** | Congelar modelo cuantizado; piloto n=15; conjunto de control de olvido antes de entrenar | `registry.jsonl` + reporte PRELIMINAR + `forgetting_baseline.json` | Reproducibilidad exacta; control fijo y documentado | **Hecho parcial**: conjunto de 400 ítems con SHA-256 y manifiesto, `lai forgetting-baseline\|run`, control nulo medido (10 % de ruido del mismo modelo). **Ampliado (2026-12-11)**: `control_combined.jsonl` 5.224 ítems reales (MMLU+C-Eval), MDE 1,94 pp — meta ≈3.136 alcanzada; queda suite agéntica. |
| **1. Refinador determinista + RECAP** | **P0** | Limpieza de diffs y refinamiento post-generación | `patch_refiner`, `patch_comparator` | Cero regresiones; reducción medible de líneas/complejidad | **Hecho el refinador** (REQ-049): `patch_refiner.rs` + `lai patch refine\|compare`, 23 tests. RECAP sigue pendiente: requiere decisión de Regla 0. |
| **2. Memoria y contexto** | **P1** | Localización estática ≤8K; KV `f16` vs `q8_0`; especulación medida | `inference_optimization_report.md` | Menor tiempo por tarea sin exceder RAM/VRAM ni perder acierto | **Parcial.** `LAI_KV_CACHE_TYPE` y `--kv-cache-type` implementados; flag `--draft` existe; **no hay informe comparativo medido**. |
| **3. Router de reparabilidad** | **P1** | Reglas de escalado/abstención; medir `R_fallback` y `H_harm` | `router_calibration_report.md` | Reducción de coste o aumento neto de aciertos | **Parcial.** `repair_router.rs` clasifica fallos y propone estrategia; **no** enruta por reparabilidad observada ni mide daño. |
| **4. QLoRA de adaptación** | **P1** | Adaptador 4 bits con protocolo de 8 GB + auditoría de olvido | `adapter/` + `forgetting_audit_report.md` + pre/post | Mejora direccional sin pérdida >1 pp en control | **Parcial.** `specialist train/pipeline` delega en `llama-finetune` (CPU); **sin** QLoRA NF4, sin batch efectivo configurable, sin auditoría de olvido. |
| **5. IFIM / FIM mínimo** | **P2** | Piloto 500–2.000 instancias, solo si Fase 4 no degradó | `fim_experiment_report.md` | Mejora medible **en su métrica** sin degradar base | **No existe.** |
| **6. Destilación** | **P2** | Estudiante 1.5B desde profesor | `distillation_report.md` | Iguala o supera al base sin olvido >1 pp | **No existe**; además requiere decisión sobre el profesor (§8). |

> **Corrección sobre la Fase 4:** el documento original titula la fase
> «3B–7B» pero su nota crítica concluye que la mejor relación riesgo/beneficio
> es **1.5B–3B**. Se separa en dos objetivos: **4a (1.5B–3B, recomendado)** y
> **4b (7B, solo si el 3B es demostrablemente insuficiente)**.

---

## 4. Prioridades

| # | Acción | Respaldo | Impacto |
|---|---|---|---|
| 1 | Reportar n=15 como PRELIMINAR y definir el conjunto de control de olvido | El olvido se enmascara con métricas proxy (TERCEROS) | Alto: evita desplegar adaptadores dañinos |
| 2 | Refinador **determinista** de parches; RECAP después | RECAP reduce +242 % a +4,24 % (TERCEROS) | Alto: ataca verbosidad sin GPU de entrenamiento |
| 3 | QLoRA 4 bits sobre 1.5B–3B (r=16, batch efectivo ≥8) + auditoría | Viable en 4–8 GB (TERCEROS); r=16/batch 8 elimina el olvido | Medio-alto |
| 4 | KV `q8_0` como opción por defecto en equipos con RAM limitada | `-ctk q8_0` soportado por llama.cpp (verificado en docs) | Medio |
| 5 | Medir especulación (`--spec-draft-n-max`) antes de adoptarla | El blog citado **no** aporta el dato de aceptación en código | Medio: evita optimizar a ciegas |
| 6 | Router por reparabilidad observada y recalibración tras adaptadores | AUROC 0,53–0,57 de la incertidumbre (TERCEROS) | Medio |
| 7 | IFIM mínimo 500–2.000 instancias, con su propia métrica | Ganancias en 1.5B–7B (TERCEROS) | Bajo-medio, condicional |

---

## 5. Probabilidades de éxito (estimaciones, no medidas)

Las cifras siguientes son **juicio del autor del roadmap**. No son resultados de
lai ni intervalos de confianza; se mantienen como expectativas para planificar y
deben reemplazarse por mediciones (Regla 12) en cuanto existan.

| Intervención | Estimación | Nota |
|---|---|---|
| PRELIMINAR + RECAP | ~90 % de ejecución | No dependen de entrenamiento |
| QLoRA 1.5B–3B con auditoría | ~70–80 % | Ruido alto con pocos pasos |
| QLoRA 7B en 8 GB | ~50–60 % | Menos pasos viables, más riesgo de rechazo |
| IFIM mínimo | ~40–50 % | Puede no alcanzar significancia con 500–2.000 |
| Destilación | ~50–60 % | Depende de la calidad del profesor |

El riesgo principal **no** es «esperar n=30», sino **desplegar un adaptador sin
medir su olvido**. La Fase 0 es la intervención que más reduce el riesgo del
programa.

---

## 6. Integración con el código existente

| Pieza del roadmap | Módulo actual | Qué falta |
|---|---|---|
| Registro de mediciones (Fase 0) | `swebench/registry.py`, `lai_rust/src/estimate.rs`, `DOCS/REGISTRO_SWE.md` | Nada estructural; faltan corridas |
| Auditoría de olvido (Fase 0/4) | — | Todo: conjunto fijo, runner, McNemar |
| Refinador de parches (Fase 1) | `change_engine.rs`, `repair_engine.rs` | Limpieza determinista de diffs y comparador |
| KV cache (Fase 2) | `llm.rs` (`with_kv_cache_type`), `services.rs`, `main.rs` (`--kv-cache-type`), `LAI_KV_CACHE_TYPE` | Informe medido f16 vs q8_0 |
| Especulación (Fase 2) | `main.rs`/`commands.rs` (`--draft`) | Medición; validar que se pasa a llama.cpp |
| Router (Fase 3) | `repair_router.rs`, `stagnation.rs` | Features de reparabilidad y métricas de daño |
| Entrenamiento (Fase 4) | `specialist.rs`, `training.rs`, `training_pipeline.rs` (delega en `llama-finetune`) | QLoRA NF4 real, batch efectivo, r=16, auditoría |
| Datos verificados (Fase 4/5) | `specialist_data.rs` (rejection sampling con contratos) | Reutilizable para IFIM si se valida el contrato |

**Estado medido del proyecto:** `swebench/data/registry.jsonl` tiene **9 runs**;
el último registrado es `qwen3:1.7b` con 30 intentos, 2 evaluados y 1 resuelto
(3,3 %; IC 95 % [0,6 %; 16,7 %]). Solo Qwen3-8B tiene una medición previa de
8/62 (12,9 %, PRELIMINAR). **No hay ninguna medición de adaptadores QLoRA.**

---

## 7. Backlog ejecutable

Los requisitos están en `.docs/requirements/`:

| REQ | Título | Prioridad | Estado |
|---|---|---|---|
| REQ-048 | Auditoría de olvido obligatoria antes de desplegar adaptadores | P0 | **Implementado** (falta el conjunto de control) |
| REQ-049 | Refinador determinista de parches post-generación | P0 | **Implementado** |
| REQ-050 | Métricas y validación de entrenamiento | P1 | Implementado |
| REQ-053 | Protocolo QLoRA de 4 bits para equipos de 4–8 GB | P1 | Borrador |
| REQ-051 | Router por reparabilidad observada y recalibración | P1 | Borrador |
| REQ-052 | Piloto IFIM mínimo con métrica propia | P2 | Borrador |

> REQ-050 ya existe en código (`lai_rust/src/training_metrics.rs`); se documenta
> aquí porque la Fase 4 lo necesita para comparar corridas. El protocolo QLoRA es
> **REQ-053**, no REQ-050: ese identificador ya estaba en uso en el código.

Orden recomendado: REQ-049 (sin GPU, valor inmediato) → REQ-048 (habilita todo
lo demás) → REQ-053 → REQ-051 → REQ-052.

---

## 8. Contradicciones con las reglas del proyecto (decisión pendiente)

1. **Regla 0 vs entrenamiento externo.** El documento original asume entrenar el
   refinador de RECAP «en infraestructura externa» y servir al profesor de
   destilación «desde una API». Ambas cosas introducen dependencia de cloud para
   producir artefactos que luego usa `lai`. Opciones: (a) entrenar en local con
   `lai specialist`; (b) aceptar el artefacto de terceros como dato de entrada,
   documentando procedencia y licencia; (c) renunciar a la pieza. **Requiere
   decisión explícita del operador** (P1.23). Mientras no la haya, el backlog
   asume la opción (a)/(b) con el refinador determinista como primer paso.
2. **Regla 4 vs profesor remoto.** Servir al profesor desde una API externa no
   genera código del usuario, pero sí consume un modelo no local en el pipeline
   de entrenamiento. Debe declararse como excepción explícita (`--allow-remote`)
   o evitarse.
3. **Regla 12 vs probabilidades.** Las cifras de §5 no son estimaciones con
   denominador; se etiquetan como juicio y no deben citarse como medida.

---

## 9. Referencias (estado de verificación)

Detalle completo, con URL/DOI y qué se comprobó, en
`DOCS/VERIFICACION_REFERENCIAS_2026-12-09.md`.

| # | Referencia | Estado |
|---|---|---|
| 1 | Zhang, Fan (2026), *The Resolution Blind Spot*, `arXiv:2611.37140` | ✅ Verificada (título, autores, cifras) |
| 2 | Blanco (2026), *Memory-Constrained Reasoning*, Zenodo `10.5281/zenodo.21134677` | ✅ Verificada (preprint de tesis) |
| 3 | Aquanode (2026), *LLM Fine-Tuning Frameworks Compared* | ✅ Verificada (blog; 5 GB mínimo) |
| 4 | local-llm.net (2026), *Unsloth vs Axolotl vs LLaMA-Factory* | ✅ Verificada (blog; tabla 11/16/17 GB) |
| 5 | Sun et al. (2026), IFIM, `arXiv:2509.24637`, Findings EMNLP 2026 | ⚠️ Existe; el título citado era el nombre del método |
| 6 | GaLore, `arXiv:2403.03507` (2024) | ⚠️ Existe; el 65,5 % es del paper, no de «PyPI 2026»; «8–32×» no verificado |
| 7 | Blogs de gama baja (llama.vscode presets) | ✅ Verificada (blogs; no es una fuente primaria) |
| 8 | Aryan, *Resource-Aware Arabic LLM Creation*, `arXiv:2412.17548` | ⚠️ Existe; es **Springer 2025**, no «Taylor & Francis 2026» |
| 9 | [OI] (2026), *Why we no longer evaluate SWE-bench Verified* | ⚠️ Existe; el 59,4 % es de 138 problemas auditados (27,6 % del set); «~30 % en Pro» no verificado |
| 10 | Wang et al. (2026), *Function-Aware FIM as Mid-Training*, `arXiv:2607.12463` | ⚠️ Existe; primer autor es **Yubo Wang**, no «Liu, X.» |
| 11 | Luo et al. (2026), RECAP, `arXiv:2608.13292` | ✅ Verificada (título, autores, cifras) |
| 12 | Karim & Jamshidi (2026), *The Repairability Gap* | ⚠️ Existe; es **workshop** (MLForSys) de NeurIPS 2026 |
| 13 | Wang et al. (2026), *Signed Rescue Routing*, `arXiv:2609.07786` | ✅ Verificada (0,6811 vs 0,6659 en el texto completo) |
| 14 | Guía de KV-cache en llama.cpp | ✅ `-ctk/-ctv q8_0` documentado; el delta de perplejidad no se midió aquí |
| 15 | Intelligibberish (2026), *Speculative Decoding: Drafts, EAGLE-3, n-gram* | ⚠️ Existe; **no** contiene «aceptación ~0,15 en código» ni «n_max=2 más lento que n_max=1 en CPU» |
| 16 | Brown, Cai & DasGupta (2001), *Interval Estimation for a Binomial Proportion* | ✅ Verificada (`Statist. Sci. 16(2):101–133`) |

---

## 10. Qué falta para que este roadmap sea una medida y no una expectativa

1. Ejecutar la Fase 0 (conjunto de control + piloto n=15 reproducible).
2. ~~Implementar REQ-049~~ (hecho). Falta medirlo sobre parches reales de `auto`: hay que acumular una muestra y reportar la reducción con su n.
3. Medir KV `f16` vs `q8_0` en este equipo y registrar tiempo/memoria.
4. Implementar REQ-048 antes de cualquier QLoRA.
5. Solo entonces, REQ-053 con presupuesto de 4 h y auditoría previa.

---

## 11. Inferencia Activa (Active Inference) — Integración con el roadmap de gama baja

**Motivación:** La Regla 20 establece que LAI no debe confundir predicción de siguiente token (inferencia amortizada pasiva) con inferencia activa bajo el Principio de Energía Libre (FEP). En hardware de 4–8 GB, la inferencia activa aporta **exploración dirigida por incertidumbre (EIG)** que reduce drásticamente el contexto y los tokens necesarios (Regla 14), sustituyendo heurísticas ciegas ($\epsilon$-greedy, temperatura) por un término calculable de ganancia de información.

### 11.1 Cómo encaja en las fases existentes

| Fase del roadmap actual | Integración de Inferencia Activa |
|---|---|
| **Fase 0 (Línea base, telemetría, auditoría de olvido)** | Añadir métricas de VFE (sorpresa) y EIG por paso; registrar `free_energy_trace.jsonl` junto a `registry.jsonl`. |
| **Fase 1 (Refinador determinista + RECAP)** | El refinador determinista (REQ-049) es compatible: limpia diffs antes de que el bucle FEP evalúe $G(\pi)$. RECAP (si se decide local, Regla 0) sería un proponente de $\mathbf{B}'$ (transiciones refinadas). |
| **Fase 2 (Memoria y contexto: KV `q8_0`, especulación)** | **Alto impacto:** la acción epistémica (maximizar EIG) reduce la necesidad de contexto largo. Medir: tokens/tarea con EIG vs. sin EIG en benchmarks propios. KV `q8_0` amplía ventana; EIG la usa eficientemente. |
| **Fase 3 (Router de reparabilidad)** | Sustituir heurísticas de incertidumbre (entropía, AUROC 0.53–0.57 TERCEROS) por **EIG sobre causas raíz**: acciones de diagnóstico que maximizan $I(\text{Causa}; \text{Evidencia} \mid \pi)$. Recalibrar router tras cada adaptador (Fase 4) vía aprendizaje de $\mathbf{B}$. |
| **Fase 4 (QLoRA adaptación)** | El núcleo FEP aprende $\mathbf{A}, \mathbf{B}, \mathbf{D}$ online (Dirichlet conjugado) **sin GPU**. QLoRA solo para comprimir el modelo base si el tamaño del POMDP lo requiere. Auditoría de olvido (REQ-048) se extiende a: ¿el adaptador degrada la capacidad de inferencia activa (EIG en tareas de diagnóstico)? |
| **Fase 5 (IFIM / FIM mínimo)** | IFIM propone $\mathbf{B}_{\text{FIM}}$ (transiciones de infilling); FEP evalúa su EIG en tareas de completado. Métrica propia: adherencia a instrucción + ganancia de información. |
| **Fase 6 (Destilación)** | Estudiante 1.5B distila **política FEP** ($\pi^* = \arg\min G(\pi)$), no solo logits. Profesor = núcleo FEP + LLM proponente (Wen 2025). Requiere decisión Regla 0 sobre profesor. |

### 11.2 Nuevos REQs derivados (para `.docs/requirements/`)

| REQ | Título | Prioridad | Dependencia |
|---|---|---|---|
| REQ-054 | Núcleo Mínimo de Inferencia Activa (VFE/EFE/EIG en NumPy/Rust) | P0 | Fase 0 |
| REQ-055 | Criterio de Causalidad Epistémica (test laberinto en T automatizado) | P0 | REQ-054 |
| REQ-056 | LLM como Proponente de Modelos del Mundo (bucle hipótesis→refutación) | P1 | REQ-054, Fase 3 |
| REQ-057 | Reducción de Modelos Bayesiana sobre Hipótesis LLM | P1 | REQ-056 |
| REQ-058 | Router de Reparación por EIG (diagnóstico dirigido por información) | P1 | REQ-054, Fase 3 |
| REQ-059 | Métricas de VFE/EIG en Telemetría y Registro SWE | P1 | REQ-054, Fase 0 |

### 11.3 Validación empírica en 4–8 GB (Regla 12/18)

- **Laberinto en T (implementación NumPy de referencia, §3 del documento base):** éxito ≥ 95 % con EIG, ≤ 55 % sin EIG ($n \ge 200$, IC Wilson 95 %). Criterio de falsación: si con EIG=1.0 no supera 90 % en 200 episodios, revisar implementación.
- **SWE-bench piloto propio:** medir `(tokens/tarea, resueltas/intentadas)` con y sin bucle FEP en la misma muestra ($n \ge 30$ para comparar, Regla 12).
- **Gameworld 10k (VERSES AXIOM, TERCEROS):** referencia de eficiencia muestral ~3.175 pasos / 950K params vs DreamerV3 24.207 pasos / 420M. **No medido en LAI**; registrar como TERCEROS.
- **ARC-AGI-3 `ls20` (Chouhan 2026, TERCEROS):** bucle hipótesis→acción epistémica→refutación→revisión sin recompensa externa.

### 11.4 Alineación con reglas del proyecto

| Regla | Cómo se refuerza |
|---|---|
| **Regla 0** | Núcleo FEP 100 % local (NumPy/Rust), sin API cloud. LLM proponente opcional, local (Ollama/llama.cpp). |
| **Regla 4** | Generación de código de usuario sigue usando LLM local; FEP gobierna *qué* acciones tomar (exploración, diagnóstico, planificación). |
| **Regla 14** | EIG reduce tokens/contexto al dirigir la exploración a observaciones informativas. Medible: `lai tokens` con/sin FEP. |
| **Regla 16** | Criterio de causalidad epistémica (EIG=0 vs EIG=1) es evidencia de mejora real, no intuición. |
| **Regla 17** | Referencias primarias verificadas (Friston 2017, Da Costa 2020, Parr 2022, Champion 2025, Friston 2025/26, Wen 2025, Chouhan 2026, Heins 2022). |
| **Regla 18** | Pre-registro obligatorio: predicción (EIG>0 mejora éxito) y criterio de falsación (≤90 % en laberinto en T) **antes** de medir. |
| **Regla 19** | Núcleo FEP es simbólico/probabilístico (≤ 100 KB), no requiere LLM grande. Compatible con modelos ultra-ligeros como proponentes. |

---

## 12. Referencias de Inferencia Activa (añadidas a la tabla del §9)

| # | Referencia | Estado |
|---|---|---|
| 17 | Friston, FitzGerald, Rigoli, Schwartenbeck, Pezzulo (2017), *Active Inference: A Process Theory*, Neural Computation 29(1) | ✅ Verificada (DOI 10.1162/NECO_a_00912) |
| 18 | Da Costa, Parr, Sajid, Veselic, Neacsu, Friston (2020), *Active inference on discrete state-spaces*, J. Math. Psych. 99 | ✅ Verificada (DOI 10.1016/j.jmp.2020.102447) |
| 19 | Parr, Pezzulo, Friston (2022), *Active Inference: The Free Energy Principle in Mind, Brain, and Behavior*, MIT Press | ✅ Verificada (libro) |
| 20 | Champion, Bowman, Marković, Grześ (2025), *A concise mathematical description of active inference in discrete time*, J. Math. Psych. / arXiv | ⚠️ Existe (preprint/artículo); verificar DOI final |
| 21 | Friston, Da Costa, Tschantz, Heins, Buckley, Verbelen, Parr (2025/2026), *Active inference and artificial reasoning*, arXiv:2512.21129 / Nature Communications | ⚠️ Preprint / en revisión; citar como preprint |
| 22 | Wen (2025), *World Model Proposal and Iterative Falsification with LLMs and Active Inference*, arXiv preprint | ⚠️ Preprint; verificar versión final |
| 23 | Chouhan (2026), *Toward Turing's Child Machine: Active Inference with LLMs*, Zenodo (mayo 2026) | ⚠️ Preprint Zenodo; no peer-reviewed |
| 24 | Soothsayer Analytics & VERSES AI (2025–2026), *Third-Party Validation of AXIOM on Gameworld 10k* | ⚠️ Informe técnico terceros; no paper académico |
| 25 | Heins, Millidge, Demekas, Klein, Friston, Couzin, Tschantz (2022), *pymdp: A Python library for active inference*, JOSS 7(73) | ✅ Verificada (DOI 10.21105/joss.04098) |

---

## 13. Revisión 2026-12-16 — estado medido (sin cambiar las fases de entrenamiento)

Esta revisión **no** altera las fases 4/5/6 ni las decisiones de QLoRA,
destilación o IFIM. Actualiza el estado de las piezas de orquestación y
verificación que condicionan su evaluación.

| Pieza | Estado 2026-12-16 | Evidencia (medida local) |
|---|---|---|
| Tool calling en modelos pequeños | Fallback textual imprescindible | `qwen2.5-coder:7b` + Ollama 0.32.14: 0/105 `tool_calls` nativas; selección efectiva 100/105 = 95,2 % [89,3–97,9]; argumentos válidos 104/105 = 99,0 % [94,8–99,8] |
| Sonda de capacidad (`doctor --strict`) | Distingue nativo / texto / ninguno | Antes aceptaba el campo `tools` sin comprobar la conducta; corregido |
| Verificación formal | Integrada en la puerta de `auto` | Z3 real, e2e 2/2: `(assert false)` acepta, `(assert true)` rechaza; fail-closed si falta el binario |
| Estancamiento | Identidad de fallo y parada por parches irrelevantes | Batería e2e n=30: 10/10 converge, 10/10 parche idéntico, 10/10 `StopBranch` en el cuarto intento |
| Trazabilidad | `task_id` + `gen_ai.*` en `LlmCall` | Test e2e sobre `telemetry.jsonl` real |

**Implicaciones para 4–8 GB:**

1. **PA-Tool (esquemas/alias para tool calling nativo) queda pospuesto** mientras
   el endpoint no emita `tool_calls` nativas; optimizar esquemas no cambiaría el
   camino real. Primero, mejorar el parser y medir argumentos/ejecución.
2. El coste de la puerta formal es **cero** en tareas sin artefactos formales
   (`.dfy`, `.smt2`, `.tla`), por lo que puede dejarse activa por defecto.
3. Las mediciones de tool calling son de **selección y argumentos aislados**, no
   de ejecución end-to-end; no se extrapolan a la tasa de resolución SWE.

Referencias: `DOCS/CAMBIOS_2026-12-16_TOOLCALL_MEDICION.md`,
`DOCS/CAMBIOS_2026-12-16_CASCADA_FORMAL.md`,
`DOCS/CAMBIOS_2026-12-16_ESTANCAMIENTO_OBSERVABILIDAD.md` y
`DOCS/PUNTAJES_PROGRAMACION_AUTONOMA.md` (Regla 21).
