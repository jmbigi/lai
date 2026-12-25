# Pre-registro — T1a: corrida pareada n=29 (2026-12-25)

**Reglas:** 0, 12, 13, 15, 17, 18, 22, 24, 26, 34, 35.
**Nota 14:** 45/100. Este documento **no** sube la nota por sí mismo.

## 1. Condición de activación

Este pre-registro solo se ejecuta si el **Gate C** de
`DOCS/PREREGISTRO_T1A_DEV6_2026-12-25.md` se cumple con el adaptador
`lai-t1a-e8-3b:latest`:

- **≥2/6** tareas resueltas en Dev6, y
- **≥4/6** con parche no vacío.

Si Gate C falla, **no se ejecuta** esta corrida; T1a se cierra como negativo y
la categoría 14 sigue en **45/100**.

## 2. Pregunta

¿El paquete T1a-E8 (Qwen2.5-3B-Instruct + LoRA `assistant-only` entrenado con
22 trayectorias verificadas + arnés Agentless `edits`) resuelve al menos
**6 de las 29** instancias S0-válidas frente al baseline congelado **0/29**,
sin regresiones y con McNemar exacto bilateral p<0,05?

## 3. Muestra

- Fuente congelada: `experiments/swe_strategy/sample_n30.json` (30 instancias,
  5 repos × 6).
- Se excluye la única instancia S0-inválida: `django__django-10097`
  (`DOCS/MEDICION_S0_VALIDEZ_2026-12-24.md`).
- **n = 29**, sin reemplazo ni selección posterior. La lista es exactamente
  `sample_n30.json` menos `django__django-10097`.

## 4. Protocolo

- Modelo: `lai-t1a-e8-3b:latest` (Ollama local, 4-bit, ≤3B; sin cloud en
  inferencia).
- Arnés: `swebench/run_eval.py` con `--agentless --agentless-mode edits`,
  `--no-oracle-hints`, `--timeout 900`, `--max-iterations 10`, perfil `full`,
  planner `hybrid`, `LAI_AGENTLESS_STEPS=3`,
  `--base-url http://127.0.0.1:11434/v1`.
- Sin `FAIL_TO_PASS`, `PASS_TO_PASS`, parche gold, tests ocultos ni
  `LAI_TEST_CMD`; no se modifican tests.
- Evaluación: `python3 swebench/evaluate.py --predictions
  swebench/data/predictions/<run>.jsonl --run-id <run>`.
- Registro: `swebench/data/registry.jsonl` y `DOCS/REGISTRO_SWE.md` generado
  con `--doc`; el binario y su SHA-256 quedan en el `.config.json`.

## 5. Baseline congelado y comparación

- Baseline: `baseline_n30_v3` con `lai auto` 5 iteraciones, sin pistas,
  **0/29** S0-válidas (cota superior ≈10,3 %; Wilson [0–11,7 %]).
- El paquete candidato cambia **modelo y arnés** respecto al baseline; por
  tanto la comparación mide el paquete completo, no solo el adaptador. Se
  declarará esta confusión y no se atribuirá todo el efecto al LoRA.
- Un control base con el mismo arnés (`lai-base-chat-3b` + Agentless `edits`)
  es opcional y no se exige para la puerta; si se ejecuta, se reporta aparte.

## 6. Puerta de decisión (pre-registrada)

Con n=29, 0 regresiones y McNemar exacto bilateral:

- **Pasa** si el candidato resuelve **≥6/29** adicionales (≥20,7 pp) y el
  McNemar da **p<0,05**.
- **No pasa** si resuelve **<6/29**, o si hay **≥1 regresión** (una instancia
  que el baseline resolvía y el candidato no), o si p≥0,05.
- Con n=29 y 0 regresiones, el mínimo que alcanza p<0,05 es **6** (6/29,
  p=0,03125, McNemar exacto unilateral duplicado).
- El resultado es **PRELIMINAR** por n<30 (Regla 12); no se presenta como
  capacidad consolidada.

## 7. Consecuencia sobre la nota 14

- Si la puerta **pasa**: se registra la evidencia, se actualiza la fila 14 con
  la medición y la revisión de progreso decide la subida con la checklist.
- Si la puerta **falla**: **14 sigue en 45/100**; se publica el negativo, se
  actualizan lecciones y no se repite el mismo adaptador.
- En ningún caso se usa el profesor cloud como oráculo ni se sube la nota por
  el resultado de Dev6 aislado.

Assisted-by: DeepSeek V4.1 Flash (opencode)
Revisado-por: pendiente de revisión humana
