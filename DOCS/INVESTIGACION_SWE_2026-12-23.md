# Investigación externa para la categoría 14 — SWE local (2026-12-23)

**Reglas:** 17, 18, 21, 22, 24, 25, 28.
**Objetivo:** contrastar la estrategia SWE de lai con fuentes primarias verificables,
sin presentar cifras externas como resultados propios.
**Búsqueda:** websearch + lectura de abstracts/HTML de arXiv y repositorios
oficiales el 2026-12-23. Todas las cifras son externas y se citan como contexto.

---

## 1. Fuentes y hallazgos

| Fuente | Región / tipo | Hallazgo relevante | Implicación para lai |
|---|---|---|---|
| **Agentless** — Xia et al., arXiv:2407.01489 (2024, FSE 2025) | EE. UU. (UIUC), peer-reviewed | Pipeline localización → reparación → validación; **32,00 % en SWE-bench Lite** con coste ~0,70 USD, sin agente complejo | Refuerza el diseño por etapas de la estrategia; no hace falta un agente elaborado para obtener señal, pero la reparación debe ser sólida |
| **How Much Do Structural Tools Help Small Coding Agents?** — Bellam, arXiv:2610.33958 (2026) | EE. UU. (UT Austin), preprint | 9 modelos, 500 tareas SWE-bench; las herramientas suben la precisión de función **6–10 pp en 7/9 modelos**; la búsqueda por embeddings aporta, el grafo casi nada; **un 4B con herramientas sigue por debajo de un 32B sin ellas** | Los modelos 1,7–4B se benefician de localización/embeddings, pero no se cierra la brecha de tamaño; hay que especializar y medir el techo con honestidad |
| **SWE-Gym** — Pan et al., arXiv:2412.21139 (2024/2025, ICML 2025) | EE. UU., peer-reviewed | 2.438 tareas reales ejecutables; fine-tuning de agentes + verificadores: **hasta +19 pp** y **32,0 % en SWE-bench Verified** | Los datos ejecutables y el verificador son la palanca; un 3B necesita entrenamiento específico, no solo prompt |
| **R2E-Gym** — Jain et al., arXiv:2504.07164 (2025) | EE. UU., preprint | >8,7K tareas sintéticas ejecutables; **34,4 % pass@1** con 32B; verificadores híbridos (ejecución + sin ejecución) llegan a **51 %** | Escalar datos sintéticos y combinar verificadores; el test-time compute importa |
| **SWE-smith** — Yang et al., arXiv:2504.21798 (2025) | EE. UU., preprint | **50K instancias de 128 repos** generadas por inyección de bugs; **40,2 % Pass@1** con 32B | Para lai: pipeline local de datos sintéticos verificables + LoRA; no depender solo de issues reales |
| **SWE-Flow** — Zhang et al., arXiv:2506.09003 (2025, ICML 2025) | China (Alibaba/Qwen), peer-reviewed | Datos TDD con Runtime Dependency Graph: **16.061 train / 2.020 test**; el fine-tuning de modelos abiertos mejora tareas TDD | Fuente regional (Asia) y método replicable localmente para generar currículos de reparación con tests |
| **Lingma SWE-GPT** — Ma et al., DOI:10.1145/3728981 (2025) | China (Alibaba), peer-reviewed | Modelo de proceso de desarrollo; Lingma SWE-GPT 72B reporta **30,20 %** de issues resueltas | Confirma que el tamaño/entrenamiento específico importa; no es una opción local en 8 GB |
| **Qwen2.5-Coder** — Hui et al., arXiv:2409.12186 (2024) | China (Alibaba), technical report | Serie code-specific **0,5B/1,5B/3B/7B/14B/32B**, preentrenada con >5,5B tokens de código y datos sintéticos | Nuestros v10 usan Qwen2.5 general; una base **Qwen2.5-Coder-3B/7B** es una línea futura más adecuada para SWE |
| **From Finding to Fixing** — Shi et al., arXiv:2610.25826 (2026) | Preprint | 16.248 trayectorias; la localización **no mejora consistentemente** la reparación; localización exacta reduce tokens hasta **39,2 %**, pero los métodos actuales suelen gastar más; las **causas del bug** ayudan | Medir localización y reparación por separado; incluir descripción de causa; no vender FL como solución |
| **Does SWE-Bench-Verified Test Agent Ability or Model Memory?** — Prathifkumar et al., arXiv:2512.10218 (2025) | Canadá (Waterloo), preprint | Modelos **3× mejores** en SWE-bench Verified que en BeetleBox/SWE-rebench; **6×** al localizar archivos; posible contaminación | SWE-bench Verified sirve para comparar, pero no basta; usar SWE-rebench/held-out y declarar el riesgo |
| **SWE-rebench** — Badertdinov et al., arXiv:2505.20411 (2025, NeurIPS 2025) | Europa (Nebius), peer-reviewed | >21.000 tareas interactivas y benchmark **decontaminado**; algunas puntuaciones en Verified están infladas | Evaluación futura en SWE-rebench; no reutilizar Verified como única prueba |
| **Thinking Longer, Not Larger** — Ma et al., arXiv:2503.23803 (2025) | China (Alibaba), preprint | Test-time compute: 32B alcanza **46 % en SWE-bench Verified** con trayectorias y búsqueda guiada por verificador | Best-of-N y verificación ejecutable son la vía para un modelo pequeño; el presupuesto debe medirse |

