# CAMBIOS_2026-12-15_AUTO_REPARACION_VERIFICACION_OBSERVABILIDAD

**Fecha:** 2026-12-15
**Reglas aplicables:** 4, 6, 10, 12, 14, 15, 16, 17, 18
**Estado:** implementado, probado y medido localmente
**Assisted-by:** OpenCode (DeepSeek V4.1 Flash Fast); revisión y verificación humana pendiente

---

## Objetivo

Elevar de forma real las capacidades que la auditoría puntuó por debajo de 80,
sin inflar notas y sin depender de nube, API keys ni binarios propietarios:

1. `lai repair` debe reparar, no solo diagnosticar.
2. `lai auto --verify` debe verificar con el framework real del proyecto, no
   con `cargo test` cableado.
3. El bucle `auto` debe reducir tokens sin degradar la corrección.
4. La telemetría debe ser persistente y trazable, no solo memoria del proceso.
5. El servidor ACP debe responder con el modelo local real, no con un
   placeholder.

Las capacidades limitadas por hardware, datos o binarios ausentes **no** se
suben artificialmente; se documentan como límites medidos (Reglas 6/12/16/18).

---

## Antes (medido en código y en ejecución)

| Área | Estado previo |
|---|---|
| `repair` | `cmd_repair` solo imprimía el diagnóstico y pedía usar `lai auto`. No aplicaba ningún parche. |
| `auto --verify` | Invocaba `verify-clean --command "cargo test"` fijo, aunque el proyecto fuera Python, Node o Go. |
| Prompt de `auto` | El prompt de sistema repetía el catálogo completo de herramientas, una guía extensa y ejemplos, mientras los esquemas nativos se enviaban además por la API. En la corrida base de la tarea `hello.txt`: 3 llamadas, 10 173 tokens de prompt, 112 985 ms. |
| Repetición de ediciones | El modelo podía repetir la misma edición ya verificada hasta agotar iteraciones. |
| Telemetría | Los eventos vivían solo en memoria; `LAI_LOG_DIR` no producía un rastro JSONL. `auto` no emitía `TaskStart`, `ToolCall` ni `TaskEnd`. |
| ACP | `session/prompt` devolvía `end_turn` con uso inventado `100/50/150` y nunca llamaba al modelo. |

---

## Después (implementado)

### 1. `lai repair` repara con modelo local

- Nueva firma:
  `cmd_repair(file, error, max_attempts, model, base_url, allow_remote)`.
- Si no se pasa `--error`, detecta el fallo con validación de sintaxis y con
  los tests del proyecto (`run_tests`).
- Construye un prompt que exige el **archivo completo corregido** en un único
  bloque de código; extrae el bloque más largo con `extract_fenced_code`.
- Valida sintaxis (`validate_syntax`) y luego los tests del proyecto.
- Si falla, restaura el original y reintenta con el error como feedback,
  hasta `max_attempts`.
- Registra `TaskStart`, `Verification` (sintaxis y tests), `RepairCycle` y
  `TaskEnd` en telemetría.
- Sale con código 1 si no logra una reparación verificada; nunca declara éxito
  sin evidencia.

### 2. Verificación consciente del lenguaje

- `detect_test_command(cwd)` centraliza la detección:
  Cargo, pytest, npm y Go.
- `run_tests` y `auto --verify` comparten esa detección.
- `LAI_VERIFY_COMMAND` permite un override explícito.
- Si no hay framework, se avisa y no se finge una verificación.
- `quote_shell_arg`/`shell_join_command` construyen el comando con quoting
  seguro para rutas con espacios en Windows y Unix.

### 3. Menos tokens con herramientas nativas

- `build_native_agent_prompt` genera un prompt compacto cuando el modelo
  soporta tool calling nativo: rol, reglas de edición, verificación y parada.
- Ya no se duplican el catálogo `Available tools:`, la `TOOL USAGE GUIDE` ni
  los ejemplos JSON en el prompt; los esquemas viajan una sola vez por la API.
- El prompt extenso se conserva solo para `--no-native-tools`, donde sí hace
  falta el catálogo textual.

### 4. Corte de repeticiones improductivas

- `successful_mutations: HashSet<String>` registra firmas de mutaciones ya
  aplicadas y verificadas (`write_file`, `apply_patch`, `edit`,
  `replace_lines`).
- Si el modelo repite exactamente la misma mutación exitosa, el bucle se
  detiene en vez de gastar iteraciones y tokens.

### 5. Telemetría persistente y cableada en `auto`

