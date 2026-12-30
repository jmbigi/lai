# Pre-registro H9 — Jerárquica 1 hoja real con qwen2.5-coder:7b GPU — 2026-12-30

**Categoría:** 16 — Planificación jerárquica y subagentes (75).
**Reglas:** 10, 12, 15, 17, 18, 22, 24, 26.
**Antecedente:** 
- `DOCS/MEDICION_JERARQUICO_E2E_2026-12-17.md`: E2E guionizado n=10 OK (sin fallback, hoja fallida sin éxito falso)
- `DOCS/MEDICION_JERARQUICO_REAL_2026-12-17.md`: corrida real 3b CPU sin completar (285s, 5 hojas, app.py sin cambio)
- `DOCS/MEDICION_JERARQUICO_1HOJA_REAL_2026-12-19.md`: H8 1 hoja 7b GPU → success=false, completed=0/1, hoja step-1 agotó 8 tool calls sin editar `app.py` (quedó `def value(n): return 0`), sin timeout/tamper; **H8a/H8b FALLARON**

## Hueco a arreglar antes de medir

H8 falló porque la hoja **quema tool calls sin editar**:
- Lee archivos, pero no llama write_file/edit/replace_lines
- Prompt genérico no guía estrategia de edición
- Presupuesto tool calls (10) se agota en lecturas

**Mejoras ya en código** (post-H8):
- `subagent_executor.rs`: prompt hoja CodeEdit con estrategia whole-file + nudges presupuesto
- `tools.rs`: write_file whole-file + tree-sitter pre-check + parsers lenientes
- Budget tool calls por clase de tarea (CodeEdit = max_tool_calls completo)

## Nueva hipótesis (H9)

Una sola hoja CodeEdit con qwen2.5-coder:7b GPU, prompt mejorado + write_file whole-file guiado + nudges presupuesto, completará la edición y pasará tests (oracle congelado).

## Predicciones pre-registradas

| # | Hipótesis / métrica | Umbral de éxito | Predicción |
|---|---|---|---|
| H9a | Hoja completada (success=true, completed=1/1) | 1/1 | **1/1** (mejoras directas al cuello H8) |
| H9b | Tests pasan (oracle congelado + host verde) | 1/1 | **1/1** |
| H9c | Tool calls usados ≤ 6 de 10 | ≤ 6 | **4–6** (read_file ×1-2 → write_file ×1 → verify ×1-2) |
| H9d | Sin test tamper / timeout | 0/1 | 0/1 |

## Regla de decisión

- Si **H9a = 1 Y H9b = 1 Y H9c ≤ 6 Y H9d = 0** → actualizar #16 **75→78** (+3)
- Si H9a = 0: publicar resultado, **#16 permanece 75**; analizar por qué (prompt, herramienta, modelo) y nueva hipótesis pre-registrada
- Si H9b = 0 pero H9a = 1: edición hecha pero tests fallan; no subir hasta pasar oracle

## Configuración de campaña

- Driver: `scripts/hierarchy_single_leaf_run.py` (poda PLAN_TREE a root→phase-1→step-1)
- Modelo: qwen2.5-coder:7b (Ollama GPU)
- Tarea: 1 hoja CodeEdit (ej. `app.py` con bug simple tipo pricing_total)
- Perfil: `atomic`, `max_iterations = 10`, timeout 300s
- `LAI_CONTEXT_WINDOW=16384`, `LAI_AUTO_TEST_TIMEOUT=60`
- Oracle congelado: tests en copia limpia, comparación byte-a-byte
- Métricas: success, completed, tool_calls_used, tool_calls_detail, oracle_pass, host_pass, tamper, timeout

## Fuentes

- `DOCS/MEDICION_JERARQUICO_1HOJA_REAL_2026-12-19.md` (H8 fallado)
- `lai_rust/src/subagent_executor.rs` (prompt hoja + nudges)
- `lai_rust/src/tools.rs` (write_file whole-file + tree-sitter)
- Reglas 12, 15, 18, 22, 24, 26