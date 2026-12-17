# Cambio 2026-12-16 — Estancamiento con identidad de fallo correcta y traza correlacionada

**Regla 10:** registro antes/después.
**Regla 17:** fuentes externas citadas.
**Regla 18:** pre-registro `DOCS/PREREGISTRO_ESTANCAMIENTO_2026-12-16.md`.
**Requisitos relacionados:** REQ-006, REQ-014, REQ-042, REQ-054.
**Estado:** implementado, testeado y medido con un modelo guionizado (n=30).

---

## 1. Problema

La campaña exploratoria (antes del pre-registro) encontró tres defectos en la
detección de estancamiento y una carencia de observabilidad:

1. `tool_batch_hash` hasheaba la tool call completa, incluido su `id`: el mismo
   parche repetido con un `id` nuevo nunca coincidía, así que
   `StopIdenticalPatch` no podía dispararse.
2. `FailureFingerprint::key` incluía `patch_hash` y `modified_files`. Cada
   parche creaba una clave nueva, por lo que `max_without_progress`/`StopBranch`
   no podía acumular el mismo fallo entre intentos.
3. La verificación posterior al cierre del modelo re-registraba como intento
   nuevo el mismo estado ya verificado tras la edición. Una rama que acababa de
   reducir fallos se detenía como «parche idéntico» (falso positivo observado:
   `converge` terminaba con estancamiento antes del arreglo).
4. `LlmCall` se registraba con `task_id = "unknown_task"` y `duration_ms = 0`;
   no había correlación task → LLM → tool ni atributos `gen_ai.*`.

## 2. Antes

- El detector podía detener una rama que convergía (fallo reproducido con un
  modelo guionizado: 3 → 2 tests fallidos y parada en el segundo estado).
- El mismo parche con distinto `id` no se reconocía.
- `StopBranch` no acumulaba parches distintos.
- La telemetría de LLM no permitía reconstruir una corrida por `task_id`.

## 3. Después

- `tool_batch_hash` hashea **nombre + argumentos**; el `id` de la tool call no
  forma parte del parche.
- `FailureFingerprint::key` identifica el **fallo** (tipo, mensaje normalizado,
  símbolos, ubicación, tests fallidos). El parche se compara aparte con la
  etiqueta `patch#hipótesis` en `observe`.
- Los intentos se cuentan tras cada edición; la re-verificación al cierre del
  modelo no registra un segundo intento del mismo estado.
- `LlmClient::with_task_id` propaga el `task_id` de la sesión a `LlmCall`;
  `record_llm_call` mide la duración real y adjunta atributos `gen_ai.*` en
  `data` sin cambiar el esquema del evento.

## 4. Investigación externa (Regla 17)

- OpenTelemetry, *Semantic Conventions for GenAI*:
  <https://opentelemetry.io/docs/specs/semconv/gen-ai/> y
  <https://github.com/open-telemetry/semantic-conventions-genai> — un trace por
  ejecución de agente, spans hijos para modelo y herramientas, atributos
  `gen_ai.*` (`request.model`, `usage.input_tokens`, `usage.output_tokens`).
- Konishi, H., *Agent Reliability Engineering Design Guide* (2026):
  <https://hidekazu-konishi.com/entry/agent_reliability_engineering_design_guide.html>
  — la detección de estancamiento exige un predicado de progreso explícito
  basado en el estado del mundo, no en lo que el agente declara.
