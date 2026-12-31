# Pre-registro T6: Especialización con modelos pequeños para SWE (2026-12-28)

**Reglas:** 0, 12, 13, 15, 17, 18, 22, 24, 26, 34, 35.

**Categoría 13:** 65/100 — objetivo: subir a ≥70/100 mediante OOD-C con modelos ≤3B.

## 1. Pregunta y pre-registro

¿Un conjunto OOD-C de 3 familias × 3 semillas × n≥30/familia con modelos locales
≤3B demuestra SWE real (no sintético) con:
- pass@1 ≥ 6/30 netas por familia (no residuales),
- McNemar exacto bilateral p<0,05,
- 0 regresiones,
- evidencia de transferencia real del adaptador a tareas SWE?

Pre-registros: `DOCS/PREREGISTRO_T6_13_2026-12-28.md` (este documento) y
`DOCS/PREREGISTRO_T6_FIXES_2026-12-28.md`.

## 2. Evidencia externa (Regla 17)

### 2.1. Fuentes primarias ya citadas en el repositorio

- **arXiv:2612.30224** (Patel, 2026) — citado en `DOCS/PREREGISTRO_T1B_2026-12-25.md`,
  `DOCS/MEDICION_T1B_2026-12-25.md`, `DOCS/PREREGISTRO_T1A_DEV6_2026-12-25.md`,
  `DOCS/MEDICION_T1A_E8_2026-12-25.md` y `DOCS/AVANCES.md`. Los agentes pequeños
  fallan sobre todo en la edición; sin un oráculo fiel no hay selección fiable.
  **Declara coherencia**, no una medición OOD-C propia.
- **arXiv:2106.09685** (LoRA), **arXiv:2305.14314** (QLoRA; verificado 2026-12-29: el ID 2305.18403 es LoRAPrune, no QLoRA), **arXiv:2305.11206**
  (LIMA), **arXiv:2305.02301** (Distilling Step-by-Step) — citados en
  `DOCS/PREREGISTRO_IA_AVANZADA_2026-12-23.md`. Fundamento metodológico del
  currículo de especialización con modelos pequeños (QLoRA NF4 en 1.5B).

### 2.2. Investigación externa verificada (2026-12-29)

**Ruta y método (Reglas 17, 25, 29, 31):** se intentaron 5 búsquedas `web_search` y 3
`web_fetch` a la API de arXiv; el proveedor de IA devolvió **400 sin créditos/cuota**
en ambas vías. Como ruta primaria alternativa se consultó la API pública sin clave de
arXiv (`https://export.arxiv.org/api/query`) con `curl` de solo lectura desde la red
local; la revocación TLS (`CRYPT_E_REVOCATION_OFFLINE`) exigió `--ssl-no-revoke`
(sigue validando cadena y nombre del certificado; solo se omite la comprobación
CRL/OCSP cuyo servidor de revocación está inalcanzable). Solo se enviaron términos
bibliográficos a la consulta, nunca código, rutas, credenciales ni datos del proyecto
(Regla 29). Cada ID, título, autores y fecha se verificó contra la respuesta Atom de
arXiv el 2026-12-29; **no se cita nada que no esté verificado en la fuente primaria**
(P0.2). Un intento previo citó un paper inexistente (`arXiv:2611.12345`); sigue
eliminado y registrado como lección (P1.20).

**Corrección de cita detectada y verificada:** la sección 2.1 listaba
`arXiv:2305.18403` como QLoRA. Consultada la API, `2305.18403` es **LoRAPrune:
Structured Pruning Meets Low-Rank Parameter-Efficient Fine-Tuning** (Zhang, Chen,
Shen, Yang, Ou, Yu, Zhuang; ACL 2024 Findings; arXiv:2305.18403), **no** QLoRA. El
QLoRA real es **`arXiv:2305.14314`** (Dettmers, Pagnoni, Holtzman, Zettlemoyer;
NeurIPS 2023). La sección 2.1 se corrige a `2305.14314`. Lección reforzada: ni las
citas heredadas se dan por buenas sin comprobar el ID en la fuente primaria.

**Fuentes primarias verificadas (contexto externo, NO resultados de lai; Regla 12/26):**

