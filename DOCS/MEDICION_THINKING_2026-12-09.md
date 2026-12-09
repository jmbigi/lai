# Medición — recorte de `thinking` (reasoning effort) — 2026-12-09

**Reglas aplicables:** Regla 14 (minimizar tokens sin degradar corrección),
Regla 11 (una variable por medición), Regla 17 (basado en evidencia), Regla 16
(solo mejoras medibles). **Estado:** implementado **opt-in**; el comportamiento
por defecto **no cambia**.

## Problema

Los modelos razonadores (`qwen3`, `qwen3.5`, `deepseek-r1`) generan un bloque
interno de *thinking* antes de responder o llamar a una herramienta. `lai` ya lo
oculta en pantalla (`strip_think_tags`), pero **el modelo lo sigue generando** y
se paga en tiempo y tokens por turno.

## Qué se probó (medido en este equipo)

`qwen3:8b` (Q4_K_M, 5.2 GB), Ollama 0.32.14, RTX 3070 Laptop (8 GB).

### Mecanismos para desactivar el thinking

| Mecanismo | Endpoint | ¿Funciona? | Evidencia |
|---|---|---|---|
| `think: false` | nativo `/api/chat` | **Sí** | thinking 0, 2 tokens, 0.25 s |
| `think: false` | `/v1/chat/completions` | No | thinking ~800, 194 tokens |
| `/no_think` (sufijo) | `/v1/chat/completions` | No | thinking ~1298 |
| `chat_template_kwargs.enable_thinking=false` | `/v1` | No | thinking 795 |
| **`reasoning_effort: "none"`** | **`/v1`** | **Sí** | thinking 0, 2 tokens, 0.29 s |

`lai` habla `/v1/chat/completions`, así que el único mecanismo efectivo ahí es
`reasoning_effort`. (El `chat_template_kwargs.enable_thinking=false` que `lai`
enviaba era un no-op en este Ollama.)

### Efecto a través de `lai` (modelo caliente, misma pregunta)

Prompt: `Responde solo con el numero: cuanto es 2+2`.

| Configuración | Respuesta | Tiempo (2 corridas) |
|---|---|---|
| thinking ON (por defecto) | `4` | 4.07 s · 3.47 s |
| `LAI_AUTO_THINK=0` | `4` | **0.89 s · 0.73 s** |

Misma corrección en esta tarea; ~4–5× menos tiempo.

`lai auto` con `LAI_AUTO_THINK=0` y `qwen3:8b` creó `hola.py` correcto y terminó
con `Aceptación … sintaxis validada` (exit 0).

## Implementación

- `ChatRequest` envía `reasoning_effort` **solo si** se configura
  (`skip_serializing_if = None`), por lo que el comportamiento por defecto no
  cambia.
- `LlmClient::new` resuelve el valor desde el entorno:
  - `LAI_REASONING_EFFORT=none|low|medium|high` (prioridad).
  - `LAI_AUTO_THINK=0|false|off|no` → `none`.
- Test determinista: `llm::tests::reasoning_effort_is_opt_in_and_maps_auto_think`.

## Límite honesto (Regla 18)

- La medición es sobre una tarea **trivial** y un prompt de chat. **No** se ha
  medido la calidad en tareas complejas con `reasoning_effort=none`; desactivar
  el razonamiento puede reducir la corrección en problemas que lo requieren.
- Por eso es **opt-in** y por defecto se mantiene el thinking. Antes de
  proponerlo como valor por defecto habría que medir la tasa de verificación
  (Regla 12: denominador, IC, n) en tareas reales con y sin recorte.
- `deepseek-r1` no expone un apagado limpio equivalente por `reasoning_effort`
  en todas las versiones; su `thinking` puede seguir apareciendo.

## Calidad medida después (n=6, PRELIMINAR)

Ver `DOCS/MEDICION_THINKING_CALIDAD_2026-12-09.md`. Resumen:

- **Calidad:** ON 6/6 y OFF 6/6 (IC95 % Wilson [61 %, 100 %] ambos). A `n=6` no
  se observa degradación.
- **Velocidad en `auto`:** OFF fue **más lento** (mediana 110.6 s vs 85.9 s).
- **Corrección:** la ganancia de 4–5× de este documento es **solo** de `chat`
  trivial; **no generaliza** al bucle de agente.
- **Decisión:** el recorte sigue **opt-in**; el comportamiento por defecto no
  cambia.
