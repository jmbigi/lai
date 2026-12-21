# Plan de mejora 2026-12-21 (continuación) — huecos reales del plan maestro

**Regla 10:** registro antes/después.
**Regla 16:** cada cambio con propósito medible.
**Regla 21:** no se sube nota sin evidencia nueva ≤7 días.
**Estado:** parcialmente ejecutado; lo pendiente está marcado.

Partiendo del `DOCS/PUNTAJES_PROGRAMACION_AUTONOMA.md` y del
`DOCS/PLAN_MAESTRO_ESTADO.md`, se revisaron los huecos declarados y se
seleccionaron los que eran **accionables hoy** (código o medición local), no los
bloqueados por GPU/entrenamiento.

---

## Ejecutado

### 1. Fallback silencioso residual en streaming (P1.19) — cat. 5

**Antes:** las dos rutas de streaming fijaban `grammar/json_schema/
response_format: None` y devolvían texto libre aunque el usuario hubiera pedido
un esquema. Ignorar la opción es un fallback silencioso.

**Después:** `LlmClient::check_streaming_supports_structured` falla con mensaje
accionable; `cmd_auto` lo detecta antes del bucle (exit 2).

Evidencia:
```
cargo test --test streaming_no_structured_output   -> 6 passed
lai auto "di hola" --streaming --json-schema '...' -> exit 2
```

### 2. Arnés H9: log íntegro y clasificación de errores — cat. 4/9/14

**Antes:** `stdout_tail: out[-1400:]` y **ningún** campo de errores. No se podía
distinguir `edit_not_found` de `✗ Error`, ni reconstruir la trayectoria. Contar
sobre el tail medía el artefacto de captura.

**Después:**
- `lai_full.log` por caso (stdout+stderr completos).
- `classify_tool_errors()` sobre el log íntegro: `edit_not_found`,
  `repeat_identical`, `tool_not_found`, `execution_error`, `parse_error`,
  `timeout`; cuenta **líneas**, no ocurrencias.
- Campos nuevos en el JSONL: `full_log_path`, `tool_errors`,
  `tool_errors_total`, `log_lines`, `log_chars`.

Evidencia: `pytest tests/test_edit_multifile_campaign.py` → 5 passed (2 nuevos).

### 3. Reducción de duplicación

La validación temprana de `cmd_auto` se mantiene (da el mensaje antes de gastar
presupuesto) y ahora cubre también `--streaming`, coherente con la barrera del
cliente.

---

## En curso

### 4. Tool calling nativo n=105 con `qwen3:8b` — cat. 5

La nota 5 dice «repetir con un modelo que emita `tool_calls` nativas». Ese
modelo ya está identificado y medido (§`MEDICION_TOOLCALL_ATRIBUCION`): emite
`tool_calls` en ambos endpoints. El test `tool_call_accuracy` es configurable
por `LAI_TOOLCALL_MODEL`; la corrida está lanzada. **Resultado pendiente: no se
declara hasta tener el número con su IC.**

---

## No ejecutado, y por qué

| Hueco | Por qué no hoy |
|---|---|
| Campaña SWE n≥30 (cat. 14) | Bloqueada por capacidad de generación; 0/5 en 0,5B/3B/7B. Requiere pre-registro nuevo |
| Campaña bucle real n≥30 (cat. 4) | ~horas de GPU; el arnés ya está instrumentado (punto 2) |
| Compuerta de routing por defecto (cat. 12) | Requiere auditoría previa; cambiar el default sin ella viola Regla 16 |
| Verificadores formales Crown/Marabou/ERAN (cat. 18) | Instalación externa; el fail-closed ya está medido |
| Matriz Windows/macOS (cat. 17) | No hay esos hosts |
| Localizador línea/hunk (cat. 1) | H3 falló en holdout; requiere idea nueva pre-registrada |

---

## Estado del tablero

Ninguna nota se modifica en este documento: 13 sigue 60 y 14 sigue 45. La subida
de cualquier categoría exige medición nueva con su IC y el criterio congelado.

**Assisted-by:** DeepSeek V4.1 Flash Fast (refuseless)
