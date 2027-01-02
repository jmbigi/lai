# Avances de la Regla 37 — tabla de progreso (2027-01-02)

**Qué es.** Tabla de avances del plan de mejora de la Regla 37
(`PLAN_MEJORA_REGLA37_2027-01-02.md`): estado por fase, estado de los 5
procesos que la regla exige, resultados de la evaluación pareada y límites
honestos. Cada fila enlaza el artefacto ejecutable o la medición
reproducible (Regla 22).

**Cómo se actualiza.** Con cada fase ejecutada o evidencia nueva; las filas
cerradas no se reescriben; un estado solo cambia con evidencia reciente
(≤30 días) y veredicto del checker (Reglas 24/38).

## 1. Fases F0–F6

| Fase | Objetivo | Estado | Evidencia | Límite honesto |
|------|---------|--------|-----------|----------------|
| **F0** | Línea base y gobernanza | **CUMPLE** | Plan + doc de cambios + 25 fuentes verificadas + índice: commit `1a57c5a`; checkers base ejecutados | Sin KPIs de servicio: no se afirman |
| **F1** | Tareas reales y oráculos | **CUMPLE** | `experiments/regla37/tasks/real_dev_v1.jsonl` (30 tareas con oráculo determinista), `scripts/regla37_eval.py`; la línea base vive en los brazos `base` de `runs/H1_*` y `runs/H2_*` | Categorías con n=6–8 < 30 → PRELIMINAR (Regla 12) |
| **F2** | Mejora de arnés con pre-registro | **CUMPLE (2 resultados)** | Pre-registros `prereg/H1_*`, `prereg/H2_*`; corridas `runs/H1_*` (negativo) y `runs/H2_*` (positivo significativo) | Positivo SOLO para `qwen2.5-coder:1.5b` + `harness_policy_v1`; el negativo H1 se conserva visible |
| **F3** | LoRA/QLoRA local ≤3B | **BLOQUEADO (declarado)** | `runs/F3_collect_only.json` (`blocked_env`) | Sin peft/datasets/bitsandbytes, sin GPU, sin `registry.jsonl`/`kpis.json`; sin entrenamiento ni KPIs inventados (Regla 24); continuidad en host Linux |
| **F4** | Routing medido y uso real | **CUMPLE** | `routing_profile.json` (aceptado solo para 1.5b), `runs/F4_real_use.json` (uso real n=3, 3/3, revisión humana), `ledger.jsonl` (5 eventos), perfil `regla37-qwen25coder-1p5b-harness-v1` integrado en `lai_models.json` y validado por `cargo test --test lai_models_registry`, rollback probado: backup → corrupt → restore con SHA-256 idéntico `3ca97f1cb0d1f2a198806cb84b0eedcb97ef203320d931f8f81d81a8de36c514` | Uso advisory/experimental, no edición autónoma; n=3 PRELIMINAR; la tasa integrada es de la suite+harness, no capacidad general |
| **F5** | Checker y revisión permanente | **CUMPLE** | `scripts/check_regla37.py` + `scripts/test_check_regla37.py` (8/8 PASS, con dos tests falla-antes/pasa-después de la Regla 38) + `scripts/test_regla37_eval.py` (7/7 PASS) + integración en `scripts/progress_review.py` | Veredicto global actual: PARCIAL 3/5 (§2) |
| **F6** | Revisión y retiro (cada 30 días) | **EN CURSO** | Primera revisión ejecutada 2027-01-02: salida real de `python scripts/check_regla37.py` (§2) | Próxima revisión ≤ 2027-02-01; el estado solo se actualiza con veredicto |

Artefactos consolidados en los commits `1a57c5a` (documentación F0) y
`89034f0` (evaluador pareado, ledger, evidencia de herramientas, checker y
tests); push a `origin/windows` verificado el 2027-01-02
(`Everything up-to-date`). El incremento B (perfil medido integrado en el
router + checker endurecido) se documenta en
`CAMBIOS_2027-01-02_REGLA37_ROUTING_PERFIL.md`.

