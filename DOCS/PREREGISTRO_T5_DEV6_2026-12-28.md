# Pre-registro — T5: corrida Dev6 (`t5_focus`) (2026-12-28)

**Reglas:** 0, 12, 13, 15, 17, 18, 22, 24, 26, 34, 35.
**Nota 14 vigente:** 45/100 (T4 falló n=29: 3/29, McNemar p=0,25).

## 1. Pregunta

¿La estrategia T5 (localización determinista con `t5_locator.py`, reparación centrada en un método/`func` con el modelo local 3B `lai-t1a-e8-3b:latest`, selección por tests públicos acotados, fallback preservado para `sk-13439`) resuelve **≥2/6** en Dev6 y emite **≥4/6** parches no vacíos, sin aumentar el tamaño del modelo y sin cloud/API keys?

## 2. Muestra

`experiments/swe_strategy/dev6.json` (congelada):

- `django__django-13417`
- `django__django-15814`
- `matplotlib__matplotlib-13989`
- `scikit-learn__scikit-learn-10297`
- `sphinx-doc__sphinx-10323`
- `sympy__sympy-11618`

Sin reemplazo ni selección posterior.

## 3. Protocolo

- `lai-t1a-e8-3b:latest` (≤3B, local vía Ollama `127.0.0.1:11434/v1`), `network: host` solo para alcanzar localhost desde el contenedor; ningún envío externo.
- `python3 swebench/run_eval.py --agentless --agentless-mode t5_focus --no-oracle-hints --timeout 900 --max-iterations 1 --profile full --planner deterministic`.
- Sin `FAIL_TO_PASS`, `PASS_TO_PASS`, `test_patch`, parche gold ni tests ocultos en prompts/logs. Solo issue público, código base, tests públicos descubiertos.
- Sin corrección manual de salida del modelo; sin editar tests del producto.
- Validación con suites públicas acotadas por tarea (máximo timeout 120 s por suite).
- Evaluación oficial `swebench/evaluate.py`; registro en `swebench/data/registry.jsonl`; `DOCS/REGISTRO_SWE.md` regenerado con `--doc` (no editar a mano).

## 4. Puerta (Gate C)

- **≥2/6 resueltas** y **≥4/6 con parche no vacío** → **cumplido**: procede a n=29.
- Si Gate C falla: parar, declarar negativo, 14 se mantiene 45/100.

---

**Registro posterior a ejecución:** `DOCS/REGISTRO_SWE.md`, fila `t5-focus-dev6`; `swebench/data/evaluation/<run>/report.json`.