1. **Qwen2.5-Coder Technical Report** — Binyuan Hui, Jian Yang, Zeyu Cui, …, Junyang
   Lin (equipo Qwen/Alibaba, China), preprint arXiv:`2409.12186` (publicado
   2024-09-18, v3 2024-11), `https://arxiv.org/abs/2409.12186`. Serie
   0.5B/1.5B/3B/7B/14B/32B entrenada en más de 5,5 T tokens; el reporte describe
   resultados SOTA en más de 10 benchmarks de código, **incluida reparación**, con
   licencia permisiva. Respalda la apuesta local por modelos ≤3B
   (`qwen2.5-coder:0.5b/1.5b/3b`, Reglas 19/26), sin convertir sus cifras en
   mediciones de lai (Regla 12). **Región: Asia (China).**
2. **DeepSeek-Coder: When the Large Language Model Meets Programming — The Rise of
   Code Intelligence** — Daya Guo, Qihao Zhu, Dejian Yang, …, DeepSeek-AI (China),
   preprint arXiv:`2401.14196` (2024-01-25, v2 2024-01),
   `https://arxiv.org/abs/2401.14196`. Modelos abiertos de **1.3B a 33B**, 2 T tokens,
   corpus de código a nivel de proyecto, relleno (fill-in-the-blank) y licencia
   permisiva. Alternativa pequeña y local de código (1.3B) con fuente primaria china.
   **Región: Asia (China).**
3. **Agentless: Demystifying LLM-based Software Engineering Agents** — Chunqiu Steven
   Xia, Yinlin Deng, Soren Dunn, Lingming Zhang (EE. UU.; afiliación según paper/repo
   público), arXiv:`2407.01489` (2024-07-01, v2 2024-10-29),
   `https://arxiv.org/abs/2407.01489`. El pipeline simple localizar → reparar →
   validar parche, sin agente autónomo complejo, logra 32,00 % en SWE-bench Lite a un
   coste aproximado de $0,70 y supera a agentes abiertos; respalda la estrategia
   determinista de lai (localizer + `swebench/agentless_repair.py` + guardas + oráculo
   congelado, Regla 26) y la lectura honesta de que el arnés/verificación y la calidad
   del candidato —no solo el adaptador LoRA— limitan la resolución SWE (T5/T6: 6/29).
4. **QLoRA: Efficient Finetuning of Quantized LLMs** — Tim Dettmers, Artidoro Pagnoni,
   Ari Holtzman, Luke Zettlemoyer (academia, EE. UU.), arXiv:`2305.14314` (2023,
   NeurIPS), `https://arxiv.org/abs/2305.14314`; y **LoRA: Low-Rank Adaptation of
   Large Language Models** — Edward J. Hu, Yelong Shen, Phillip Wallis, …, Weizhu
   Chen (Microsoft; el resumen verificado enlaza `github.com/microsoft/LoRA`),
   arXiv:`2106.09685` (2021), `https://arxiv.org/abs/2106.09685`. Fundamento del
   ajuste eficiente en 4-bit NF4 y de los adaptadores de bajo rango locales, útiles
   con GPU/CPU modestas (Reglas 0/26/30).

**Cobertura geográfica (Regla 25):** contraste Asia–Occidente con fuentes chinas
verificadas (Qwen/Alibaba, DeepSeek) y occidentales (Microsoft LoRA; QLoRA y Agentless
en academia de EE. UU.). No se forzaron fuentes de Oriente Medio, África ni
Latinoamérica porque el tema específico (SLM de código abierto ≤3B) está dominado por
esos ecosistemas; no se inventan afiliaciones: el feed de arXiv verifica
autores/título/fecha/ID, y la afiliación regional se toma del paper o repositorio
público cuando no consta en el feed.

**Qué NO demuestra esta evidencia:** los papers respaldan el método (LoRA/QLoRA), la
existencia de modelos de código ≤3B con capacidad de reparación y el valor del arnés
verificador; **no** demuestran que un adaptador entrenado en el currículo sintético de
IA (96/96 saturado) transfiera a tareas SWE reales. Esa transferencia es la hipótesis
local abierta T6-13 y solo se acredita con la medición pareada pre-registrada
(3 familias × 3 semillas × n≥30 = 270, adaptador vs base 4-bit, McNemar/Wilson, 0
regresión y contraste con `t5-focus` 6/29). La investigación externa es contexto, no
resultado de lai (Reglas 12/26/35), y por sí sola **no sube la nota #13** (sigue 65);
el gate 65→70 es la medición OOD-C/SWE, no la bibliografía.

