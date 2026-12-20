# Medición — Routing multilingüe H5 (#12) — 2026-12-19

**Categoría:** 12 — Routing y selección de modelo (70).
**Reglas:** 10, 12, 15, 17, 18, 22, 24, 26.
**Pre-registro:** `DOCS/PREREGISTRO_ROUTING_MULTILINGUAL_2026-12-19.md`.

## Incidente de harness y corrección

- Primer intento con `--base-url http://127.0.0.1:11434/v1`: el script añade `/api/generate`, por lo que Ollama devolvió 404 (`/v1/api/generate`). Corrección de uso: `--base-url http://127.0.0.1:11434`.
- Segundo intento válido de conexión: `qwen3:1.7b` devolvió 30/30 respuestas vacías. Diagnóstico: `routing_benchmark.py` fija `num_predict=24`; `qwen3:1.7b` es modelo de razonamiento y gastaba esos tokens en `thinking`, sin respuesta final (`eval_count=24`, `got=""`). La llamada directa sin límite sí devolvía `OK` con campo `thinking`.
- Corrección de harness (sin cambiar umbrales ni prompts): payload de `/api/generate` con `"think": false` (mecanismo documentado en AGENTS.md para Ollama), extraído a `ollama_generate_payload()` y cubierto por test. Con `think:false`, `qwen3:1.7b` devolvió etiqueta no vacía y `qwen2.5-coder:7b` siguió funcionando.
- La corrida inicial pensante se conservó en scratchpad como evidencia (`routing_multilingual_2026-12-19-thinking-starved.json/.log`); el resultado final corresponde al rerun con harness corregido.

## Resultado final (n=30 por suite y modelo)

| Modelo | Suite | Accuracy | IC95 | Latencia media |
|---|---|---:|---|---:|
| qwen3:1.7b | classification_multilingual | 15/30 = 0,500 | [0,332–0,668] | 0,409 s |
| qwen3:1.7b | extraction_multilingual | 1/30 = 0,033 | [0,006–0,167] | 0,364 s |
| qwen2.5-coder:7b | classification_multilingual | 29/30 = 0,967 | [0,833–0,994] | 0,521 s |
| qwen2.5-coder:7b | extraction_multilingual | 30/30 = 1,000 | [0,886–1,000] | 0,428 s |

Estrategias sobre 60 tareas:

- `always_small`: 16/60 = 0,267, latencia 0,387 s.
- `always_large`: 59/60 = 0,983, latencia 0,474 s.
- `routed_by_class`: 59/60 = 0,983, latencia 0,474 s; selección por clase: ambas suites → `qwen2.5-coder:7b`.

## Decisión pre-registrada

- H5a (7b ≥0,85 en ambas): **SÍ** (0,967 y 1,000).
- H5b (1.7b clasificación ≥0,75 y extracción ≥0,65): **NO** (0,500 y 0,033).
- H5c (latencia pequeño/mayor ≤0,65 en ambas): **NO** (0,409/0,521≈0,79; 0,364/0,428≈0,85).
- H5d (integridad n=30, 0 errores de servidor, suites antiguas intactas): **SÍ** tras la corrección; 5 tests de routing multilingüe pasan.
- H5e (routing por clase con exactitud del mayor y ahorro medio): `routed_by_class` empata con `always_large` y no ahorra latencia porque ambas clases seleccionan 7b; no hay ahorro medible.

## Conclusión

**#12 permanece en 70.** El pequeño local medido (`qwen3:1.7b`) no es suficiente para estas suites multilingües con el harness actual; la única selección viable medida es el modelo local mayor (`qwen2.5-coder:7b`), que es una escalada local explícita (Regla 26), no cloud. No se reajustan umbrales sobre el mismo set.

## Fuentes

- Reglas 12/15/17/18/22/24/26; pre-registro H5; `scripts/routing_benchmark.py` (`ollama_generate_payload`, `think:false`); `tests/test_routing_multilingual.py`; JSON final en scratchpad `routing_multilingual_2026-12-19.json`.
