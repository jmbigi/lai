# FUENTES_GLOBALES_2026-12-17

**Reglas:** 6, 12, 17, 18, 21, 22, 25
**Fecha de verificación:** 2026-12-17
**Propósito:** catálogo de fuentes primarias y verificables de múltiples regiones
del mundo para fundamentar decisiones de LAI sin sesgo exclusivamente
occidental. Las cifras de terceros son **contexto metodológico**, nunca
resultados propios de LAI (Reglas 6, 12 y 21).

## Criterios de selección

- Fuente primaria y trazable: paper con arXiv/DOI, documentación oficial,
  estándar o repositorio de la organización que desarrolla la tecnología.
- Se registra región, organización/autores, fecha, URL/DOI y tipo de fuente
  (revisado por pares, preprint, informe técnico, comunicación oficial).
- Las fuentes se consultaron y verificaron el 2026-12-17 (descarga/selección
  guardada en el historial de la sesión); no se inventan citas ni datos.
- Se busca cobertura de Asia (China, India, Japón, Sudeste Asiático), Oriente
  Medio, África, Latinoamérica, Europa/EE. UU. y organismos internacionales
  según el tema. Si una región relevante no tiene fuente aplicable, se declara
  la limitación.

## Catálogo verificado

| Región | Organización / autores | Fuente (título, año, tipo) | Enlace | Uso en LAI |
|---|---|---|---|---|
| China | Qwen Team, Alibaba | *Qwen2.5 Technical Report*, 2024/2025 (preprint arXiv:2412.15115) | <https://arxiv.org/abs/2412.15115> | Familia open-weight de múltiples tamaños; Qwen2.5-Coder como base de modelos locales de código. Verificado: resumen y metadatos descargados. |
| China | Qwen Team, Alibaba | *Qwen3 Technical Report*, 2025 (preprint arXiv:2505.09388) | <https://arxiv.org/abs/2505.09388> | Modelos 0.6B–235B densos/MoE, modos thinking/no-thinking, 119 idiomas; base para medir modelos locales y no asumir que “pequeño = suficiente”. Verificado: resumen y metadatos descargados. |
| India | Sarvam AI | *Sarvam-M: Explorations in Post Training and Inferencing Optimizations for a Hybrid Indic LLM*, 2025-05-23 (blog técnico oficial) | <https://www.sarvam.ai/blogs/sarvam-m> | Adaptación de un modelo base de 24B a lenguas índicas con SFT/RLVR y optimización de inferencia; evidencia de que el rendimiento depende del contexto lingüístico y de la evaluación local. Cifras externas, no reproducidas por LAI. Verificado: página descargada. |
| India | Kadiyala et al. (incl. autores de India/EE. UU.) | *Improving Multilingual Capabilities with Cultural and Local Knowledge in Large Language Models While Enhancing Native Performance* (Mantra-14B), 2025 (preprint arXiv:2504.09753) | <https://arxiv.org/abs/2504.09753> | 485K muestras inglés-hindi, ~3 % mejora media sin degradar inglés, 140 intentos; muestra que el ajuste cultural/local no requiere vocabulario nuevo. Verificado: resumen y metadatos descargados. |
| Oriente Medio (EAU) | Technology Innovation Institute (TII) | *Falcon-H1: A Family of Hybrid-Head Language Models Redefining Efficiency and Performance*, 2025 (informe técnico arXiv:2507.22448) | <https://arxiv.org/abs/2507.22448> | Familia híbrida Transformer+SSM de 0.5B a 34B, 18 idiomas, contexto hasta 256K; motiva medir eficiencia real (latencia/calidad) por tamaño y no extrapolar por país o arquitectura. Verificado: resumen y metadatos descargados. |
| África | Tonja et al., Lelapa AI y colaboradores | *InkubaLM: A small language model for low-resource African languages*, 2024 (preprint arXiv:2408.17024) | <https://arxiv.org/abs/2408.17024> | Modelo de 0.4B para lenguas africanas de bajos recursos, tareas de traducción/QA/AfriMMLU/AfriXnli; apoya la especialización de modelos pequeños y la evaluación en el idioma/contexto de uso. Verificado: resumen y metadatos descargados. |
| Asia (Japón) | Fujii et al. (instituciones japonesas) | *Continual Pre-Training for Cross-Lingual LLM Adaptation: Enhancing Japanese Language Capabilities*, 2024 (preprint arXiv:2404.17790) | <https://arxiv.org/abs/2404.17790> | Swallow: pre-entrenamiento continuado y vocabulario extendido para japonés, hasta 100B tokens; evidencia de que la adaptación lingüística requiere datos y evaluación propios. Verificado: resumen y metadatos descargados. |
| Asia (Sudeste Asiático) | Ng et al., AI Singapore y colaboradores | *SEA-LION: Southeast Asian Languages in One Network*, 2025 (IJCNLP-AACL 2025 Main Track; arXiv:2504.05747) | <https://arxiv.org/abs/2504.05747> | Modelos Llama/Gemma SEA-LION v3 para 11 lenguas del Sudeste Asiático; demuestra que la evaluación anglocéntrica deja lenguas de bajos recursos fuera. Verificado: resumen y metadatos descargados. |
| Latinoamérica | Iniciativa LatamGPT | *LatamGPT — A language model made in Latin America, for Latin America* (sitio oficial del proyecto, 2026) | <https://www.latamgpt.org/en> | Iniciativa regional abierta para lenguas y contextos latinoamericanos; se cita como fuente primaria de proyecto, **no** como benchmark revisado por pares. Verificado: página oficial descargada. |
| Asia / global | Zan et al. (Multi-SWE-bench / Multi-SWE-RL) | *Multi-SWE-bench: A Multilingual Benchmark for Issue Resolving*, 2025 (preprint arXiv:2504.02605; 1.632 instancias Java, TypeScript, JavaScript, Go, Rust, C y C++; 68 anotadores; métodos Agentless, SWE-agent y OpenHands) | <https://arxiv.org/abs/2504.02605> | Contexto global para resolución de issues y categoría SWE (14); cubre ecosistemas no exclusivamente Python/Occidente. Las cifras externas no son resultados de lai. Verificado: resumen y metadatos descargados. |
| Europa / EE. UU. / internacional | RouteLLM, FrugalGPT, W3C/WHATWG, Microsoft, OpenTelemetry, ISO/IEC/IEEE | RouteLLM arXiv:2406.18665; FrugalGPT arXiv:2305.05176; Microsoft `cmd` official syntax (`/S`, `/C`, comillas); OTLP spec; GenAI semconv; WHATWG SSE; ISO/IEC/IEEE 29148:2018 | <https://arxiv.org/abs/2406.18665>, <https://arxiv.org/abs/2305.05176>, <https://learn.microsoft.com/en-us/windows-server/administration/windows-commands/cmd>, <https://opentelemetry.io/docs/specs/otlp/>, <https://opentelemetry.io/docs/specs/semconv/gen-ai/>, <https://html.spec.whatwg.org/multipage/server-sent-events.html> | Complemento de estándares, routing/coste y sintaxis oficial Windows; se combinan con las fuentes no occidentales anteriores, no las sustituyen. |