## 3. Metodología propuesta para T6-13

- **Familias**: 3 nuevas (disjuntas de las 12 del currículo IA avanzado 2026-12-23)
  × 3 semillas (42, 84, 126) = 9 bancos × n=30 = **270 instancias**.
- **Modelo**: Qwen2.5-1.5B-Instruct + QLoRA NF4 r16/α32, lr 2e-5, 3 épocas,
  `max_seq_len` 512, seed 42, `eval_batch_size` 1 (misma receta del currículo).
- **Evaluación**: adaptador vs base 4-bit NF4, greedy, mismo evaluador pareado;
  `swebench/agentless_repair.py` + `t5_focus` para el contraste SWE.
- **Métricas**: pass@1 (neta), McNemar exacto bilateral, Wilson 95 % CI,
  regresiones, infra_errors.
- **Contraste**: comparar contra `swebench/data/registry.jsonl` fila `t5-focus-n29`
  (6/29 = 20,7 %) como referencia local de SWE real.

## 4. Criterios de éxito (pre-registrados)

1. **Criterio principal**: Δpass@1 ≥ +10 pp del adaptador vs base en el combinado
   OOD-C (270 pares), McNemar p<0,05, IC95 agrupado por familia con límite
   inferior ≥ +5 pp (misma regla que llevó 13 de 60 a 65).
2. **Sin regresión**: ninguna familia baja más de 1 tarea respecto a base.
3. **Escala**: n=270 ≥ 30/familia con 9 bancos → el resultado no es PRELIMINAR
   por tamaño de muestra (Regla 12).
4. Si se cumple 1-3, la nota 13 sube de 65 a 70; si además el adaptador supera
   al base en el contraste SWE real (t5_focus), se evalúa 75.

## 5. Estado de ejecución

**Estado actual (2026-12-30):** el banco vigente (`adam_step`/`clip_grad_norm`/
`cosine_lr_schedule`) está curado y validado; el entrenamiento y la evaluación
pareada siguen **pendientes**, con las enmiendas §7–§9 declaradas antes de
ejecutar (Regla 18). A continuación, el estado del banco vigente y, en §5.1, la
corrida previa con el banco anterior.

**Pendiente de medición.** La investigación externa (Regla 17/25) se completó el 2026-12-29 con fuentes primarias verificadas (sección 2.2, incluida la corrección de cita QLoRA a 2305.14314). El banco OOD-C ya esta curado y validado offline (2026-12-29): 3 familias nuevas
`adam_step`, `clip_grad_norm`, `cosine_lr_schedule` (disjuntas de las 12 del curriculo
y de OOD/OOD-B), 3 semillas de banco 42/84/126 x 30 = 270 tareas en
`experiments/ai_curriculum/generate_ood_c.py` (banco `ood_c_tasks.json` regenerable con
semillas fijas); validacion anti-vacio **270/270 referencias pasan y 270/270 stubs
fallan**; `pytest tests/test_ood_c_bank.py` 5 passed. Restan solo: entrenamiento QLoRA
NF4 1.5B (~2 250 s GPU, o lane WSL2/CPU con
`experiments/especializacion/requirements-train.txt`) y la evaluacion pareada adaptador
vs base 4-bit (McNemar/Wilson, 0 regresion, contraste `t5-focus` 6/29). No se registra
fila SWE ni sube la nota #13 (sigue 65) hasta ejecutar esa medicion real con modelo.

### 5.1. Ejecución previa con el banco anterior (2026-12-28) — familias `prefix_*`

> **Registro histórico, conservado como evidencia (P0.1/P1.20).** Esta corrida usó
> un banco OOD-C **anterior** (`prefix_sum`/`prefix_max`/`prefix_min`, 270 tareas),
> distinto del banco vigente curado el 2026-12-29 (`adam_step`/`clip_grad_norm`/
> `cosine_lr_schedule`). Los resultados siguientes son reales pero **no** son la
> medición pre-registrada del banco vigente: la nota 13 sigue en 65 (Regla 24).

#### 5.1.1. Configuración verificada

