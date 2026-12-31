# Plan de investigación y entrenamiento SWE (S5, 2026-12-23)

**Reglas:** Primera, 17, 18, 19, 21, 22, 24, 25, 28.
**Requisitos:** REQ-013, REQ-060, REQ-062.
**Prioridad:** investigar y **entrenar** modelos locales; la evaluación es la
verificación, no el objetivo.

## 1. Lección de S4

- El especialista sintético aprendió diffs: **8/60 → 60/60** (p=4,44e-16).
- Pero **no transfirió** a SWE real: `swe-edit-3b` + Agentless diff falló en
  `django-15814` (`unrecognized input`).
- Conclusión: el siguiente ciclo debe entrenar con **contextos realistas**
  (varios archivos, funciones distractoras, tests ejecutables, causas del bug),
  no solo funciones de 5 líneas.

## 2. S5 — currículo SWE realista local

### Datos

- Repositorios Python locales/open source (p. ej. el propio `swebench/`,
  `scripts/` o un repo pequeño clonado localmente).
- Inyección de bugs determinista sobre funciones con tests:
  operadores, condiciones, retornos, índices, guards y acumuladores.
- Cada tarea: issue con causa, archivo(s) con bug, test que falla, diff de
  referencia; **solo entran trayectorias verificadas** (rejection sampling).
- **Split por repositorio/módulo**, no por instancia: el test no comparte
  archivos con train.
- Objetivo inicial: **300–600 train**, **60–100 held-out**; multiarchivo
  progresivo.

### Entrenamiento

- Base preferida: **Qwen2.5-Coder-3B-Instruct** (cuando la descarga local se
  complete); fallback local `Qwen2.5-3B-Instruct`.
- QLoRA NF4 r16/α32, lr 2e-5, 2–3 épocas, `max_seq_len` 768–1024,
  `eval_batch_size` 1, seed 42.
- Currículo: primero archivo único, luego 2–3 archivos; incluir causa del bug
  y salida de test.
- Rejection sampling: el profesor local (7B/14B vía Ollama) o el propio alumno
  genera candidatos; solo los que aplican y pasan tests entran al dataset.

### Verificación

1. Held-out sintético: aplicar diff + tests (como S4, pero archivos largos).
2. SWE real n=30: baseline vs especialista, mismo arnés, oráculo íntegro.
3. McNemar exacto, Wilson, por repo, coste y fallos.
4. Registro en `swebench/data/registry.jsonl` y en el programa de investigación.

## 3. Criterio de promoción

- **Componente:** ≥10 pp sobre base en held-out realista, p<0,05.
- **Categoría 14:** solo sube con SWE real n=30, Δ≥10 pp, McNemar p<0,05 y
  oráculo íntegro.
- Un éxito sintético **no** sube la nota; se publica como componente.

## 4. Próximos pasos inmediatos

1. Cerrar y documentar la campaña n=30 actual (baseline 0/30; intervención en
   curso).
2. Construir el generador S5 de repos locales con inyección de bugs y tests.
3. Entrenar S5 y medir en held-out; si mejora, integrar en Agentless diff/lines.
4. Confirmar en SWE real n=30 y decidir la nota.

## 5. S6 — repositorios reales, tests y feedback

**Estado que motiva S6:** S4 y S5a lograron 60/60 en sintético, pero la
integración real solo transfirió **formato** (diff válido en archivo correcto)
y falló la **semántica** (`django-15814`, hunk incorrecto). Baseline n=30:
0/30. La nota 14 sigue 45.

### S6.1 Datos de repositorios reales (local)

- Usar repositorios Python locales con tests ejecutables: paquete `swebench/` y
  `scripts/`/`tests/` como train; reservar módulos completos como held-out.
- Inyección de bugs por AST: operadores, comparaciones, constantes, retornos,
  índices, guards y acumuladores; **solo se conserva la tarea si el test falla**
  y la referencia lo vuelve a poner verde.
- Cada tarea: issue con causa, archivo(s), test que falla, diff de referencia.
- **Split por módulo/repositorio**, nunca por instancia. Objetivo: 200–400
  train, 60 held-out; después multiarchivo.
- Validación obligatoria: mutación falla, referencia pasa; 0 tests vacíos.

### S6.2 Rejection sampling y feedback

- Profesor local `qwen2.5-coder:7b` vía Ollama: propone parches sobre el buggy;
  se aplican y ejecutan tests; **solo trayectorias verdes entran al dataset**.
- Si el parche falla, el error de test se reinyecta como feedback y se intenta
  una corrección acotada (máx. 2 reintentos). Se registra tasa de aceptación.
- Sin cloud, sin API keys; todo local.

### S6.3 Entrenamiento

- Base preferida **Qwen2.5-Coder-3B-Instruct** si la descarga local se
  completa; fallback `Qwen2.5-3B-Instruct`.
- QLoRA NF4 r16/α32, lr 2e-5, 2 épocas, `max_seq_len` 1024,
  `eval_batch_size` 1, seed 42.
- Currículo: archivo único → 2–3 archivos; incluir causa y salida de test.
- Pre-registro: `DOCS/PREREGISTRO_SWE_S6_2026-12-23.md`.

### S6.4 Evaluación

1. Held-out real de repos: aplicar diff + tests; base vs S6, McNemar.
2. SWE real n=30: baseline 0/30 vs S6; mismo binario, tests congelados.
3. Coste/tiempo, tasa de aplicación, fallos por categoría y falsos positivos.
4. Registro en `swebench/data/registry.jsonl` y RP-2026-005.

### S6.5 Iteración gradual (3 h)

| Bloque | Trabajo | Criterio de avance |
|---|---|---|
| 0–30 min | Generador S6.1 y validación de 20 tareas | 20/20 mutación falla + referencia pasa |
| 30–60 min | Ampliar a 200/60 y split por módulo | sin fuga train/held-out |
| 60–120 min | Rejection sampling local + entrenamiento S6 | dataset verificado y adapter guardado |
| 120–150 min | Evaluación held-out real | Δ y McNemar |
| 150–180 min | Integración SWE n=30 o informe de bloqueo | evidencia y decisión |

Si un bloque falla, se documenta y se pasa al siguiente sin inflar la nota.

### S6.6 Riesgos y mitigación

- **Fuga de tests:** split por módulo/repo y congelar tests.
- **Mutaciones triviales:** exigir al menos un test que falle y referencia verde.
- **GPU 8 GB:** QLoRA 4-bit, batch 1, `max_seq_len` 1024; OOM se registra.
- **Descarga Coder estancada:** fallback local Qwen2.5-3B; no bloquear.
- **Sobreajuste al repo:** held-out de otro módulo/repositorio.
- **Contaminación SWE-bench:** confirmar con SWE-rebench/held-out.

## 6. Fuentes

Agentless (arXiv:2407.01489), SWE-Gym (arXiv:2412.21139), R2E-Gym
(arXiv:2504.07164), SWE-smith (arXiv:2504.21798), SWE-Flow
(arXiv:2506.09003), Qwen2.5-Coder (arXiv:2409.12186), localización
(arXiv:2610.25826), contaminación (arXiv:2512.10218, arXiv:2505.20411).

Assisted-by: DeepSeek V4.1 Flash (opencode)
Revisado-por: pendiente de revisión humana
