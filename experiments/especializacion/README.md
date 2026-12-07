# Experimento: especialización vs tamaño en hardware de gama baja

**Hipótesis del proyecto (Regla 0):** en equipos con poca memoria y sin GPU, la
**capacidad efectiva** no la da el tamaño del modelo sino la combinación de
(a) descomposición del problema en subproblemas verificables,
(b) especialización del modelo en una distribución concreta y
(c) orquestación determinista con verificación.

Este experimento mide la parte (b): ¿un modelo **pequeño especializado** alcanza
a un modelo **grande generalista** en tareas de una distribución concreta?

---

## Diseño

| Elemento | Decisión | Por qué |
|---|---|---|
| Muestra | `tasks.jsonl`: 12 tareas con contrato ejecutable | El contrato es el juez; no hay evaluación subjetiva |
| Métrica | Contrato superado (`lai code` sale con 0 y marca «Contrato superado») | Falsable: un modelo que no resuelve, falla |
| Control | `qwen2.5:0.5b` base (mismo modelo, sin entrenar) | Aísla el efecto del entrenamiento |
| Tratamiento | `qwen2.5:0.5b` + LoRA entrenado con datos sintetizados | Misma arquitectura y tamaño; solo cambia el ajuste |
| Referencia | `qwen3:8b` generalista | 16× más parámetros |
| Casos ocultos | Campo `hidden` de cada tarea | Detecta si el modelo memorizó el contrato en vez de generalizar |
| Repetición | Misma semilla, misma temperatura, mismo presupuesto | Regla 11: una variable a la vez |
| Estadística | Tasa + IC de Wilson 95 %; PRELIMINAR si n < 30 | Regla 12 |

## Pipeline

1. **Sintetizar datos verificados** (rejection sampling con contrato):
   ```bash
   lai specialist synthesize experiments/especializacion/tasks.jsonl \
       experiments/especializacion/data --model qwen3:8b --candidates 4 --decompose
   ```
   Solo se aceptan candidatos que pasan el contrato. Es el mismo principio que
   STaR: generar, verificar y quedarse con lo que se puede comprobar.

2. **Entrenar LoRA** (CPU, `llama-finetune`):
   ```bash
   lai specialist pipeline models/qwen2.5-0.5b-fp32.gguf \
       experiments/especializacion/data/train.jsonl \
       experiments/especializacion/adapter.gguf \
       experiments/especializacion/especialista-q4.gguf \
       --epochs 1 --rank 8 --specialist-for CodeEdit
   ```

3. **Evaluar** los tres brazos sobre las mismas tareas:
   ```bash
   python3 experiments/especializacion/evaluate.py \
       --tasks experiments/especializacion/tasks.jsonl \
       --model qwen3:8b --model qwen2.5:0.5b --model especialista \
       --hidden --out experiments/especializacion/resultados.md
   ```

## Qué resultado sería informativo

| Resultado | Interpretación |
|---|---|
| Especializado ≈ grande, ambos > base | **Apoya la hipótesis**: con datos verificados, un 0.5B compite en su distribución |
| Especializado > base pero < grande | La especialización ayuda, pero no cierra la brecha: el tamaño sigue pesando |
| Especializado ≈ base | El entrenamiento no aportó: revisar datos, tamaño de muestra o hiperparámetros |
| Cae en casos ocultos | Memorizó el contrato: el dato no enseña la función |

Ningún resultado se presentará como conclusión con n = 12; el experimento es
**PRELIMINAR** por diseño (Regla 12). Su valor es fijar el método y el arnés.

## Referencias (Regla 17)

Verificadas el 2026-12-07:

- **Zelikman, E., et al.** *STaR: Bootstrapping Reasoning With Reasoning.*
  NeurIPS 2022. arXiv:2203.14465. — Generar candidatos, **verificar** y quedarse
  con los correctos (rejection sampling) es el mecanismo de
  `specialist synthesize`.
- **Gunasekar, S., et al.** *Textbooks Are All You Need.* arXiv:2306.11644
  (2023). — phi-1: 1.3B parámetros con datos seleccionados alcanza 50.6 % pass@1
  en HumanEval. Evidencia externa de que **calidad de datos > tamaño**; **no
  reproducida por lai**.
- **Zhou, D., et al.** *Least-to-Most Prompting.* arXiv:2205.10625 (2022). —
  Descomponer en subproblemas y resolverlos en orden: base del plan por pasos.
- **Wang, L., et al.** *Plan-and-Solve Prompting.* ACL 2023. arXiv:2305.04091. —
  Separar plan de resolución mejora el razonamiento multi-paso.
- **Yang, J., et al.** *SWE-agent.* NeurIPS 2024. arXiv:2405.15793. — El
  andamiaje determinista, no el tamaño, hace viable al agente.

> Las cifras de phi-1 son de su paper y **no** se presentan como resultado de
> lai. La medición propia es la tabla que produce `evaluate.py`.

## Estado

- [x] Conjunto de tareas con contratos y casos ocultos (`tasks.jsonl`).
- [x] Evaluador con IC de Wilson (`evaluate.py`).
- [ ] Síntesis de datos (pendiente: requiere la GPU libre).
- [ ] Entrenamiento y evaluación de los tres brazos.
