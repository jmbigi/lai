# Investigación Regla 39 — fuentes para edición exacta, recuperación de tools y SLMs (2027-01-02)

**Reglas aplicadas:** 17 (investigación externa obligatoria con fuentes
verificables), 25 (diversidad geográfica y rigor de fuentes), 11 (las cifras
externas nunca se presentan como resultados de lai), 22 (toda mejora necesita
evidencia local antes/después).

**Método:** búsqueda web + fetch directo de las páginas arXiv de las cuatro
fuentes primarias (2027-01-02). Cada entrada declara región, autores, fecha,
tipo de fuente y URL/DOI. Las fuentes sin fetch completo se marcan como
*secundarias* y no se citan como evidencia primaria.

---

## 1. Fuentes primarias verificadas (fetch de página completa)

### 1.1 Fine-tune de SLMs para tool calling (EE. UU., workshop)

- **Título:** *Small Language Models for Efficient Agentic Tool Calling:
  Outperforming Large Models with Targeted Fine-tuning*
- **Autores:** Priyanshu Jhandi, Orkaz Kazi, Sruthi Subramanian, Nathan Sendas
- **Fecha:** enviado 17-dic-2025; revisión v2 9-mar-2026
- **Identificador:** arXiv:2512.15943 [cs.AI]; DOI `10.48550/arXiv.2512.15943`
- **URL:** <https://arxiv.org/abs/2512.15943>
- **Región:** EE. UU.
- **Tipo de fuente:** preprint **aceptado en workshop** (AAAI 2026 Workshop on
  Agentic AI Benchmarks and Applications for Enterprise Tasks) — no es
  peer-review de congreso completo.
- **Resultado reportado:** fine-tune de OPT-350M (1 época, TRL SFT);
  **77.55 % pass rate en ToolBench** frente a ChatGPT-CoT 26.00 %,
  ToolLLaMA-DFS 30.18 % y ToolLLaMA-CoT 16.27 %.
- **Nota honesta:** el abstract también destaca tareas de resumen, QA y datos
  estructurados; las cifras son externas y **no** son resultados de lai
  (Regla 11).

### 1.2 Recuperación ante interrupciones de respuesta de tools (Asia, AAAI 2027)

- **Título:** *Training LLM Agents to Recover from Tool-Response Interruptions*
- **Autores:** Shuo Chen, Yifan Chen, Yiqun Luo, Yanjun Wang, Bowen Zhu,
  Hanwang Zhang, Shengjie Zhao, Chaochao Lu
- **Fecha:** 15-dic-2026
- **Identificador:** arXiv:2612.23508 [cs.CL]; DOI `10.48550/arXiv.2612.23508`
- **URL:** <https://arxiv.org/abs/2612.23508>
- **Región:** Asia (NTU Singapur y autores chinos)
- **Tipo de fuente:** **aceptado en AAAI 2027 (peer-review)**
- **Resultado reportado:** taxonomía de interrupciones de respuesta de tool
  (runtime execution / response integrity / content consistency) y método
  **TRIAL** (RL interruption-aware). Supera a la base y a GRPO en la media de
  5 benchmarks × 3 escalas, recupera más con menor coste extra de interacción
  y retiene desempeño OOD en 7 benchmarks.

### 1.3 Copia exacta de spans: decodificación con restricciones (Asia, NeurIPS 2026)

- **Título:** *When Copying Is Hard: Copy-Constrained Decoding for Exact Span
  Reproduction*
- **Autores:** Jingcheng Zhang, Li Gao, Zhenyu Liu, Ruiyin Zeng, Zhenyu Song,
  Ruqing Yan, Kentaro Inui, Xixin Chen
- **Fecha:** 20-oct-2026
- **Identificador:** arXiv:2610.28393 [cs.CL]; DOI `10.48550/arXiv.2610.28393`
- **URL:** <https://arxiv.org/abs/2610.28393>
- **Región:** Asia (Japón/China; Inui — Tohoku)
- **Tipo de fuente:** **NeurIPS 2026 (peer-review)**
- **Resultado reportado:** copiar un span exacto aunque esté en contexto falla
  por deriva de límites; propone **CopyGen** (decidir cuándo copiar, cuánto y
  cuándo parar, con verificación token a token): **+35 % de exact match
  relativo sin fine-tune y +4 % con SFT**. Conclusión: la copia exacta es un
  problema de control de decodificación, no se obtiene gratis.

