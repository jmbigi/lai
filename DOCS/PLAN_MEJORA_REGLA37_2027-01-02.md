# Plan de mejora de la Regla 37 (2027-01-02)

- **Estado:** aprobado explícitamente por el operador humano el 2027-01-02
  para documentación y ejecución por fases.
- **Objeto:** Regla 37 — modelos locales y entrenados de LAI para mejorar el
  desarrollo propio de LAI.
- **Reglas aplicables:** 0, 4, 10, 12, 14, 15, 16, 17, 18, 19, 21, 22, 23,
  24, 25, 26, 27, 28, 29, 30, 31, 32, 33, 34, 35, 36, 37, 38 y 39.
- **Naturaleza:** plan operativo verificable; no modifica el texto de la
  Regla 37 ni las notas del tablero oficial de 20 categorías (Regla 21).
- **Regla 0:** todo el plan es local-first, sin nube obligatoria, API keys ni
  cuentas externas. Las fuentes externas son evidencia de contexto (Reglas
  17/25/36), nunca oráculo ni dependencia de ejecución.

## 1. Resumen ejecutivo

La Regla 37 ya existe en la documentación y está declarada en los artefactos
normativos. Su brecha no es de definición sino de **cumplimiento operativo
verificable**: faltan tareas reales de desarrollo de LAI en la evaluación,
evidencia reciente y portable de uso, un ledger trazable y un checker
determinista que distinga un cumplimiento real de la simple presencia de la
palabra «Regla 37».

Este plan convierte la Regla 37 en un ciclo de auto-mejora local con oráculo
determinista:

```
observar uso y fallos reales de LAI
  -> minar y clasificar con oráculo (tests, compilador, checkers)
  -> atribuir causa y priorizar UNA hipótesis
  -> pre-registrar métrica, n, umbral y criterio de parada (hash)
  -> candidato de bajo riesgo (arnés/memoria/regla/skill/prompt)
     o adaptador LoRA/QLoRA local <=3B
  -> evaluación pareada base vs candidato
     (guardianes congelados + tareas reales + holdout)
  -> compuerta: Regla 39 + no regresión + estadística + seguridad + humano + rollback
  -> registro en routing medido y uso real en LAI con ledger local
  -> revisión longitudinal (30 días / Regla 32)
  -> promover, iterar, congelar o retirar
```

**Criterio de éxito:** los cinco procesos del numeral 2 de la Regla 37 tienen
(a) artefacto versionado, (b) evidencia local reciente de uso en una tarea
real de desarrollo de LAI y (c) verificación determinista en el checker. El
puntaje 77/100 citado en la revisión previa no es una nota oficial y solo
podrá actualizarse por la vía de la Regla 32 con evidencia verificable.

## 2. Diagnóstico de brechas (2027-01-02)

| Proceso Regla 37 | Artefacto actual | Evidencia local existente | Brecha principal |
|---|---|---|---|
| (a) Servicio de especialización con KPIs y promoción sin regresión (Regla 30) | `scripts/training_service.py`, `registry.jsonl`/`kpis.json` en host Linux | Adaptadores v1–v15; `training_service.py` implementa pre-registro SHA-256, QLoRA/LoRA, evaluación pareada base vs adaptado, `decide` y `promote` | En este host Windows no existen `registry.jsonl` ni `kpis.json`; los guardianes son en su mayoría tareas atómicas/sintéticas; no hay snapshot portable ni evidencia reciente de una tarea real de LAI a nivel repositorio |
| (b) Evaluación en tareas reales antes de adoptar (Reglas 19/26/35) | `experiments/agentic_ab`, `experiments/especializacion`, `scripts/check_regla39_hola.py` | v15 CUMPLE Regla 39 (n=2 PRELIMINAR); LoRA 0.5B +13–15/96 en guardianes; 1.5B sin ganancia; Qwen3-8B SWE real 8/62 = 12.9 %; qwen3:1.7b 1/30 = 3.3 % | No existe suite congelada de tareas reales de desarrollo de LAI (revisión, reparación, planificación, edición, localización, tool routing) con oráculos deterministas y split train/dev/holdout; no hay 3 semillas para todos los candidatos ni transferencia SWE demostrada en ≤3B |
| (c) Registro en routing medido y selección por capacidad | `lai_models.json`/`LAI_MODEL_REGISTRY`, mediciones de routing | H5 multilingüe fue negativo: 1.7B 15/30 y 1/30 frente a 7B 29/30 y 30/30; el router eligió 7B sin ahorro | No hay perfiles medidos por adaptador y dominio conectados al uso cotidiano; riesgo de elegir por nombre o tamaño en vez de por evidencia |
| (d) Herramientas neuronales integradas y activas | DeBERTa/tool classifier, embeddings/repomap, localizer BM25, RAG/memoria, inferencia activa | Evidencia dispersa en experimentos y gobernanza | No hay ledger único de uso real por herramienta/modelo; no se puede demostrar frescura ni cobertura de uso en el desarrollo de LAI |
| (e) Revisión periódica del cumplimiento (Regla 32) | `scripts/progress_review.py`, `scripts/check_metarules.py` | `progress_review.py --check` da CUMPLE con aviso por KPIs ausentes; `check_metarules.py` solo exige la aguja «Regla 37» en documentos | No existe verificación operativa de los cinco procesos, de la frescura de la evidencia ni de la cadena pre-registro → evaluación → decisión → rollback |

