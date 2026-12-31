# Pre-registro — T1a: guardián T1c y cribado Dev6 (2026-12-25)

**Reglas:** 0, 12, 13, 15, 17, 18, 22, 24, 26, 34, 35.
**Nota 14:** 45/100. Este documento **no** sube la nota; fija la puerta antes
de ejecutar el cribado.

## 1. Pregunta

¿Un adaptador LoRA del 3B local entrenado con trayectorias verificadas T1a
(`assistant-only loss`, profesor cloud acotado Regla 29) conserva la capacidad
base y resuelve al menos **2/6** tareas de Dev6 con un arnés de edición mínima
sin oráculo oculto?

## 2. Estado de partida medido (antes de Dev6)

| Medición | Base `lai-base-chat-3b` | T1a-E2 (`lai-t1a-3b`) | Referencia previa `lai-v10-3b-chat` |
|---|---:|---:|---:|
| Banco L1, función completa (`run_ladder`, 9 tareas) | 4/9 = 44,4 % | 4/9 = 44,4 % | 5/9 = 55,6 % |
| Banco L1, protocolo edit-JSON T1a (`eval_t1a_bank`, 9 tareas) | 0/9 | 0/9 | no medido |
| Trayectorias retenidas (8 sitios, edit-JSON) | 0/8 | **1/8** | no medido |
| Trayectorias de entrenamiento (14 sitios, edit-JSON) | 0/14 | **2/14** | no medido |

- T1a-E2 se entrenó con 14 trayectorias, 2 épocas y **solo 4 pasos de
  optimizador** (`train_loss=0,4325`, 50,2 s). El adaptador mejora el formato
  de edición y resuelve 1/8 retenidos frente a 0/8 de la base, pero **no
  alcanza el guardián T1c** de 5/9 (56 %) fijado en
  `DOCS/INVESTIGACION_14_TRAYECTORIAS_II_2026-12-25.md`.
- **Corrección pre-declarada E8:** mismo split (14 train / 8 val), mismos
  hiperparámetros, 8 épocas (16 pasos de optimizador) para corregir el
  subentrenamiento evidente de E2. E8 se evalúa una vez en L1, train y
  retenidos. Solo si E8 cumple **L1 ≥ 5/9** y **retenidos ≥ 1/8** (y no baja
  train) se considera elegible para Dev6; si no, T1a se cierra como negativo
  sin gastar Dev6 ni n=29. Se documentan E2 y E8, sin seleccionar por
  resultados de Dev6.

## 3. Muestra y protocolo de Dev6 (solo si E8 pasa el guardián)

- Muestra congelada: `experiments/swe_strategy/dev6.json` (6 instancias:
  `django__django-13417`, `django__django-15814`,
  `matplotlib__matplotlib-13989`, `scikit-learn__scikit-learn-10297`,
  `sphinx-doc__sphinx-10323`, `sympy__sympy-11618`).
- Arnés: `swebench/run_eval.py --agentless --agentless-mode edits`,
  `--no-oracle-hints` (sin `FAIL_TO_PASS`/`PASS_TO_PASS`, sin `LAI_TEST_CMD`,
  sin parche gold ni tests ocultos), `LAI_AGENTLESS_STEPS=3`, perfil `full`,
  `--timeout 900`, `--max-iterations 10`, `--base-url
  http://127.0.0.1:11434/v1`, binario `swebench/bin/lai` SHA-256
  `ddbd0a55f954f5e53e27f6e467133ea4b4d176e9d3f14c4223499e2261713de1`.
- Modelo local ≤3B en Ollama, 4-bit, greedy/seed fijo; sin cloud en
  inferencia; no se modifican tests.
- Evaluación oficial: `python3 swebench/evaluate.py --predictions
  swebench/data/predictions/<run>.jsonl --run-id <run>`.

## 4. Puerta de decisión (pre-registrada)

- **Gate C (cribado):** ≥ **2/6** resueltas y ≥ **4/6** con parche no vacío.
- Si Gate C **pasa**: se pre-registra y ejecuta la corrida pareada n=29
  S0-válidas (baseline congelado 0/29) con la misma información; se exige
  ≥6/29 netas, 0 regresiones y McNemar exacto bilateral p<0,05. Solo entonces
  se evalúa subir la nota 14.
- Si Gate C **falla** (o el guardián T1c no se supera): se detiene, se publica
  el negativo y **14 sigue en 45/100**; no se corre n=29.

## 5. Investigación aplicada (Reglas 17 y 25)

- `arXiv:2612.30224` (Patel, 2026): en tareas Python con oráculo fiel, los
  agentes pequeños fallan sobre todo al **escribir la edición**, no al
  localizar; E4B acierta 57 % de tareas de un solo sitio frente a 18 % de
  varios sitios, y LoRA con unos cientos de ejemplos no mueve esa brecha.
  Refuerza medir edición acotada y no confundir localización con reparación.
- `arXiv:2602.22124` (SWE-Protégé, 2026): colaboración selectiva con experto
  en Qwen2.5-Coder-7B (42,4 % SWE-bench Verified); **no** es ≤3B y no se
  adopta como resultado propio.
- DOI `10.1145/3843282.3844442` (*Who Should Own the Loop?*): el arnés
  determinista por etapas pesa más que cambiar de modelo en ≤3B.
- Model card `MenteEAI/MenteE-Code-3B`: pérdida en todos los roles degradó
  HumanEval 94→50 %; justifica `assistant-only loss` y el guardián T1c.
- Cobertura: Europa/EE. UU. y China (Qwen/Alibaba, OpenBMB); preprints y
  model cards declarados; ninguna cifra externa se presenta como medición de
  lai.

Assisted-by: DeepSeek V4.1 Flash (opencode)
Revisado-por: pendiente de revisión humana
