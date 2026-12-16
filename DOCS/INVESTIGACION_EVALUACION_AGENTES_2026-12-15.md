# Investigación: evaluación de agentes autónomos de programación (2026-12-15)

**Regla aplicable:** 17 (investigación externa obligatoria) y 21 (tablero de
puntajes).
**Método:** búsqueda web y lectura de resúmenes/documentación oficial el
2026-12-15. Las fuentes externas se usan como marco de evaluación; **ninguna
cifra externa se presenta como resultado de lai**.

## 1. Pregunta

¿Qué dimensiones debe medir un tablero de 20 categorías para evaluar
programación autónoma avanzada sin inflar notas, sin depender de un único
benchmark y sin confundir capacidad del modelo con calidad del arnés?

## 2. Hallazgos principales

1. **Un solo benchmark no basta.** SWE-bench mide resolución de issues con los
   tests del repositorio, pero no mide coste, latencia, seguridad,
   mantenibilidad ni tareas largas. AgentBench, OSWorld, TheAgentCompany,
   τ-bench, Terminal-Bench y SWE-Lancer cubren entornos y habilidades
   distintas. Un tablero serio combina resultado, proceso, coste y riesgo.
2. **La evaluación debe controlar el coste.** *AI Agents That Matter* muestra
   que comparar solo precisión favorece agentes que gastan más llamadas y
   tokens; la evaluación debe reportar precisión y coste conjuntamente, y ser
   reproducible.
3. **La contaminación invalida comparaciones.** OpenAI dejó de reportar
   SWE-bench Verified en 2026 por contaminación y problemas de diseño, y
   recomienda SWE-bench Pro. Todo resultado debe registrar versión, fecha,
   conjunto y procedencia; nunca mezclar versiones.
4. **La fiabilidad a largo plazo es una dimensión propia.** METR mide el
   "time horizon" al 50 % de éxito y documenta que la duración de tareas que
   un agente completa con esa fiabilidad crece con el tiempo, pero sigue
   siendo limitada. Un agente puede resolver tareas cortas y fallar en tareas
   de varias horas.
5. **La productividad autopercibida no es evidencia.** El ensayo aleatorizado
   de METR con 16 desarrolladores experimentados (246 tareas) encontró que el
   uso de IA de principios de 2025 hizo las tareas un 19 % más lentas
   (IC 95 %: +2 % a +39 %), aunque los participantes creían ser un 20 % más
   rápidos. Hay que medir resultado y tiempo, no opinión.
6. **La autonomía es una decisión de diseño, no solo capacidad.** Feng,
   McDonald y Zhang proponen cinco niveles según el rol del usuario
   (operador, colaborador, consultor, aprobador, observador). Un agente capaz
   puede operar con más supervisión; uno limitado puede operar solo en tareas
   muy acotadas.
7. **Gobernanza y medición son continuas.** NIST AI RMF 1.0 (función
   `MEASURE`) e ISO/IEC 42001:2023 exigen métricas apropiadas, seguimiento y
   mejora continua. OWASP Top 10 para LLM/agentes añade riesgos de inyección,
   agencia excesiva, cadena de suministro y consumo no acotado.
8. **La observabilidad necesita un vocabulario común.** Las convenciones
   semánticas GenAI de OpenTelemetry estandarizan `gen_ai.*` para modelos,
   tokens, duración y sesiones; sin trazas comparables no se puede auditar una
   mejora.

## 3. Fuentes consultadas