### 2.1 Riesgos técnicos identificados por la investigación

- **Autoevaluación sesgada:** los evaluadores LLM reconocen y favorecen sus
  propias generaciones (Panickssery et al., 2024); la autocorrección intrínseca
  sin feedback externo no mejora de forma fiable el razonamiento y puede
  degradarlo (Huang et al., 2024).
- **Decaimiento del auto-aprendizaje:** en modelos pequeños, el juicio propio
  puede mejorar al principio y decaer después; si el usuario no ve el resultado
  real, las lecciones pueden reforzar fallos (Kongsilp, 2026a). Las notas o la
  recuperación enseñan poco cuando el modelo no puede resolver la tarea; el
  ajuste fino ayuda, pero puede no transferir a herramientas fuera de
  distribución (Kongsilp, 2026b).
- **Colapso por datos recursivos:** entrenar de forma indiscriminada con datos
  generados por el propio modelo causa degeneración (Shumailov et al., 2024).
- **Erosión de capacidades:** la auto-evolución no es monótona; puede perder
  capacidades previas mientras mejora otras (Yu et al., 2026).
- **Memoria que transfiere negativamente:** las trazas crudas pueden causar transferencia
  negativa entre dominios; los resúmenes abstractos transfieren mejor (Kim et
  al., 2026).
- **Actualizar el arnés no equivale a obtener beneficio:** el beneficio del
  arnés no es monótono con la capacidad del modelo; los modelos débiles pueden
  no activar o no seguir el artefacto aprendido (Lin et al., 2026).
- **Riesgo de seguridad y auto-modificación:** se aplican Reglas 23, 29 y 30:
  sandbox, mínimo privilegio, aprobación humana, rollback probado y ninguna
  auto-promoción de cambios sensibles o irreversibles.

## 3. Fundamentos científicos y límites (Reglas 17, 24, 25, 35, 36)

Las fuentes se consultaron en línea y se catalogan en
`DOCS/FUENTES_GLOBALES_2026-12-17.md` (adición 2027-01-02). La tabla siguiente
resume las fuentes principales; todas las cifras externas son **contexto**, no
resultados de LAI.

