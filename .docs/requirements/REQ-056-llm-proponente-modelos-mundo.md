---
id: REQ-056
titulo: LLM como proponente de modelos del mundo con refutación
estado: Implementado
prioridad: P1
version: "1.0"
fecha_creacion: 2026-12-23
responsable: Operador de lai
---

# REQ-056 — LLM como proponente de modelos del mundo con refutación

## Contexto

`DOCS/ROADMAP_GAMA_BAJA_2026-12-09.md` §11.2 y `DOCS/PENDIENTES_2026-12-09.md`
R12 definen este requisito como el bucle en el que un LLM **local** propone un
modelo generativo (A, B, C) y el núcleo de inferencia activa lo instancia como
POMDP, planifica con EFE/EIG y lo refuta con la evidencia observada antes de
reconsultar al LLM. La motivación metodológica está en el ADR
`DOCS/ADR-0015-active-inference-elara.md` y en las referencias primarias
Friston et al. (2025, arXiv:2512.21129 — antes atribuido a «Wen (2025)» por
error; corregido el 2027-01-01 tras verificar la fuente, Regla 24) y Chouhan
(2026, Zenodo, preprint).

Hoy `lai_rust/src/active_inference.rs` **sí** contiene el núcleo numérico
(matrices A/B/C/D, `vfe_step`, `efe_plan`, `information_gain`, `one_step_efe`,
`learn_parameters`), pero **no existía ningún llamador** que tome un modelo
propuesto por un LLM, lo valide y cierre el ciclo hipótesis→refutación. El
2027-01-01 se añadió ese llamador (`lai_rust/src/world_model.rs`,
subcomando `lai hypothesize`); ver `DOCS/CAMBIOS_2027-01-01_REQ056_BUCLE_PROPOSICION_REFUTACION.md`.

## Requisito

lai debe poder recibir un modelo generativo A/B/C propuesto por un LLM local,
validarlo (`GenerativeMatrices::validate`), instanciarlo como `ActiveInferenceEngine`,
planificar con `efe_plan`/`one_step_efe` y marcar el modelo como **refutado**
cuando la verificación observada contradiga la predicción, reconsultando al LLM
con la evidencia acumulada — todo sin dependencia cloud (Regla 0) y con el LLM
local como proponente, nunca como oráculo.

## Criterios de aceptación

- [x] Existe una ruta de código (no un test sintético) que:
      texto de tarea → LLM local → A/B/C propuestos → `GenerativeMatrices::new`
      → `ActiveInferenceEngine` → `efe_plan(1)` no vacío.
      *(2027-01-01: `world_model.rs::run_world_model_loop` + CLI
      `lai hypothesize`, feature `active-inference`.)*
- [x] Un modelo propuesto que no pase `GenerativeMatrices::validate` se rechaza
      con error explícito y **no** se registra como hipótesis aceptada
      (sin fallback silencioso, P1.19/P1.26).
      *(`Verdict::Rechazado` con el error de validación; test
      `fake_proposer_with_invalid_model_is_rechazado_never_aceptado`.)*
- [x] La refutación es medible: un modelo cuyas predicciones contradicen la
      evidencia observada (`vfe_step` sobre la observación real) queda marcado
      como refutado y dispara una reconsulta con la evidencia acumulada.
      *(Umbral pre-registrado `P(o_real) < 1/num_obs`; test
      `contradicted_model_is_refuted_and_reconsulted_with_evidence`.)*
- [x] Test que puede fallar: un proponente falso que devuelve matrices inválidas
      o un modelo que predice lo contrario de la observación debe producir
      veredicto `refutado`, no `aceptado`.
      *(Tests `fake_proposer_…` ⇒ `Rechazado` y `contradicted_…` /
      `persistent_contradiction_ends_refuted_not_aceptado` ⇒ `Refutado`;
      11 tests `world_model_tests` verdes 2027-01-01.)*
