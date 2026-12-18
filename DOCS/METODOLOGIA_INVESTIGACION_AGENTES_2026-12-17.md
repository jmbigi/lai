# Metodología de investigación para mejorar el tablero de autonomía — 2026-12-17

**Reglas:** 12, 15, 16, 17, 18, 21, 22, 25.
**Requisito:** REQ-054 (tablero de autonomía).
**Propósito:** mejorar de forma real y verificable las categorías <80 de
`DOCS/PUNTAJES_PROGRAMACION_AUTONOMA.md`, sin inflar notas ni simular
resultados de modelos que no se ejecutaron.

---

## 1. Protocolo de investigación (por hipótesis)

1. **Pre-registro antes de medir.** Cada hipótesis se escribe en
   `DOCS/PREREGISTRO_<tema>_2026-12-17.md` con: pregunta, mecanismo, baseline,
   muestra y n, métrica principal, predicción numérica, falsación y límites.
2. **Fuentes externas verificables (Regla 17).** Estándares, papers y
   documentación oficial se citan en el pre-registro y en el documento de
   cambio; la IA no es evidencia. Fuentes base de esta ronda:
   - ISO/IEC/IEEE 29148:2018 (requisitos no ambiguos y verificables).
   - SWE-bench Verified <https://www.swebench.com/verified.html> y
     SWE-bench arXiv:2310.06770; Multi-SWE-bench arXiv:2504.02605.
   - Agentless arXiv:2407.01489 (localización determinista previa).
   - Active Inference: Friston et al. 2017 DOI:10.1162/NECO_a_00912 y
     Da Costa et al. 2020 DOI:10.1016/j.jmp.2020.102447.
   - Generative Agents arXiv:2304.03442; LongMemEval arXiv:2410.10813.
   - RouteLLM arXiv:2406.18665; FrugalGPT arXiv:2305.05176.
   - ReCAP arXiv:2510.23822; LLMCompiler arXiv:2312.04511.
   - ProD arXiv:2610.19439 (estancamiento con progreso verificado).
   - **Cobertura global (Regla 25):** además de Europa/EE. UU., se consultan
     fuentes primarias de China (Qwen2.5/3, Alibaba), India (Sarvam-M,
     Mantra-14B), Oriente Medio (Falcon-H1, TII), África (InkubaLM, Lelapa),
     Japón (Swallow), Sudeste Asiático (SEA-LION) y Latinoamérica (Latam-GPT).
     Catálogo y tipo de fuente: `DOCS/FUENTES_GLOBALES_2026-12-17.md`. Las
     cifras externas son contexto, no resultados de lai.
3. **Baseline medido primero** con el código actual, en el mismo entorno y
   con el mismo n; luego cambio mínimo y misma medición.
4. **Mecanismo activo y test falsable (Regla 15).** El test debe fallar si el
   mecanismo no actúa (p. ej. `used_active_inference == true`, boost aplicado,
   rollback con SHA-256, flags que cambian la decisión). No vale solo el
   resultado agregado.
5. **Regla de decisión:**
   - Predicción cumplida → mantener cambio, documentar medición + cambio +
     `AVANCES.md` y actualizar la nota según la rúbrica de la Regla 21.
   - Predicción falsada → revertir el cambio de comportamiento y publicar el
     resultado negativo (sin subir la nota).
6. **Techo honesto de nota (Regla 21):**
   - Evidencia determinista, mock o guionizada no cruza de <80 a ≥80 en
     categorías cuyo límite sea la calidad del modelo local (4, 9, 11, 12, 16).
     Como máximo sube dentro de la banda 61–79 con límite documentado.
   - Categorías sin dependencia de calidad de modelo (1 localizador,
     2 requisitos, 6 edición/rollback, 15 A/B EIG) pueden aspirar a 80 si
     cumplen su condición y la rúbrica (e2e local reproducible con límites).
   - Categorías 13 (45) y 14 (45) siguen bloqueadas: no se cambian sin
     entrenamiento/campaña real con modelo.

## 2. Gate de modelo local (Fase B)

Comprobado al inicio de la sesión (2026-12-17):

- `GET http://127.0.0.1:11434/api/tags` (Ollama): **sin respuesta**;
  `ollama` no está instalado en este entorno.
- `GET http://127.0.0.1:8080/health` (llama.cpp): **sin respuesta**.

**Consecuencia:** la Fase B (campañas con modelo local real para 9, 11 A/B
`auto`, 12, 16 real) **no se ejecutó** en la primera ronda. No se simulan
resultados de modelo ni se suben notas que dependan de ellos. Se dejan
pre-registros/harnesses reproducibles listos.

**Actualización (misma sesión):** se localizó Ollama instalado con modelos
locales (qwen2.5-coder 0.5b/1.5b/3b/7b, qwen3 4b/8b, etc.) y se inició el
servidor en 127.0.0.1:11434. Smoke real de `lai auto` con
`qwen2.5-coder:1.5b` sobre una tarea simple: **89,2 s, 4 iteraciones, test en
rojo** (el modelo escribió `n * 2` en vez de 100). Con esa latencia/calidad no
se completó ninguna campaña real n≥30 (9, 11 A/B, 12, 13, 14, 16 real); no se
alteró ninguna nota por modelos reales. La vía queda documentada para un
modelo más rápido/capaz o más tiempo de cómputo.