| Región | Fuente (autores, año, tipo) | Enlace / DOI | Implicación para el plan |
|---|---|---|---|
| Asia (China/Japón/etc.) + EE. UU./Reino Unido | Gao et al., *A Survey of Self-Evolving Agents*, 2026, TMLR | arXiv:2507.21046 | Marco what/when/how; memoria, herramientas, arquitectura, seguridad y co-evolución |
| Canadá/Japón | Zhang et al., *Darwin Gödel Machine*, 2026, preprint | arXiv:2505.22954 | Evolución abierta de agentes de código; requiere sandbox y supervisión humana. Cifras con modelos frontera, no transferibles sin medición local |
| EE. UU./Reino Unido | Huang et al., *LLMs Cannot Self-Correct Reasoning Yet*, ICLR 2024 | arXiv:2310.01798 | El oráculo externo es obligatorio; no aceptar auto-corrección como prueba |
| EE. UU. | Yuan et al., *Self-Rewarding Language Models*, ICML 2024 | arXiv:2401.10020 | Auto-recompensa viable a gran escala (70B); no extrapolar a ≤3B |
| EE. UU. | Panickssery et al., *LLM Evaluators Recognize and Favor Their Own Generations*, 2024, preprint | arXiv:2404.13076 | Evitar juez único auto-generado; usar tests deterministas/cegados |
| Reino Unido | Robeyns et al., *A Self-Improving Coding Agent* (SICA), 2025, preprint | arXiv:2504.15228 | Auto-edición de política/arnés sin gradientes; 17 %→53 % en subconjunto SWE-bench Verified con modelo frontera |
| EE. UU. | Zweiger et al., *Self-Adapting Language Models* (SEAL), 2025, preprint | arXiv:2506.10943 | Self-edits y recompensa de rendimiento posterior; requiere verificación local |
| China/EE. UU./Reino Unido | Zhao et al., *Absolute Zero*, 2025, preprint | arXiv:2505.03335 | Auto-propuesta de tareas con ejecutor de código como recompensa verificable |
| China/EE. UU. | Yin et al., *Gödel Agent*, ACL 2025 | arXiv:2410.04444 | Auto-referencia con objetivos; no implica permiso de auto-modificación sin control |
| Reino Unido/Canadá | Shumailov et al., *AI models collapse...*, Nature 2024 | DOI 10.1038/s41586-024-07566-y | Obligatorio dato real verificado y filtros; evitar auto-consumo recursivo |
| India | Kakade et al., *Polaris*, ACL 2026 Findings | arXiv:2603.23129 | Policy repair para SLM (7B) con parches pequeños y auditables; mecanismo transferible, modelo >3B |
| EE. UU. | Ling et al., *PACE*, 2026, preprint | arXiv:2605.23019 | Primero prompt/arnés con validación holdout; SLM 4B–14B, sin actualizar pesos |
| Tailandia | Kongsilp, *Learning through Discernment*, 2026, preprint | arXiv:2611.23716 | Necesidad de resultado real y exclusión de fallos; el auto-juicio decae |
| Tailandia | Kongsilp, *How Much Can SLMs Learn on the Job?*, 2026, preprint | arXiv:2612.28037 | Medir por categoría en held-out; LoRA ayuda pero puede no generalizar a herramientas |
| EAU/Reino Unido | Tan et al., *Evolve Where It Matters*, 2026, preprint | arXiv:2611.25429 | Evolución de skills guiada por cobertura de instrucciones y causa raíz |
| Corea del Sur/EE. UU. | Kim et al., *Memory Transfer Learning*, EMNLP 2026 | `aclanthology.org/2026.emnlp-main.2666/` | Memoria entre dominios: usar insights abstractos, no trazas crudas; medir transferencia negativa |
| EE. UU. | Lin et al., *Harness Updating Is Not Harness Benefit*, EMNLP 2026 | arXiv:2605.30621 | Medir por separado la generación del cambio y su beneficio real |
| EE. UU. | Jiang et al., *RuleEvolve*, NeurIPS 2026 | arXiv:2610.00650 | Reglas de codificación evolutivas con juez LLM; añadir tests deterministas |
| EE. UU. | Yu et al., *Do Self-Evolving Agents Forget?*, 2026, preprint | arXiv:2605.09315 | Suites de preservación de capacidad y no regresión |
| EE. UU. | Acikgoz et al., *Self-Improving LLM Agents at Test-Time*, 2025, preprint | arXiv:2510.07841 | Ajuste en test-time con pocos ejemplos; requiere holdout |
| EE. UU. | Belcak et al., *Small Language Models are the Future of Agentic AI*, 2026, posición | arXiv:2506.02153 | SLMs locales como opción económica para tareas especializadas repetidas |
| Brasil | Mohamed, Villas y dos Reis, *Leveraging LLM Reflection...*, IJCCI 2025 / Springer CCIS 2026 | DOI 10.1007/978-3-032-15632-7_24 | Memoria de reflexión externalizada; caveat: crítico LLM no local y modelo 8B/2.7B |
| Uganda/EE. UU. | Rajesh et al., *MANANA*, NeurIPS 2026 | arXiv:2606.31036 | Memoria de prompt auditable en bajos recursos; no es auto-modificación de pesos |