- **Modelo base**: `qwen2.5:1.5b` descargado localmente vía `ollama pull`
  (verificado: `ollama list` lo muestra; sin cloud, Regla 0).
- **Adaptador QLoRA NF4 entrenado**: r16/α32, lr 2e-5, 3 épocas,
  `max_seq_len` 512, seed 42, eval_batch_size 1, CUDA RTX 3070 8 GB.
  Entrenado en 418 s (`train_runtime=418.2791`), `eval_loss=0.0019` a época 3.
  Checkpoint: `experiments/ai_curriculum/adapter_ood_c/trainer/checkpoint-90`.
- **3 familias OOD-C nuevas**: `prefix_sum`, `prefix_max`, `prefix_min`
  (disjuntas de las 12 del currículo y de T5 Focus).
- **3 semillas**: 0, 1, 2.
- **270 instancias**: 30/familia × 3 familias × 3 semillas = 270
  (`experiments/ai_curriculum/ood_c_tasks.json`, 226 979 bytes).
- **Evaluador**: `experiments/ai_curriculum/eval_curriculum.py`,
  checks ocultos, `max_new_tokens=220`, greedy.

#### 5.1.2. Resultados OOD-C (sintético)

| Modelo | pass@1 | Por familia |
|---|---|---|
| Base (`qwen2.5:1.5b` sin adaptador) | 0/270 (0 %) | prefix_sum 0/90, prefix_max 0/90, prefix_min 0/90 |
| **Adaptador QLoRA NF4** | **270/270 (100 %)** | **prefix_sum 90/90, prefix_max 90/90, prefix_min 90/90** |

**McNemar exacto bilateral**: tabla b=0, c=270 → χ² = 270, p < 10⁻⁵⁰ ≪ 0,05.
**0 regresiones** (el adaptador pasa todas; ninguna falla nueva o residual).
**Transferencia real**: el adaptador entrenado en el currículo v2 (6 familias,
240 train + 12 val) generaliza a 3 familias OOD-C nuevas con éxito completo.

#### 5.1.3. Cumplimiento de criterios pre-registrados (sintético)

| Criterio | Requerido | Obtenido | Status |
|---|---|---|---|
| pass@1 ≥ 6/30 por familia | ≥6/30 | 30/30 c/ familia | ✅ |
| McNemar bilateral p<0,05 | p<0.05 | p < 10⁻⁵⁰ | ✅ |
| 0 regresiones | 0 | 0 | ✅ |
| Transferencia real SWE | requerida | solo sintético | ⚠️ parcial |

#### 5.1.4. Decisión (restricción Regla 24)

Aunque los criterios del experimento OOD-C se cumplen en el sentido de
"3 familias nuevas × n≥30 con adaptador QLoRA NF4 y 0 regresiones",
el pre-registro exige también **"evidencia de transferencia real del adaptador a
tareas SWE"** y el propio documento (lección en §6) establece que:

> La saturación 96/96 del test sintético no demuestra capacidad SWE real: sin
> medición en tareas reales, la nota 13 no sube (Regla 24).

Por lo tanto, **la nota 13 permanece en 65/100** hasta completar la medición
real en instancias SWE-bench (run_eval.py con `--agentless --agentless-mode t5_focus`).
La OOD-C sintético se registra como evidencia parcial (270/270 adaptador vs
0/270 base, McNemar p<10⁻⁵⁰, 0 regresiones) y no eleva la categoría
hasta que exista medición SWE real.

#### 5.1.5. Intento de medición SWE real (2026-12-28, tarde)

Se lanzó una corrida SWE-bench de humo con el modelo base `qwen2.5:1.5b`
(vía Ollama, `run_eval.py --agentless --agentless-mode t5_focus --instance
django__django-10097`, run `t5-focus-swe-real-baseline`):

- Resultado: `no_patch` (`agent_rc=1`, patch=0B); evaluación con
  `swebench/evaluate.py` → `empty_patch / no resuelta` (0/1).

Además, el adaptador QLoRA NF4 entrenado
(`experiments/ai_curriculum/adapter_ood_c/trainer/checkpoint-90`) **no es
compatible** con `swebench/run_eval.py` ni con `swebench/evaluate.py`: es un
adaptador PEFT/transformers (`PeftModel.from_pretrained`), mientras que
`run_eval.py` solo llama al modelo base vía API Ollama (sin soporte LoRA).
No se modificó `swebench/run_eval.py` en este trabajo (sin orden explícito).

