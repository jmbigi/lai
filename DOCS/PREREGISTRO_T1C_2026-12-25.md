# Pre-registro — T1c: feedback de tests públicos para reparar regresiones (2026-12-25)

**Reglas:** 0, 12, 13, 15, 17, 18, 22, 24, 26, 34, 35.
**Nota 14:** 45/100. Este documento fija la puerta antes de medir.

## 1. Pregunta

¿Usar el fallo de los tests públicos como **feedback de reparación** después de
la selección de T1b convierte alguno de los casi-aciertos de Dev6 en una tarea
resuelta, alcanzando **≥2/6** sin usar tests ocultos?

## 2. Motivación medida

T1b obtuvo **6/6 parches y 0/6 resueltas**. `django__django-13417` resolvió
**2/2 F2P** pero rompió **27 P2P**; es un casi-acierto. T1b solo usó los tests
públicos para **seleccionar**, no para **reparar**. T1c añade hasta 2 rondas de
reparación guiadas por el fallo público.

## 3. Implementación congelada

- `swebench/agentless_repair.py --agentless-mode edits_multi` con
  `LAI_AGENTLESS_REPAIR_ROUNDS=2`.
- Flujo:
  1. T1b: 3 candidatos y selección por tests públicos.
  2. Se aplica el seleccionado.
  3. Si los tests públicos fallan (`status=1`), se pasa el fallo al modelo y se
     pide un JSON `{old,new}` mínimo.
  4. `old` debe aparecer exactamente una vez en el **archivo actual**; `new`
     debe compilar; solo se edita el archivo objetivo.
  5. Se repite hasta 2 rondas o hasta que los tests públicos pasen / no haya
     señal.
- No usa `FAIL_TO_PASS`, `PASS_TO_PASS`, `test_patch`, parche gold ni tests
  ocultos. No edita tests. Sin cloud en inferencia.
- Timeout de tests públicos: 75 s; Django con `tests/runtests.py`, resto con
  `pytest -q -x`.

## 4. Muestra y protocolo

- Muestra congelada Dev6: `experiments/swe_strategy/dev6.json` (6 instancias).
- Modelo: `lai-t1a-e8-3b:latest` (3B + LoRA E8, 4-bit, local).
- Arnés: `swebench/run_eval.py --agentless --agentless-mode edits_multi
  --no-oracle-hints --timeout 900 --max-iterations 10 --profile full
  --planner hybrid --env LAI_AGENTLESS_STEPS=3
  --env LAI_AGENTLESS_REPAIR_ROUNDS=2
  --base-url http://127.0.0.1:11434/v1`.
- Evaluación oficial: `python3 swebench/evaluate.py --predictions
  swebench/data/predictions/<run>.jsonl --run-id <run>`.

## 5. Puerta de decisión

- **Gate C-T1c:** ≥ **2/6** resueltas y ≥ **4/6** con parche no vacío.
- Si pasa: n=29 S0-válidas, ≥6/29 netas, 0 regresiones, McNemar exacto
  bilateral p<0,05. Solo entonces se evalúa subir 14.
- Si falla: T1c se cierra como negativo, no se corre n=29 y **14 sigue en
  45/100**.
- Dev6 es un cribado pequeño; un positivo no es confirmación.

## 6. Límites

- Los tests públicos no contienen el `FAIL_TO_PASS` del issue; el feedback
  puede reparar regresiones sin garantizar la corrección semántica.
- El modelo puede sobreajustar a los tests públicos y romper otros
  comportamientos.
- Si el runner no funciona, se marca `sin señal` y no se simula éxito.
- No hay una estrategia publicada que garantice ≥6/29 para un ≤3B.

## 7. Investigación aplicada

- `arXiv:2612.30224` (Patel, 2026): los agentes pequeños fallan al editar; el
  feedback de ejecución y la selección de candidatos son las palancas.
- DOI `10.1145/3843282.3844442`: el arnés determinista por etapas
  (localización → repro → edición → feedback) pesa más que cambiar de modelo.
- `arXiv:2602.22124` (SWE-Protégé): 7B + experto cloud, no ≤3B; no se adopta.
- `LocalSWEAgent` con Qwen2.5 3B: 0 bugs corregidos; techo local observado.

Assisted-by: DeepSeek V4.1 Flash (opencode)
Revisado-por: pendiente de revisión humana
