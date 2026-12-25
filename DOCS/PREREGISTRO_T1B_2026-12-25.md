# Pre-registro — T1b: candidatos múltiples y selección por tests públicos (2026-12-25)

**Reglas:** 0, 12, 13, 15, 17, 18, 22, 24, 26, 34, 35.
**Nota 14:** 45/100. Este documento **no** sube la nota; fija la puerta antes de
medir.

## 1. Pregunta

¿La generación de **varios candidatos** con el 3B local y su **selección por
tests públicos** (sin tests ocultos, sin `test_patch`, sin `FAIL_TO_PASS`)
resuelve al menos **2/6** tareas de Dev6, frente a **0/6** del candidato
T1a-E8 de una sola pasada?

## 2. Hipótesis y mecanismo

- T1a-E8 ya aprendió el formato de edición (`{old,new}`) y pasó el guardián
  local, pero su única pasada eligió parches semánticamente erróneos.
- T1b explora la hipótesis de **selección en tiempo de inferencia**: si se
  generan tres candidatos con temperatura/seed distintos y se descartan los
  que rompen los tests públicos existentes, aumenta la probabilidad de
  conservar un parche correcto sin usar el oráculo oculto.
- La selección **no** usa `FAIL_TO_PASS`, `PASS_TO_PASS`, parche gold,
  `test_patch` ni tests ocultos. Solo usa tests públicos que ya están en el
  repositorio y que mencionan la función/clase objetivo.

## 3. Implementación congelada antes de medir

- Modo nuevo: `swebench/agentless_repair.py --agentless-mode edits_multi`.
- Por tarea:
  1. localización y bloque actuales (los mismos de T1a);
  2. tres candidatos con `temperature`/`seed` = `(0.0,42)`, `(0.4,43)`,
     `(0.8,44)`, hasta 3 ediciones cada uno;
  3. validación sintáctica de cada candidato;
  4. ejecución de hasta 2 tests públicos que mencionan la función/clase
     (Django con `tests/runtests.py`; resto con `pytest -q -x`), timeout 75 s;
  5. selección: pasa tests públicos > sin señal/timeout > falla; empate por
     menor diff y luego por orden;
  6. se escribe el candidato seleccionado; si no hay candidato válido, no hay
     parche.
- No se editan tests; el candidato solo puede tocar el archivo objetivo.

## 4. Muestra y protocolo

- Muestra congelada Dev6: `experiments/swe_strategy/dev6.json` (6 instancias).
- Modelo: `lai-t1a-e8-3b:latest` (Qwen2.5-3B + LoRA E8, 4-bit, local).
- Arnés: `swebench/run_eval.py --model lai-t1a-e8-3b:latest --agentless
  --agentless-mode edits_multi --no-oracle-hints --timeout 900
  --max-iterations 10 --profile full --planner hybrid
  --env LAI_AGENTLESS_STEPS=3 --base-url http://127.0.0.1:11434/v1`.
- Sin cloud en inferencia; sin claves; sin tests ocultos.
- Evaluación oficial: `python3 swebench/evaluate.py --predictions
  swebench/data/predictions/<run>.jsonl --run-id <run>`.

## 5. Puerta de decisión

- **Gate C-T1b:** ≥ **2/6** resueltas y ≥ **4/6** con parche no vacío.
- Si pasa: se corre la muestra pareada **n=29** S0-válidas con el mismo
  protocolo; se exige ≥6/29 netas, 0 regresiones y McNemar exacto bilateral
  p<0,05. Solo entonces se evalúa subir 14.
- Si falla: T1b se cierra como negativo, no se corre n=29 y **14 sigue en
  45/100**.
- Dev6 es un cribado pequeño y ya se usó para T1a; un resultado positivo aquí
  **no** es confirmación. La decisión de nota depende solo de n=29.

## 6. Límites declarados

- Los tests públicos del repo **no contienen** el test nuevo del issue; la
  selección reduce regresiones, no garantiza resolver el `FAIL_TO_PASS`.
- El runner de tests puede no funcionar en algún repo; se marca `sin señal` y
  no se inventa un resultado.
- La selección por diff pequeño puede favorecer parches incompletos; se
  reporta el diff seleccionado.
- No hay una estrategia publicada que garantice ≥6/29 para un ≤3B; T1b es una
  hipótesis, no una promesa.

## 7. Investigación aplicada

- `arXiv:2612.30224` (Patel, 2026): los agentes pequeños fallan sobre todo al
  **editar**; la selección de candidatos con tests escritos por el modelo
  mejora el resultado. T1b usa una aproximación permitida: tests públicos
  existentes, no tests ocultos.
- DOI `10.1145/3843282.3844442`: el arnés por etapas pesa más que cambiar de
  modelo en ≤3B.
- `arXiv:2602.22124` (SWE-Protégé): 42,4 % con 7B + experto cloud; **no** es
  un resultado ≤3B ni se adopta como propio.
- `LocalSWEAgent` con Qwen2.5 3B: 0 bugs corregidos; techo local observado.

Assisted-by: DeepSeek V4.1 Flash (opencode)
Revisado-por: pendiente de revisión humana
