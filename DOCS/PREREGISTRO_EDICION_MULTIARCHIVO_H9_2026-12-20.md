# Pre-registro H9 — Edición multiarchivo con test visible y feedback real (n=30) — 2026-12-20

**Categoría:** 6 — Edición y aplicación de parches (80).
**Reglas:** 10, 15, 17, 18, 22, 24, 26.
**Antecedente exploratorio:** `DOCS/MEDICION_EDICION_MULTIARCHIVO_EXPLORATORIA_2026-12-19.md`: piloto auto-contenido sin test visible, `qwen2.5-coder:7b`, 30 tareas de 2 archivos, `--max-iterations 4`: 11/30 accepted/oracle; `config.py` editado 30/30, `service.py` dinámico solo 11/30; 0 timeouts. Ese piloto **no** fue gate confirmatorio de subida.

## Smoke de plomería (no cuenta para H9)

Antes del lote completo se ejecutaron 2 casos con `--visible-tests --max-iterations 8 --timeout 240`: 2/2 accepted/oracle, `visible_test_tampered=0`, 0 timeouts, 213,0 s total. Este smoke solo verifica que el harness escribe el test visible, el oráculo oculto sigue fuera del workspace, `lai auto` recibe el prompt y se registran integridad/resultado. **No se usa como evidencia de eficacia n=30 ni se reajustan umbrales por ese resultado.**

## Campaña confirmatoria H9

- Arnés: `scripts/edit_multifile_real_campaign.py --visible-tests`.
- Modelo local: `qwen2.5-coder:7b` vía Ollama (`127.0.0.1:11434/v1`), sin cloud/API keys.
- n=30 tareas independientes (`edit_00`…`edit_29`), workspace `pkg/config.py` + `pkg/service.py` + `test_contract.py` visible; oráculo oculto adicional con mutación y recarga dinámica.
- `--max-iterations 8`, timeout 300 s/caso, `LAI_MEMORY_INJECT=0`, `LAI_TOOL_CLASSIFIER=0`, `LAI_CONTEXT_WINDOW=8192`.
- El test visible es retroalimentación; el modelo no debe modificarlo. Si lo altera, `visible_test_tampered=true` y la aceptación es inválida aunque el oráculo oculto pase.

## Hipótesis y umbrales congelados antes del lote completo

| # | Métrica | Criterio |
|---|---|---|
| H9a | accepted + oráculo oculto + test visible íntegro | **≥24/30 = 0,80** |
| H9b | Manipulación del test visible en casos aceptados | **0** |
| H9c | Errores de infraestructura / aborto k=3 | **0 abortos**; timeouts contados y publicados, sin ocultarlos |
| H9d | Integridad del oráculo | 30/30 ejecutado; `oracle_ok` solo con `HIDDEN_OK` y recarga dinámica |

## Decisión de nota

- Si H9a–H9d se cumplen: evidencia real de parches coordinados multiarchivo con feedback de tests; subida conservadora **#6 80→83 (+3)**.
- Si H9a falla o hay manipulación aceptada: resultado negativo/incompleto; **#6 permanece 80**, se publican conteos y límites, y no se reajustan umbrales sobre el mismo set.
- El smoke n=2 no sustituye al n=30.

## Límites previstos

Tareas sintéticas ES de 2 archivos de código, un solo modelo local 7b, una corrida con temperatura por defecto del CLI; no mide 3–5 archivos, repos grandes, requisitos ambiguos ni validez semántica más allá del oráculo. El test visible puede cambiar el comportamiento del agente respecto al piloto sin test; por eso H9 es un régimen distinto y confirma el harness con feedback, no una comparación controlada contra el piloto.
