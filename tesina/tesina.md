# LAI: Un caso de estudio en IA local, soberana y verificable para la ingeniería de software asistida por modelos de lenguaje pequeños

## Versión consolidada final — Proyecto LAI y tesina doctoral al estado actual de desarrollo

---

## Nota de estatus del proyecto

**LAI se encuentra en fase de desarrollo.** Esta versión consolida el estado actual del proyecto y de la investigación realizada hasta ahora. No constituye una evaluación final de producto ni una certificación de rendimiento. Las métricas internas disponibles —especialmente la línea base SWE-bench— se presentan como evidencia preliminar y como punto de partida de la hoja de ruta de evaluación.

Las **Reglas 0, 26 y 18 del proyecto se mantienen sin cambios**. Se interpretan aquí como condiciones de diseño y gobernanza orientadas al éxito verificable de LAI: soberanía local, suficiencia de modelos pequeños en dominios acotados y falsificación honesta antes de concluir capacidades o descartar técnicas.

---

# 1. Ficha del proyecto LAI en su estado actual

**Proyecto:** LAI — Local AI Code Assistant.  
**Naturaleza:** proyecto en desarrollo de asistente local de programación.  
**Objeto de estudio:** estudio de caso instrumental con auditoría metodológica.  
**Línea de investigación:** agentes locales, modelos de lenguaje pequeños y evaluación verificable.  
**Programa:** Doctorado en Ingeniería Informática / Inteligencia Artificial.

## 1.1. Reglas vigentes del proyecto

**Regla 0 — Filtro arquitectónico de soberanía local.** Cualquier característica, dependencia o diseño que introduzca una dependencia obligatoria de la nube, claves de API o software propietario es rechazado salvo aprobación explícita y documentada del operador.

**Regla 26 — Hipótesis de suficiencia de modelos pequeños.** No depender de LLMs grandes, sino usar modelos locales ≤3B hechos más capaces con herramientas y parsers, memoria y RAG, routing y cascadas con compuerta medida, reflexión y verificación, y especialización LoRA, en lugar de escalar de modelo ante cada fallo.

**Regla 18 — Gobernanza de la evaluación.** Antes de concluir que una técnica “no ayuda”, debe demostrarse que tuvo una oportunidad justa: régimen válido, recursos iguales, mecanismo verificado —sin fallback silencioso—, predicción preregistrada y falsificación honesta.

## 1.2. Evidencia interna disponible hasta ahora

- **Coste fijo de esquemas de herramientas en ventana de 4.096 tokens:** perfil `full` con 27 herramientas y ~4.195 tokens fijos —102% de la ventana—; perfil `lazy` con 9 herramientas y ~2.226 tokens —54%—; perfil `bash` con 1 herramienta y ~258 tokens —6%—.
- **Línea base SWE-bench preliminar:** 8/62 = 12.9% con Qwen3-8B, marcada explícitamente como **PRELIMINAR**.
- **Auditoría de olvido obligatoria:** el pipeline `specialist` exige `--forgetting-audit` para el registro de adaptadores QLoRA/LoRA. Se documenta una observación medida: el primer intento perdió 10 pp de capacidad general.
- **Regla 18 operativa:** preregistro de predicciones y falsificación honesta como condición de conclusión.

## 1.3. Criterios de éxito verificable de LAI

En su estado actual, el éxito de LAI se entiende como avance verificable hacia un agente local, soberano y útil en dominios acotados por esquemas y API. Los criterios son:

1. **Mantener la soberanía local** sin dependencias obligatorias de nube, API o software propietario, conforme a la Regla 0.
2. **Demostrar suficiencia acotada** de los modelos pequeños con herramientas, routing medido, adaptación ligera y verificación determinista, conforme a la Regla 26.
3. **Controlar el coste de contexto**, convirtiendo la selección de herramientas en una decisión de ingeniería de contexto de primer orden.
4. **Auditar el olvido antes de desplegar adaptadores**, como condición operativa y no como verificación accesoria.
5. **Producir evidencia controlada y preregistrada** antes de consolidar afirmaciones de capacidad, conforme a la Regla 18.

---

# 2. Tesina doctoral consolidada

## Resumen

La presente tesina examina el proyecto LAI (Local AI Code Assistant) como caso de estudio de una alternativa arquitectónica en desarrollo a la dependencia de modelos de lenguaje de gran escala y servicios en la nube para la ingeniería de software asistida. LAI se define por una restricción de soberanía local —inferencia en la máquina del usuario, sin claves de API ni cuentas externas obligatorias— y por una tesis técnica: que los modelos pequeños (≤3B parámetros), reforzados con enrutamiento medido, recuperación de herramientas, adaptación ligera y verificación determinista, pueden ser suficientes en dominios acotados por esquemas y API.