### 3.1 Limitaciones declaradas (Reglas 24/25/35)

- La revisión externa fue dirigida, no una revisión sistemática exhaustiva.
- Gran parte de los trabajos de 2026 son preprints; se indica su estado.
- La mayoría de los estudios usa modelos frontera, cerrados o mayores de 3B
  (DGM, SICA, Polaris 7B, PACE 4B–14B, GPT-5.x en varios trabajos). Sus cifras
  **no se transfieren** a los modelos locales ≤3B de LAI sin medición propia.
- No se localizó un estudio primario de auto-mejora de agentes de código con
  institución africana; se usa el caso adyacente ugandés de memoria de prompt
  y se declara la brecha. La cobertura geográfica incluye China, Japón, India,
  Corea del Sur, Tailandia, EAU, Brasil, Uganda, Reino Unido, Canadá y EE. UU.
- El ancla de calidad de la Regla 35 no está medida para este protocolo; por
  tanto **no se fija un umbral de capacidad T > R**. La compuerta operativa es
  comparativa: mejora pareada y no regresión. Cualquier acreditación de
  capacidad superior al ancla exige medir R con el mismo protocolo.
- Regla 29: este plan no requiere profesor cloud. Si en el futuro se usara la
  excepción, solo podría recibir enunciados sintéticos, nunca código/rutas/
  secretos de LAI, con registro, verificación local y aprobación humana.

## 4. Diseño operativo del ciclo LAI-37

### 4.1 Tareas reales de desarrollo de LAI

La suite `experiments/regla37/tasks/real_dev_v1.jsonl` debe contener tareas
reproducibles con workspace Git congelado, presupuesto de tokens/tiempo, sin
red y oráculo determinista. Categorías mínimas:

1. **Revisión de código:** detectar un defecto en un archivo real de LAI y
   justificarlo con evidencia verificable.
2. **Reparación dirigida:** proponer un parche que haga pasar un test/checker
   determinista.
3. **Planificación:** generar un plan verificable con `lai plan` o formato
   equivalente anclado a referencias del repo.
4. **Creación/edición de archivos:** suelo Regla 39 (`hola.py`) y ampliación a
   archivos de código pequeños con salida verificable.
5. **Localización:** señalar archivo/símbolo/línea correctos mediante BM25 o
   herramienta local; oráculo por coincidencia exacta.
6. **Tool routing/clasificación:** elegir herramienta/perfil correcto para una
   tarea; oráculo determinista y matriz de confusión.

Cada fila debe tener: `id`, `categoria`, `repo_commit`, `prompt`, `oracle`,
`timeout_s`, `max_tokens`, `split` (`train`/`dev`/`holdout`), `source`
(issue/commit/fallo real), `sha256` de los archivos de referencia y
`expected`.

### 4.2 Datos y currículo

- **Fuente primaria:** fallos reales de LAI con resultado verificado por test,
  compilador/checker, diff o revisión humana registrada. Extraer con
  `scripts/recovery_flywheel.py` y extenderlo si hace falta.
- **Exclusión de fallos:** un intento fallido nunca se etiqueta como éxito; las
  lecciones solo se admiten si el oráculo confirma el resultado (Kongsilp,
  2026a).
- **Procedencia:** cada fila de entrenamiento lleva `source`, `oracle`,
  `result`, `commit`, `hash`, `date` y `license`. Deduplicación y control de
  fuga contra dev/holdout.
- **Mezcla:** mayoría de datos reales verificados; el sintético es complemento
  pre-registrado y auditado. Nunca entrenar solo con bucles auto-generados
  (riesgo de colapso, Shumailov et al., 2024). Si se usa profesor local mayor
  (p. ej. 7B), se declara como escalada local medida (Regla 26); nunca nube
  por defecto.
- **Memoria:** guardar insights abstractos con procedencia, alcance e
  invalidación por archivo; no inyectar trazas crudas sin validación (Kim et
  al., 2026). La memoria de reflexión debe usar oráculo determinista local, no
  un crítico LLM como única verdad.