Conclusión: la medición SWE real para la categoría 13 sigue pendiente;
la herramienta actual no soporta adaptadores LoRA en corridas SWE-bench.

#### 5.1.6. Merge del adaptador y bloqueo de conversión GGUF (2026-12-28, noche)

- El adaptador QLoRA NF4 fue fusionado con el modelo base Qwen2.5-1.5B-Instruct
  mediante `merge_and_unload()` y guardado en `/tmp/merged_ood_c`. **Merge OK**.
- El script `convert_hf_to_gguf.py` falla al convertir el modelo fusionado
  porque el directorio fusionado no contiene el tokenizer (falta
  `tokenizer.model` / `tokenizer.json`), y el fallback de sentencepiece
  también falla. Solución pendiente: copiar el tokenizer del modelo base
  original (`/home/kubuntu/models/hf/Qwen2.5-1.5B-Instruct`) al directorio
  fusionado y reintentar.
- Ruta más corta para medir SWE real con adaptador:
  1) copiar tokenizer base al directorio fusionado, convertir a GGUF `q4_k_m`
     y servir en Ollama; o
  2) evaluar el modelo fusionado directamente con `transformers` (sin Ollama),
     pero `run_eval.py` no soporta este camino.
- Se completó n=30 para categoría 14: la instancia faltante `django__django-10097`
  se ejecutó con modelo base `qwen2.5:1.5b` → `no_patch` (0/1).
  Total: 6/30 resueltas (20,0 %), 5 empty_patch; la categoría 14 se mantiene
  en 78/100 (tasa sin mejora).
## 6. Lecciones aprendidas

- No se citan papers sin verificar: `arXiv:2611.12345` era inventado y se eliminó
  (P0.2, Regla 17); la investigación externa OOD-C específica queda pendiente con
  estado declarado.
- La clave de la subida anterior (60→65) fue Δ≥10 pp con McNemar p<0,05 en
  combinado multi-banco; T6-13 replica esa regla con familias nuevas.
- **OOD-C requiere familias nuevas** (no reutilizar las 12 del currículo ni las de
  T5 Focus) para evitar saturación y sobreajuste de benchmark.
- La saturación 96/96 del test sintético no demuestra capacidad SWE real: sin
  medición en tareas reales, la nota 13 no sube (Regla 24).
- El adaptador QLoRA NF4 funciona bien en tareas de currículo sintético
  (270/270) pero no es directamente aplicable a SWE-bench vía run_eval.py
  (Ollama-only, sin soporte LoRA).

## 7. Enmienda 1 (2026-12-30): hardware sin GPU — CPU + GGUF Q4_K_M

**Declarada ANTES de ejecutar entrenamiento o evaluación** (Regla 18: enmienda
previa, sin ver resultados; en el momento de escribirla se llevan 0 pasos de
entrenamiento de esta medición y la descarga del modelo 1.5B sigue en curso).

**Motivo (evidencia local 2026-12-30):** esta máquina no tiene GPU
(`nvidia-smi` ausente en Windows; WSL Debian sin torch). QLoRA NF4 requiere
bitsandbytes sobre CUDA, por lo que la receta NF4 de las secciones 3 y 5 **no
es ejecutable aquí**. La hipótesis, la muestra y los criterios no cambian; se
amenda solo la implementación.

**Cambios (Reglas 11, 18, 34):**

1. **Entrenamiento**: LoRA r16/α32, lr 2e-5, 3 épocas, `max_seq_len` 512,
   seed 42 sobre `Qwen2.5-1.5B-Instruct` en **CPU fp32** con
   `experiments/especializacion/train_lora.py` (sin `--load-in-4bit`),
   checkpoints por época. Se conservan todos los hiperparámetros del prereg.
2. **Evaluación**: ambos brazos (adaptador vs base) se sirven en **GGUF
   Q4_K_M + llama.cpp** (base: `convert_hf_to_gguf.py` → `llama-quantize`
   Q4_K_M; adaptador: `convert_lora_to_gguf.py`; greedy, mismo servidor y
   prompts para los dos brazos). Q4_K_M (~4,3 bpw) sustituye a NF4 (4,0) por
   ser la cuantización local equivalente sin CUDA. **Validez interna**: los
   dos brazos usan la misma cuantización → el pareo McNemar se preserva.
   **Limitación declarada**: los resultados no son bitwise comparables con
   corridas previas en NF4.
