# Pre-registro — T2: mini-coder-1.7B con arnés bash (2026-12-25)

**Reglas:** 0, 12, 13, 15, 17, 18, 22, 24, 26, 34, 35.
**Nota 14:** 45/100. Este documento fija la puerta antes de medir.

## 1. Pregunta

¿`ricdomolm/mini-coder-1.7b` (1,7B, MIT, entrenado con 400k trayectorias de
mini-swe-agent) con un arnés bash local alcanza **≥2/6** en Dev6 sin tests
ocultos y sin modelos grandes?

## 2. Evidencia externa (no es medición de lai)

- Model card `ricdomolm/mini-coder-1.7b`: **18,6 pass@1** en SWE-bench Verified
  Bash only con mini-swe-agent; 50,4 pass@100; supera a SWE-agent-LM 7B (15,2)
  y a Qwen3 4B Instruct (4,0) en esa tabla.
- Licencia MIT; base Qwen3-1.7B-Base; 400k trayectorias de SWE-smith.
- No se presenta como resultado propio; es la razón para medirlo localmente.

## 3. Implementación congelada

- Modelo local `lai-mini-coder-1.7b` (GGUF IQ4_NL, Ollama, 4-bit), sin cloud.
- Arnés `bash_agent` en `swebench/agentless_repair.py`:
  - prompt de ingeniero con un comando bash por respuesta;
  - comandos en `/testbed`, timeout 60 s, hasta `LAI_BASH_STEPS=20`;
  - el modelo puede inspeccionar, reproducir, editar y ejecutar tests públicos;
  - no se le muestran `FAIL_TO_PASS`, `PASS_TO_PASS`, `test_patch`, gold ni
    tests ocultos;
  - no se corrige a mano ningún parche;
  - el parche final se extrae con `swebench/run_eval.py` y se evalúa con
    `swebench/evaluate.py`.
- Sin edición de tests por prompt; si el modelo los edita, la corrida se
  reporta y no se acepta como mejora.

## 4. Muestra y protocolo

- Dev6 congelado: `experiments/swe_strategy/dev6.json` (6 instancias).
- `run_eval.py --model lai-mini-coder-1.7b:latest --agentless
  --agentless-mode bash_agent --no-oracle-hints --timeout 900
  --max-iterations 10 --profile full --planner hybrid
  --env LAI_BASH_STEPS=20 --base-url http://127.0.0.1:11434/v1`.
- Evaluación oficial con `swebench/evaluate.py`.
- Registro en `swebench/data/registry.jsonl` si se evalúa.

## 5. Puerta de decisión

- **Gate C-T2:** ≥2/6 resueltas y ≥4/6 parches.
- Si pasa: n=29 S0-válidas, ≥6/29 netas, 0 regresiones, McNemar p<0,05.
- Si falla: T2 se cierra como negativo; **14 sigue en 45**.
- Dev6 es un cribado; no confirma capacidad.

## 6. Límites

- El modelo card usa mini-swe-agent con hasta 250 pasos y contexto grande;
  T2 usa 20 pasos y 32k de contexto, por lo que un resultado menor no refuta
  la cifra del fabricante.
- El arnés `bash_agent` es una aproximación, no mini-swe-agent exacto.
- El modelo es 1,7B (≤3B), pero no es el 3B ya adaptado; se declara el cambio
  de variable.
- Sin tests ocultos ni corrección manual.

Assisted-by: DeepSeek V4.1 Flash (opencode)
Revisado-por: pendiente de revisión humana
