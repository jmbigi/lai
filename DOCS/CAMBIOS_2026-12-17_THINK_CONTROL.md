# Cambio 2026-12-17 — Control de `think` en el cliente nativo

**Reglas:** 10, 17 y 22.
**Origen:** medición de tool calling con `qwen3:8b`.
**Estado:** implementado y probado.

---

## 1. Problema

`qwen3:8b` activa razonamiento (thinking) y consume el presupuesto de tokens
antes de emitir la tool call. Con `max_tokens=256` la medición daba 68/105
`NO-CALL`; con 2048 la corrida agotó **3600 s** sin terminar. El cliente nativo
no permitía desactivar el thinking.

## 2. Antes → después (fechado 2026-12-17)

| Estado | Comportamiento |
|---|---|
| Antes | No se enviaba `think`; el thinking competía con la llamada |
| Después | `LAI_OLLAMA_THINK=0` envía `think: false` en la petición nativa; `1` lo activa; sin variable no se envía (comportamiento anterior) |

Verificado con `curl`: `think:false` + 1024 tokens emite `tool_calls` nativas en
~3,6 s.

## 3. Investigación aplicada (Regla 17)

- Documentación de Ollama: parámetro `think` para modelos con razonamiento.
- Qwen3: el modo thinking es opcional; sin desactivarlo, el presupuesto de
  salida se consume en razonamiento y la llamada a herramienta puede truncarse.

## 4. Funcionalidad

- `lai_rust/src/llm.rs`: campo `think: Option<bool>` en `NativeChatRequest`,
  `resolve_think`/`parse_think`, y `think: self.think` en los tres payloads
  nativos.
- Test `think_is_opt_in_and_parsed` (0/false/off, 1/true, valor inválido).
- `AGENTS.md`: variable documentada.

## 5. Evidencia

| Comando | Resultado |
|---|---|
| `curl` con `think:false` (1024 tokens) | `tool_calls` nativas en ~3,6 s |
| `cargo test --lib llm::tests::think_is_opt_in` | passed |
| `cargo clippy --all-targets -- -D warnings` | OK |

## 6. Límites

- `think` lo entiende Ollama; llama.cpp ignora el campo (no se envía salvo que
  se configure la variable).
- No cambia el comportamiento por defecto.
- No mide calidad con/sin thinking; solo viabiliza la medición de tool calling.

## 7. Coste de reversión

Bajo: quitar el campo y la variable restaura el payload anterior.

## 8. Autoría y uso de IA

Assisted-by: DeepSeek V4.1 Flash 1214 Free (opencode)
Revisado-por: pendiente de revisión humana