| # | Fuente | Tipo | Qué aporta al tablero |
|---:|---|---|---|
| 1 | Jimenez et al., *SWE-bench: Can Language Models Resolve Real-World GitHub Issues?*, ICLR 2024. <https://arxiv.org/abs/2310.06770> | Benchmark | Resolución de issues con tests del repositorio; base de la categoría SWE. |
| 2 | OpenAI, *Introducing SWE-bench Verified* (2024). <https://openai.com/index/introducing-swe-bench-verified/> | Benchmark curado | 500 tareas revisadas por expertos; útil como referencia histórica, no como verdad actual. |
| 3 | OpenAI, *Why SWE-bench Verified no longer measures frontier coding capabilities* (2026). <https://openai.com/index/why-we-no-longer-evaluate-swe-bench-verified/> | Auditoría | Contaminación y problemas de diseño; obliga a registrar versión y usar SWE-bench Pro. |
| 4 | Deng et al., *SWE-Bench Pro: Can AI Agents Solve Long-Horizon Software Engineering Tasks?* (2025). <https://arxiv.org/abs/2509.16941> | Benchmark | Tareas largas y resistentes a contaminación. |
| 5 | Liu et al., *AgentBench: Evaluating LLMs as Agents*, ICLR 2024. <https://arxiv.org/abs/2308.03688> | Benchmark multi-entorno | 8 entornos; razonamiento, decisión y seguimiento de instrucciones. |
| 6 | Xie et al., *OSWorld: Benchmarking Multimodal Agents for Open-Ended Tasks in Real Computer Environments*, NeurIPS 2024. <https://arxiv.org/abs/2404.07972> | Benchmark de entorno real | 369 tareas reales en Ubuntu y 43 en Windows; entorno y estado final. |
| 7 | Xu et al., *TheAgentCompany: Benchmarking LLM Agents on Consequential Real World Tasks* (2024). <https://arxiv.org/abs/2412.14161> | Benchmark de trabajo profesional | Tareas consecuentes en un lugar de trabajo simulado. |
| 8 | Yao et al., *τ-bench: A Benchmark for Tool-Agent-User Interaction in Real-World Domains* (2024). <https://arxiv.org/abs/2406.12045> | Benchmark de interacción | Uso de herramientas, política y usuario simulado; fiabilidad multi-turno. |
| 9 | Merrill et al., *Terminal-Bench: Benchmarking Agents on Hard, Realistic Tasks in Command Line Interfaces* (2026). <https://arxiv.org/abs/2601.11868> | Benchmark de terminal | 89 tareas CLI; los mejores agentes quedaban por debajo del 65 %. |
| 10 | *SWE-Lancer: Can Frontier LLMs Earn $1 Million from Real-World Freelance Software Engineering?*, ICML 2025. <https://arxiv.org/abs/2502.12115> | Benchmark económico | 1 488 tareas reales de Upwork por valor de 1 M USD; incluye tareas de gestión. |
| 11 | Kapoor et al., *AI Agents That Matter* (2024). <https://arxiv.org/abs/2407.01502> | Metodología | Evaluación controlada por coste, reproducibilidad y optimización conjunta precisión/coste. |
| 12 | Kwa et al., *Measuring AI Ability to Complete Long Software Tasks* (2025). <https://arxiv.org/abs/2503.14499> | Estudio longitudinal | Horizonte temporal al 50 % de éxito; la fiabilidad en tareas largas es una dimensión propia. |
| 13 | Becker et al., *Measuring the Impact of Early-2025 AI on Experienced Open-Source Developer Productivity* (2025). <https://arxiv.org/abs/2507.09089> | Ensayo aleatorizado | 16 desarrolladores, 246 tareas; 19 % más lentas con IA, contra una percepción de 20 % más rápidas. |
| 14 | Feng, McDonald y Zhang, *Levels of Autonomy for AI Agents* (2025). <https://arxiv.org/abs/2506.12469> | Marco de autonomía | Cinco niveles según el rol del usuario; la autonomía es una decisión de diseño. |
| 15 | NIST, *AI Risk Management Framework 1.0* y *Generative AI Profile* (NIST AI 600-1). <https://www.nist.gov/itl/ai-risk-management-framework> · <https://doi.org/10.6028/NIST.AI.600-1> | Gobernanza | Función `MEASURE`: métricas apropiadas, seguimiento y mejora continua. |
| 16 | ISO/IEC 42001:2023, *Information technology — Artificial intelligence — Management system*. <https://www.iso.org/standard/42001> | Estándar de gestión | Sistema de gestión de IA, mejora continua y evidencia auditable. |
| 17 | OWASP, *Top 10 for LLM Applications 2025* y *Top 10 for Agentic Applications 2026*. <https://genai.owasp.org/llm-top-10/> · <https://genai.owasp.org/resource/owasp-top-10-for-agentic-applications-for-2026/> | Seguridad | Inyección, agencia excesiva, cadena de suministro, consumo no acotado y fallos en cascada. |
| 18 | OpenTelemetry, *GenAI semantic conventions*. <https://opentelemetry.io/docs/specs/semconv/gen-ai/> · <https://github.com/open-telemetry/semantic-conventions-genai> | Observabilidad | Atributos `gen_ai.*` para modelo, tokens, duración, sesión y herramientas. |
| 19 | DORA, *Software delivery performance metrics*. <https://dora.dev/guides/dora-metrics/> | Operación | Throughput e inestabilidad; cambio, recuperación y rework como métricas de entrega. |

## 4. Implicaciones concretas para lai

- **Nota local, no externa.** La tabla de `DOCS/PUNTAJES_PROGRAMACION_AUTONOMA.md`
  puntúa la implementación local de lai; los benchmarks externos solo sirven
  para elegir qué medir y cómo interpretar límites.
- **Evidencia obligatoria.** Cada fila cita un archivo, test, comando o
  medición local. Una capacidad solo documentada no puede superar 40; una
  implementada sin extremo a extremo fiable no puede superar 70; una con
  evidencia local reproducible puede superar 80.
- **Coste y tiempo visibles.** Las categorías de contexto/tokens, SWE y bucle
  autónomo deben considerar tokens, latencia y coste, no solo aciertos.
- **Fiabilidad y horizonte.** La categoría de bucle autónomo no se sube por
  resolver una tarea corta; se exige una batería con tareas de distinta
  duración y tasa de éxito repetida.
- **Autonomía con control.** Sandbox, verificación, rollback y observabilidad
  son categorías de primera clase, no adornos.
- **Actualización periódica.** La fecha y la evidencia se revisan al menos cada
  30 días y en cada cambio que afecte una categoría; el verificador
  `scripts/check_autonomy_scores.py` falla si la tabla envejece o pierde
  justificaciones.

## 5. Límites de esta investigación

- No se reprodujeron los benchmarks externos en este equipo; se citan como
  marco, no como resultados propios.
- Las cifras de METR, OpenAI y Terminal-Bench corresponden a sus fechas y
  configuraciones; no se extrapolan a lai.
- La búsqueda web no sustituye una revisión sistemática; las fuentes se
  eligieron por relevancia directa, oficialidad o revisión por pares.
