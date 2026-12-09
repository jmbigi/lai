# Verificación de referencias del roadmap de gama baja — 2026-12-09

**Propósito.** Comprobar una a una, con evidencia ejecutada (P0.1/P0.2), las 16
referencias de `DOCS/ROADMAP_GAMA_BAJA_2026-12-09.md`, y separar lo que dice la
fuente de lo que el roadmap le atribuye. No introduce cambios de
comportamiento.

**Método.**

- arXiv: `https://arxiv.org/abs/<id>` (página oficial del abstract) y, cuando el
  dato estaba en el cuerpo, `https://arxiv.org/html/<id>v1`.
- Zenodo: API oficial `https://zenodo.org/api/records?q=…`.
- NeurIPS: ficha oficial `https://neurips.cc/virtual/2026/<id>`.
- Blogs y documentación: URL directa citada en cada fila.
- Búsqueda web para localizar la fuente cuando el documento no daba URL.
- Fecha de consulta: **2026-12-09**.

**Criterio.** Se distingue *existe* (la fuente es localizable) de *dice lo que se
le atribuye* (el dato aparece en la fuente). Una referencia puede existir y estar
mal atribuida.

---

## 1. Resultado global

| Estado | Nº | Referencias |
|---|---:|---|
| Verificada (existe y el dato coincide) | 9 | 1, 2, 3, 4, 7, 11, 13, 14, 16 |
| Existe con atribución incorrecta o imprecisa | 6 | 5, 6, 8, 9, 10, 12 |
| Existe pero **no contiene** el dato citado | 1 | 15 |

> Total: 16. La ref. 14 se cuenta como verificada **solo en el flag**
> (`-ctk q8_0`); su delta de perplejidad queda sin verificar (ver §15).

---

## 2. Referencia 1 — Zhang & Fan (2026)

- **arXiv:** `2611.37140`, enviado 2026-11-27. DOI `10.48550/arXiv.2611.37140`.
- **Título devuelto:** *The Resolution Blind Spot: How Proxy Metrics and
  LLM-as-a-Judge Mask Forgetting and Reject Pareto-Superior Models in
  Low-Resource 7B Fine-Tuning*. Coincide con el citado.
- **Autores:** Yuyang Zhang, Baosong Fan. El roadmap dice «Zhang, Y., et al.»:
  correcto (dos autores).
- **Datos comprobados en el abstract:**
  - Seis adaptadores encadenados r=8, batch efectivo 1: **−2,43 a −3,75 pp**
    sobre **1.359** preguntas de C-Eval/CMMLU, McNemar exacto **p ≤ 0,039**;
    hasta **−12,3 pp** en Computer Networks. ✔
  - r=16, batch efectivo 8: 70,79 % vs 70,86 % base, **p=1,000**; **+2,87 pp**
    sobre el modelo desplegado, **p=0,0084**. ✔
  - Juez LLM de 144 ítems: **61:61**, p=1,000. ✔
  - MDE al 80 % con N=144: **13,1–13,7 pp**; +5 pp requieren **N≈983**. ✔
  - Deriva de formato hasta **−14,9 pp**. ✔ (no citada en el roadmap)
- **Conclusión:** verificada. Es la fuente más importante del roadmap y la que
  obliga a corregir el tamaño del conjunto de control (§2.4 del roadmap).

## 3. Referencia 2 — Blanco (2026)

- **Zenodo:** registro `21134677`, DOI `10.5281/zenodo.21134677`, publicado
  **2026-07-02**, tipo *preprint* (tesis, University of Deusto), autor
  **Endika Blanco**, CC-BY-4.0.
- **Título:** *Memory-Constrained Reasoning: A native QLoRA engine for
  entropy-driven GRPO*. Coincide.
- **Datos comprobados en la descripción oficial:** backbone 4-bit NF4 congelado,
  adaptadores LoRA manuales, checkpointing consciente de VRAM, recuperación de
  OOM por fase; perfil de **768 tokens** completa un diagnóstico de **40 pasos**
  en **RTX 3060 Ti** sin OOM; deltas de pass@1 **positivos pero
  estadísticamente inciertos**.
- **Conclusión:** verificada. Matiz importante: es un **preprint de tesis**, no
  una publicación revisada por pares, y su propio resultado principal es
  incierto. El roadmap no lo sobreafirma.

