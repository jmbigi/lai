# Cambio 2026-12-16 — Medición de tool calling y sonda honesta de `doctor`

**Regla 10:** registro antes/después.
**Regla 12:** estimación con denominador, n e IC de Wilson.
**Regla 17:** fuentes externas citadas.
**Regla 18:** pre-registro `DOCS/PREREGISTRO_TOOLCALL_2026-12-16.md`.
**Requisito:** REQ-051.
**Estado:** medido con un modelo local; sin extrapolación.

---

## 1. Problema

La categoría 5 del tablero pedía «medir precisión de tool calls n≥100 por modelo
y perfil». Además, `doctor --strict` daba por bueno un modelo con solo comprobar
que el endpoint aceptara el campo `tools`, y la petición de sonda pedía
explícitamente **no** usar herramientas. Con `qwen2.5-coder:7b` eso producía un
falso positivo: el endpoint aceptaba `tools` pero el modelo devolvía la llamada
como texto JSON, no como `tool_calls` nativas.

## 2. Medición (pre-registrada)

- Modelo: `qwen2.5-coder:7b` (Ollama 0.32.14, `127.0.0.1:11434`).
- 105 peticiones (21 herramientas del perfil `full` × 5), temperatura 0.
- Métrica primaria (enmienda 2): nombre de la primera tool call **efectiva** —
  nativa o parseada del texto con `parse_tool_calls_from_text` (el mismo camino
  que usa `auto`).

| Métrica | Resultado | IC 95 % (Wilson) |
|---|---|---|
| Tool calls **nativas** | 0/105 = **0,0 %** | [0,0 %; 3,5 %] |
| Selección **efectiva** (nativo + texto) | 100/105 = **95,2 %** | [89,3 %; 97,9 %] |
| Sin ninguna llamada parseable | 0/105 | — |
| **Argumentos válidos** contra el esquema elegido (enmienda 3) | 104/105 = **99,0 %** | [94,8 %; 99,8 %] |
| Argumentos válidos en llamadas correctas | 99/100 | — |

Fallos (5): `edit`→`replace_lines` en «Sustituye el valor 10 por 20 en
config.py»; `run_command`→`git_status` en «Corre git status»; y 3 casos de
`bash`→`run_command` (el modelo prefiere `run_command` cuando la petición dice
«shell»). Se reportan como confusión entre herramientas solapadas, no como
fallo del parser.

**Hallazgo:** Ollama devuelve el tool call en `message.content` como
`{"name": ..., "arguments": {...}}`; `message.tool_calls` llega vacío. La
predicción de la métrica efectiva (≥60 %) se cumple; la métrica nativa queda
refutada y se publica tal cual.

## 3. Cambio en `doctor --strict`

**Antes:** `chat_with_tools` + `Ok(_)` → «acepta tools». La sonda pedía «No uses
herramientas».

**Después:** la sonda pide llamar a `ping`; `classify_tool_probe` decide:
- `Native`: emite `tool_calls` → ✓.
- `Text`: solo texto parseable → advertencia (funciona con el fallback, medido
  95,2 %), pero se recomienda un modelo con tools nativas.
- `None`: no llama a `ping` → error y `--strict` sale con 1.

Además, `doctor` informa de la disponibilidad de `dafny`, `z3` y `tlc` para la
puerta formal (ausencia declarada, no asumida).

Verificado en vivo con `qwen2.5-coder:7b`: sale 0 con la advertencia de fallback
(antes decía «acepta tools» sin distinguir).

**Investigación externa (Regla 17):**
- OpenTelemetry GenAI semconv (no aplica aquí; se cita por trazabilidad).
- Documentación de Ollama para tool calling:
  <https://github.com/ollama/ollama/blob/main/docs/api.md> — el soporte de
  `tools` depende del modelo y la plantilla; aceptar el campo no garantiza
  emitir `tool_calls`.
- Pre-registro y enmiendas: `DOCS/PREREGISTRO_TOOLCALL_2026-12-16.md`.

## 4. Archivos

- `lai_rust/src/commands.rs`: `parse_tool_calls_from_text` público (mismo orden
  de parsers que `auto`); `auto` ahora usa ese helper para que producción y
  medición no diverjan.
- `lai_rust/src/init_wizard.rs`: sonda de `doctor` + `ToolProbe` + test.
- `lai_rust/tests/tool_call_accuracy.rs`: medición n=105 (ignorada, requiere
  Ollama).
- `Makefile`: objetivo `measure-toolcall`.
- Tablero, CHANGELOG, plan, pre-registro y este registro.

## 5. Verificación

| Fecha | Comando | Resultado |
|---|---|---|
| 2026-12-16 | `cargo test --test tool_call_accuracy -- --ignored --nocapture` | 100/105 efectivo; 99,0 % argumentos válidos |
| 2026-12-16 | `cargo test --lib init_wizard::tests::tool_probe` | passed |
| 2026-12-16 | `lai doctor --strict --model qwen2.5-coder:7b` | exit 0 + advertencia de fallback |
| 2026-12-16 | `cargo fmt --check` / `cargo clippy --all-targets -- -D warnings` | OK |
| 2026-12-16 | `python3 scripts/check_metarules.py` | OK (122) |

## 6. Límites

- Un modelo, un perfil y un endpoint; no se extrapola a otros.
- Mide selección de herramienta, no argumentos ni ejecución.
- Las peticiones las escribió el autor: puede haber sesgo hacia nombres de
  herramientas.
- No se probó con `tool_choice: required` (cambiaría la distribución).
- No hay campaña con tareas reales de `auto`; solo selección aislada.

## 7. Coste de reversión

Bajo: revertir `doctor` a la comprobación anterior y retirar el test de medición.
No hay datos ni migraciones.

## 8. Autoría y uso de IA

Assisted-by: DeepSeek V4.1 Flash 1214 Free (opencode)
Revisado-por: pendiente de revisión humana