## 2. Cobertura regional (Regla 25)

- **Asia/China:** Qwen2.5-Coder, SWE-Flow, Lingma SWE-GPT, Thinking Longer.
- **EE. UU./Canadá:** Agentless, SWE-Gym, SWE-smith, R2E-Gym, estudio de tools
  para modelos pequeños, estudio de memoria/contaminación.
- **Europa:** SWE-rebench (Nebius).
- **Limitación declarada:** no se localizaron fuentes primarias específicas de
  SWE-bench para África, Oriente Medio o Latinoamérica en esta búsqueda; no se
  inventan ni se sustituyen por blogs. Se declara la limitación.

## 3. Lectura para lai

1. **Un 3B no resuelve SWE general** con prompts: las herramientas ayudan, pero
   el estudio de modelos pequeños muestra que 4B+tools sigue por debajo de 32B.
   El objetivo realista es **especialización estrecha + verificación**, no
   igualar un 32B.
2. **La localización es necesaria pero no suficiente.** El estudio de FL no ve
   mejora consistente en reparación; hay que medir reparación/validación aparte.
3. **Datos ejecutables y verificador** son la palanca de SWE-Gym/R2E/SWE-smith/
   SWE-Flow. Para lai: generar tareas sintéticas locales con tests, entrenar un
   adaptador de edición/parche y usar best-of-N + verificación.
4. **Base code-specific:** Qwen2.5-Coder-3B/7B es una base mejor que Qwen2.5
   general para una futura especialización SWE; requiere descarga/entrenamiento
   local y no se asume disponible.
5. **Evaluación:** SWE-bench Verified puede estar contaminado; usar SWE-rebench
   o held-out de repositorios no vistos como confirmación.
6. **Test-time compute:** best-of-N con verificación ejecutable y descripción de
   causa; presupuesto explícito por instancia.

## 4. Ajustes a la estrategia local

- S2/S3: mantener localización + edición guiada, añadir **reparación de
  indentación** y verificación; el techo de 3B se mide, no se presume.
- S4: entrenar un **especialista local de edición/parche** con datos sintéticos
  ejecutables (estilo SWE-smith/SWE-Flow) y base **Qwen2.5-Coder-3B/7B** si se
  consigue localmente.
- S5: confirmar en **SWE-rebench/held-out** y registrar el riesgo de
  contaminación de Verified.
- No se copia ninguna cifra externa al tablero; solo se usa como contexto
  (Reglas 12/17/25).

## 5. Enlaces

- https://arxiv.org/abs/2407.01489
- https://arxiv.org/abs/2610.33958
- https://arxiv.org/abs/2412.21139
- https://arxiv.org/abs/2504.07164
- https://arxiv.org/abs/2504.21798
- https://arxiv.org/abs/2506.09003
- https://doi.org/10.1145/3728981
- https://arxiv.org/abs/2409.12186
- https://arxiv.org/abs/2610.25826
- https://arxiv.org/abs/2512.10218
- https://arxiv.org/abs/2505.20411
- https://arxiv.org/abs/2503.23803

Assisted-by: DeepSeek V4.1 Flash (opencode)
Revisado-por: pendiente de revisión humana
