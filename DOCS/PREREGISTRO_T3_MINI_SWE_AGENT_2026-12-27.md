# Pre-registro — T3: mini-coder-1.7B con mini-swe-agent nativo (2026-12-27)

**Reglas:** 0, 12, 13, 15, 17, 18, 22, 24, 26, 34, 35.
**Nota 14:** 45/100. Se activa tras el cribado T2.

## 1. Pregunta

¿`ricdomolm/mini-coder-1.7b` con su arnés nativo **mini-swe-agent** (100 pasos,
bash, tests públicos) resuelve **≥2/6** en Dev6 sin tests ocultos y sin modelos
grandes?

## 2. Motivación

- T2 usó un arnés bash propio y produjo 5/6 parches, pero 0/6 resoluciones; el
  primer caso llegó a **2/2 F2P** y rompió P2P.
- El model card reporta **18,6 pass@1** en SWE-bench Verified Bash only con
  mini-swe-agent; T3 usa el arnés nativo, no una aproximación.
- No se adopta la cifra externa como resultado propio.

## 3. Implementación congelada

- `mini-swe-agent 3.1.0` en venv local, sin cloud.
- Modelo Ollama `lai-mini-coder-1.7b:latest` (IQ4_NL, 40k contexto).
- Config local `experiments/calibration_ladder/mini-swebench-backticks-local.yaml`
  (parser de texto `mswea_bash_command`, válido para modelos locales):
  `step_limit=100`, `cost_limit=0`, `environment_class=docker`,
  `model_name=ollama_chat/lai-mini-coder-1.7b:latest`,
  `api_base=http://127.0.0.1:11434`.
- Dataset Dev6 saneado: solo `instance_id`, `repo`, `base_commit`, `version`,
  `problem_statement`, `image`. **Sin** `test_patch`, `FAIL_TO_PASS` ni
  `PASS_TO_PASS`; el agente no ve tests ocultos.
- Evaluación con `swebench/evaluate.py` sobre las predicciones.
- No se corrige a mano ningún parche; no se editan tests.

## 4. Muestra y protocolo

- Dev6 congelado (6 instancias).
- `mini-extra swebench --subset /tmp/user/1000/dev6_dir --split train
  -m ollama_chat/lai-mini-coder-1.7b:latest
  -c experiments/calibration_ladder/mini-swebench-local.yaml
  -o /tmp/user/1000/mini-t3 --workers 1`.
- Evaluación oficial local; registro en `swebench/data/registry.jsonl` si se
  evalúa.
- Sin cloud en inferencia; sin claves; sin tests ocultos.

## 5. Puerta

- **Gate C-T3:** ≥2/6 resueltas y ≥4/6 parches.
- Si pasa: n=29 S0-válidas, ≥6/29 netas, 0 regresiones, McNemar p<0,05.
- Si falla: T3 se cierra; **14 sigue en 45**.
- Dev6 es cribado; no confirma capacidad.

## 6. Límites

- 100 pasos frente a 250 del model card; un resultado menor no refuta la cifra
  del fabricante.
- El dataset saneado omite tests ocultos; la evaluación se hace aparte.
- El modelo es 1,7B (≤3B), pero no es el 3B adaptado; se declara el cambio.

Assisted-by: DeepSeek V4.1 Flash (opencode)
Revisado-por: pendiente de revisión humana

## 7. Enmienda previa a la medición (2026-12-27)

El piloto de 50 pasos terminó en `LimitsExceeded` sin `patch.txt`; no se usa como medición de capacidad. Se eleva el límite a 100 pasos antes de ejecutar el cribado Dev6. La puerta no cambia.