La tesina sistematiza la evidencia externa que respalda esta tesis, principalmente la formalización de sistemas SLM-default/LLM-fallback de Sharma y Mehta (2025) y la evidencia de Tool RAG con clasificadores DeBERTa en TinyAgent (Erdogan et al., 2024), y la contrasta con los hallazgos internos documentados por LAI: el coste fijo de los esquemas de herramientas en ventanas de 4K, una línea base preliminar de SWE-bench (8/62 = 12.9% con Qwen3-8B), la obligatoriedad de auditorías de olvido tras QLoRA/LoRA y la Regla 18 como protocolo de falsación honesta. También se integra el hallazgo de Zhang y Fan (2026) sobre el olvido en fine-tuning de modelos 7B y el sesgo de las métricas proxy y del juez LLM.

El análisis concluye que LAI presenta una trayectoria técnicamente plausible y una cultura de evaluación prometedora, y que su éxito dependerá de cerrar las brechas de evidencia mediante evaluaciones controladas y preregistradas. La contribución más duradera de LAI no es una métrica de rendimiento, sino una cultura de evaluación: la institucionalización de la falsación preregistrada y la auditoría de olvido como condiciones de despliegue. La agenda de investigación resultante exige evaluaciones controladas de la cascada que conecta modelos pequeños con herramientas y verificación determinista, la replicación controlada de Tool RAG y la medición del impacto del olvido en modelos pequeños.

### 6.4. Implicaciones para la práctica

Para los practicantes, la tesina sugiere tres recomendaciones:

1. **Medir el coste fijo de las herramientas antes de elegir un modelo.** En ventanas de 4K, un perfil de 27 herramientas puede consumir más que la ventana completa; la selección de herramientas es una decisión de ingeniería de contexto, no un detalle de implementación.
2. **Auditar el olvido antes de desplegar cualquier adaptador.** La evidencia de Zhang y Fan muestra que el olvido es la norma y que las métricas proxy pueden enmascararlo; una auditoría con preguntas objetivas y pruebas de McNemar es una condición de despliegue razonable.
3. **Preregistrar las predicciones antes de evaluar una técnica.** La Regla 18 de LAI proporciona un modelo operativo: antes de concluir que una técnica no ayuda, documentar el régimen, los recursos, el mecanismo y la predicción.

---

## Capítulo 7. Conclusiones

La tesina ha examinado el proyecto LAI como caso de estudio de una pregunta científica concreta: ¿puede un agente de programación construido sobre modelos locales pequeños, con adaptación ligera, enrutamiento medido y verificación determinista, ser útil sin recurrir a la nube?

La respuesta que emerge de la evidencia es **afirmativa en plausibilidad y dirección, y condicional en evidencia controlada**. La literatura respalda la plausibilidad de la tesis en dominios acotados por esquemas y API: los SLM son suficientes y a menudo superiores en esas cargas, el Tool RAG con clasificadores ligeros reduce el coste de contexto, y la verificación determinista cierra parte de la brecha con modelos mayores. Los hallazgos internos de LAI —el coste de tokens de las herramientas, la línea base SWE preliminar, la obligatoriedad de las auditorías de olvido y la Regla 18— constituyen un conjunto de prácticas defendibles y transferibles.

LAI se encuentra en fase de desarrollo. La medición SWE de 12.9% es preliminar y de una sola configuración; no hay todavía comparación controlada del routing contra un baseline; no hay ablación del Tool RAG en el repositorio de LAI. La Regla 18 exige esta evidencia antes de descartar una técnica, y la hoja de ruta de éxito exige también producirla antes de consolidar afirmaciones de capacidad.

La contribución más duradera de LAI puede no ser un modelo o una métrica, sino una **cultura de evaluación**: la de un proyecto que trata la falsación honesta como una regla de ingeniería, que audita el olvido antes de desplegar adaptadores y que distingue entre resultados medidos y capacidades declaradas. En un ecosistema donde las afirmaciones de rendimiento suelen ser optimistas, esta cultura es, en sí misma, un hallazgo transferible y una base para el éxito verificable del proyecto.

---

## Referencias