## 4. Referencia 3 — Aquanode (2026)

- **URL:** `https://aquanode.io/blog/llm-fine-tuning-frameworks`
- **Dato:** «Its docs list a 7B model at 5 GB of VRAM with QLoRA (4-bit), as an
  absolute minimum». Coincide con «mínimos de 5 GB».
- **Conclusión:** existe y coincide, pero es un **blog** que resume la tabla del
  proyecto Unsloth; no es una medición independiente. El mínimo de 5 GB es
  «absolute minimum» del vendor, no un escenario de entrenamiento realista.

## 5. Referencia 4 — local-llm.net (2026)

- **URL:** `https://local-llm.net/compare/unsloth-vs-axolotl-vs-llama-factory`
- **Tabla devuelta (7B, QLoRA, contexto 1024, batch 1):** Unsloth **11 GB /
  3.400 tok/s**; Axolotl **16 GB / 1.500**; LLaMA-Factory **17 GB / 1.400**;
  baseline HF+PEFT 18 GB / 1.200. Coincide con el roadmap.
- **Conclusión:** verificada como fuente secundaria. Las cifras son del autor
  del blog; no hay metodología publicada ni repetibilidad comprobable.

## 6. Referencia 5 — Sun et al. (IFIM)

- **arXiv:** `2509.24637` (v1 2025-09-29; v3 2026-09-03). **Título real:**
  *Extending Fill-In-the-Middle with Instructions for Steerable Code
  Completion*. Comentario: «Accepted by EMNLP 2026 Findings».
- **Autores:** Zhensu Sun, Chengran Yang, Chao Peng, Pengfei Gao, Xiaoning Du,
  Li Li, David Lo.
- **Datos comprobados:** «gains hold … across model scales from **1.5B to 7B**»
  y «at a **modest training cost**». ✔
- **Discrepancias:**
  1. El roadmap lo cita como *Instruction-aware Fill-In-the-Middle (IFIM)*, que
     es el **nombre del método**, no el título del artículo.
  2. El identificador es de **2025** (`2509.*`), no de 2026; el año 2026
     corresponde a la aceptación en EMNLP.
  3. El benchmark es de **100 instrucciones de desarrolladores reales** y mide
     **adherencia a la intención en autocompletado**, no calidad de parches.
- **Conclusión:** existe y respalda el dato de escalas y coste, pero **no**
  respalda extrapolar la mejora al benchmark privado de tareas del agente.

## 7. Referencia 6 — GaLore

- **arXiv:** `2403.03507` (2024), *GaLore: Memory-Efficient LLM Training by
  Gradient Low-Rank Projection*. Repositorio: `jiaweizzhao/galore`.
- **Dato comprobado:** «reduces memory usage by up to **65.5 %** in optimizer
  states» al pre-entrenar LLaMA. ✔
- **Discrepancias:**
  1. El roadmap lo cita como «GaLore AdamW: Memory-efficient PyTorch optimizer.
     **PyPI, 2026**». El 65,5 % es del **paper de 2024**, no de un paquete PyPI
     de 2026.
  2. El ahorro «**8–32×** en matrices grandes» **no aparece** en el abstract ni
     en las fuentes consultadas. **NO VERIFICADO.**
- **Conclusión:** el dato de 65,5 % es correcto; la atribución de año/venue y la
  cifra 8–32× no lo son.

## 8. Referencia 7 — Blogs de gama baja

- **URLs:** `techyorker.com`, `rottenwifi.com`, `geekchamp.com`,
  `itechguides.com`, `sekin.in`, `macmyths.com` publican el mismo artículo
  *Best Lightweight Coding AI Models for PCs With Limited RAM (2026 Guide)*.
- **Dato comprobado:** los presets de **llama.vscode** apuntan a un preset
  **Qwen 1.5B FIM por debajo de 8 GB de VRAM**, un 3B por debajo de 16 GB, y
  **Qwen2.5-Coder 1.5B/0.5B Q8_0** como ejemplos CPU-only. ✔
- **Conclusión:** el dato existe, pero la fuente es contenido SEO replicado; la
  fuente primaria es la documentación de **llama.vscode**. Citar el blog como
  «recursos de gama baja» es débil.

