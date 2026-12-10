# Pre-registro: LoRA real en CPU para el especialista 0,5B (2026-12-10)

**Regla 18.** Escrito antes de entrenar el adaptador definitivo y antes de
evaluar. Si el resultado contradice la predicción, se publica igual.

**Autor:** agente (DeepSeek V4.1 Flash). **Revisión humana:** pendiente.
**Estado:** pre-registrado; adaptador definitivo aún no entrenado.

---

## 1. Motivación y cambio de entrenador

El pipeline anterior usaba `llama-finetune`, que hace *full fine-tune* y no
produce un adaptador LoRA (ADR-0011). El experimento de especialización quedó
bloqueado porque el artefacto esperado —un adaptador pequeño— no era el que
generaba la herramienta.

Este pre-registro cubre una vía local y abierta:

| Elemento | Decisión |
|---|---|
| Entrenador | PyTorch CPU + `transformers` + PEFT |
| Modelo base | `Qwen/Qwen2.5-Coder-0.5B-Instruct` (Apache-2.0), pesos locales en `models/qwen2.5-coder-0.5b-instruct` |
| Adaptador | LoRA real, `r=16`, `alpha=32`, `dropout=0.05` |
| Datos | `experiments/especializacion/data/train.jsonl` (20 ejemplos verificados) |
| Evaluación | `experiments/especializacion/heldout/tasks.jsonl` (12 tareas disjuntas) |
| Control de olvido | primeros 100 elementos barajados con semilla 42 de `experiments/forgetting/control-3200.jsonl` |
| Precisión | FP32 en CPU; sin CUDA, sin bitsandbytes, sin nube |

La GPU Intel UHD no soporta CUDA. El entrenamiento se ejecuta en CPU y se
reporta el tiempo real; no se presenta una estimación como medición.

---

## 2. Hipótesis y predicciones

**H1 (especialización):** el adaptador LoRA supera al modelo base en el contrato
visible de las 12 tareas de evaluación, sin usar esas tareas en entrenamiento.

**H2 (generalización):** la ventaja se mantiene en los casos ocultos, que se
ejecutan sobre la solución ya generada y no se usan como prompt.

**H3 (no olvido catastrófico):** el adaptador no pierde más de 5 puntos
porcentuales de precisión en el control de 100 preguntas.

| Comparación | Predicción | Criterio de falsación |
|---|---|---|
| Adaptador vs base, contrato visible | +2 tareas o más (≥16,7 pp) | adaptador ≤ base |
| Adaptador vs base, casos ocultos | no cae más de 1 tarea | cae 2 o más tareas |
| Adaptador vs base, control 100 | diferencia absoluta ≤ 5 pp | cae más de 5 pp |

Con `n=12` el resultado es **PRELIMINAR** (Regla 12). No se afirmará
significancia estadística si el número de pares discordantes no la permite. Se
publicarán tasa, IC de Wilson 95 %, McNemar exacto cuando existan pares
discordantes y el contexto completo.

---

## 3. Hiperparámetros congelados

| Parámetro | Valor |
|---|---|
| Épocas | 3 |
| Batch por dispositivo | 1 |
| Acumulación de gradiente | 8 |
| Batch efectivo | 8 |
| Longitud máxima | 512 tokens |
| Learning rate | 2e-4 |
| Warmup | 1 paso |
| Scheduler | cosine |
| Optimizador | AdamW |
| Semilla | 42 |
| Hilos CPU | 8 |
| Gradient checkpointing | sí |
| Módulos LoRA | `q_proj,k_proj,v_proj,o_proj,gate_proj,up_proj,down_proj` |

El adaptador se guarda en `experiments/especializacion/adapter-lora-r16` y sus
métricas en `metrics.json`. El modelo base no se modifica.

---

## 4. Protocolo de evaluación

1. **Generación determinista:** `do_sample=False`, máximo 256 tokens nuevos,
   mismo prompt para base y adaptador.
2. **Extracción de código:** se eliminan cercas Markdown y se conserva el bloque
   Python; se ejecuta en un espacio de nombres aislado.
