# Pre-registro — MoE pequeño optimizado/entrenado vs denso algo mayor sin optimizar (2026-12-23)

**Reglas:** 0, 12, 17, 18, 22, 24, 25, 26, 30. **Requisitos:** REQ-013,
REQ-062. **Estado:** pre-registro escrito; **no ejecutado**. Falta la decisión
de descargar el MoE y asignar GPU/tiempo.

## 1. Hipótesis

Un **MoE local pequeño** (≈1,3B parámetros activos / ≈6,9B totales),
**optimizado y bien entrenado** con datos verificados del proyecto y serving
ajustado (Q4 + KV `q8_0`), **iguala o supera en éxito verificado** a un modelo
**denso algo mayor** (≈3B) **sin entrenar y con serving por defecto**, con
**menor o igual coste por éxito** (tokens × latencia).

Es la hipótesis de la Regla 26: la capacidad efectiva se desplaza de los
parámetros al sistema (datos, especialización, cuantización y serving), no se
asume que “más parámetros” sea siempre mejor.

## 2. Brazos

| Brazo | Modelo | Optimización | Entrenamiento |
|---|---|---|---|
| **A. MoE optimizado** | OLMoE-1B-7B-0924-Instruct (6,9B total, 1,3B activos, 64 expertos top-8) | Q4_K_M, KV `q8_0`, contexto 8192, serving local | QLoRA NF4 r16 **solo si se autoriza el fp16 (≈13 GB)**; si no, inferencia optimizada y la parte “entrenado” queda **no probada** |
| **B. Denso mayor sin optimizar** | Qwen2.5-3B-Instruct (3,1B densos) | Q4_K_M, configuración por defecto | **Sin fine-tuning** |

No se usa un MoE mayor (deepseek-coder-v2:16b, Qwen1.5-MoE 14B, qwen3-coder
30B): exceden el límite de tamaño. Si OLMoE Q4 no cabe o no se autoriza, el
A/B se declara **bloqueado por hardware**, no se sustituye por un modelo mayor.

## 2b. Límite de tamaño (decisión del operador, 2026-12-23)

**No exagerar el tamaño.** El experimento se limita a:

- MoE: **≤7B parámetros totales y ≤1,5B activos**, cuantizado **Q4_K_M**
  (≈4 GB). Nada de 14B/16B/30B (Qwen1.5-MoE, deepseek-coder-v2:16b,
  qwen3-coder 30B quedan fuera).
- Denso de comparación: **≤3B** (Qwen2.5-3B-Instruct), Q4.
- Descarga: **solo el Q4 (~4 GB)**; no se descarga el fp16 (~13 GB) “por si
  acaso”.
- Si el fine-tuning del MoE exige pesos fp16 y no cabe en 8 GB, **no se hace**:
  se declara que el brazo A es solo inferencia optimizada y la parte
  “bien entrenado” queda como hipótesis no probada, sin fingir resultados.

## 3. Por qué estos modelos

- **OLMoE**: abierto (pesos, datos, código), 1,3B activos/6,9B totales, 64
  expertos top-8; Q4 ≈4 GB, cabe en 8 GB. Referencia: Muennighoff et al.
  (2024), arXiv:2409.02060.
- **Qwen2.5-3B**: denso Apache-2.0, 3,1B, disponible local; es “un poco más
  grande” en cómputo activo que 1,3B. Referencia: Qwen2.5
  (arXiv:2412.15115).
- Alternativa MoE grande: Qwen1.5-MoE-A2.7B (14,3B total/2,7B activos) no cabe
  en 8 GB ni en Q4 (~28 GB fp16); se descarta para este hardware.

## 4. Métricas y diseño

- **Principal:** éxito verificado por tarea en un banco **retenido** de
  desafíos (IA/tool-calling/código) con oráculo oculto; n≥30 por brazo.
- **Coste:** tokens de prompt+completion, latencia p50/p95, VRAM pico,
  segundos por éxito y tokens por éxito.
- **Secundarias:** tasa de código válido, errores de herramienta, olvido en un
  control general (el MoE no debe degradar >1 pp).
- **Diseño pareado:** mismas tareas, mismos prompts, mismo presupuesto de
  iteraciones/contexto y mismo arnés; semillas fijas; ejecución local.
- **Análisis:** McNemar exacto; Wilson 95 % por brazo; n<30 = PRELIMINAR.

## 5. Predicción y falsación

- **H1:** A (MoE entrenado/optimizado) ≥ B (denso 3B sin entrenar) en éxito, y
  mejor coste por éxito.
- **Falsación:** si A ≤ B en éxito con p≥0,05, o si el coste por éxito de A no
  es menor, o si A empeora el control de olvido >1 pp, **se rechaza** y se
  publica el negativo. No se reajusta el umbral ni se elige el mejor
  checkpoint mirando el test.

## 6. Riesgos y límites

- **Entrenar MoE con LoRA** no es trivial: PEFT debe cubrir los pesos de
  expertos; se hará un smoke test (cargar, aplicar LoRA, contar parámetros)
  antes de la campaña. Si no es viable, se declara y no se finge “bien
  entrenado”.
- 8 GB de VRAM: OLMoE QLoRA puede no caber con contexto largo; se probará
  `max_seq_len` 256/384 y Q4.
- Descarga: OLMoE Q4 ≈4 GB (o ≈13 GB HF fp16); requiere decisión del operador.
- La comparación es de **este hardware** y de tareas del proyecto; no
  generaliza a otros regímenes.
- No se usa cloud ni API keys.

## 7. Fuentes

- Muennighoff et al. (2024), *OLMoE: Open Mixture-of-Experts Language Models*,
  arXiv:2409.02060.
- Qwen Team (2024), *Qwen2.5 Technical Report*, arXiv:2412.15115.
- Cai et al. (2024), *A Survey on Mixture of Experts*, arXiv:2407.06204.
- Dettmers et al. (2023), *QLoRA*, arXiv:2305.18403; Hu et al. (2021),
  *LoRA*, arXiv:2106.09685.
- PEFT, *LoRA* (MoE expert weights): <https://huggingface.co/docs/peft/en/package_reference/lora>.
- Estudio de eficiencia MoE en hardware de consumidor: arXiv:2606.21428
  (contexto, no medición local).
- Cobertura geográfica (Regla 25): OLMoE (EE. UU.), Qwen2.5 y survey MoE
  (China); no hay benchmark verificado de Latinoamérica/África para este
  régimen.

## 8. Decisión pendiente (operador)

Descargar **solo** OLMoE-1B-7B en **Q4_K_M (~4 GB)** y hacer el smoke test de
encaje en 8 GB; el A/B se ejecuta después. Sin esa decisión, el pre-registro
queda como diseño y **no se declara nada**.

> Si el operador considera que incluso 7B totales es demasiado, la alternativa
> honesta es no hacer este A/B con MoE y declararlo bloqueado por hardware; no
> se sustituye por un 16B/30B para “cumplir”.

Assisted-by: DeepSeek V4.1 Flash (opencode)
Revisado-por: pendiente de revisión humana