## 9. Referencia 8 — Arabic LLM / QLoRA en 4 GB

- **arXiv:** `2412.17548` (2024-12-23), *Resource-Aware Arabic LLM Creation:
  Model Adaptation, Integration, and Multi-Domain Testing*. Autores: Prakash
  Aryan et al.
- **Dato comprobado:** Qwen2-1.5B adaptado con QLoRA en un sistema con **solo
  4 GB de VRAM**. ✔
- **Discrepancias:** el roadmap lo cita como «**Taylor & Francis (2026)**». La
  versión publicada es un **capítulo de Springer**
  (`10.1007/978-3-031-83793-7_27`, 2025). Ni la editorial ni el año coinciden.
- **Conclusión:** el dato es correcto; la atribución bibliográfica, no.

## 10. Referencia 9 — [OI] y SWE-bench

- **URL:** `https://openai.com/index/why-we-no-longer-evaluate-swe-bench-verified/`
  (23 de febrero de 2026), y la entrada posterior *Separating signal from noise
  in coding evaluations*.
- **Dato comprobado:** «**59.4 %** of the **138 problems** contained material
  issues in test design and/or problem description».
- **Discrepancias:**
  1. El roadmap dice «59,4 % de tests defectuosos en Verified». El 59,4 % es de
     los **138 problemas auditados** (≈27,6 % del set de 500), no de todo
     SWE-bench Verified. La generalización es incorrecta.
  2. «~30 % de tareas rotas en Pro» **NO VERIFICADO** en las fuentes consultadas.
- **Conclusión:** el 59,4 % existe con otro denominador; el 30 % no se pudo
  confirmar.

## 11. Referencia 10 — FIM mid-training

- **arXiv:** `2607.12463` (v1 2026-07-14; v3 2026-07-19). **Título real:**
  *Function-Aware Fill-in-the-Middle as Mid-Training for Coding Agent Foundation
  Models*.
- **Autores:** **Yubo Wang**, Jiarong Liang, Yuxuan Zhang, Xuye Liu, Cong Wei,
  Yuyu Zhang, Ping Nie, Wenhu Chen. El roadmap cita «**Liu, X., et al.**»: el
  primer autor es **Wang, Y.**; Liu es el cuarto. Atribución incorrecta.
- **Datos comprobados:** corpus de **2,6B tokens** de 968 repositorios;
  **+2,8/+3,0** en SWE-bench Verified para 7B/14B y **+3,2** en Qwen3-8B;
  +3,7/+4,0/+5,4 en SWE-bench Lite. ✔
- **Conclusión:** el dato coincide; el autor citado, no.

## 12. Referencia 11 — RECAP

- **arXiv:** `2608.13292` (2026-08-13), *Refine After Generation: Toward Correct
  and Concise Patches in LLM-based Program Repair*. Autores: Wenqiang Luo, Jacky
  Keung, Xiaoyu Shi, Yicheng Sun, Boyang Yang, Zhou Yang, Haoye Tian.
- **Datos comprobados:** cambios totales medios de **+242,14 % a +4,24 %**;
  cambios netos de **+348,24 % a −39,75 %**; preserva o mejora hasta **42
  instancias**; los baselines de prompting/untangling/minimalidad pierden **49 a
  217 instancias**. ✔
- **Conclusión:** verificada en título, autores y cifras. Es la referencia mejor
  alineada con el roadmap.

## 13. Referencia 12 — Repairability Gap

- **Ficha oficial:** `https://neurips.cc/virtual/2026/178984` — *Poster in
  Workshop: ML for Systems*. OpenReview `a0hn7SZjbJ`. Autores: Mohammed Karim,
  Pooyan Jamshidi.
- **Datos comprobados:** AUROC **0,531–0,569** para GPT (features de
  incertidumbre y desacuerdo); mejor en Qwen (FEVER 0,644, MMLU 0,679);
  «repairability … is deployment-specific». ✔
- **Discrepancia:** el roadmap lo cita como «NeurIPS 2026» sin indicar que es un
  **workshop**, no la conferencia principal. No invalida el dato, pero cambia el
  peso que se le puede dar.
- **Conclusión:** existe y los números coinciden; el venue está sobredimensionado.

## 14. Referencia 13 — Signed Rescue Routing

