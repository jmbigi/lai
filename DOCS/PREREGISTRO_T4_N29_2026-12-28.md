# Pre-registro — T4: corrida pareada n=29 (2026-12-28)

**Reglas:** 0, 12, 13, 15, 17, 18, 22, 24, 26, 34, 35.
**Nota 14:** 45/100. Se activa porque T4 pasó Gate C en Dev6.

## 1. Resultado que activa la corrida

T4 (`hint_search` + fallback 3B) en Dev6:

- **2/6 resueltas** (`django-13417`, `django-15814`).
- **5/6 parches**, 1 vacía, 0 infra.
- Gate C: ≥2/6 resueltas y ≥4/6 parches → **cumplido**.

## 2. Pregunta

¿T4 resuelve **≥6/29** instancias S0-válidas frente al baseline congelado
**0/29**, con 0 regresiones y McNemar exacto bilateral p<0,05?

## 3. Muestra

- `experiments/swe_strategy/sample_n30.json` menos `django__django-10097`
  (S0-inválida); n=29.
- Sin reemplazo ni selección posterior.

## 4. Protocolo

- `lai-t1a-e8-3b:latest` como fallback de aplicabilidad; T4 no usa el modelo
  para las pistas/guardas.
- `run_eval.py --agentless --agentless-mode hint_search --no-oracle-hints
  --timeout 900 --max-iterations 1 --profile full --planner deterministic`.
- Sin `FAIL_TO_PASS`, `PASS_TO_PASS`, `test_patch`, gold ni tests ocultos.
- Sin corrección manual; no se editan tests.
- Evaluación oficial `swebench/evaluate.py`; registro en
  `swebench/data/registry.jsonl`.

## 5. Puerta

- **≥6/29 resueltas netas**, **0 regresiones**, **McNemar exacto bilateral
  p<0,05** (n=29, 0 regresiones: b≥6, p=0,03125).
- Si pasa: se actualiza la fila 14 con la evidencia y la revisión de progreso
  decide la subida.
- Si falla: **14 sigue en 45/100**.
- Resultado PRELIMINAR por n<30 (Regla 12).

## 6. Tiempo

- 29 tareas, hint search + fallback E8: ~15–30 min.
- Evaluación: ~2–5 min.

Assisted-by: DeepSeek V4.1 Flash (opencode)
Revisado-por: pendiente de revisión humana
