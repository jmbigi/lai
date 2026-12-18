# Medición: base ≤3B viable — qwen3:1.7b (2026-12-18)

**Reglas:** 0, 10, 12, 18, 19, 21, 22, 24, 26. **REQ-060. Categorías 12/13.**
**Crudo:** `experiments/agentic_ab/runs/ab-n32-qwen3-1.7b.json`,
`experiments/agentic_ab/runs/canary-n16-qwen3-1.7b.json`.
**Etiqueta:** medición de capacidad (un brazo) con modelo local ≤3B.

---

## 1. Pregunta

La escalada a 7b mostró que el techo era el modelo (31/32 vs 3/32). Pero la
Regla 19/26 pide modelos **≤3B** como vía preferente. Faltaba saber:

> ¿Existe un modelo local ≤3B que **cierre tareas** en este arnés y sirva como
> base real para especializar?

## 2. Resultado

| Set | qwen2.5-0.5B | **qwen3:1.7b** | qwen2.5-coder:7b |
|---|---:|---:|---:|
| `tasks_v1` (32) | 2–3/32 | **28/32** [72,0 – 95,6] % | 31/32 [84,0 – 99,5] % |
| `canary_v1` (16) | 0–1/16 | **12/16** [55,6 – 91,7] % | 14/16 [64,0 – 96,5] % |
| Mutaciones válidas | 47–67 % | 40/43 (93,0 %) · 15/25 (60,0 %) | 100 % · 90,5 % |
| p50 / p95 | 20–28 / 27–180 s | 33,5 / 87,3 s · 40,3 / 124,6 s | 3,9 / 6,3 s |
| s por éxito | 182–373 | **44,7 · 69,2** | 4,1 · 7,5 |

- `qwen3:1.7b` resuelve **28/32** y **12/16**: un modelo **≤3B** que sí cierra
  tareas, con ~7× menos coste por éxito que el 0,5B.
- Fallos del canario con 1.7b: 4 de 16, uno de ellos `k06` (añadir función a un
  módulo existente), el mismo tipo que falla el 7b.

## 3. Interpretación

1. **Hay base ≤3B viable.** El problema no era «modelos pequeños» en abstracto,
   sino el 0,5B concreto: 1.7b pasa de 3/32 a 28/32.
2. Esto **refuerza la Regla 26 en su forma correcta**: el defecto puede ser un
   modelo ≤3B, pero el tamaño mínimo debe elegirse **con medición**, no por
   dogma. 0,5B no sirve para estas tareas; 1.7b sí.
3. La especialización (LoRA/tool-call) tiene ahora una base sobre la que puede
   mover la aguja: especializar 1.7b, no 0,5B.
4. La compuerta de routing (`min_measured_success_rate`) queda justificada con
   tres puntos medidos en el mismo arnés: 0,5B 9 %, 1.7b 88 %, 7b 97 %.

## 4. Consecuencias

- **Categoría 12 (routing, 70):** tres niveles medidos con el mismo arnés. No
  sube con una sola corrida, pero la compuerta ya tiene evidencia de los tres
  modelos.
- **Categoría 13 (especialización, 45):** el siguiente experimento debe usar
  `qwen3:1.7b` como base (cierra tareas). Se documenta como propuesta, no como
  resultado.
- **Categoría 14 (SWE, 45):** sugiere que un modelo ≤3B que cierra tareas puede
  mover la resolución SWE más que el refinador; pendiente de campaña.

## 5. Límites

- Un solo modelo ≤3B y dos sets sintéticos; no se extrapola a SWE-bench.
- Comparación entre modelos no pareada; el tamaño del efecto (3→28) hace
  implausible el ruido, pero se declara.
- `qwen3:1.7b` es un modelo de razonamiento: parte de su coste son tokens de
  pensamiento. No se midió `LAI_OLLAMA_THINK=0` aquí; puede reducir el coste.
- 0,5B corre en CPU/llama.cpp y 1.7b/7b en GPU/Ollama: la latencia no es una
  comparación limpia de eficiencia; la tasa de éxito sí.

## 6. Reproducir

```bash
python3 scripts/agentic_ab.py --only-arm base \
  --base-url-base http://127.0.0.1:11434/v1 --model-base qwen3:1.7b \
  --preflight 4 --json-out experiments/agentic_ab/runs/ab-n32-qwen3-1.7b.json \
  --logs-dir experiments/agentic_ab/runs/logs-qwen3-1.7b

python3 scripts/agentic_ab.py --tasks experiments/agentic_ab/canary_v1.json \
  --only-arm base --base-url-base http://127.0.0.1:11434/v1 \
  --model-base qwen3:1.7b --preflight 4 \
  --json-out experiments/agentic_ab/runs/canary-n16-qwen3-1.7b.json \
  --logs-dir experiments/agentic_ab/runs/logs-canary-qwen3-1.7b
```

---

Assisted-by: DeepSeek V4.1 Flash (refuseless) — agente; revisión humana
pendiente. Inferencia 100 % local (Ollama + GPU).
