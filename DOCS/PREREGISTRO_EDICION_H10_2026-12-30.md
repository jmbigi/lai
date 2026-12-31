# Pre-registro H10 — Edición multiarchivo con oracle congelado — 2026-12-30

**Categoría:** 6 — Edición y aplicación de parches (80).
**Reglas:** 10, 12, 15, 17, 18, 22, 24, 26.
**Antecedente:** 
- `DOCS/MEDICION_MULTIARCHIVO_ROLLBACK_2026-12-17.md`: batería determinista n=30 (30/30 OK, 15s) — sin LLM real
- `DOCS/MEDICION_EDICION_MULTIARCHIVO_EXPLORATORIA_2026-12-19.md`: piloto exploratorio qwen2.5-coder:7b, 11/30 accepted/oracle, config 30/30 pero service dinámico 11/30
- `DOCS/MEDICION_EDICION_MULTIARCHIVO_H9_2026-12-20.md`: H9 confirmatorio n=30, 8/30 accepted/oracle, 10/30 HIDDEN_OK, 12 timeouts; **H9a ≥24/30 FALLADO**

## Hueco a arreglar antes de medir

H9 falló porque:
1. Modelo modifica tests en lugar de código (tamper detectado por oracle congelado → HIDDEN_OK)
2. Timeouts (12/30) por bucles de lectura/edición sin progreso
3. Prompt no guía estrategia whole-file + tree-sitter pre-check

**Mejoras ya en código** (post-H9):
- `subagent_executor.rs`: prompt subagente con estrategia edición recomendada + nudges presupuesto
- `tools.rs`: write_file whole-file + tree-sitter pre-check (syntax, símbolos, shrink ≥75%)
- `tools.rs`: parsers lenientes (indentation_agnostic_span, fuzzy_span, closest_region_hint)

## Nueva hipótesis (H10)

Con oracle congelado (tests inmutables en copia limpia) + prompt mejorado + write_file whole-file guiado, la tasa accepted/oracle subirá a ≥24/30.

## Predicciones pre-registradas

| # | Hipótesis / métrica | Umbral de éxito | Predicción |
|---|---|---|---|
| H10a | Accepted/oracle en 30 tareas 2-archivos (config + service dinámico) | ≥ 24/30 = 0,80 | **0,60–0,80** (basado en H9 8/30 + mejoras prompt/herramientas) |
| H10b | Timeouts | ≤ 3/30 = 0,10 | **0,05–0,15** (nudges presupuesto + límite tool calls) |
| H10c | Test tamper (oracle_tampered) | 0/30 | 0/30 (oracle congelado lo previene) |
| H10d | Falsos positivos (accepted pero oracle rojo) | 0/30 | 0/30 |

## Regla de decisión

- Si **H10a ≥ 0,80 Y H10b ≤ 0,10 Y H10c = 0 Y H10d = 0** → actualizar #6 **80→85** (+5)
- Si H10a < 0,80: publicar resultado, **#6 permanece 80**; nueva hipótesis pre-registrada tras análisis de fallos (Regla 18)
- Si H10c > 0: oracle congelado falló; investigar y no subir

## Configuración de campaña

- Driver: `scripts/edit_multifile_real_campaign.py --visible-tests` (oracle congelado obligatorio)
- Modelo: qwen2.5-coder:7b (Ollama GPU)
- Tareas: 30 fixtures únicas 2-archivos (`pkg/config.py` + `pkg/service.py`)
- Perfil: `atomic` (herramientas escritura), `max_iterations = 8`, timeout 300s/tarea
- `LAI_CONTEXT_WINDOW=16384`, `LAI_AUTO_TEST_TIMEOUT=60`, `LAI_TOOL_CLASSIFIER=0`
- Oracle: copia limpia de tests antes de cada tarea, comparación byte-a-byte post-ejecución

## Fuentes

- `DOCS/MEDICION_EDICION_MULTIARCHIVO_H9_2026-12-20.md` (H9 fallado)
- `lai_rust/src/subagent_executor.rs` (prompt + nudges implementados)
- `lai_rust/src/tools.rs` (write_file whole-file + tree-sitter + parsers lenientes)
- Reglas 12, 15, 18, 22, 24, 26