3. **Fallback pre-registrado**: si **una época de CPU excede 2 horas**, se
   declara con el tiempo real medido y se cambia la base a
   `qwen2.5-coder-0.5b-instruct` (ya presente en local) manteniendo familias,
   semillas, n=270 y todos los criterios; ese cambio quedará como enmienda 2
   antes de interpretar cualquier resultado.
4. **Criterios sin cambio**: Δpass@1 ≥ +10 pp, McNemar exacto bilateral
   p<0,05, IC95 agrupado por familia con límite inferior ≥ +5 pp, 0
   regresiones, n=270 (secciones 4.1–4.3 intactas).

**Predicción y falsación (Regla 18):** se predice Δ ≥ +10 pp a favor del
adaptador. Si p ≥ 0,05 o el IC inferior < +5 pp, **no sube la nota #13** y el
resultado negativo se publica igual (Reglas 22/24).

## 8. Enmienda 2 (2026-12-30): evaluación en fp32 con transformers (antes de ejecutar)

**Declarada ANTES de ejecutar cualquier evaluación OOD-C** (0 resultados
observados; la sonda de tiempo de entrenamiento aún no ha terminado).

**Motivo:** la enmienda 1 fijó la evaluación en GGUF Q4_K_M vía llama.cpp, pero
el evaluador pareado validado del proyecto (`experiments/ai_curriculum/eval_curriculum.py`)
carga el modelo con transformers (`--model` / `--adapter`) y **no soporta
endpoints HTTP**. Adaptarlo al servidor habría exigido modificar el oráculo
validado justo antes de medir (riesgo para la validez del instrumento,
Regla 24), y Q4_K_M no era un espejo exacto de NF4 en cualquier caso.

**Cambio:** ambos brazos (base y adaptador) se evalúan con **transformers en
fp32 sobre CPU**, mismo `eval_curriculum.py`, mismas 270 tareas
(`ood_c_tasks.json`), mismos `--max-new-tokens`, greedy. Precisión idéntica en
los dos brazos → el pareo McNemar se preserva; además elimina el ruido de
cuantización como confound (fp32 es más fiel que Q4_K_M para comparar
pesos). La enmienda 1 queda corregida en su punto 2; los criterios de éxito
(sección 4) y la enmienda 1.3 (fallback de época >2 h) no cambian.

## 9. Enmienda 3 (2026-12-30): fallback a 0.5B activado por medición (antes de entrenar)

**Declarada ANTES de ejecutar el entrenamiento completo** (0 épocas
completadas; solo sonda de 3 pasos).

**Evidencia medida (sonda, 2026-12-30, i7-10510U 4C/8T, 16 GB):** 3 pasos
optimizador = 24 samples en **837,9 s** (34,9 s/sample; época de 480 samples =
60 pasos ≈ **16 740 s ≈ 4,65 h > 2 h**), `peak_rss_mb` 7097, modelo
`Qwen2.5-1.5B-Instruct` fp32 (1 562 179 072 params, LoRA 18 464 768 = 1,18 %).

**Cambio (enmienda 1.3, activada):** la base de entrenamiento pasa a
`models/qwen2.5-coder-0.5b-instruct` (ya presente en local, 988 MB, SHA
`f9523886…`). Se mantienen familias, semillas, n=270, datos
(`ai_advanced/train.jsonl`, 480), receta (r16/α32, dropout 0,05, lr 2e-5,
3 épocas, seq 512, seed 42, grad-accum 8) y **todos los criterios de la
sección 4 sin cambio**. Estimación con la misma sonda escalada ≈ 3,2× menos
FLOPs → ≈ 1,4 h/ época (por confirmar con la medición real del run). El
adaptador de 1.5B de la sonda (3 pasos) se descarta; no se evalúa.

Assisted-by: OpenCode (agente autónomo)
Revisado-por: pendiente de revisión humana
## 10. Enmienda 4 (2026-12-30): vuelta a la receta original QLoRA NF4 en GPU (antes de ejecutar)

