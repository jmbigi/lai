# CAMBIOS 2026-12-18 — Calidad real: pass@k negativo y aviso de modelo medido

**Fecha:** 2026-12-18
**Reglas:** 10, 12, 14, 17, 18, 21, 22, 24, 26 · **REQ-053 / REQ-060**
**Categorías:** 12/13 (sin cambio de nota)

---

## 1. Qué se investigó

La palanca estándar para el cuello de corrección es **muestreo repetido con
verificador** (best-of-k). Se verificaron por API de arXiv:

| Referencia | arXiv | Fecha |
|---|---|---|
| Large Language Monkeys: Scaling Inference Compute with Repeated Sampling | 2407.21787 | 2024-07-31 |
| Self-Consistency Improves CoT Reasoning | 2203.11171 | 2022-03-21 |
| Scaling LLM Test-Time Compute Optimally | 2408.03314 | 2024-08-06 |

Y se revisó el módulo `best_of_n.rs`: existe pero **no está cableado** a ningún
comando (código muerto).

## 2. Medición: pass@3 con verificador perfecto

`scripts/agentic_passk.py` reutiliza el arnés (aislamiento, verificador oculto) y
ejecuta k=3 intentos por tarea y brazo sobre `canary_v2` (96 ensayos).

| Brazo | pass@3 | Wilson 95 % | Estimador | Mutaciones |
|---|---:|---|---:|---|
| Base | **0/16** | [0 – 19,4] % | 0,000 | 25/92 |
| Adaptado v2 | **1/16** | [1,1 – 28,3] % | 0,062 | 46/108 |

- McNemar pass@3: p=1,0. Con 3× coste, el adaptado gana **una** tarea.
- **Negativo publicado**: el fallo del 0,5B es sistemático; repetir no cambia el
  contenido. No se productiza `--best-of` para este modelo.

## 3. Mejora real de producto

`lai auto` ahora **avisa** cuando el modelo elegido tiene una tasa de éxito
**medida** por debajo del umbral (default 60 %, configurable con
`LAI_QUALITY_WARN_THRESHOLD`), y recomienda la escalada medida:

```
⚠ Calidad medida de 'base-0.5b': 9 % de tareas cerradas (umbral 60 %).
Para tareas de agente se midió qwen3:1.7b ≈88 % y qwen2.5-coder:7b ≈97 % con el mismo arnés.
Considera escalar explícitamente (--model qwen3:1.7b) o usar un modelo mayor local.
```

- Solo avisa si hay `measured_success_rate` en el registro: **no inventa** una
  calidad que no se midió.
- **No cambia el modelo ni el comportamiento** (Regla 26: escalada explícita,
  nunca silenciosa).
- Función pura testeada (`quality_warning_fires_only_below_threshold`) y aviso
  verificado en una corrida real con registro temporal.

## 4. Decisión y notas

- **13 sigue en 50**: pass@k no aporta y el aviso es diagnóstico, no capacidad.
- **12 sigue en 70**: el aviso conecta la compuerta de calidad medida con el uso
  real, pero no es un benchmark nuevo de routing.
- El módulo `best_of_n` sigue sin cablear; se declara como no usado en vez de
  presentarlo como capacidad.

## 5. Verificación ejecutada

| Comando | Resultado |
|---|---|
| `python3 scripts/agentic_passk.py --k 3` | 96 ensayos; base 0/16, v2 1/16, p=1,0 |
| `cargo test --lib quality_warning` | 1 passed |
| Aviso en corrida real (registro con 0,09) | aparece en stderr |
| `check_metarules` / `check_docs_index` / `check_autonomy_scores` | OK |
| `ruff check .` / `cargo fmt` | limpios |

## 6. Límites

- Verificador perfecto (test oculto del arnés); en producción la suite del
  usuario puede ser incompleta.
- n=16, k=3; PRELIMINAR.
- El aviso depende de que el registro tenga mediciones; sin registro no hay
  aviso (y así se declara).

---

Assisted-by: DeepSeek V4.1 Flash (refuseless) — agente; revisión humana
pendiente. Inferencia 100 % local.
