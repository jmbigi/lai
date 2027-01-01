# Cambio 2027-01-01 — REQ-056: bucle LLM proponente → validación → refutación → reconsulta (Regla 10)

## 1. Problema / antes

- `.docs/requirements/REQ-056-llm-proponente-modelos-mundo.md` estaba en
  **Borrador** (v0.1): no existía ninguna ruta de código que tomara un modelo
  generativo propuesto por un LLM local, lo validara y cerrara el ciclo
  hipótesis→refutación. El núcleo (`active_inference.rs`) existía pero sin
  llamador (estado honesto registrado en la fila de evidencia 2026-12-23).
- La atribución de la referencia primaria era **errónea**: el REQ y el
  header de `active_inference.rs` atribuían arXiv:2512.21129 a «Wen (2025)».
  La verificación de la fuente (Regla 17/24) demostró que es
  **Friston, Da Costa, Tschantz, Heins, Buckley, Verbelen & Parr (2025),
  «Active inference and artificial reasoning»** (ver §3). Corregido en ambos
  sitios el 2027-01-01.
- El roadmap (Tema 9) declaraba «Falta: REQ-056 en el loop real».

## 2. Después

Ruta de código real (no test sintético), CLI `lai hypothesize`:

1. **`lai_rust/src/world_model.rs`** (nuevo, módulo entero bajo
   `#[cfg(feature = "active-inference")]`):
   - `trait ProposalSource` (proponente intercambiable) + `LocalProposer`
     que usa `LlmClient` (endpoint local, Regla 4) + `FakeProposer` en tests.
   - `run_world_model_loop(proposer, tarea, observacion, max_rounds)`: por
     ronda → prompt con la evidencia acumulada → LLM local →
     `parse_proposed_model` → `GenerativeMatrices::new/validate` →
     `ActiveInferenceEngine::new` → `efe_plan(1)` no vacío →
     `evaluate_verdict` → si `Refutado`, la evidencia se acumula en el
     prompt de la siguiente ronda (reconsulta) hasta aceptar o agotar
     `max_rounds`.
   - Umbral de refutación pre-registrado (Regla 18): el modelo se declara
     **refutado** si la probabilidad predicha de la observación real es
     peor que el azar uniforme (`P(o_real) < 1/num_obs`), medido **antes**
     de ejecutar `vfe_step` sobre la observación (la VFE se registra como
     veredicto, no como evidencia circular).
   - Matrices inválidas ⇒ `Verdict::Rechazado` con error explícito;
     **nunca** se registra como aceptada (P1.19/P1.26).
2. **`lai_rust/src/active_inference.rs`**: `GenerativeMatrices::new` y
   `GenerativeMatrices::validate` (dominio: dimensiones coherentes, valores
   finitos y no negativos, columnas de `A` con masa observable > 0,
   `sum(d) > 0`). Corregida la atribución arXiv:2512.21129 (Wen →
   Friston et al. 2025).
3. **`lai_rust/src/main.rs` + `commands.rs`**: subcomando
   `lai hypothesize <TAREA> [--observe N] [--max-rounds 3]` con
   `check_endpoint()` (Regla 4) antes de la primera llamada; imprime EFE por
   acción, veredicto y evidencia acumulada. Sin feature `active-inference`
   el subcomando no existe (documentado, no un fallback silencioso).
4. `Makefile`: `active-inference-check` ejecuta ahora también
   `cargo test --features active-inference world_model`.

## 3. Investigación externa (Reglas 17/25)

| Fuente | Región | Tipo | Uso |
|---|---|---|---|
| Friston, Da Costa, Tschantz, Heins, Buckley, Verbelen & Parr (2025), «Active inference and artificial reasoning», arXiv:2512.21129 | Reino Unido / EE. UU. / Bélgica | preprint (arXiv), **verificado 2027-01-01** | Fuente primaria del bucle propuesta→refutación con modelos generativos e information gain; **corrige la atribución errónea «Wen (2025)»** del REQ y del header de código |
| «Falsifiable world models through active visual experimentation» (OpenReview) | internacional | revisión por pares (OpenReview) | Hipótesis falsables y experimentación activa |
| Wu et al., DiscoverPhysics, arXiv:2605.26087 | China | preprint | Modelos del mundo falsables con evidencia experimental (Regla 25) |
| Chouhan (2026, Zenodo, preprint) | declarado en REQ-056 | preprint | Citado en el REQ como referencia original; **no re-verificado en este cambio** (se declara) |