## Aplicación a esta ronda (2026-12-17)

- **Routing y compuerta de calidad medida (categoría 12):** Qwen2.5/3 y
  Falcon-H1 muestran familias con tamaños y modos de cómputo muy distintos;
  Sarvam-M/Mantra/Swallow/InkubaLM/SEA-LION muestran que el rendimiento depende
  del idioma, dominio y datos. Por tanto LAI no decide por región ni por tamaño
  nominal: mide exactitud y latencia localmente (H1–H4) y exige una tasa de
  éxito medida antes de sustituir un modelo (`min_measured_success_rate`).
- **Evaluación local:** los benchmarks externos se citan como contexto; las
  notas del tablero solo usan mediciones propias reproducibles.
- **Próximas revisiones:** mantener este catálogo actualizado y añadir fuentes
  de otras regiones/idiomas cuando una decisión lo requiera.

## Limitaciones declaradas

- No todas las fuentes son revisadas por pares: Sarvam-M y LatamGPT son
  comunicaciones oficiales de proyecto; Qwen2.5/3, Falcon-H1, InkubaLM,
  Swallow, SEA-LION, Mantra y Multi-SWE-bench son preprints/informes técnicos
  (SEA-LION indica aceptación IJCNLP-AACL 2025; Multi-SWE-bench es arXiv:2504.02605).
- El catálogo no cubre aún todas las regiones del mundo ni todos los idiomas;
  se amplía cuando el tema lo exige (Regla 25).

## Anexo 2026-12-18 — Verificación de referencias citadas en la revisión del plan

