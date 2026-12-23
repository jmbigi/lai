# Estrategias de especialización: qué funcionó, qué falló y por qué (2026-12-23)

**Reglas:** 10, 12, 17, 18, 19, 22, 25, 30. **Ámbito:** servicio local de
especialización (Regla 30) y adaptadores LoRA/QLoRA del proyecto.
**Estado:** documento de estrategia basado en mediciones locales y fuentes
primarias; no declara capacidades nuevas.

---

## 1. Estrategias que funcionaron (con evidencia local)

### S1. Datos verificados por contrato + flywheel (la palanca principal)

- v10: **3/192 → 24/192** en OOD (McNemar p=2,0e-05), 3/3 semillas
  significativas en L2 (+15,6/+15,6/+10,4 pp).
- El flywheel genera trayectorias y solo entran las que pasan el contrato
  (rejection sampling); el dataset del servicio creció a **1 493 filas
  verificadas** con dedup SHA-256.
- Lección: la calidad/verificación del dato movió la aguja más que cambiar de
  modelo o de tamaño. Referencias: Distilling Step-by-Step
  (arXiv:2305.02301) y LIMA (arXiv:2305.11206) para calidad sobre cantidad.

### S2. Guardián congelado multi-banco + aceptación sin regresión

- Bancos id/style/ood/family/family_b (32 tareas), nunca L1/L2 para aceptar.
- Solo se promueve si no hay regresión y hay evidencia en ≥2 bancos (v3).
- Resultado: **2 aceptados / 15 rechazados**; el ciclo 9 superó su test
  pre-registrado en L3b nominalmente (**+10,4 pp, p=0,0129**; sin superar
  Bonferroni de 18 ciclos, α≈0,00278) y el ciclo 2 (v1) **no** se confirmó en
  L1/L3b (+2,1 pp, p=0,754). El guardián evita promociones por ruido.
- Referencia metodológica: McNemar exacto (1947) y intervalos de Wilson
  (Brown, Cai & DasGupta 2001).

### S3. QLoRA 4-bit NF4 para 0,5B–3B en 8 GB

- 3B QLoRA: `train_runtime` 4 012,79 s, adapter sha256 `ac23c599…`, servido con
  `q4_k_m` + adapter. Permite especializar 3B en una RTX 3070 Laptop de 8 GB.
- Referencia: QLoRA (arXiv:2305.18403).

### S4. Pre-registro + SHA-256 + publicación de negativos

- Cada hipótesis se pre-registra antes de medir (fichero + SHA), con predicción
  y falsación. Los rechazos se publican (rank8_w2, upper_layers) en vez de
  ocultarse. Esto permite aprender de fallos y evita cherry-picking.
- Reglas 18/22; lecciones `L-2026-*`.

### S5. Preflight de capacidad antes de gastar GPU

- Causa raíz del ciclo 21: **2 932 736** parámetros entrenables (33 % del mejor
  de **8 798 208**) con train_loss 0,186 vs 0,090 → id 13→3 (p=0,002).
- Estrategia nueva: `--trainable-only` mide parámetros en CPU y el servicio
  omite hipótesis que bajen del **50 %** del mejor, registrándolas como
  `omitida_capacidad`; el ciclo continúa con la configuración completa.
- Validación real: ciclo 22 omitió `attn_only` (**2 162 688**) en 11 s y siguió
  entrenando en GPU. Ver `DOCS/CAMBIOS_2026-12-23_ESTRATEGIA_CAPACIDAD.md`.

### S6. Disciplina de medición del arnés

- Brazos pareados con el mismo servidor, orden alternado, McNemar exacto,
  Wilson 95 %, bootstrap por familia y MDE calculado.
- Se corrigieron dos defectos que inflaban resultados: MDE dividido por
  discordancias (2026-12-20) y configuración del brazo base mal fusionada.
- Referencias: SWE-bench (arXiv:2310.06770) para separar predicción/evaluación;
  Brown et al. 2001 para IC.

---

## 2. Estrategias que fallaron (y qué enseñaron)

| Estrategia | Resultado | Causa medida | Decisión |
|---|---|---|---|
| LoRA solo capas 16–23 (`upper_layers`) | id 13→3, family 8→2, p=0,002 | 2,93 M params (33 %), loss 0,186 | Publicado negativo; no repetir sin capacidad |
| LoRA solo atención (`attn_only`) | **Omitida** por preflight (2,16 M) | Capacidad <50 % | No se gasta GPU |
| rank 8 (ciclos 19–20) | Rechazados | 4,40 M params (50 %), loss ~0,17 | En el suelo; solo con más datos/épocas |
| rank 32 (ciclos 17–18) | Rechazados por guardián | 17,6 M params; no mejora | Más capacidad no basta |
| Ciclo 2 aceptado v1 | No confirmado en L1/L3b (+2,1 pp, p=0,754) | Selección/ruido del guardián | Aceptación v3 (≥2 bancos) |