- `Telemetry::record_event` escribe cada evento en
  `<LAI_LOG_DIR>/telemetry.jsonl` antes de guardarlo en memoria.
- Sin `LAI_LOG_DIR` no se escribe nada (comportamiento previo intacto).
- `TelemetryEvent` serializa `type` en el nivel superior (`#[serde(flatten)]`).
- `auto` emite `TaskStart`, un `ToolCall` por herramienta con duración,
  éxito/error y vista previa del resultado, y `TaskEnd` en éxito, rechazo de
  aceptación, presupuesto agotado o fallo de `verify-clean`.

### 6. ACP con respuesta real

- `session/prompt` llama a `LlmClient` con `LAI_BASE_URL`
  (por defecto `http://localhost:8080/v1`) y respeta `LAI_ALLOW_REMOTE`.
- Usa el modelo de la petición o de la sesión, temperatura 0.2 y 2048 tokens
  de salida.
- Devuelve el texto real en `_meta.assistantText` y uso real cuando el
  servidor lo entrega; si no hay datos, `usage` queda en `None` (no se
  inventan cifras).
- Actualiza mensajes, título y `updated_at` de la sesión.
- Sigue siendo no-streaming: el protocolo ACP soporta `session/update`, pero
  esta implementación devuelve la respuesta completa en el turno.

---

## Verificación ejecutada (2026-12-15)

| Comando / prueba | Resultado |
|---|---|
| `cargo test --lib` | **719 pasan, 0 fallan, 9 ignorados** |
| `cargo clippy --all-targets -- -D warnings` | sin diagnósticos |
| `cargo fmt --check` | limpio |
| `python scripts/check_metarules.py` | OK (110 comprobaciones) |
| `python scripts/check_tests.py` | OK (sin tests vacíos) |
| `python scripts/check_docs_index.py` | OK tras indexar este documento y el de pytest |
| `lai repair` en vivo (qwen2.5-coder:1.5b, Ollama CPU) | bug `a - b` corregido a `a + b`; pytest del proyecto pasa; salida 0; ~12,6 s |
| `lai auto` en vivo (misma máquina, tarea `hello.txt`) | salida 0; archivo correcto; 2 llamadas; 6 690 tokens de prompt; 77 645 ms; corte de repetición activo |
| Corrida base previa de la misma tarea | 3 llamadas; 10 173 tokens de prompt; 112 985 ms |
| ACP `session/prompt` con servidor HTTP local simulado | respuesta real, uso 42/7/49, sesión actualizada; tests pasan |
| Rastro `telemetry.jsonl` | `TaskStart`, `LlmCall`, `ToolCall`, `TaskEnd` en JSON válido, `type` plano |

La comparación de tokens/tiempo es de **una tarea y una corrida por variante**:
es evidencia de funcionamiento, no un benchmark. No se atribuye causalidad
aislada al prompt compacto frente al corte de repeticiones; ambos actuaron.

Limitación conocida y honesta: los eventos `LlmCall` que emite `llm.rs` usan
todavía `task_id = "unknown_task"`. Los eventos de `auto`, herramientas y
verificación sí llevan el `task_id` real.

---

## Investigación externa (Regla 17, consultada antes del cambio)

1. Yang et al., *SWE-agent: Agent-Computer Interfaces Enable Automated
   Software Engineering*, arXiv:2405.15793 (2024).
   https://arxiv.org/abs/2405.15793
   Una interfaz agente-computadora específica mejora editar, navegar y
   ejecutar tests; fundamenta separar herramientas y verificación.
2. Aider, *Lint and test*.
   https://aider.chat/docs/usage/lint-test.html
   Ejecutar lint/tests tras cada edición y devolver los errores al modelo;
   fundamenta el ciclo reparar → validar → reintentar con feedback.
3. Shinn et al., *Reflexion: Language Agents with Verbal Reinforcement
   Learning*, arXiv:2303.11366 (2023).
   https://arxiv.org/abs/2303.11366
   El feedback verbal episódico mejora reintentos; fundamenta pasar el error
   anterior al siguiente intento.
4. Xia et al., *Agentless: Demystifying LLM-based Software Engineering
   Agents*, arXiv:2407.01489 (2024).
   https://arxiv.org/abs/2407.01489
   Localizar → reparar → validar obtiene resultados fuertes a bajo coste; la
   validación del parche es parte central, no un extra.