Se consultó la **API pública de arXiv** (solo lectura, HTTPS) para comprobar las
referencias externas que la revisión del plan citaba por título. Resultado
honesto: **4 verificadas, 3 no localizadas**. Las no localizadas no se usan como
evidencia en ningún documento de medición.

| Referencia | Estado | arXiv | Fecha | Autores (primeros) |
|---|---|---|---|---|
| Mingbird: A Local-First Agent Harness Enabling Small Open Models to Complete Real Tasks | verificada | 2610.02001 | 2026-10-01 | Hao Wang, Ting Huang |
| Three Roles, One Model: Role Orchestration at Inference Time to Close the Performance Gap Between Small and Large Agents | verificada | 2604.11465 | 2026-04-13 | S. Aaron McClendon, Jorge Gallego-Feliciano, Stavros Zervoudakis |
| Resolution Diagnostics for Paired LLM Evaluation | verificada | 2605.30315 | 2026-05-28 | Anany Kotawala |
| The SWE-Bench Illusion: When State-of-the-Art LLMs Remember Instead of Reason | verificada | 2506.12286 | 2025-06-14 | Shanchao Liang, Spandan Garg, Roshanak Zilouchian Moghaddam |
| «Who Should Own the Loop?» | **no localizada** por título en arXiv | — | — | — |
| «validbutwrong» | **no localizada** por título en arXiv | — | — | — |
| «StructureBench» | **no localizada** por título en arXiv | — | — | — |

Consecuencias para lai (Reglas 17, 24, 25):

- La tesis «el arnés es la palanca en modelos pequeños» queda **respaldada por
  dos fuentes verificadas** (Mingbird 2610.02001; Three Roles 2604.11465), pero
  **no se copian sus cifras** como resultados propios; las decisiones se toman
  con las mediciones locales de este repositorio, que además son **negativas**
  en tres palancas de arnés (presupuesto, extracto del test, guarda de ruta).
- La advertencia sobre comparaciones pareadas sin potencia se apoya en
  Resolution Diagnostics (2605.30315), coherente con el MDE no alcanzable
  medido aquí.
- La advertencia sobre contaminación de SWE-bench se cita como contexto
  (2506.12286); lai no la usa para justificar ninguna nota.
- Las tres referencias no localizadas **no se citan** en decisiones ni
  mediciones: citarlas sería inventar procedencia (Regla 24).

## Adición 2026-12-31 — Regla 38 (prueba de regresión y mejora acumulativa)