### 4.3 Candidatos de mejora y orden de riesgo

1. **Arneses/prompts/reglas/skills/memoria** (bajo riesgo, reversibles):
   parches pequeños, revisables, evaluados por cobertura y causa raíz; aplicar
   solo con tests deterministas.
2. **Routing y perfiles de capacidad:** medir por dominio y tarea; no asignar
   un adaptador sin fila en el ledger.
3. **Adaptadores LoRA/QLoRA locales ≤3B:** entrenar con 3 semillas, datos
   auditados y evaluación pareada completa; nunca sobrescribir el modelo base
   ni los adaptadores promovidos sin snapshot.
4. **Nunca:** auto-modificación silenciosa del núcleo Rust, commits automáticos
   a `main`, cambios a tests/oráculos para hacer pasar un candidato, descargas
   de modelos o paquetes no verificados, o dependencia de nube/API keys.

### 4.4 Evaluación pareada y estadística (Reglas 12, 18, 35, 14)

- **Pre-registro:** antes de ejecutar, guardar en `experiments/regla37/prereg/`
  el `id`, hipótesis única, variable, tarea primaria, métrica, n objetivo,
  criterio de éxito, criterio de falsación y SHA-256. No cambiar la métrica a
  posteriori (Regla 18).
- **Pareado:** mismas tareas, hardware, cuantización, contexto, presupuesto de
  tokens, timeout y oráculo para base y candidato; una sola variable por
  ciclo (Regla 11). Alternar o fijar orden cuando corresponda.
- **Muestras:** `n < 30` es **PRELIMINAR**; `0/n` se reporta como cota superior
  `3/n`, nunca como 0 % (Regla 12). Para confirmación, calcular n con el MDE
  observado; como mínimo 30 pares por categoría primaria y 3 semillas en LoRA
  (reportar todas, incluidas las negativas).
- **Estadística:** McNemar exacto para pares binarios, delta pareado, IC 95 %
  de Wilson para proporciones, MDE/potencia explícitos. Reportar siempre
  denominador, contexto y timeouts (≤20 %).
- **Holdout congelado:** hash y manifiesto antes de mirar resultados; nunca
  usarlo para tunear prompts ni para seleccionar seeds. Separar por tiempo,
  commit o repositorio para evitar fuga.
- **Preservación de capacidades:** además de la tarea objetivo, ejecutar los
  guardianes existentes (incluidos Regla 39 y toolcall) y una muestra de tareas
  previas; **cero regresiones**. Si hay regresión, rechazar o rollback.
- **Eficiencia:** registrar tokens por tarea resuelta, latencia y perfil de
  herramientas; no empeorar el coste fijo sin justificación pre-registrada
  (Regla 14).

### 4.5 Compuerta de promoción

Un candidato solo se promueve si cumple **todo**:

1. Pre-registro, dataset con procedencia y hashes completos.
2. Evaluación pareada con n/IC/prueba/MDE; sin fugas; resultado reproducible.
3. Mejora estricta en la métrica primaria y **0 regresiones** en guardianes
   obligatorios y preservación de capacidades.
4. Timeouts ≤20 %, 0 manipulación de tests/oráculos, 0 red, 0 secretos.
5. Regla 39 fresca para todo adaptador/modelo que se use o promueva:
   `scripts/check_regla39_hola.py` crea `hola.py` con salida canónica y lo
   edita a `hola desde lai`, más variante si aplica; registrar base, adaptador,
   SHA-256, fecha e intentos.
6. Aprobación humana explícita registrada y rollback probado (restauración
   verificada del snapshot anterior).
7. Perfil de routing actualizado solo con la medición; ledger y gobernanza
   actualizados. Si falla cualquier punto, se rechaza y se publica el
   resultado negativo (Regla 18).

## 5. Fases de ejecución

Cada fase es reversible y gradual (Regla 34); el operador autorizó ejecutar
todas. Las fechas son estimaciones operativas, no promesas de resultado.