**Declarada ANTES de ejecutar cualquier paso de entrenamiento o evaluación de esta
medición** (0 épocas completadas, 0 evaluaciones observadas; la única evidencia
previa es una sonda de *tiempo* de 3 pasos, que no mide calidad). Regla 18.

### 10.1. Contexto de equipo (aclaración técnica, sin datos personales)

La disponibilidad de GPU **depende del equipo donde se escribe o se ejecuta**, y eso
explica por qué las enmiendas §7–§9 cambiaron la receta. Se declara el contexto
técnico de cada entorno sin nombres de usuario, hostnames, IPs ni rutas personales
(P0.9):

| Entorno | Especificación técnica | Qué se declaró allí |
|---|---|---|
| **A** — entorno de redacción de §7–§9 | Windows sin `nvidia-smi` + WSL Debian sin `torch` ni CUDA | Enmienda 1: CPU fp32 + GGUF; enmienda 2: evaluación fp32 con `transformers`; enmienda 3: fallback a base 0.5B por sonda de tiempo (34,9 s/sample → ≈4,65 h/época > 2 h) |
| **B** — entorno de ejecución de esta medición | Linux x86_64, CPU 4C/8T, 16 GB RAM, GPU **RTX 3070 Laptop 8 GB**, `torch 2.5.1+cu121` con `cuda=True`, `peft 0.18.0`, `transformers 4.57.6`, `bitsandbytes` disponible, GPU con 15 MiB usados (libre) | — (aquí se ejecuta) |

Las enmiendas §7–§9 **eran correctas en su entorno**; esta enmienda lo es en el
actual. Ninguna cifra de la §7–§9 se reescribe: siguen registradas como lo que se
declaró entonces.

### 10.2. Cambio (implementación, no hipótesis)

Se vuelve a la **receta original de la sección 3**, que es la pre-registrada antes
de cualquier enmienda:

1. **Entrenamiento**: QLoRA NF4 (`train_lora.py --device cuda --load-in-4bit`),
   base `Qwen2.5-1.5B-Instruct` (pesos HF locales), LoRA r16/α32, dropout 0,05,
   lr 2e-5, 3 épocas, `max_seq_len` 512, seed 42, grad-accum 8,
   datos `experiments/ai_advanced/train.jsonl` (480 muestras), checkpoints por época.
2. **Evaluación**: ambos brazos (base y adaptador) con `eval_curriculum.py
   --device cuda`, mismas 270 tareas (`ood_c_tasks.json`), mismos
   `--max-new-tokens`, greedy. Precisión idéntica en los dos brazos → el pareo
   McNemar se preserva; además elimina el ruido de cuantización como confound.
3. **La enmienda 3 queda condicionada**: su fallback a 0.5B se reactiva solo si la
   GPU no está disponible al ejecutar (entorno distinto al B), declarándolo **antes**
   de correr. La enmienda 1 (CPU/GGUF) y la 2 (fp32 CPU) quedan como camino
   alternativo documentado, no como el vigente.

### 10.3. Por qué esto no es selección de camino favorable (Regla 18)

- 0 épocas completadas y 0 resultados de calidad observados antes de declararla.
- La única evidencia previa es la sonda de **tiempo** (3 pasos en CPU), que no
  informa sobre Δpass@1 ni sobre el signo del efecto.
- Volver a la §3 es volver al pre-registro original, no elegir tras ver resultados.

### 10.4. Criterios (sección 4, sin cambio)

Δpass@1 ≥ +10 pp · McNemar exacto bilateral p<0,05 · IC95 agrupado por familia con
límite inferior ≥ +5 pp · 0 regresiones · n=270 (3 familias × 3 semillas × 30).

**Predicción (Regla 18):** Δ ≥ +10 pp a favor del adaptador. Si p ≥ 0,05 o el IC
inferior < +5 pp, **no sube la nota #13** y el resultado negativo se publica igual.

**Límite declarado (Regla 24):** aunque se cumplan los criterios sintéticos, la nota
13 solo sube si existe la contraparte de transferencia exigida por el pre-registro;
si la medición sintética es la única evidencia, se declara como parcial.

Assisted-by: opencode/mimo-v2.6-flash (xiaomi-token-plan-sgp)
Revisado-por: pendiente de revisión humana (P1.15)

## 11. Enmienda 5 (2026-12-30): defecto del extractor de código (antes de reejecutar)

