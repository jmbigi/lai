# Pre-registro — reparación guiada por tests con modelo local pequeño (2026-12-24)

**Reglas:** 12, 15, 17, 18, 21, 22, 24, 25, 26, 28.
**Requisitos:** REQ-013, REQ-060, REQ-062.
**Categoría:** 14 (componente; **no cambia la nota** por sí solo).
**Restricción del operador:** mejorar **sin usar modelos más grandes**.

## 1. Hipótesis

H1: con el **mismo** `Qwen2.5-3B-Instruct` (4-bit, sin adaptador), un arnés que
(a) edita solo la función objetivo con alcance AST determinista, (b) muestrea
varios candidatos y (c) usa el recuento de tests como feedback iterativo,
resuelve más tareas que la generación de diff de una sola pasada.

H0: el arnés no mejora; la corrección depende de la capacidad del modelo y no
del procedimiento.

## 2. Diseño (congelado antes de leer resultados)

- Tareas: `experiments/swe_train_s6/heldout_s6b.jsonl` (10 tareas nunca usadas
  para entrenar; 5 `bestof_metrics`, 5 `locate_hint`).
- Modelo: `Qwen2.5-3B-Instruct`, 4-bit NF4, `max_new_tokens` 400, sin adaptador.
- Brazo A (`single`): 1 propuesta greedy, edición AST de la función objetivo,
  sin feedback.
- Brazo B (`search`): 4 candidatos por ronda (T=0,8, top_p=0,95), hasta 2
  rondas; el mejor candidato por (fallos, -pasan) inicia la ronda siguiente con
  la salida de tests como feedback; parada temprana si pasa.
- Oráculo: `pytest -q <test_file>` real; éxito = returncode 0.
- Control externo: el diff de una sola pasada ya medido en estas mismas 10
  tareas → base **0/10** (`results/base_heldout_s6b.json`).

## 3. Criterio de éxito

- **Éxito del componente:** B resuelve ≥1 tarea y B > A.
- **Sin señal:** B = A = 0. Se publica el negativo y la nota 14 sigue en 45.
- **No se sube la nota 14** con este experimento: hace falta SWE real n≥30,
  Δ≥10 pp, McNemar p<0,05 y oráculo íntegro.
- Si hay discordancias B vs A, se reporta McNemar exacto (n = discordancias).

## 4. Sesgos declarados

- El feedback de tests usa la **misma suite pública** del repositorio (lo que un
  desarrollador ve al ejecutar los tests). No es el protocolo PASS_TO_PASS /
  FAIL_TO_PASS oculto de SWE-bench; por eso este experimento mide reparación a
  nivel de repositorio con suite pública y **no** se presenta como pass@1 SWE.
- n=10: resultado **PRELIMINAR** (Regla 12); sin intervalo estrecho.
- El nombre de la función objetivo se toma del issue (entrada legítima).

## 5. Fuentes primarias que motivan el diseño

- FLAMES (arXiv:2410.16655, ICSE 2026): modelos 1B–7B, búsqueda best-first
  guiada por validación de tests.
- PSearch (arXiv:2507.01827, ASE 2026): búsqueda estructurada sobre parches
  intermedios con evaluación iterativa.
- Agentless (arXiv:2407.01489): localización → reparación por pasos.
- RepairAgent (ICSE 2025): reparación como agente con herramientas.

Assisted-by: DeepSeek V4.1 Flash (opencode)
Revisado-por: pendiente de revisión humana