## 2. Los 5 procesos de la Regla 37 (checker)

Salida real de `python scripts/check_regla37.py` (2027-01-02, tras la
integración del perfil):

| Proceso | Estado | Motivo |
|---------|--------|--------|
| `a_servicio_kpis` | **BLOQUEADO** | Entrenamiento/promoción bloqueados en este host; sin `registry.jsonl` ni `kpis.json`; no se inventan KPIs ni ciclos (Reglas 24/30) |
| `b_evaluacion_real` | **CUMPLE** | H2 n=30: base 4/30 → candidato 25/30; Δ +70 pp; McNemar p=9,5e-07; H1 negativo conservado; evidencia Regla 39 v15 CUMPLE |
| `c_routing_medido` | **CUMPLE** | Perfil aceptado solo para `qwen2.5-coder:1.5b` + `harness_policy_v1`; uso real n=3; rollback probado; perfil `regla37-qwen25coder-1p5b-harness-v1` integrado en `lai_models.json` con rate 0,833333 y n=30 coherentes con `routing_profile.json` (verificado también por `cargo test --test lai_models_registry`) |
| `d_herramientas` | **PARCIAL** | Solo `lai locate` (BM25 determinista) ejecutado hoy; clasificador DeBERTa y embeddings no medidos; el repo-map no encontró los archivos nuevos no indexados y no se usa como evidencia |
| `e_revision` | **CUMPLE** | 8 documentos Regla 37; revisión determinista integrada en `progress_review.py`; tests Regla 38 falla-antes/pasa-después |

**Veredicto global: PARCIAL — 3/5 CUMPLE**
(`{'CUMPLE': 3, 'PARCIAL': 1, 'BLOQUEADO': 1, 'OBSOLETO': 0, 'SIN_EVIDENCIA': 0}`).

## 3. Evaluación pareada de arnés (F1/F2)

| Hipótesis | Modelo | Base | Candidato | Δ | McNemar p | Veredicto |
|-----------|--------|------|-----------|---|-----------|-----------|
| H1 | `qwen2.5-coder:0.5b` | 3/30 | 6/30 | +10 pp | 0,25 | **NEGATIVO** — no se promueve |
| H2 | `qwen2.5-coder:1.5b` | 4/30 | 25/30 | +70 pp | 9,5e-07 | **POSITIVO significativo** — `harness_policy_v1` aceptado SOLO para 1.5b |

- H2 por categoría (n<30, PRELIMINAR): `code_review` 5/6, `doc_fact` 4/8,
  `localization` 8/8, `tool_routing` 8/8.
- Condiciones: temperatura 0, semilla 0, `num_ctx` 2048, servidor Ollama
  loopback (`127.0.0.1:11434`), oráculos deterministas; sin red ni cloud
  (Regla 0).
- El resultado negativo de H1 se conserva visible y no se afirma
  generalización a otros modelos (Regla 24).

## 4. Siguientes pasos graduales

1. **d → CUMPLE:** medir en este host el clasificador de herramientas
   (DeBERTa) y los embeddings con latencia y recall reales.
2. **a → …:** requiere el servicio de especialización con KPIs activo
   (Regla 30: `registry.jsonl`, `kpis.json`); hoy bloqueado en este host.
3. **F6:** próxima revisión ≤ 2027-02-01 con
   `python scripts/check_regla37.py` y `python scripts/progress_review.py`.

## 5. Límites declarados (Reglas 12/24)

- n=30 por brazo en H1/H2; las categorías con n<30 son PRELIMINAR.
- Alcance: solo `qwen2.5-coder` 0.5b/1.5b y solo `harness_policy_v1`;
  hoy no se entrenaron pesos nuevos.
- F3 sin ejecutar por entorno (sin GPU ni dependencias de entrenamiento);
  no se afirman KPIs ausentes.
- Uso real F4 advisory con revisión humana, n=3.
- `c = CUMPLE` no implica sustitución automática de modelo:
  `LAI_ROUTE_SMALL=1` sigue siendo opt-in explícito.
- Ninguna fase usó cloud ni API keys (Regla 0).
