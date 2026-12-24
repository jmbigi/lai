# Pre-registro — cribado dev de MiniCPM5-2B (categoría 14, 2026-12-24)

**Reglas:** 0, 12, 15, 17, 18, 22, 24, 26.
**Estado:** congelado antes de ejecutar el cribado dev.
**No cambia la nota 14**: es selección de candidato, no confirmación.

## Pregunta

¿Un modelo local **≤3B** con evidencia pública SWE-bench fuerte
(`openbmb/MiniCPM5-2B`, 2.516.756.480 parámetros totales, Apache-2.0,
GGUF Q4_K_M) con el arnés `lai auto` existente resuelve tareas SWE reales
fuera de la muestra congelada, como para justificar una corrida completa
en las 29 S0-válidas?

## Por qué este candidato (investigación 2026-12-24)

- Model card OpenBMB: SWE-bench Verified **46,4 %** (reportado por el
  fabricante); evaluación de LFM3: **34,8 %** (OpenCode). No son mediciones
  independientes, pero superan ampliamente a Qwen3.5-2B (6,8 % independiente)
  y a los modelos ≤3B ya cribados en lai.
- LFM3-1.7B también reporta 43,4 % (OpenCode) pero su licencia es
  “LFM Open License”, no Apache-2.0; MiniCPM5-2B es Apache-2.0 y pesa 2,5B
  totales (≤3B).
- `Paper “Who Should Own the Loop?” (2026)` muestra que el arnés determinista
  importa más que el modelo en ≤3B; por eso se prueba primero el arnés real
  `lai auto` y no se asume que la cifra del fabricante se reproduzca.

## Modelo y protocolo (congelados)

- Modelo Ollama: `minicpm5-2b-16k:latest` (copia de
  `openbmb/minicpm5-2b:latest`, Q4_K_M, `num_ctx=16384`, `temperature=0.2`).
- Arnés: `swebench/run_eval.py --no-oracle-hints --max-iterations 8
  --timeout 220 --force`, perfil `full`, planner `hybrid`.
- Desactivar thinking: `LAI_OLLAMA_REASONING_EFFORT=none`,
  `LAI_OLLAMA_THINK=0` (el shim `/v1` de Ollama lo ignora si no se añade;
  medido 2026-12-24).
- Sin `FAIL_TO_PASS`/`PASS_TO_PASS` en prompt ni en `LAI_TEST_CMD`.
- Evaluación: `swebench/evaluate.py` oficial local, red `none`.
- Hardware: RTX 3070 Laptop 8 GB; sin cloud.

## Dev6 (congelado, disjunto de las 29 S0-válidas)

Tareas con imagen Docker ya cacheada y fuera de la muestra primaria:

1. `sympy__sympy-17630`
2. `sympy__sympy-13647`
3. `sphinx-doc__sphinx-8595`
4. `scikit-learn__scikit-learn-25747`
5. `django__django-14999`
6. `matplotlib__matplotlib-25775`

El smoke de ingeniería previo en `sympy__sympy-20590` (fuera de Dev6) solo
verificó que el modelo emite tool calls y edita con `num_ctx=16384`; no se
usa para la decisión de cribado.

## Criterio de decisión (go / no-go)

- **Go** a evaluación completa en las 29 S0-válidas si el adaptador resuelve
  **≥2/6** tareas Dev6 según el evaluador oficial y al menos 4/6 tienen
  parche no vacío.
- **No-go** si resuelve 0–1/6: se publica negativo y no se gasta la corrida
  completa. Un 1/6 (16,7 %) está por debajo de la tasa necesaria para la
  puerta (≥6/29 = 20,7 %) y n=6 no permite prometerla.
- Si hay go, la corrida completa se pre-registrará aparte con la muestra
  congelada de 29 y la puerta ≥6/29 con 0 regresiones (McNemar p<0,05).
- **Tiempo máximo del cribado:** 20 minutos; si se excede, se registra el
  estado y no se encadena la corrida completa.

## Límites

- Dev6 es pequeño (n=6); no estima capacidad general ni cambia la nota.
- La cifra 46,4 % es del fabricante; no se asume replicada con Q4_K_M, 16k,
  8 iteraciones ni el arnés lai.
- Una muestra de cribado pequeña puede fallar por varianza; se publica el
  resultado tal cual.
