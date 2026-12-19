# Medición — Tokens de prompt en n=32 tareas (compacto nativo vs extenso) — 2026-12-19

**Categoría:** 10 — Gestión de contexto y tokens (80→83).
**Reglas:** 10, 12, 14, 15, 17, 18, 22, 24.
**Alcance:** superficies reales de prompt (`commands.rs`) + tokenizador real
Qwen2.5-0.5B-Instruct local (`tokenizers` 0.22.2) sobre las **32 tareas** de
`experiments/agentic_ab/tasks_v1.json` × 3 perfiles (`full`, `lazy`, `bash`);
sin modelo ni cloud (la calidad de tarea no se midió: lane GPU del productor
ocupado).

## Cambio realizado

1. **Refactor exacto**: el bloque `match tool_profile` del prompt de texto
   (`--no-native-tools`, 241 líneas) se movió sin cambiar su texto a
   `build_text_agent_prompt(tool_profile, tools_description)`; `cmd_auto` lo
   llama igual que antes (`cargo check` OK, test existente de prompt compacto
   OK).
2. **API de medición** en `commands.rs`: `PromptSurface {
   native_system, native_tools_json, extended_system_effective, bug_task }` y
   `prompt_surface_for_measurement(profile, task)`. Reproduce exactamente:
   - nativo: `build_native_agent_prompt` + `serde_json` de esquemas que viajan
     en `tools`;
   - texto: `build_text_agent_prompt` y la inyección
     `\n\n# HERRAMIENTAS DISPONIBLES\n\n<tools_description>` que hace
     `LlmClient::chat_with_text_tools_max_tokens` cuando el prompt no contiene
     `Available tools:` (caso `bash`), sin campo `tools`.
3. **Arnés**: ejemplo Rust `lai_rust/examples/prompt_surfaces.rs` (vuelca
   superficies reales), script `scripts/evaluate_prompt_tokens.py` (tokeniza
   con el tokenizer real y agrega por perfil), test Rust
   `lai_rust/tests/token_prompt_battery.rs` (paridad de catálogo/reglas y
   controles bug/no-bug) y tests Python `tests/test_evaluate_prompt_tokens.py`.

## Resultado real (2026-12-19)

Comando:
`python3 scripts/evaluate_prompt_tokens.py --json-out <json>` →
**n=32 tareas × 3 perfiles = 96 superficies**, tokenizer real
`/home/kubuntu/models/hf/Qwen2.5-0.5B-Instruct/tokenizer.json`.
Definición de conteo: `encode(text, add_special_tokens=False)` por componente
(system; JSON de herramientas o catálogo embebido; texto de la tarea); total
por tarea = fijos + tokens de tarea; sin overhead de plantilla de chat.

| Perfil | Nativo medio | Extenso medio | Ahorro medio | Ahorro % | Rango % | Nativo más barato | IC95 Wilson |
|---|---:|---:|---:|---:|---|---:|---|
| full | 3 328,0 | 4 009,0 | **681,0** | **17,0 %** | 17,0–17,0 | 32/32 | [0,893–1,000] |
| lazy | 1 921,0 | 2 833,0 | **912,0** | **32,2 %** | 32,1–32,3 | 32/32 | [0,893–1,000] |
| bash | 472,0 | 476,0 | **4,0** | **0,8 %** | 0,8–0,9 | 32/32 | [0,893–1,000] |

- **Nativo más barato en 96/96** superficies reales.
- El **32,2 %** de `lazy` es coherente con el −34 % puntual previo (1 tarea,
  6 690 vs 10 173); `full` ahorra 17,0 % y `bash` solo 0,8 % (su prompt corto
  es casi idéntico y en texto solo añade el catálogo inyectado de `bash`).
- `bug_tasks=0` en las 32 tareas de `tasks_v1.json` (no contienen palabras de
  bug); la rama bug se verificó con control sintético: `Bug workflow` aparece
  en `full`/`lazy` solo si la tarea es bug; `bash` nunca lo usa.
- Los rangos casi constantes por perfil reflejan que el texto de las tareas
  es corto; el ahorro fijo es la superficie de sistema+herramientas.

## Validación

- `cargo test --test token_prompt_battery` → **1 passed** (n=32, catálogo de
  cada perfil coincide con los esquemas nativos, todo nombre aparece en el
  extenso, nativo sin `Available tools:`/`TOOL USAGE GUIDE`, reglas de edición
  presentes, control bug/no-bug).
- `pytest tests/test_evaluate_prompt_tokens.py -q` → **6 passed** (suma
  nativo+esquemas, tarea, ahorro/ratio, error por campo faltante/duplicado,
  medias y Wilson, informe).
- `cargo test --lib native_system_prompt` →
  `native_system_prompt_is_compact_and_does_not_duplicate_tool_schemas` **ok**.
- `cargo clippy --all-targets -- -D warnings` OK; `cargo fmt --check` OK;
  `ruff check .` OK.

## Límites honestos (por qué #10 sube 80→83, no más)

- **Sin calidad**: no se ejecutó modelo para medir éxito/calidad de tarea con
  prompt compacto vs extenso (el lane GPU/eval está ocupado por el productor);
  el tablero pedía «tokens y calidad»: aquí se cumple la parte de tokens a
  n≥30, no la de calidad.
- Un solo tokenizer (Qwen2.5-0.5B-Instruct); otros modelos/familias pueden
  variar en conteo.
- Se cuentan superficies fijas (system + herramientas) + texto de tarea; no se
  incluye overhead de plantilla de chat, contexto de proyecto inyectado,
  historial ni respuestas de herramientas (el contexto de proyecto diluye aún
  más el % fijo).
- `tasks_v1.json` no tiene tareas bug (`bug_tasks=0`) y las tareas son cortas;
  la medición de calidad y de tareas largas queda pendiente.
- Conteo aditivo por componente (no tokenización de la concatenación exacta
  de la plantilla); un solo host; sin validación externa.

## Decisión

**#10 80→83 (+3)**: batería multi-tarea n=32×3 con tokenizer real y paridad
estructural; incremento conservador porque la calidad con modelo queda sin
medir. Siguiente: A/B pre-registrado de calidad (compacto full/lazy vs texto
extenso) en modelo local cuando el lane esté libre, incluyendo contexto de
proyecto y tareas bug/largas.

## Archivos

- `lai_rust/src/commands.rs` (`build_text_agent_prompt`, `PromptSurface`,
  `prompt_surface_for_measurement`)
- `lai_rust/examples/prompt_surfaces.rs`
- `lai_rust/tests/token_prompt_battery.rs`
- `scripts/evaluate_prompt_tokens.py`
- `tests/test_evaluate_prompt_tokens.py`
- `DOCS/PUNTAJES_PROGRAMACION_AUTONOMA.md` (#10 80→83 + historial)
- `DOCS/CAMBIOS_2026-12-18_REGLA26_MODELO_PEQUENO_INTELIGENTE.md` (Addendum 12)
- `DOCS/README.md` (índice)
