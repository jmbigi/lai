# Investigación 14 (III): self-tests, consolidación y feedback (2026-12-25)

**Reglas:** 0, 12, 17, 18, 22, 24, 25, 26, 28.
**No sube la nota.** Orienta T1d/T1e con evidencia primaria.

## 1. El dato que ordena la siguiente prueba

CodeFuse-Agent (2026) estudia 500 instancias de SWE-bench Verified:

- **88 %** (440/500) incluyeron tests autogenerados durante la depuración.
- De esas, **35,7 %** (157/440) fallaron la evaluación ground-truth aunque el
  agente creyera que su parche pasaba sus propios tests.
- Un solo rollout resuelve 65,2 %; el oráculo best-of-N llega a 82,4 %. El
  problema no es solo generar, sino **seleccionar**.
- Su propuesta: **consolidar tests de varias trayectorias** y ordenar los
  parches por número de tests que pasan. Con 4 trayectorias y TTS reportan
  61,67 % en SWE-bench Lite (modelos cloud grandes; no es un resultado ≤3B).

Fuente: `codefuse-ai/CodeFuse-Agent`, `tech_report.md` (2026), sección 2.

## 2. Implicación para lai

1. **T1d (un self-test generado desde el issue) es una señal débil.** Si el
   self-test es incompleto o incorrecto, puede fallar antes del parche y no
   pasar con ningún candidato; o pasar con un parche equivocado.
2. **La consolidación de varios self-tests** es más robusta que uno solo: un
   parche debe pasar varios tests independientes, no uno.
3. **El feedback de tests públicos** (T1c) no sustituye el F2P oculto; sirve
   para regresiones, no para corrección semántica.
4. **La selección debe combinar señales:** self-tests consolidados, tests
   públicos de regresión y simplicidad del diff. Ninguna sola es suficiente.

## 3. Diseño T1e propuesto (no ejecutado aún)

- Generar 3 candidatos de parche (T1b) y **3 self-tests independientes** desde
  el issue (T1d), descartando los que no fallen antes del parche.
- Consolidar los self-tests que reproducen en un solo archivo `/tmp`.
- Puntuar cada candidato por:
  1. self-tests consolidados que pasa;
  2. tests públicos de regresión que pasa;
  3. menor diff como desempate.
- Si ningún candidato pasa ningún self-test, no se inventa señal: se usa el
  fallback de T1b y se declara el resultado.
- Sin tests ocultos, sin `test_patch`, sin parche gold, sin edición manual.

## 4. Fuentes y límites

- CodeFuse-Agent (2026): auto-tests y TTS; modelos cloud grandes, no ≤3B.
- `arXiv:2612.30224` (Patel, 2026): los agentes pequeños fallan sobre todo al
  editar; la selección con tests es una palanca, pero no garantiza F2P.
- DOI `10.1145/3843282.3844442`: arnés por etapas para ≤3B.
- `arXiv:2602.22124` (SWE-Protégé): 7B + experto cloud; no es ≤3B.
- Cobertura: Europa/EE. UU. y China (CodeFuse/Alibaba); preprints y reportes
  técnicos declarados. Ninguna cifra externa se presenta como medición de lai.

Assisted-by: DeepSeek V4.1 Flash (opencode)
Revisado-por: pendiente de revisión humana