3. **Juez:** las expresiones del contrato y los casos ocultos. No hay juicio
   subjetivo del agente.
4. **Control de olvido:** se puntúa cada opción por log-probabilidad media y se
   elige la mayor; misma plantilla para base y adaptador.
5. **Registro:** se guardan salidas crudas, aciertos, tiempos y hashes en JSON.

El script de evaluación es `experiments/especializacion/eval_lora.py`. No se
modifica el holdout después de ver los resultados.

---

## 5. Amenazas y controles

| Amenaza | Control |
|---|---|
| Fuga train/test | A y B disjuntos; B nunca se usa para entrenar |
| Memorización | casos ocultos ejecutados sobre la solución generada |
| Adaptador no aplicado | se registra el número de parámetros entrenables y el hash del adaptador |
| Comparación injusta | mismo prompt, misma longitud, misma precisión y misma CPU |
| Carga del sistema | no se ejecuta otra medición durante la evaluación |
| Muestra pequeña | etiqueta PRELIMINAR y IC de Wilson; sin conclusiones absolutas |

---
 
## 7. Resultado y falsación honesta (añadido tras evaluar)
 
**Fecha de evaluación:** 2026-12-10  
**Adaptador evaluado:** `experiments/especializacion/adapter-lora-r16`  
**Evaluación base:** `experiments/especializacion/heldout/lora-base.json`  
**Evaluación LoRA:** `experiments/especializacion/heldout/lora-r16.json`
 
| Comparación | Predicción | Resultado observado | Falsación |
|---|---|---|---|
| Contrato visible (12 tareas) | +2 tareas o más | **Base 11/12, LoRA 9/12** (Δ −2) | **SÍ — H1 falsificada** |
| Casos ocultos (12 tareas) | no cae más de 1 | **Base 11/12, LoRA 10/12** (Δ −1) | **SÍ — H2 falsificada** |
| Control olvido (100 items) | ≤ 5 pp de caída | **Base 27 %, LoRA 28 %** (Δ +1 pp) | No (H3 no falsificada) |
 
**McNemar exacto:** visible p=0.5, ocultos p=1.0, control p=1.0.  
**Wilson 95 % (visible):** base [64.6 %, 98.5 %], LoRA [46.8 %, 91.1 %].  
**Wilson 95 % (ocultos):** base [64.6 %, 98.5 %], LoRA [55.2 %, 95.3 %].  
**Wilson 95 % (control):** ambos [20.1 %, 37.5 %].
 
**Tareas donde LoRA pierde frente a base:**
- `caesar` (contrato visible)
- `is_anagram` (contrato visible)
- `title_case` (casos ocultos)
 
**Conclusión:** La hipótesis principal **H1 es FALSIFICADA**. El adaptador LoRA r=16
**no supera** al modelo base; por el contrario, hay regresión neta en 2 tareas del
contrato visible y 1 en casos ocultos. H3 (no olvido) no se falsifica, pero no
es suficiente para rescatar H1/H2. Con `n=12` la etiqueta es **PRELIMINAR**; no
se extrae conclusión absoluta. Se publica la tasa, Wilson y McNemar exacto; no se
reporta solo el porcentaje. No se simulan métricas.
 
**Regla 18 cumplida:** pre-registro previo, régimen equitativo (misma CPU,
precisión, prompt, longitud), mecanismo verificado (adaptador cargado y
parámetros entrenables confirmados), predicción registrada y falsación honesta.

---
 
## 8. Referencias
 
- Hu et al., *LoRA: Low-Rank Adaptation of Large Language Models*, arXiv:2106.09685.
- Dettmers et al., *QLoRA*, arXiv:2305.14314 (referencia de QLoRA; esta corrida
  usa LoRA FP32 en CPU, no QLoRA).
- Biderman et al., *LoRA Learns Less and Forgets Less*, arXiv:2405.09673.
- ADR-0010 (entrenamiento solo local) y ADR-0011 (llama-finetune no es LoRA).
- `DOCS/PREREGISTRO_ESPECIALIZACION_2026-12-08.md` (diseño A/B y casos ocultos).