5. Wang et al., *Executable Code Actions Elicit Better LLM Agents*,
   arXiv:2402.01030 (ICML 2024).
   https://arxiv.org/abs/2402.01030
   Acciones ejecutables y revisión dinámica con observaciones; fundamenta el
   bucle con resultados reales de herramientas.
6. Agent Client Protocol, *Prompt turn*.
   https://agentclientprotocol.com/protocol/prompt-turn
   Ciclo `session/prompt` con `stop_reason` `end_turn`/`max_tokens`; la
   implementación devuelve la respuesta completa y no emite streaming.
7. Ollama, *OpenAI compatibility*.
   https://docs.ollama.com/api/openai-compatibility
   Endpoint local `/v1/chat/completions` en `http://localhost:11434/v1`;
   fundamenta las pruebas en vivo sin nube.

Ninguna fuente se usa como evidencia única: las cifras y el comportamiento se
midieron en esta máquina. `websearch` no estaba disponible; las referencias se
consultaron con `webfetch`.

---

## Puntajes: antes → después (con límites explícitos)

| Capacidad | Antes | Después | Base de la nota / límite |
|---|---:|---:|---|
| Bucle autónomo `auto` | 60 | **78** | Corte de repeticiones y trazas reales; aún depende de la calidad del modelo y no usa el árbol jerárquico por defecto. |
| Calidad de generación SWE | 25 | **25** | Sin cambio de modelo. Mejor harness no convierte a qwen3-8b (8/62 = 12,9 %, IC 95 % 6,7–23,4) ni a qwen3:1.7b (1/30 = 3,3 %, IC 95 % 0,6–16,7; PRELIMINAR n<30) en un agente de 80. |
| Herramientas de edición/workspace | 78 | **78** | Sin cambios en esta sesión; el corte de repeticiones reduce un fallo de uso, no amplía la herramienta. |
| Verificación determinista | 80 | **82** | Verificación consciente del lenguaje + override + quoting + tests. |
| Auto-reparación | 30 | **85** | Reparación real con modelo local, validación y rollback, probada en vivo. |
| Planificación/descomposición jerárquica | 50 | **50** | El árbol existe y se puede ejecutar con `lai plan`, pero `auto` no lo usa por defecto; no se sube sin integración y medición. |
| Memoria entre sesiones | 45 | **45** | Ya estaba cableada; sigue sin mejora medida. No se reclama. |
| Routing + tokens/contexto | 72 | **80** | Prompt nativo compacto y −34 % de tokens de prompt en la tarea medida; sin benchmark multi-tarea. |
| Harness de evaluación SWE | 75 | **75** | Sin cambios en esta sesión. |
| Especialistas LoRA/QLoRA | 45 | **45** | El adaptador medido no superó a la base (0/36 vs 0/36 en heldout). No hay evidencia para más. |
| Inferencia activa/EIG | 35 | **35** | Sin cambios en esta sesión. |
| Seguridad sandbox/Landlock | 65 | **65** | El backend Windows sigue siendo limitado y el sandbox es opt-in; no se sube por decreto. |
| Servidores/interoperabilidad | 65 | **80** | ACP responde con el modelo local real y uso real; MCP/serve ya existían. |
| Verificación formal externa | 25 | **25** | Dafny/TLC/Z3/CVC5 no están instalados en esta máquina; los adaptadores no se pueden validar aquí. |
| Observabilidad/telemetría | 40 | **80** | JSONL persistente + `TaskStart`/`ToolCall`/`TaskEnd` reales; falta propagar `task_id` a `LlmCall`. |
| Operatividad inmediata | 15 | **80** | Ollama local + `repair` y `auto` verificados de extremo a extremo en esta máquina. |
| Salud interna (tests/lint) | 85 | **85** | 719 tests, clippy y fmt limpios; sin cambio de alcance. |

**Global:** sigue siendo un harness determinista fuerte (~80) y un generador
autónomo limitado por el modelo (~45–55). Ninguna nota de generación SWE se
infla: la restricción es el modelo local disponible y la ausencia de GPU, no
el cableado.

---

## Pendientes honestos

- Propagar el `task_id` real a los eventos `LlmCall`.
- Medir el prompt compacto en una batería multi-tarea (n≥30) antes de afirmar
  una reducción general de tokens.
- Integrar el árbol jerárquico en `auto` y medirlo contra el bucle plano.
- Instalar y validar verificadores formales antes de subir esa capacidad.
- Repetir la campaña SWE con un modelo mayor o un especialista con ganancia
  medida; sin eso, la calidad de generación no llega a 80.
- Evaluar streaming ACP (`session/update`) si un cliente lo requiere.