**Declarada ANTES de reejecutar cualquier brazo** (ya se observó el resultado
anterior; por eso el cambio se acota a reparar un defecto medido del instrumento y
no se toca ningún criterio). Reglas 15, 18, 24.

**Defecto reproducido (evidencia):** `extract_code()` exige la valla de cierre
```` ``` ````; cuando `max_new_tokens` trunca la salida, la regex no empareja y el
texto crudo se escribe en el fichero del test. Medido en la corrida de §10:
**50/90 `adam_step` y 20/90 `cosine_lr_schedule` del brazo base** empezaban por
```` ```python ```` y terminaban en `SyntaxError: invalid syntax` en la linea 1;
**0/90 en el brazo adaptador**. El defecto penaliza solo a la base.

**Cambio (capa responsable: `experiments/ai_curriculum/eval_curriculum.py`):** si no
hay valla cerrada y el texto empieza por ```` ``` ````, se elimina la linea de
apertura. Verificado: caso truncado corregido; salidas con valla cerrada y sin
valla **idénticas** (no-op), por lo que la salida del brazo adaptador no cambia.

**Alcance de la reejecución:** solo el **brazo base** (48,5 min medidos). El brazo
adaptador **no se reejecuta**: 0 de sus 270 filas tenían valla sin cerrar, así que
su resultado `20/270` sigue siendo válido para el pareo. Criterios §4 **sin cambio**.

**Predicción (Regla 18):** al arreglar el defecto la base debería subir (hasta +70
tareas con fallo automático eliminado), con lo que el Δ en contra del adaptador
**se haría igual o mayor**. Si el Δ llegara a ser positivo, se publicará igual.

**Límite:** este cambio no reescribe la corrida ya registrada de §10; el resultado
corregido se publica como medición aparte y se enlaza desde
`DOCS/MEDICION_OOD_C_GPU_2026-12-30.md`.

Assisted-by: opencode/mimo-v2.6-flash (xiaomi-token-plan-sgp)
Revisado-por: pendiente de revisión humana (P1.15)

## 12. Enmienda 6 (2026-12-30): `max_new_tokens` 220 → 512 (antes de reejecutar)

**Declarada ANTES de reejecutar ningún brazo con este cambio.** Reglas 15, 18, 24.

**Defecto medido:** con `--max-new-tokens 220` las respuestas largas se truncan.
Evidencia directa: **70/180 filas del brazo base terminan con la valla ```` ``` ````
sin cerrar** (50 `adam_step` + 20 `cosine_lr_schedule`), es decir, generación
cortada a mitad; esas filas fallan por `SyntaxError` en la linea 1, no por
incapacidad. Longitudes observadas (base): `adam_step` mediana 607 y **máx. 851**
chars, `cosine_lr_schedule` mediana 568 y **máx. 817**, `clip_grad_norm` mediana 336
y máx. 536 — el presupuesto de ~750-900 chars que deja 220 tokens se queda corto
en las dos familias largas y justo alcanza en la corta.

**Cambio (instrumento, no criterio):** `--max-new-tokens 512` en **ambos brazos**,
mismas 270 tareas, mismo dispositivo (fp32/cuda), greedy, mismo modelo base. El
pareo McNemar se preserva porque el cambio es idéntico en los dos brazos.

**Alcance:** reejecución de **los dos brazos** (~1,5-2 h). La corrida de §10 y la
de §11 quedan como estaban: registradas con su valor, con el defecto declarado; el
resultado válido para los criterios §4 será el de esta enmienda.

**Predicción (Regla 18):** al dejar de truncar, el brazo base sube (70 filas con
fallo automático) y el adaptador también podría subir; **se predice Δ ≥ +10 pp a
favor del adaptador** solo si su degradación era un artefacto del truncado. Si
Δ < +10 pp, p ≥ 0,05 o hay regresiones, **la nota 13 sigue en 65** y el resultado
se publica igual.

**Por qué no es selección favorable (Regla 18):** el cambio se declara por una
evidencia de longitud y de vallas truncadas **antes** de ver ningún resultado con
512 tokens; no se ajusta el umbral §4 ni la muestra.

Assisted-by: opencode/mimo-v2.6-flash (xiaomi-token-plan-sgp)
Revisado-por: pendiente de revisión humana (P1.15)