| Fase | Plazo orientativo | Objetivo | Entregables | Criterio de salida |
|---|---|---|---|---|
| **F0** | 1–2 días | Línea base y gobernanza | Snapshot de hashes de adaptadores v10/v15, datasets y guardianes; ejecución de checkers; este plan + doc de cambios; inventario de entorno | Checkers base en verde; árbol y baseline documentados; sin afirmar KPIs ausentes |
| **F1** | Semana 1 | Tareas reales y oráculos | `experiments/regla37/tasks/real_dev_v1.jsonl`, `guards/`, manifiesto, eval runner; reporte base `runs/F1_baseline.*` | ≥1 categoría primaria con n≥30 confirmatoria o PRELIMINAR declarada; 0 red; oráculos reales |
| **F2** | Semana 1–2 | Mejora de arnés/memoria/reglas | Pre-registro, candidato reversible, evaluación pareada, resultado (positivo o negativo) en ledger/run | Mejora estricta + no regresión, o negativo concluyente documentado; sin actualizar pesos |
| **F3** | Semana 2–4 | LoRA/QLoRA local ≤3B | Auditoría de dataset (procedencia, dedup, fuga), manifiesto, 3 semillas si el entorno lo permite, evaluación completa | Adaptador candidato con gate completo, o bloqueo de entorno declarado con evidencia y plan de continuidad en host Linux |
| **F4** | Semana 3–4 | Routing medido y uso real | Perfil de routing, ≥1 uso real en tarea LAI con revisión humana, ledger de uso, rollback probado | Evidencia real registrada, sin secretos/red; uso con modelo promovido |
| **F5** | Semana 4–5 | Checker y revisión permanente | `scripts/check_regla37.py`, runner/schema, test falla-antes/pasa-después, integración con `progress_review.py`/`make check` | Checker falla con evidencia ausente/obsoleta y pasa con evidencia real; CUMPLE |
| **F6** | Continuo (cada 30 días) | Revisión y retiro | Informe de revisión, estado de 5/5 procesos, modelos retirados o actualizados | 5/5 procesos con artefacto + evidencia reciente; estado actualizado solo con veredicto |

### 5.1 Detalle operativo por fase

- **F0:** verificar `git status`, versión y remoto; registrar SHA-256 de
  `experiments/especializacion/adapter-v15-stop`, de datos de guardianes y de
  scripts relevantes. Comprobar disponibilidad real de Python, módulos
  (`torch`, `transformers`, `peft`, `safetensors`, `accelerate`), Ollama y
  servidores loopback. Si falta GPU/`peft`/servicio, documentarlo como límite
  de entorno, no inventar KPIs.
- **F1:** construir tareas desde el repositorio y ejecutarlas con el modelo
  local disponible (p. ej. `qwen2.5-coder:3b` vía Ollama en loopback, y
  `adapter-v15-stop` cuando su shim esté disponible). El baseline debe ser
  reproducible y guardar salida cruda, veredicto y tokens/tiempo. Las tareas
  que requieran GPU o adaptadores no disponibles se marcan como bloqueadas,
  no como fallidas inventadas.
- **F2:** probar al menos un candidato de arnés/memoria/regla. Ejemplos
  fundamentados: memoria de reflexión con oráculo determinista, regla de
  cobertura de skills, o instrucción de verificación de edición; pre-registrar
  y comparar contra baseline con las mismas tareas. Si el resultado es nulo o
  negativo, registrarlo y no afirmar mejora.
- **F3:** auditar los datos existentes y generar manifiesto de entrenamiento
  desde fallos reales. Si `peft`/GPU no están disponibles en este host, no
  simular entrenamiento: dejar preparado el comando reproducible y el
  bloqueo declarado; si es posible entrenar en CPU con las dependencias
  verificadas, ejecutar 3 semillas y evaluar. Cualquier adaptador nuevo debe
  pasar Regla 39 antes de usarse.
- **F4:** registrar el perfil medido (modelo, tarea, tasa con IC, fecha) y
  realizar una tarea real de LAI con revisión humana: por ejemplo revisar o
  reparar un archivo de documentación/script pequeño que no modifique el
  núcleo ni datos sensibles, con diff revisado, tests y rollback. Si el modelo
  no supera la compuerta, el uso real debe hacerse con el mejor modelo local
  medido y declarar que no hubo promoción.