### 1.4 QLoRA internaliza conocimiento de tools en SLMs (EE. UU./Oriente Medio, preprint)

- **Título:** *Internalizing Tool Knowledge in Small Language Models via QLoRA
  Fine-Tuning*
- **Autores:** Yehonatan Shemla, Assaf Yakobe, Tushar Agarwal, Dhruv Patel,
  Kaoutar El Maghraoui
- **Fecha:** 18-may-2026 (v2 26-may-2026)
- **Identificador:** arXiv:2605.17774 [cs.CL]; DOI `10.48550/arXiv.2605.17774`
- **URL:** <https://arxiv.org/abs/2605.17774>
- **Región:** EE. UU. / Oriente Medio (autoría de IBM Research)
- **Tipo de fuente:** **preprint** (sin venue declarado)
- **Resultado reportado:** QLoRA 8-bit con ~1.700 ejemplos en Gemma-4-E4B y
  Qwen3-4B; inferencia *description-free* (sin catálogo de tools en el prompt)
  **supera al baseline informado** (AT-F1 0.65 vs 0.47; judge 3.88 vs 2.88)
  con −82.6 % de longitud de entrada; r=32 maximiza la calidad, rangos menores
  preservan el conocimiento general; **Qwen3-4B muestra mayor catastrophic
  forgetting** en MC general.

---

## 2. Fuentes localizadas sin fetch completo (secundarias — verificar antes de citar como primaria)

- `github.com/AbdelStark/sommelier` (repo): fine-tune de SLMs para tool calling
  JSON; argument exact match 0.707 → 0.876, full-call exact match
  0.705 → 0.874 (repo reproducible, no paper).
- `github.com/XIECHENG6/small-llms-tool-use` (repo): QLoRA 1.5B con 3K
  ejemplos → 86.6 % EM function calling (7B: 89.4 %).
- arXiv:2609.23742 (preprint): *Constrained Decoding Eliminates Structural
  Failures in Small LLMs but Reveals a Scale-Dependent Semantic Gap* — validez
  de esquema 78.6–92.9 % → 100 %, brecha semántica dependiente de escala.
- ACL Anthology `2026.findings-emnlp.1762` **PRFC** (EMNLP 2026 Findings,
  peer-review): recuperación progresiva desde errores de function-calling con
  feedback de errores.
- arXiv:2611.11581 (preprint) *Same Error, Different Recovery*;
  arXiv:2509.18847 (preprint) *structured reflection* para tools;
  arXiv:2603.16901 (preprint) AISA-AR function calling en árabe;
  arXiv:2612.47968 (preprint) Bangla/Banglish tool calling + abstención;
  arXiv:2601.15094 (preprint) multi-task QLoRA en código (0.5B con menos
  issues PMD que single-task).

---

## 3. Traducción a medición local (Reglas 17/22/25)

- **Copiado exacto de literales** (núcleo del dataset v16): CopyGen (NeurIPS
  2026) confirma que el drift en copias exactas es frecuente incluso con el
  target en contexto → justifica el diseño v16 (líneas completas
  `print('expr')` como old/new) y la medición local con la suite held-out y el
  E2E.
- **Recuperación tras errores de tool**: TRIAL (AAAI 2027) y PRFC (EMNLP 2026
  Findings) coinciden con el fallo local del postfix v15 (4 `edit` inválidos
  repetidos sin recuperación) → candidato natural para el dataset **v17**
  (muestras tool-error → retry corregido), pre-registrado, sin tocar la suite
  v15.
- **QLoRA en SLMs internaliza conocimiento de tools** (Shemla et al.) respalda
  la dirección de las Reglas 19/26; el riesgo de forgetting reportado refuerza
  la evaluación sin-olvido ya pre-registrada en v16.
- ToolBench/EM fijados externamente son contexto, **no** resultados de lai
  (Regla 11); toda afirmación de mejora sale de la medición local v16.

---

## 4. Estado

- Este documento es investigación de contexto (Regla 17); no cambia por sí solo
  ninguna nota ni capacidad declarada (Reglas 21/22).
- El resultado del entrenamiento v16 y su evaluación preregistrada se publican
  en `DOCS/CAMBIOS_2027-01-01_REGLA39_HOLA_PY_E2E.md` §2.10 y en
  `DOCS/MODELOS_LOCALES.md`.
