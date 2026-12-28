# Medición T3: mini-coder-1.7B con mini-swe-agent nativo (2026-12-27)

**Reglas:** 0, 12, 13, 15, 17, 18, 22, 24, 26, 34, 35.
**Categoría 14:** **45/100 — sin cambio.** Gate C de T3 no superado.

## 1. Pregunta y pre-registro

¿`ricdomolm/mini-coder-1.7b` con su arnés nativo mini-swe-agent (100 pasos,
bash, tests públicos) resuelve ≥2/6 en Dev6 sin tests ocultos?

Pre-registro: `DOCS/PREREGISTRO_T3_MINI_SWE_AGENT_2026-12-27.md`.

## 2. Implementación

- `mini-swe-agent 3.1.0` en venv local; sin cloud.
- Modelo Ollama `lai-mini-coder-1.7b:latest` (IQ4_NL, 1,7B, 40k contexto).
- Config `mini-swebench-backticks-local.yaml`: `step_limit=100`,
  `litellm_textbased`, parser de bloques ```bash```, Docker, `/testbed`.
- Dataset Dev6 **saneado**: solo `instance_id`, `repo`, `base_commit`,
  `version`, `problem_statement`, `image`; sin `test_patch`, `FAIL_TO_PASS` ni
  `PASS_TO_PASS`.
- Sin corrección manual de parches; sin edición de tests.

## 3. Resultado Dev6

| Instancia | Parche | Resuelta | F2P | P2P | Estado del agente |
|---|---:|---:|---:|---:|---|
| `django__django-13417` | 496 B | **no** | **1,0** | 0,911 | submitted |
| `django__django-15814` | 0 B | **no** | — | — | submitted vacío |
| `matplotlib__matplotlib-13989` | 0 B | **no** | — | — | límite de 100 pasos |
| `scikit-learn__scikit-learn-10297` | 0 B | **no** | — | — | submitted vacío |
| `sphinx-doc__sphinx-10323` | 0 B | **no** | — | — | submitted vacío |
| `sympy__sympy-11618` | 741 B | **no** | 0,0 | 1,0 | submitted |

Resumen oficial:

- **0/6 resueltas** (0 %; n=6, PRELIMINAR).
- **2/6 con parche**, **4/6 vacías**, 0 infra.
- `django-13417`: 2/2 F2P, pero 25 P2P rotos → no resuelta.
- `sympy-11618`: el parche no toca el F2P.
- Tiempo de la corrida: **26 min 29 s**.

Informe: `swebench/data/evaluation/t3-mini-swe-agent-dev6/report.json`.

## 4. Decisión

Gate C-T3 exigía ≥2/6 resueltas. Resultado **0/6** → **falla**.
No se ejecuta n=29; **14 sigue en 45/100**.
Se cierra la línea de modelos ≤3B con SWE nativo probados (T2/T3).

## 5. Diagnóstico

1. **El modelo nativo tampoco pasa P2P.** `django-13417` repite el patrón de
   T2: acierta el test del issue y rompe regresiones. El cuello es la
   corrección semántica completa, no el formato del agente.
2. **Cuatro tareas quedaron vacías**, aunque el proceso marcó “submitted”:
   el modelo no produjo `patch.txt` útil o no llegó a editar. La disciplina de
   sumisión sigue siendo un problema del agente pequeño.
3. **No se refuta el 18,6 % del model card**: allí se usan hasta 250 pasos y
   un arnés completo; T3 usó 100 pasos, 6 tareas y un dataset saneado.
4. Con T1a–T1e, T2 y T3, **no hay evidencia local** de que un ≤3B probado
   alcance ≥2/6 en este Dev6. La nota 14 no sube.

## 6. Evidencia

- `DOCS/PREREGISTRO_T3_MINI_SWE_AGENT_2026-12-27.md`
- `swebench/data/predictions/t3-mini-swe-agent-dev6.jsonl` (ignorado por git)
- `swebench/data/evaluation/t3-mini-swe-agent-dev6/report.json`
- `/tmp/user/1000/mini-t3-batch100/` (trayectorias, fuera del repo)
- `experiments/calibration_ladder/t3_batch100.log`

Assisted-by: DeepSeek V4.1 Flash (opencode)
Revisado-por: pendiente de revisión humana
