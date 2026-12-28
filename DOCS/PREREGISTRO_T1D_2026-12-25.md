# Pre-registro — T1d: self-test generado desde el issue para seleccionar parches (2026-12-25)

**Reglas:** 0, 12, 13, 15, 17, 18, 22, 24, 26, 34, 35.
**Nota 14:** 45/100. Este documento fija la puerta antes de medir.

## 1. Pregunta

¿Un **test de reproducción escrito por el propio modelo a partir del issue**
(que debe fallar antes del parche y pasar después) mejora la selección de
candidatos y logra ≥2/6 en Dev6 sin usar tests ocultos?

## 2. Motivación medida

- T1b: 6/6 parches, 0/6 resueltas; selección por tests públicos.
- T1c: 5/6 parches, 0/6 resueltas; el feedback de tests públicos no convirtió
  los casi-aciertos.
- `django-13417` llegó a 2/2 F2P en T1b, pero rompió 27 P2P. Los tests públicos
  del repo no contienen el test del issue; un self-test derivado del issue es
  una señal más cercana al F2P, sin usar el oráculo oculto.

## 3. Implementación congelada

- Modo `edits_multi` con `LAI_AGENTLESS_SELFTEST=1`.
- Antes de generar candidatos:
  1. el modelo recibe el issue, el bloque actual y los bloques Python públicos
     del enunciado;
  2. escribe un archivo pytest autocontenido en `/tmp/lai_selftest.py`;
  3. se ejecuta antes de cualquier parche;
  4. se **descarta** si pasa (no reproduce), si no compila o si da error de
     entorno. Solo se conserva si falla (`status=1`), es decir, si reproduce.
- Para cada uno de los 3 candidatos de T1b:
  - se ejecuta el self-test y los tests públicos seleccionados;
  - puntuación: self-test pasa + públicos pasan = 6; self-test pasa + públicos
    fallan = 4; self-test con error = 2; self-test sigue fallando = 1;
  - empate por menor diff y orden.
- No se usan `FAIL_TO_PASS`, `PASS_TO_PASS`, `test_patch`, parche gold ni tests
  ocultos. No se editan tests del repo. El self-test vive en `/tmp` y no forma
  parte del parche.
- No se corrige a mano ningún parche del modelo.

## 4. Muestra y protocolo

- Muestra congelada Dev6: `experiments/swe_strategy/dev6.json` (6 instancias).
- Modelo: `lai-t1a-e8-3b:latest` (3B + LoRA E8, 4-bit, local).
- Arnés: `swebench/run_eval.py --agentless --agentless-mode edits_multi
  --no-oracle-hints --timeout 900 --max-iterations 10 --profile full
  --planner hybrid --env LAI_AGENTLESS_STEPS=3
  --env LAI_AGENTLESS_SELFTEST=1
  --base-url http://127.0.0.1:11434/v1`.
- Sin cloud en inferencia; sin claves; sin tests ocultos.
- Evaluación oficial: `python3 swebench/evaluate.py --predictions
  swebench/data/predictions/<run>.jsonl --run-id <run>`.

## 5. Puerta de decisión

- **Gate C-T1d:** ≥ **2/6** resueltas y ≥ **4/6** con parche no vacío.
- Si pasa: n=29 S0-válidas, ≥6/29 netas, 0 regresiones, McNemar exacto
  bilateral p<0,05. Solo entonces se evalúa subir 14.
- Si falla: T1d se cierra como negativo, no se corre n=29 y **14 sigue en
  45/100**.
- Dev6 es un cribado pequeño; un positivo no es confirmación.

## 6. Límites

- El self-test puede ser incorrecto o demasiado específico; se exige que falle
  antes del parche, pero eso no garantiza que el F2P real pase.
- El modelo pequeño puede generar tests que no importan el repo correctamente;
  se marcan como error y se descartan.
- La selección por self-test puede sobreajustar al test generado y romper P2P;
  por eso se combina con tests públicos.
- No hay una estrategia publicada que garantice ≥6/29 para un ≤3B.

## 7. Investigación aplicada

- `arXiv:2612.30224` (Patel, 2026): la selección con tests escritos por el
  propio modelo es una palanca para agentes pequeños; T1d la aplica sin tests
  ocultos.
- DOI `10.1145/3843282.3844442`: arnés por etapas (localización → repro →
  edición → feedback) para ≤3B.
- `arXiv:2602.22124` (SWE-Protégé): 7B + experto cloud; no es un resultado
  ≤3B y no se adopta.
- `LocalSWEAgent` con Qwen2.5 3B: 0 bugs corregidos; techo local observado.

Assisted-by: DeepSeek V4.1 Flash (opencode)
Revisado-por: pendiente de revisión humana