- Cao, Y. et al., *Progress-Aware Distillation for Mitigating Stagnation in
  Small Language Model Agents*, arXiv:2610.19439
  (<https://arxiv.org/abs/2610.19439>) — motivación del progreso verificado.

lai no copia cifras externas: las fuentes justifican el diseño; la evidencia es
local.

## 5. Medición (pre-registrada)

`cargo test --test stagnation_battery -- --ignored` (modelo guionizado local,
proyecto pytest mínimo, `--max-iterations 10`):

| Escenario | Predicción | Resultado |
|---|---|---|
| `converge` (3 → 2 → 1 → 0 fallos) | 10/10 en verde, sin estancamiento | **10/10** en verde |
| `identical` (mismo parche dos veces) | 10/10 detenido | **10/10** detenido (guard de edición duplicada) |
| `different` (4 parches irrelevantes) | 0/10 paradas prematuras | **0/10** paradas prematuras |
| `different` + `LAI_AUTO_TEST_MAX_RUNS=8` (enmienda) | 10/10 StopBranch en el cuarto intento | **10/10** StopBranch sin paradas previas |
| `different` sin re-verificación redundante (enmienda 2, límite por defecto) | 10/10 StopBranch en el cuarto intento | **10/10** StopBranch, 0 paradas previas |

n = 30 + 10 corridas. Criterios de falsación en el pre-registro y su enmienda;
no se cumplió ninguno.

Traza: `cargo test --test stagnation_battery trace_correlates_task_id_and_gen_ai_attributes`
comprueba sobre `telemetry.jsonl` real que `TaskStart`, `LlmCall`, `ToolCall` y
`TaskEnd` comparten `task_id` (distinto de `unknown_task`) y que cada `LlmCall`
lleva `gen_ai.operation.name`, `gen_ai.request.model` y las claves de uso.

## 6. Archivos modificados

- `lai_rust/src/stagnation.rs`: clave del fallo sin parche ni archivos; tests.
- `lai_rust/src/commands.rs`: hash del parche sin `id`; intento solo tras
  edición; `task_id` en los clientes de `auto`, `code`, `chat` y `repair`.
- `lai_rust/src/llm.rs`: `task_id` + duración real + test del builder.
- `lai_rust/src/telemetry.rs`: `gen_ai_attributes` + test.
- `lai_rust/tests/stagnation_battery.rs`: batería e2e y test de traza.
- `Makefile`: objetivo `tests-estancamiento`.
- Documentación: este registro, pre-registro, tablero, `CHANGELOG.md`,
  `DOCS/README.md`, lecciones.

## 7. Verificación

| Fecha | Comando | Resultado |
|---|---|---|
| 2026-12-16 | `cargo test --lib stagnation::tests` | 12 passed |
| 2026-12-16 | `cargo test --lib stagnation_hash_tests` | 1 passed |
| 2026-12-16 | `cargo test --test stagnation_battery -- --ignored` | 30/30 según predicción |
| 2026-12-16 | `cargo test --test stagnation_battery stagnation_branch_after_four_distinct_patches -- --ignored` | StopBranch 10/10 con 4 parches distintos |
| 2026-12-16 | `cargo test --test stagnation_battery -- --ignored` (sin re-verificación redundante) | 2 tests OK; `different` 10/10 StopBranch en el cuarto intento con el límite por defecto |
| 2026-12-16 | `cargo test --test stagnation_battery trace_correlates_task_id_and_gen_ai_attributes` | passed |
| 2026-12-16 | `cargo fmt --check` | OK |
| 2026-12-16 | `cargo clippy --all-targets -- -D warnings` | OK |
| 2026-12-16 | `cargo test --quiet` | OK |
| 2026-12-16 | `python3 scripts/check_metarules.py` | OK (122 comprobaciones) |
| 2026-12-16 | `python3 scripts/check_autonomy_scores.py` | OK |

## 8. Límites

- El modelo es guionizado: mide decisiones del arnés, no calidad de un LLM real.
- `StopBranch` e2e exige `LAI_AUTO_TEST_MAX_RUNS=8`: con el valor por defecto
  (4) cada intento consume dos verificaciones y solo se observan dos intentos,
  así que la regla de cuatro parches casi nunca se alcanza en una sesión real.
  No se sube el límite por defecto porque aumentaría el coste de cada corrida.
- El guard de edición duplicada (`successful_mutations`) detiene el mismo
  parche antes que el detector; el resultado se reporta como «detenido», no
  atribuido al detector.
- Sigue sin exportación OTLP: los atributos `gen_ai.*` viven en el JSONL local.

## 9. Coste de reversión

Bajo: los cambios son locales (hash, clave, propagación de `task_id`). Revertir
la clave restaura el comportamiento anterior (paradas prematuras y `StopBranch`
inalcanzable); no hay migraciones ni datos.

## 10. Autoría y uso de IA

Assisted-by: DeepSeek V4.1 Flash 1214 Free (opencode)
Revisado-por: pendiente de revisión humana
---

## 11. Anexo 2026-12-16 — re-verificación sin cambios

**Problema:** la verificación al cierre del modelo se ejecutaba aunque no hubiera
ediciones ni tool calls desde la última suite. Gastaba una de las cuatro
verificaciones por sesión (`LAI_AUTO_TEST_MAX_RUNS`) y duplicaba el coste del
mismo estado; con el límite por defecto solo cabían dos intentos, así que
`StopBranch` (cuatro) era inalcanzable en una sesión real.

**Antes:** cada intento consumía dos ejecuciones de la suite (tras la edición y
tras el cierre); `StopBranch` requería subir el límite a 8.

**Después:** si `edits_made` y `tool_calls_made` no cambiaron desde la última
verificación, se reutiliza el fallo y no se relanza la suite. El contador de
tool calls cubre el perfil `bash` (`sed -i`), que no incrementa `edits_made`.
Con el límite por defecto de 4, cuatro intentos distintos caben y `StopBranch`
se dispara en el cuarto.

**Evidencia (pre-registro, enmienda 2, n=30):** `converge` 10/10 en verde,
`identical` 10/10 detenido, `different` 10/10 con `StopBranch` en el cuarto
intento y 0 paradas previas. La campaña específica de `StopBranch` (n=10)
sigue en 10/10.

**Límites:** un cambio externo al proceso (el usuario edita a mano) no se ve
hasta la verificación final; el detector no lo confunde con progreso, pero
tampoco lo detecta antes. No se sube `LAI_AUTO_TEST_MAX_RUNS`.

**Archivos:** `lai_rust/src/commands.rs` (fast path), `lai_rust/tests/stagnation_battery.rs`
(expectativa del cuarto intento), pre-registro (enmienda 2), este anexo.

**Coste de reversión:** bajo; quitar el fast path restaura dos ejecuciones por
intento y hace que `StopBranch` vuelva a requerir un límite mayor.