- **arXiv:** `2609.07786` (2026-09-07), *Signed Rescue Routing: Harm-Aware
  Cascades for Efficient LLM Inference*. Autores: Zheyuan Wang, Siyu Li,
  Peiqiao Song, Sijia Chen, Qianqian Song, Qiao Liu.
- **Observación:** el **abstract de la v1 tiene valores «TBD»**; los números
  están en el **texto completo** (`/html/2609.07786v1`), donde aparecen:
  - AUACC **0,6811** (SRR), **0,6716** (error predictor), **0,6659** (entropía),
    0,7121 (oráculo).
  - Qwen3-4B 61,8 % y Qwen3-8B 68,9 % en el conjunto de test; 5.165 ejemplos.
- **Conclusión:** verificada, pero **solo en el cuerpo del artículo**; quien
  consulte el abstract verá «TBD». El roadmap acierta en 0,6811 vs 0,6659.

## 15. Referencia 14 — KV cache en llama.cpp

- **Fuente:** `tools/server/README.md` de `ggml-org/llama.cpp` (consultado
  2026-12-09).
- **Dato comprobado:** `-ctk, --cache-type-k TYPE` y `-ctv, --cache-type-v
  TYPE` con valores permitidos `f32, f16, bf16, f8_e4m3, q8_0, q4_0, q4_1,
  iq4_nl, q5_0, q5_1`; **por defecto `f16`**. ✔
- **No comprobado aquí:** el delta de perplejidad «+0,002–0,05» que el roadmap
  atribuye a una «guía de KV-cache». **NO VERIFICADO** en esta sesión; requeriría
  medirlo con `llama-perplexity` en este equipo.
- **Conclusión:** el flag y su disponibilidad están verificados; el coste en
  calidad no.

## 16. Referencia 15 — Intelligibberish (2026)

- **URL:** `https://intelligibberish.com/articles/speculative-decoding-for-local-llms`
  (14 de octubre de 2026).
- **Lo que dice:** estrategias `--spec-type` de llama.cpp (`draft-simple`,
  `draft-eagle3`, `draft-dflash`, `draft-mtp`, `ngram-*`), que `--spec-draft-n-max`
  tiene **default 3**, que la aceptación es específica de la carga, y que el
  n-gram funciona mejor en **refactor de código y texto repetido**.
- **Lo que el roadmap le atribuye y NO aparece:**
  1. «aceptación en código ~0,15» — no está en el artículo.
  2. «`n_max=2` más lento que `n_max=1` en CPU» — no está en el artículo.
- **Conclusión:** la referencia existe y es útil, pero **no respalda** las dos
  cifras que el roadmap usa para justificar probar `n_max=1`. Esas cifras quedan
  como **NO VERIFICADAS**.

## 17. Referencia 16 — Brown, Cai & DasGupta (2001)

- **Fuente:** *Statistical Science* **16(2):101–133** (mayo 2001), DOI
  `10.1214/ss/1009213286`.
- **Conclusión:** verificada. Es la base correcta para los intervalos de Wilson
  que ya usa `lai_rust/src/estimate.rs` y `swebench/estimate.py` (Regla 12).

---

## 18. Correcciones que se trasladan al roadmap

| # | Corrección | Efecto |
|---|---|---|
| 1 | Conjunto de control de olvido: dimensionarlo por su MDE (1.000 → ≈4,0 pp; **3.136 para 2,5 pp**; 19.600 para 1 pp) | Cambia el diseño de la Fase 0 y de REQ-048; corregida la cifra «≥1.000 para 2–3 pp» |
| 2 | IFIM se evalúa con su métrica (adherencia/infilling), no con el benchmark SWE privado | Cambia el criterio de aceptación de la Fase 5 |
| 3 | Autores/venue de las refs 6, 8, 10 y 12 corregidos | Bibliografía honesta (Regla 17) |
| 4 | Refs 5, 9 y 15: no se les atribuye lo que no dicen | Se retiran dos justificaciones (`n_max=1`, «~30 % en Pro») |
| 5 | Delta de perplejidad de `q8_0` marcado como no medido | Obliga a medirlo antes de afirmarlo |
| 6 | Entrenamiento externo (RECAP/profesor) marcado como conflicto con la Regla 0 | Requiere decisión del operador |