- [x] El LLM proponente usa exclusivamente un endpoint local (guardia
      `is_local_url` de `llm.rs`, Regla 4/Regla 0).
      *(`LocalProposer` sobre `LlmClient`; `cmd_hypothesize` ejecuta
      `check_endpoint()` antes de la primera llamada.)*
- [x] Se documenta explícitamente en la evidencia que el bucle **no** está
      integrado aún en `auto`/`plan execute`; sólo tras completarse podrá
      reclamarse integración (Regla 22/24).
      *(Declarado en `DOCS/CAMBIOS_2027-01-01_REQ056_BUCLE_PROPOSICION_REFUTACION.md`
      §5 y en las filas del roadmap; sigue pendiente la integración.)*

## Trazabilidad

- `lai_rust/src/active_inference.rs` — `ActiveInferenceEngine`,
  `vfe_step`, `efe_plan`, `learn_parameters`, `information_gain`,
  `one_step_efe`; `GenerativeMatrices::validate` (núcleo ya existente,
  `REQ-056` como consumidor).
- `lai_rust/src/llm.rs` — `is_local_url` / `LlmClient::check_endpoint`
  (Regla 4: proponente local obligatorio).
- `lai_rust/src/planner.rs` — punto de integración previsto para nodos
  `Required` (aún sin llamada desde aquí).
- `DOCS/ADR-0015-active-inference-elara.md` — decisión del núcleo VFE/EFE/EIG.
- `DOCS/ROADMAP_GAMA_BAJA_2026-12-09.md` §11.2, `DOCS/PENDIENTES_2026-12-09.md`
  R12 — definición de alcance.
- Referencias: Friston et al. (2025, arXiv:2512.21129; antes atribuido a
  «Wen (2025)» por error, corregido 2027-01-01); Chouhan (2026, Zenodo,
  preprint, no re-verificado).
- `lai_rust/src/world_model.rs` — bucle propuesta→validación→refutación→
  reconsulta (REQ-056); `lai hypothesize` en `main.rs`/`commands.rs`.

## Evidencia

| Fecha | Comando | Resultado |
|---|---|---|
| 2026-12-23 | Lectura de `lai_rust/src/active_inference.rs` (`vfe_step`, `efe_plan`, `learn_parameters`, `information_gain`, `one_step_efe`) | Núcleo numérico presente; sin llamador que reciba un modelo propuesto por LLM. |
| 2027-01-01 | `cargo test --features active-inference world_model` | 11 passed (inválido ⇒ `Rechazado` jamás aceptado; contradicción ⇒ `Refutado` + reconsulta con evidencia). |
| 2027-01-01 | `cargo test --lib` (default) | 916 passed, 0 failed, 12 ignored. |
| 2027-01-01 | `lai.exe hypothesize "tarea de prueba"` (feature, servidor local caído) | `Bucle REQ-056 falló: error sending request for url (http://127.0.0.1:11434/v1/chat/completions)` — ruta real: `check_endpoint` (loopback, Regla 4) → llamada LLM intentada → fallo sin pánico. |

## Notas

- **Depende** del núcleo (`REQ-054` en el roadmap original; ver la colisión de
  IDs documentada en `DOCS/CAMBIOS_2026-12-23_REQ_EIG_TRAZABILIDAD.md`).
- **Estado honesto:** bucle de propuesta/refutación con LLM local
  **implementado** como `lai hypothesize` (`world_model.rs`); **falta** la
  integración en `planner.rs`/`auto`/`plan execute` (no reclamada, Regla 22/24).
- Regla 18: el criterio de falsación (modelo refutado → reconsulta) quedó
  pre-registrado en `DOCS/CAMBIOS_2027-01-01_REQ056_BUCLE_PROPOSICION_REFUTACION.md`
  antes de cualquier medición de efecto agéntico (aún sin medición).
- El candidato LLM proponente debe ser un modelo local ≤3B cuando sea posible
  (Regla 19/Regla 26); un modelo local mayor es escalado explícito y medido.