- **F5:** implementar el checker con pruebas unitarias que demuestren fallo
  antes de añadir evidencia y paso después; validar frescura (≤7 días para
  cambio de estado/nota, ≤30 días para vigencia operativa), hashes,
  prerregistro, rollback y Regla 39. Integrarlo en `progress_review.py` o en
  el flujo de `make check` sin hacer fallar el check por la ausencia de un
  servicio en un host que no lo tiene: debe distinguir «no aplica en este
  host» de «evidencia faltante».
- **F6:** revisión a 30 días con `progress_review.py`/Regla 32; retirar
  modelos obsoletos, actualizar fuentes y mantener el 5/5. El operador puede
  detener o reanudar (Regla 34).

## 6. Artefactos, ledger y checker

### 6.1 Estructura propuesta

```
experiments/regla37/
  tasks/real_dev_v1.jsonl        # tareas reales con oráculos y splits
  guards/                        # guardianes congelados + manifiesto SHA-256
  prereg/                        # hipótesis pre-registradas (JSON + hash)
  runs/                          # salidas crudas y reportes por fase
  ledger.jsonl                   # evidencia append-only (sin secretos)
  dataset_manifest_*.json        # auditoría de datos (F3)
scripts/regla37_eval.py          # runner pareado + estadística + JSON
scripts/check_regla37.py         # checker determinista de los 5 procesos
```

### 6.2 Esquema mínimo del ledger

Cada línea JSONL: `id`, `fecha`, `fase`, `tarea_id`, `repo_commit`,
`modelo_base`, `modelo_sha`, `adapter_sha`, `harness`, `oraculo`, `n`,
`exitos_base`, `exitos_candidato`, `delta`, `wilson_base`, `wilson_candidato`,
`mcnemar_p`, `mde`, `tokens_base`, `tokens_candidato`, `segundos`,
`timeouts`, `test_tamper`, `red`, `secretos`, `decision`, `aprobacion_humana`,
`rollback_probado`, `evidencia_paths`, `regla39_fecha`, `notas`. No guardar
prompts con datos personales, credenciales ni secretos.

### 6.3 Checker operativo

`scripts/check_regla37.py` valida:

1. Existencia de artefactos para los procesos (a)–(e) y de la suite real.
2. Evidencia reciente en `ledger.jsonl` por proceso, sin inventar KPIs cuando
   el servicio no está presente.
3. Integridad de hashes de pre-registro, datasets y evidencia; coherencia
   entre decisión, aprobación humana y rollback.
4. Regla 39 vigente para modelos/adaptadores usados o promovidos.
5. Modo de salida claro: `PASS`, `WARN` (host sin servicio/GPU) o `FAIL`
   (evidencia faltante/obsoleta). Prueba de regresión: falla antes de añadir
   evidencia y pasa después (Regla 38).

## 7. KPIs y umbrales operativos

| KPI | Definición | Objetivo |
|---|---|---|
| Cobertura de procesos | Procesos (a)–(e) con artefacto + evidencia reciente | 5/5 |
| Frescura | Edad de la evidencia de uso/estado | ≤7 días para cambiar estado/nota; ≤30 días vigencia operativa |
| Uso real | Tareas reales de LAI con modelo/herramienta local y revisión humana | ≥1 por semana y por modelo promovido |
| Eficacia | Delta pareado base→candidato, n, IC Wilson 95 %, McNemar exacto, MDE | n≥30 confirmatorio o PRELIMINAR explícito; mejora con significancia y sin regresión |
| Estabilidad | Regresiones en guardianes y preservación de capacidades | 0 regresiones |
| Seguridad | Red, secretos, manipulación de tests, auto-promoción | 0 incidentes; timeouts ≤20 % |
| Trazabilidad | Promociones con pre-registro+hashes+eval+aprobación+rollback | 100 % |
| Regla 39 | `hola.py` canónico + variante fresco para adaptador usado | 100 % CUMPLE |
| Eficiencia | Tokens por tarea resuelta, latencia y coste local | No empeorar sin justificación pre-registrada (Regla 14) |
| Servicio (Regla 30) | `registry.jsonl`/`kpis.json` en host o snapshot firmado | Presente o ausencia declarada; nunca inventar KPIs |

## 8. Seguridad, gobernanza y rollback