| Región | Organización / autores | Fuente (título, año, tipo) | Enlace | Uso en LAI |
|---|---|---|---|---|
| Europa (Reino Unido) | Yoo, S.; Harman, M. (King's College London) | *Regression testing minimization, selection and prioritization: a survey*, 2012 (revisado por pares, STVR 22(2):67–120) | DOI 10.1002/stvr.430 | Define el propósito de la regresión: confianza de que los cambios no dañan el comportamiento existente → base de la Regla 38 (verificación permanente). Verificado: metadados y resumen vía DOI/Crossref. |
| EE. UU. / China (UIUC; Fudan; Peking Univ.) | Lou, Y.; Benton, S.; Hao, D.; Zhang, L.; Zhang, L. | *How Does Regression Test Selection Affect Program Repair? An Extensive Study on 2 Million Patches*, 2021 (preprint arXiv:2105.07311) | <https://arxiv.org/abs/2105.07311> | Muestra que la selección de regresión es esencial para validar cambios a escala (2M parches) → la Regla 38 exige que el check permanente viva en la suite normal. Verificado: página arXiv. |
| Latinoamérica (Brasil) | Torquato, D.; Miranda, B.; Bertolino, A. (UFPR / ISTI-CNR) | *Exploring the Combination of Test Generation and Test Amplification for Regression Testing*, 2026 (preprint/congreso SBES 2026, arXiv:2611.40445) | <https://arxiv.org/abs/2611.40445> | La amplificación/generación de pruebas complementa la regresión con evidencia empírica preliminar → coherente con exigir checks que fallen de verdad (Regla 15). Verificado: página arXiv. |
| EE. UU. (Univ. Kentucky) | Wang, T.; Yu, T. | *A Study of Regression Test Selection in Continuous Integration Environments*, 2017 (informe técnico NSF PAR 10089488) | <https://par.nsf.gov/servlets/purl/10089488> | 7.018.512 commits / 918 proyectos: en CI la regresión debe ejecutarse en la ruta automática → la Regla 38 ubica los checks en `make check`/pre-commit. Verificado: PDF del repositorio NSF-PAR. |

**Limitación declarada (Reglas 17/24/25):** no se localizó una fuente
primaria africana específica sobre técnicas de prueba de regresión para
este tema; se declara en lugar de inventar la cita. Las cifras externas
son contexto metodológico, nunca resultados de LAI.

## Adición 2027-01-01 — Regla 39 (capacidad mínima de creación/edición de archivos)

| Región | Organización / autores | Fuente (título, año, tipo) | Enlace | Uso en LAI |
|---|---|---|---|---|
| Europa (Francia) | EURECOM | *Who Should Own the Loop? Harness Decomposition for Small-Model Repository Repair* (2026, workshop ACM) | DOI 10.1145/3843282.3844442 | Arnés determinista hace viables a modelos 0.8B–31B; el 0.8B free-form nunca ejecuta la edición ya descrita → la Regla 39 exige edición real de extremo a extremo. |
| EE. UU. | (preprint arXiv) | *Harness Leverage Across Model Size* (2026) | <https://arxiv.org/abs/2611.21407> | El arnés decide si la corrida deja artefacto en disco (127/357 celdas sin artefacto) → justifica medir el archivo en disco, no el texto. |
| EE. UU. | (preprint arXiv) | *Small Coding Agents Fail at the Edit, Not the Search* (2026) | <https://arxiv.org/abs/2612.30224> | Escribir el fix es la pérdida dominante (57 % single-site vs 18 % multi-site) → el suelo de la regla es la edición, no la localización. |
| EE. UU. | (preprint arXiv) | *Beyond Fluent Generation: CPU Reliability Benchmark for MCP-Style Tool Calling in Sub-2B SLMs* (2026) | <https://arxiv.org/abs/2609.07370> | Solo 5/1000 respuestas de Qwen2.5-0.5B parseables en JSON estricto → la fluidez no prueba la tool call ejecutable. |
| África (Ghana) | KNUST / Sperixlabs | *Resilient Write: A Six-Layer Durable Write Surface for LLM Coding Agents* (2026, preprint) | <https://arxiv.org/abs/2604.10842> | Fallos de escritura de agentes en sesiones reales → la escritura de archivos necesita verificación y señal estructurada. |
| Oriente Medio (EAU) | MBZUAI | *Jais 3: Introducing Arabic-centric Agentic AI* (2026, preprint técnico) | <https://arxiv.org/abs/2611.10224> | Entrenamiento agéntico con tool calls reales de lectura/escritura/edición → evidencia de que la capacidad de editar se entrena y se mide. |
| Asia (Japón) | Fujitsu Research | *Kozuchi Agent: A Language-Agnostic Open-Weight Agent for Software Repair* (ASE 2026, revisado por pares) | DOI 10.1145/3832783.3834531 | Herramientas deterministas y edición guardada; fallo de capa de edición 0,20 % → un arnés con edición verificable es alcanzable en local. |
| Latinoamérica (Brasil) | UFRGS (Reckers, Guimarães, Carro) | *Software Generation for Embedded Systems with Low-Cost LLMs: An Energy Evaluation Discussion* (J. Signal Process. Syst., 2026, revisado por pares) | DOI 10.1007/s11265-026-02000-0 | Pipeline multi-agente con LLMs locales pequeños y validador que ejecuta → la creación con modelos pequeños es viable con validación. |
| Latinoamérica (Colombia) | Pontificia Universidad Javeriana (García Rodríguez) | *Implementation and benchmarking of local LLM agents* (2026, tesis) | <https://hdl.handle.net/10554/75060> | Prompting rígido sube completitud de tarea de 19,4 % a 55,6 % con Qwen-2.5-7B local → el arnés/prompt condiciona el éxito de la acción. |
| Asia (India) | IIIT Hyderabad | *AutoSE* (2026, preprint) | <https://arxiv.org/abs/2612.41927> | 252 corridas, 642 tool calls, solo 13 resoluciones con modelos locales pequeños → la ejecución exitosa de acciones es el cuello de botella. |

**Limitación declarada (Reglas 17/24/25):** las cifras externas son
contexto, nunca resultados de LAI; la medición local (10 proyectos, 0
archivos creados con el LoRA v13) es la evidencia propia que motiva la
Regla 39. No se localizó fuente primaria africana adicional específica
sobre creación de archivos con modelos pequeños fuera de la citada
(Ghana): se declara en lugar de inventar la cita.
