# Pre-registro — T3: corrida pareada n=29 (2026-12-27)

**Reglas:** 0, 12, 13, 15, 17, 18, 22, 24, 26, 34, 35.
**Nota 14:** 45/100. Se activa **solo si T3 pasa Gate C** (≥2/6 en Dev6).

## 1. Pregunta

¿`mini-coder-1.7b` con mini-swe-agent nativo resuelve **≥6/29** instancias
S0-válidas frente al baseline congelado **0/29**, con 0 regresiones y McNemar
exacto bilateral p<0,05?

## 2. Muestra

- `experiments/swe_strategy/sample_n30.json` menos la S0-inválida
  `django__django-10097`; n=29.
- Dataset saneado para el agente: solo `instance_id`, `repo`, `base_commit`,
  `version`, `problem_statement`, `image`; **sin** `test_patch`,
  `FAIL_TO_PASS` ni `PASS_TO_PASS`.
- Evaluación con `swebench/evaluate.py`; registro en
  `swebench/data/registry.jsonl`.

## 3. Protocolo

- Modelo local `lai-mini-coder-1.7b:latest` (1,7B, IQ4_NL, 40k contexto).
- mini-swe-agent 3.1.0 + config `mini-swebench-backticks-local.yaml`
  (`step_limit=50`, parser de texto `bash`).
- Sin cloud en inferencia; sin claves; sin tests ocultos.
- No se corrige a mano ningún parche; no se editan tests.

## 4. Puerta

- **≥6/29 resueltas netas**, **0 regresiones**, **McNemar exacto bilateral
  p<0,05** (n=29, 0 regresiones: b≥6, p=0,03125).
- Si pasa: se actualiza la fila 14 con la evidencia y la revisión de progreso
  decide la subida; si falla: **14 sigue en 45**.
- Resultado PRELIMINAR por n<30 (Regla 12).

## 5. Tiempo

- 29 tareas × 50 pasos, 1 worker: **~6–9 h** de GPU local; se puede ejecutar en
  varias tandas con checkpoints. Evaluación ~2–5 min.
- Si no se quiere ese coste, no se lanza: la nota no sube.

Assisted-by: DeepSeek V4.1 Flash (opencode)
Revisado-por: pendiente de revisión humana