**Documentación primaria del proyecto LAI.** Regla 0, Regla 26, Regla 18, mediciones internas de coste de tokens, línea base SWE-bench preliminar y protocolos de auditoría de olvido. Documento de caso de estudio proporcionado para esta tesina.

**Sharma, R. y Mehta, M. (2025).** *Small Language Models for Agentic Systems: A Survey of Architectures, Capabilities, and Deployment Trade offs.* arXiv:2510.03847. https://arxiv.org/abs/2510.03847

**Erdogan, L. E. et al. (2024).** *TinyAgent: Function Calling at the Edge.* EMNLP 2024 System Demonstrations. arXiv:2409.00608. https://arxiv.org/abs/2409.00608 — Tool RAG con DeBERTa-v3-small: 3.97 herramientas recuperadas con recall 0.998, frente a 6 herramientas y recall 0.968 del RAG básico; reducción de ~2× en el prompt.

**Jimenez, C. E. et al. (2024).** *SWE-bench: Can Language Models Resolve Real-World GitHub Issues?* arXiv:2310.06770. https://arxiv.org/abs/2310.06770

**Zhang, Y. y Fan, B. (2026).** *The Resolution Blind Spot: How Proxy Metrics and LLM-as-a-Judge Mask Forgetting and Reject Pareto-Superior Models in Low-Resource 7B Fine-Tuning.* arXiv:2611.37140. https://arxiv.org/abs/2611.37140 — auditoría de 10 checkpoints Qwen2.5-7B con QLoRA: olvido de −2.43 a −3.75 pp en preguntas objetivas, deriva de formato de hasta −14.9 pp y un juez LLM que devolvió empate 61:61 entre el modelo base y el modelo Pareto-superior.

**Evidencia independiente sobre Qwen3-8B en SWE-bench Verified.** Documentación de que, en modo de llamada a herramientas, 7 de las primeras 13 respuestas fueron malformadas, lo que motivó el uso del modo texto con bloques de código cercados. (Fuente interna de LAI.)

---

## Anexo A. Nota sobre el estatus epistémico de la evidencia

Esta tesina distingue explícitamente entre tres niveles de evidencia:

- **Evidencia medida y documentada por LAI:** coste de tokens de los perfiles de herramientas, línea base SWE-bench de 12.9% (PRELIMINAR), observación de pérdida de 10 pp en el primer intento de fine-tune.
- **Evidencia externa revisada o preprint:** Sharma y Mehta (2025), Erdogan et al. / TinyAgent (2024), Jimenez et al. (SWE-bench, 2024), Zhang y Fan (2026), documentación de Qwen3-8B en SWE-bench Verified.
- **Inferencia de la tesina:** las conclusiones sobre viabilidad condicional, gobernanza epistémica y agenda de investigación.

Las afirmaciones de la tesina se apoyan en la convergencia entre los dos primeros niveles; no se presentan como confirmación definitiva de la tesis de LAI, sino como una evaluación de su plausibilidad y de sus condiciones de verificabilidad.

**Estatus de desarrollo.** Las afirmaciones de esta tesina reflejan el estado actual de LAI. La evidencia medida por LAI se considera preliminar y sujeta a actualización conforme avance el proyecto. La evaluación de éxito debe entenderse como evaluación de trayectoria y de condiciones de verificabilidad, no como certificación final.

**Cierre.** Esta versión consolidada mantiene intactas las Reglas 0, 26 y 18 del proyecto y reorienta la lectura hacia el éxito verificable de LAI: un proyecto en desarrollo con una dirección técnicamente plausible, una cultura de evaluación sólida y una hoja de ruta clara para convertir la evidencia preliminar en evidencia controlada.

## Anexo B. Bibliografía

**Orchid 1.0.** MicheRomChis. (2024). *Orchid 1.0: A ternary LLM aligned with LoRA and ORPO*. Zenodo. https://zenodo.org/records/20452163

**Lyra‑326M.** Lyra Project. (2023). *Lyra: A 326 M parameter language model*. arXiv preprint arXiv:2309.04533. https://arxiv.org/abs/2309.04533

**nanochat.** Karpathy, J. (2023). *nanochat*. GitHub repository. https://github.com/karpathy/nanochat

**Gemma 3 270 M.** DeepMind. (2024). *Gemma 3 270 M*. Blog post. https://deepmind.com/research/gemma

**LocalSWEAgent.** Author. (2025). *Tesina: Local AI Code Assistant – LocalSWEAgent baseline*. Internal document, tesina/tesina.md (section 1.2, line 108). https://github.com/jmbigi/lai/blob/main/tesina/tesina.md