**Lección central:** en este régimen, reducir capas/módulos/rank sin más datos
degrada; la palanca que funcionó fue **datos verificados**, no recortar el
adaptador. Referencia: Hu et al. (2021) §7 y Biderman et al. (2024) muestran que
aplicar LoRA a todos los módulos es la práctica que mejor ajusta.

---

## 3. Próximas estrategias (pre-registrables, sin afirmar resultados)

1. **Reducir el ruido del guardián antes de aceptar/rechazar más**: repetir
   bancos o aumentar n (32→64) y reportar el efecto. Hoy el “mejor” guardado
   (id 15) y la base re-medida (id 13) difieren 6,25 pp por ruido; el registro
   ya separa `best_stored` y `baseline_remeasured`.
2. **Calidad de datos**: near-duplicados (SimHash) y minería de fallos reales;
   medir con el mismo guardián. Referencia: Lee et al. (2022),
   *Deduplicating Training Data Makes Language Models Better*
   (arXiv:2107.06499).
3. **Contexto 384** solo si crece el truncado (hoy 4/1489); no cambia capacidad.
4. **LR/scheduler**: cosine vs lineal con la misma capacidad; pre-registrar.
5. **Base + adaptadores por rol** (experimento B del plan de cómputo) con
   control de olvido y coste de cambio.
6. **Guardián con tareas reales multiarchivo** para no sobreajustar a un solo
   archivo; hoy el A/B jerárquico es de un archivo.

Cada una exige pre-registro, n, métrica principal, falsación y presupuesto
(Regla 18); ninguna se declara ganadora sin medirse.

---

## 4. Fuentes (verificadas)

- Hu, E. J. et al. (2021). *LoRA: Low-Rank Adaptation of Large Language
  Models.* arXiv:2106.09685. <https://arxiv.org/abs/2106.09685>
- Dettmers, T. et al. (2023). *QLoRA: Efficient Finetuning of Quantized LLMs.*
  arXiv:2305.18403. <https://arxiv.org/abs/2305.18403>
- Biderman, D. et al. (2024). *LoRA Learns Less and Forgets Less.*
  arXiv:2405.09673. <https://arxiv.org/abs/2405.09673>
- Zhou, C. et al. (2023). *LIMA: Less Is More for Alignment.*
  arXiv:2305.11206. <https://arxiv.org/abs/2305.11206>
- Lee, K. et al. (2022). *Deduplicating Training Data Makes Language Models
  Better.* ACL 2022, arXiv:2107.06499.
  <https://aclanthology.org/2022.acl-long.577>
- Hsieh, C.-Y. et al. (2023). *Distilling Step-by-Step! Outperforming Larger
  Language Models with Less Training Data and Smaller Model Sizes.*
  arXiv:2305.02301. <https://arxiv.org/abs/2305.02301>
- Jimenez, C. E. et al. (2023). *SWE-bench: Can Language Models Resolve
  Real-world GitHub Issues?* arXiv:2310.06770.
  <https://arxiv.org/abs/2310.06770>
- Brown, L. D., Cai, T. T. & DasGupta, A. (2001). *Interval Estimation for a
  Binomial Proportion.* Statistical Science 16(2):101–133.
- McNemar, Q. (1947). *Note on the sampling error of the difference between
  correlated proportions or percentages.* Psychometrika 12(2):153–157.
- Cobertura geográfica (Regla 25): C-Eval (arXiv:2305.08322, China), CMMLU
  (arXiv:2306.09212, China) y Qwen2.5 (arXiv:2412.15115, China) se usaron como
  contexto de datos/modelos; no hay benchmark verificado de
  Latinoamérica/África en esta revisión, limitación declarada.
- PEFT, `LoraConfig`: <https://huggingface.co/docs/peft/package_reference/lora>

**Fecha de consulta:** 2026-12-23.

---

## 5. Límites

- Las cifras v10/L2/L3b son del régimen 0,5B–3B y tareas de tool-calling; no
  generalizan a SWE ni a modelos mayores.
- El suelo del 50 % es una estrategia de eficiencia basada en un fallo medido,
  no un óptimo demostrado.
- El guardián de 32 tareas tiene ruido; las diferencias <6 pp deben tratarse
  como preliminares hasta aumentar n o repetir bancos.
- Este documento no cambia notas del tablero (Regla 21) ni declara capacidad
  nueva.

Assisted-by: DeepSeek V4.1 Flash (opencode)
Revisado-por: pendiente de revisión humana