Declaración de límite: las cifras de reparabilidad AUROC 0,53–0,57 citadas
en REQ-051 son de terceros (Karim & Jamshidi 2026; Wang et al. 2026,
arXiv:2609.07786), no son resultados de lai.

## 4. Evidencia local (comandos y salidas reales, 2027-01-01)

| Comando | Resultado |
|---|---|
| `cargo test --features active-inference world_model` | 11 passed |
| `cargo test --features active-inference active_inference` | 11 passed (incluye la reducción de `information_gain_with_action_likelihood` a `information_gain` con A compartida) |
| `cargo test --lib` (default) | **916 passed, 0 failed, 12 ignored** (20.16 s) |
| `cargo fmt --check` / `cargo clippy --lib -- -D warnings` / `cargo clippy --features active-inference --lib -- -D warnings` | exit 0 / No issues / No issues |
| `cargo run --features active-inference --bin lai -- hypothesize --help` | Ayuda correcta (`--observe`, `--max-rounds`, default 3) |
| `lai hypothesize "tarea de prueba"` (bin default) | `unrecognized subcommand 'hypothesize'` exit 2 — sin la feature no existe (sin fallback silencioso) |
| `.\target\debug\lai.exe hypothesize "tarea de prueba"` (con feature, servidor local caído) | `Bucle REQ-056 falló: error sending request for url (http://127.0.0.1:11434/v1/chat/completions)` exit 0 — **ruta real**: `check_endpoint` acepta loopback, la llamada LLM se intenta de verdad y el fallo se maneja sin pánico |

Tests falsables destacados (pueden fallar si se ignora la lógica):

- `fake_proposer_with_invalid_model_is_rechazado_never_aceptado`: un
  proponente falso que devuelve matrices sin la clave `c` ⇒ `Rechazado` con
  error explícito, **jamás** `Aceptado`.
- `contradicted_model_is_refuted_and_reconsulted_with_evidence`: un modelo
  que predice lo contrario de la observación ⇒ ronda 1 `Refutado`, ronda 2
  acepta; el prompt de la ronda 2 contiene «EVIDENCIA OBSERVADA» y la
  predicción contradicha (si se ignorara el orden evidencia→reconsulta, el
  test falla).
- `persistent_contradiction_ends_refuted_not_aceptado`: con contradicción
  persistente y `max_rounds=2` el veredicto final es `Refutado`, nunca
  `Aceptado`.
- `validate_rejects_bad_domain` / `parse_rejects_invalid_dimensions`:
  dominio inválido ⇒ error explícito.

## 5. Límites honestos (Reglas 22/24)

- El bucle **NO** está integrado aún en `auto`/`plan execute`; es un
  subcomando independiente (`lai hypothesize`). La integración en
  `planner.rs`/`hierarchy.rs` sigue pendiente y no se reclama.
- **Sin medición de tokens** (Regla 14): no se afirma ahorro ni impacto de
  contexto; no hay corrida con LLM local real porque no hay servidor
  local disponible en este host (evidencia = ruta de código + tests +
  smoke de fallo de conexión).
- El umbral `P < 1/num_obs` está pre-registrado en este documento y en el
  código; no se afirma mejora de calidad sin medición pareada (Reglas 12/18).
- El proponente es un LLM local (Regla 4/0); jamás un oráculo: su salida
  pasa por `GenerativeMatrices::validate` + `efe_plan` deterministas antes
  de aceptarse.
- Requiere `--features active-inference`; el bin por defecto no incluye el
  subcomando (compilación sin la dependencia `elara-active-inference`).

## 6. Verificación anti-regresión (Regla 38)

- `world_model_tests` (11) y `active_inference` (11) quedan en
  `make active-inference-check` (Makefile), que es la verificación
  permanente de este cambio: si se reintroduce un fallback silencioso de
  matrices inválidas o se ignora la evidencia en la reconsulta, los tests
  fallan.
