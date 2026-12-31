# Medición T2: mini-coder-1.7B con arnés bash local (2026-12-27)

**Reglas:** 0, 12, 13, 15, 17, 18, 22, 24, 26, 34, 35.
**Categoría 14:** **45/100 — sin cambio.** Gate C de T2 no superado.

## 1. Pregunta y pre-registro

¿`ricdomolm/mini-coder-1.7b` (1,7B, MIT, entrenado con mini-swe-agent) con un
arnés bash local alcanza ≥2/6 en Dev6 sin tests ocultos ni modelos grandes?

Pre-registro: `DOCS/PREREGISTRO_T2_MINI_CODER_2026-12-25.md`.

## 2. Implementación

- Modelo Ollama `lai-mini-coder-1.7b:latest` (GGUF IQ4_NL, 1,7B, contexto 32k,
  local).
- Arnés `bash_agent` en `swebench/agentless_repair.py`: una orden bash por
  respuesta, 20 pasos, timeout 60 s, `/testbed`, prompt de no editar tests.
- Dataset y evaluación oficiales; sin `FAIL_TO_PASS`, `PASS_TO_PASS`,
  `test_patch`, gold ni tests ocultos.
- No se corrigió a mano ningún parche.

## 3. Resultado Dev6

| Instancia | Parche | Resuelta | F2P | P2P | Archivos del parche |
|---|---:|---:|---:|---:|---|
| `django__django-13417` | 2693 B | **no** | **1,0** | 0,911 | `query.py` + `reproduce_issue.py` |
| `django__django-15814` | 1555 B | **no** | 0,0 | 1,0 | solo `reproduce_issue.py` |
| `matplotlib__matplotlib-13989` | 1167 B | **no** | 0,0 | 1,0 | solo `test_hist_bug.py` |
| `scikit-learn__scikit-learn-10297` | 1679 B | **no** | 0,0 | 0,0 | `ridge.py` + `test_reproduce_issue.py` |
| `sphinx-doc__sphinx-10323` | 3178 B | **no** | 0,0 | 0,025 | `pom.xml` + `sphinx/directives/code.py` |
| `sympy__sympy-11618` | 0 B | **no** | — | — | vacío |

Resumen oficial:

- **0/6 resueltas** (0 %; n=6, PRELIMINAR).
- **5/6 con parche**, 1 vacía, 0 infra.
- `django-13417` resolvió **2/2 F2P**, pero rompió 25 P2P: casi-acierto.
- **El modelo dejó archivos de test/repro** en 3 tareas y modificó `pom.xml`
  en sphinx; el arnés no los limpió y no se corrigieron a mano.

Informe: `swebench/data/evaluation/t2-mini-coder-dev6/report.json`.

## 4. Decisión

Gate C-T2 exigía ≥2/6 resueltas. El resultado es **0/6** → **falla**.
No se ejecuta n=29; **14 sigue en 45/100**.

## 5. Diagnóstico

1. **El modelo puede producir el F2P**: django-13417 llegó a 2/2 F2P. El fallo
   se movió a las regresiones P2P y a la disciplina de archivos.
2. **El arnés bash simplificado no es mini-swe-agent**: no fuerza la limpieza
   de archivos de reproducción ni usa su formato de tool calls; el modelo dejó
   tests/repro en el parche.
3. **T2 no refuta el 18,6 % del model card**: allí se usa mini-swe-agent con
   hasta 250 pasos; T2 usó 20 pasos y un prompt propio.
4. La siguiente prueba es T3 con el arnés nativo mini-swe-agent; si también
   falla, se cierra esta línea de modelo/harness.

## 6. Evidencia

- `DOCS/PREREGISTRO_T2_MINI_CODER_2026-12-25.md`
- `swebench/data/predictions/t2-mini-coder-dev6.jsonl` (ignorado por git)
- `swebench/data/evaluation/t2-mini-coder-dev6/report.json`
- `swebench/data/logs/t2-mini-coder-dev6/*.log`
- `experiments/calibration_ladder/t2_dev6.log`, `t2_eval.log`

Assisted-by: DeepSeek V4.1 Flash (opencode)
Revisado-por: pendiente de revisión humana