- Guard local (`is_local_url()` / `check_endpoint()`) antes de cualquier
  generación; loopback únicamente (`127.0.0.1`); sin API keys ni cuentas.
- Sandbox opcional/fail-closed cuando el código no sea confiable; respetar
  `LAI_PROTECTED_PATHS`, `LAI_ENFORCE_READ_BEFORE_EDIT`, allowlists; no
  ejecutar cambios irreversibles ni tocar sistema operativo.
- Toda promoción requiere snapshot y prueba de restauración; el rollback se
  registra con SHA-256. Sin auto-aprobación (Regla 23/34).
- Sin systemd/cron sin permiso (Regla 30); en Windows no se asume servicio
  Linux. Registrar claramente el host y los límites.
- La gobernanza se anota en
  `DOCS/GOBERNANZA_HARNESSES_MODELOS_2026-12-20.md` o registro enlazado, con
  resultados positivos y negativos (Regla 33).
- No se modifica el texto de la Regla 37 ni las notas del tablero oficial en
  esta entrega; cualquier propuesta de enmienda se mantiene como propuesta
  sujeta a aprobación humana explícita.

## 9. Riesgos y mitigaciones

| Riesgo | Mitigación |
|---|---|
| Sobreajuste/fuga al holdout | Split sellado por commit/tiempo/repo; hashes; no tunear con holdout; reportar todo |
| Colapso por datos recursivos | Mayoría de datos reales verificados; excluir fallos; mezcla sintética pre-registrada y auditada |
| Auto-preferencia del juez | Oráculo determinista; juez ciego/distinto; no aceptar auto-evaluación como única prueba |
| Erosión de capacidades | Suite de preservación; cero regresiones; rollback |
| Transferencia negativa de memoria | Insights abstractos con alcance; validar por dominio; recuperación simple; medir antes/después |
| Arnés actualizado sin beneficio | Medir actualización y beneficio por separado; probar activación en modelo débil |
| Divergencia Windows/Linux | Scripts reproducibles, versiones/hashes, límites declarados; entrenamiento GPU solo en host autorizado |
| Ausencia de GPU/`peft`/servicio | Modo collect-only; no simular; declarar bloqueo y mantener fases reversibles |
| Coste de tokens | Perfiles proporcionales (Regla 14), medición por tarea resuelta |
| Fuente externa desactualizada o no verificable | Catálogo con URL/DOI/fecha/región; no inventar; declarar límites |

## 10. Presupuesto y entorno

- Coste monetario de nube: 0. Todo el cómputo es local; los modelos se usan
  por loopback.
- El host Windows actual dispone de Python 3.14.3, `torch`,
  `transformers`, `safetensors` y `accelerate`; `peft`, `datasets` y
  `bitsandbytes` no estaban disponibles en la comprobación inicial; Ollama
  responde en `127.0.0.1:11434` con varios modelos locales, entre ellos
  `qwen2.5-coder:3b`; `nvidia-smi` no existe en este host.
- Si el entrenamiento LoRA/QLoRA no es posible en este host, F3 se documenta
  como bloqueo de entorno con evidencia y queda listo para el host Linux con
  GPU; no se afirma entrenamiento ni promoción no realizados.
- Los ciclos costosos son opcionales y reversibles (Regla 34); el operador
  autorizó intentar todas las fases.

## 11. Referencias verificadas

Las referencias completas, región, tipo de fuente, fecha y enlace están en
`DOCS/FUENTES_GLOBALES_2026-12-17.md`, adición 2027-01-02. Las principales son
las de la tabla de §3. Todas fueron consultadas en línea durante la
investigación (arXiv/ACL Anthology/Springer/OpenAlex/Nature); cuando un dato
no se pudo verificar (p. ej. afiliación exacta de algún preprint) se omite o se
declara como no verificado, en lugar de inventarlo (Regla 24).

## 12. Criterio de cierre de esta entrega

1. Documento del plan y doc de cambios indexados; checkers en verde; commit y
   push.
2. Fases F0–F6 ejecutadas hasta donde el entorno real permite, con evidencia
   cruda y límites declarados; sin resultados inventados.
3. Checker `check_regla37.py` con prueba falla-antes/pasa-después.
4. Commit y push final con estado real del repositorio.