## 3. Plan de desbloqueo de categorías bloqueadas (sin cambiar notas)

| Categoría | Bloqueo real | Condición mínima de desbloqueo |
|---|---|---|
| 13 Especialización (45) | Adapter sin mejora agéntica; 0/36 held-out | Dataset agéntico verificado + A/B n≥30 con auditoría de olvido (REQ-048) |
| 14 Calidad SWE (45) | Modelo local pequeño y muestra limitada | Campaña n≥30 con modelo mayor (p. ej. 14B+) registrada en `registry.jsonl` con IC Wilson |

## 4. Criterio de actualización de notas

Una nota solo cambia si: (a) existe pre-registro; (b) la medición se puede
reproducir con un comando versionado; (c) el test falla si el mecanismo se
anula; (d) el resultado y los límites quedan en `DOCS/MEDICION_*` y en la fila
del tablero; (e) `python scripts/check_autonomy_scores.py` sigue en verde.

## 5. Paquetes de trabajo de esta ronda

| WP | Categoría | Evidencia esperada |
|---|---|---|
| WP1 | 2 Requisitos (75) | Lint de ambigüedad + batería etiquetada n=32 + integración SPEC |
| WP2 | 6 Edición/parches (78) | Batería multiarchivo n=30 con tests y rollback SHA-256 |
| WP3 | 15 Inferencia activa (78) | A/B pre-registrado n=80 EIG vs heurística estática |
| WP4 | 1 Comprensión repo (78) | Localizador sobre 30 snapshots SWE-bench reales |
| WP5 | 4 Bucle autónomo (78) | Batería e2e 20 tareas de distinta duración (mock) |
| WP6 | 11 Memoria (60) | Fix de candidatos SQL + benchmark retrieval n=32 |
| WP7 | 16 Jerárquico (70) | E2E jerárquico guionizado n≥10 (sin fallback silencioso) |

## 6. Cierre

Cada WP añade su pre-registro, medición, cambio antes/después y tests. Al
final: `make check` (fmt, clippy, cargo test, pytest, ruff, metarreglas,
docs, autonomy-scores) en verde, actualización del tablero/AVANCES/lecciones y
commit/push de `windows`.

## 7. Resultados de la ronda (2026-12-17)

| WP | Predicción | Resultado | Decisión |
|---|---|---|---|
| WP1 cat. 2 | recall≥0,85; FP≤0,10; acc≥0,85 | recall 1,000 (16/16); FP 0,000; acc 1,000 | 75→80 |
| WP2 cat. 6 | 30/30 tests y rollback | 30/30; SHA-256 exacto; 15,17 s | 78→80 |
| WP3 cat. 15 | EIG ≥ baseline léxico | EIG 47/80 (0,588) < baseline 59/80 (0,738); H1 falsada | nota 78 sin cambio |
| WP4 cat. 1 | hit@5≥0,60; MRR≥0,40; complete 100% | hit@5 22/30=0,733; MRR 0,433; complete 30/30 | 78→80 |
| WP5 cat. 4 | 16/16 verdes; 4/4 paradas; <300 s | 16/16; 4/4; 208,7 s; bug `max_writes_per_file` corregido | 78→79 (techo guionizado) |
| WP6 cat. 11 | Recall@3≥0,90; MRR≥0,70 tras fix | 0/32 → 32/32; MRR 0 → 1,000 | 60→65 (sin LLM real) |
| WP7 cat. 16 | 10/10 sin fallback; hoja fallida sin falso éxito | 10/10; failed_step=step-1; archivo intacto; 30,9 s | 70→75 (techo guionizado) |

Categorías 9, 12, 13 y 14 no cambian: requieren modelo local real y las
campañas n≥30 no se completaron (smoke 1.5b lento/fallido). Cierre de
pendientes: **WP7b** cat. 3 70→75 (DAG plano vs jerárquico n=30, 30/30 ambos,
0 fallback, 206,8 s) y **H2** cat. 15 78→80 (top-5 por
`relevancia + 0,25·EIG`; holdout n=80: 75/80 vs baseline 73/80, tamaño 8,43
vs 8,75, mecanismo activo 80/80). Las mediciones y cambios detallados están
en `DOCS/MEDICION_*_2026-12-17.md` y
`DOCS/CAMBIOS_2026-12-17_MEJORAS_CALIFICACIONES.md`.

## 8. Diversidad global de fuentes (Regla 25)

A partir del 2026-12-17 toda investigación debe cubrir regiones no
occidentales cuando el tema sea global. El catálogo verificado es
`DOCS/FUENTES_GLOBALES_2026-12-17.md`; incluye China (Qwen2.5/Qwen3), India
(Sarvam-M, Mantra-14B), EAU/Oriente Medio (Falcon-H1), África (InkubaLM/lelapa),
Japón (Swallow), Sudeste Asiático (SEA-LION) y Latinoamérica (Latam-GPT), además
de estándares y estudios de Europa/EE. UU. Cada fila registra organización,
fecha, tipo de fuente y URL; los preprints/comunicaciones oficiales se
distinguen de peer-review. Las fuentes globales motivan hipótesis y
pre-registros locales (H1–H4 de routing) y no se presentan sus cifras como
resultados propios. Si una región relevante no está cubierta, se declara la
limitación.
