# Pre-registro — S6: reparación en repositorios reales (2026-12-23)

**Reglas:** 12, 15, 17, 18, 21, 22, 24, 28. **Requisitos:** REQ-013/060/062.
**Categoría:** 14 (componente y, si procede, medida SWE real).
**Estado:** fijado antes de generar/entrenar S6.

## Hipótesis

- **H1 (componente):** un adaptador local entrenado con bugs inyectados en
  repositorios Python reales y tests ejecutables supera a su base en parches
  aplicables+correctos en **60 tareas held-out de módulos no vistos**, con
  Δ≥10 pp y McNemar p<0,05.
- **H2 (SWE real):** si H1 se cumple, el adaptador integrado en Agentless
  mejora la tasa resuelta frente al baseline 0/30 en **SWE real n=30**, con
  Δ≥10 pp, McNemar p<0,05 y oráculo íntegro.
- **H0:** sin mejora.

## Datos

- Repositorios/módulos Python locales con tests (p. ej. `swebench/` y
  `scripts/`/`tests/`), split **por módulo/repositorio**.
- Inyección AST de bugs; solo tareas donde el test falla y la referencia pasa.
- Objetivo 200–400 train, 60 held-out; multiarchivo progresivo.
- Sin cloud, sin API keys, sin datos personales.

## Entrenamiento

- Base preferida `Qwen2.5-Coder-3B-Instruct`; fallback local
  `Qwen2.5-3B-Instruct`.
- QLoRA NF4 r16/α32, lr 2e-5, 2 épocas, `max_seq_len` 1024,
  `eval_batch_size` 1, seed 42.
- Rejection sampling local con `qwen2.5-coder:7b`; solo parches verdes.

## Métricas y falsación

- Principal componente: pass@1 de parches aplicables+correctos en 60 held-out.
- Principal SWE: resueltas/30, McNemar exacto, Wilson, coste.
- **Falsación:** si el adaptador ≤ base o p≥0,05, H1 se rechaza y no se
  integra. Si no hay ≥6 resueltas en SWE real, H2 se rechaza y 14 sigue 45.
- No se reajusta la receta mirando el test; si falla, se publica el negativo y
  se diseña otra variante con datos/hipótesis nuevos.

## Límites

Repositorios pequeños/locales, un modelo y un seed; GPU 8 GB; no equivale a
SWE-bench completo ni a validación externa. La nota 14 solo cambia con la
medida SWE real pre-registrada.

Assisted-by: DeepSeek V4.1 Flash (opencode)
Revisado-por: pendiente de revisión humana
