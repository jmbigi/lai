# Cambio 2027-01-01 — REQ-058: router de reparación por EIG en el bucle real

- **Reglas**: 10 (antes/después), 14 (tokens), 15 (tests falsables), 17
  (investigación externa obligatoria), 20 (inferencia activa), 22 (evidencia
  antes que afirmación), 25 (diversidad geográfica de fuentes), 38 (verificación
  permanente).
- **Requisito**: `.docs/requirements/REQ-058-router-reparacion-eig.md`.
- **Alcance**: ordenar las sondas diagnósticas del bucle `lai repair` por
  ganancia de información esperada (EIG) y ejecutar la de mayor EIG **antes**
  de gastar tokens en el modelo, con recalibración de `B` ligada al adaptador
  activo.

## Antes / Después

| Aspecto | Antes | Después |
|---|---|---|
| Orden de sondas en `cmd_repair` | Orden fijo `syntax → tests` (hardcodeado en `commands.rs`), independiente del error | Orden decidido por EIG: `plan_repair_diagnostic_probes` → `rank_diagnostic_actions` con verosimilitud por acción; se imprime `Diagnóstico EIG (REQ-058): syntax=…, tests=… → primero: …` |
| Modelo diagnóstico | No existía | `repair_diagnostic_model`: causas `{SyntaxError, LogicError}`, observaciones `{pass, syntax_error, test_failure}`, sondas con `A[a]` propia y `B` identidad; creencias previas del texto del error (`prior_beliefs_from_hint`, determinista, empate ⇒ `[0.5,0.5]`) |
| `--error` dado | Se usaba tal cual, sin evidencia previa | Se ejecuta igualmente la sonda de mayor EIG antes del primer prompt LLM; su evidencia distinta se adjunta trazada (`[Sonda EIG …]`); evidencia idéntica no se duplica |
| EIG por acción | Solo `information_gain` con `A` compartida (imposible distinguir dos sondas) | `information_gain_with_action_likelihood`: misma fórmula `I(S;O|a)` con `A[a]` propia; con `A` compartida **coincide exactamente** con `information_gain` (test unitario) |
| Recalibración por adaptador | Inexistente | `recalibrate_after_adapter` (feature `active-inference`): `learn_parameters` sobre `B`, persistido en JSON con `adapter_id` + `adapter_sha256`; cambio de adaptador ⇒ `invalidated = true` y evidencia no heredada (coherente con REQ-048/REQ-051) |

## Investigación externa (Reglas 17/25)

Selección de tests/diagnóstico activo por ganancia de información — fuentes
primarias con diversidad geográfica (autoría/afiliación declaradas):

| Región | Fuente | Tipo |
|---|---|---|
| EE. UU. | Zheng & Rish, *Test Selection in Active Diagnosis via Entropy Approximation*, arXiv:1207.1418 (UC Berkeley / IBM T.J. Watson) | preprint |
| EE. UU./India | Pattipati & Alexandridis, *Application of Heuristic Search and Information Theory to Sequential Fault Diagnosis*, IEEE Trans. SMC 20(4), 1990 | revisado |
| Países Bajos | Feldman, Provan, van Gemund, *A Model-Based Active Testing Approach to Sequential Diagnosis*, JAIR 39 (2010); *FRACTAL: Efficient Fault Isolation Using Active Testing*, IJCAI 2009 | revisado |
| Austria | Rodler & Schmid, *Active Learning Heuristics for Sequential Diagnosis*, arXiv:1807.03083 (Alpen-Adria Universität Klagenfurt) | preprint |
| Pakistán/Australia | Siddiqi & Huang, *New Advances in Sequential Diagnosis*, AAAI (NUST Islamabad / ANU) | revisado |
| China | Zhang et al., *Optimal Sequential Diagnostic Strategy Generation Considering Test Placement Cost for Multimode Systems*, Sensors 15(10), 2015 (Academy of Sciences Shenyang / NUDT Changsha); *Test Sequencing…*, J. Cent. South Univ. 20(4), 2013 | revisado |
| EE. UU. | Palmer & Bollas, *Active fault diagnosis for uncertain systems using optimal test designs…*, ISA Trans. 93 (2019); Kalagnanam & Henrion, arXiv:1304.2362 (CMU) | revisado / preprint |
| 2026 | *Expected Free Energy as Belief-Dependent Utility for ρ-POMDPs*, arXiv:2607.16981: EFE ≡ utilidad con término EIG con peso 1 en nats; la ventaja observada de EFE es la **selección adaptativa de tests por ganancia de información** | preprint |

Traducción a lai: la literatura de diagnóstico secuencial usa exactamente el
funcional `H(q(o|a)) − E[H(p(o|s))]` para elegir el siguiente test; REQ-058 lo
aplica a las sondas del bucle de reparación. **Declaración exigida:** el AUROC
0,53–0,57 citado en el contexto de REQ-051/REQ-058 es de **terceros**
(Karim & Jamshidi, 2026, NeurIPS MLForSys workshop; Wang et al., 2026,
arXiv:2609.07786) y **no** es una medición de lai.

## Evidencia local (2027-01-01, host Windows)

| Comando | Resultado |
|---|---|
| `cargo fmt --check` | exit 0 |
| `cargo clippy --lib -- -D warnings` | `No issues found`, exit 0 |
| `cargo test --lib repair_router` | 7 passed (2 nuevos: `probe_plan_ranks_by_eig_and_flips_with_error_hint`, `diagnostic_execution_follows_eig_order_and_stops_on_evidence`) |
| `cargo test --lib repair_eig_tests` | 2 passed (nuevo: `initial_error_follows_eig_order_and_stops_on_first_evidence`, `initial_error_merges_given_error_with_probe_evidence`) |
| `cargo test --lib active_inference` | 4 passed (nuevo: `action_likelihood_eig_reduces_to_shared_a_eig`) |
| `cargo test --features active-inference --lib repair_router` | 8 passed (nuevo: `calibration_is_tied_to_adapter_identity_and_updates_b`) |
| `cargo test --lib` | 916 passed, 0 failed, 12 ignored |

Tests falsables (Regla 15): el caso con pista de lógica (`test_x failed:
AssertionError`) exige que `tests` rankee **primera** — un orden fijo
`syntax → tests` (código anterior) o un orden de entrada lo rompen; la
ejecución debe parar en la primera evidencia.

## Archivos

- `lai_rust/src/repair_router.rs` — modelo de sondas, plan por EIG,
  `run_diagnostic_in_order`, `recalibrate_after_adapter` + tests.
- `lai_rust/src/active_inference.rs` — `information_gain_with_action_likelihood` + test de reducción.
- `lai_rust/src/commands.rs` — `initial_repair_error` y cableado en `cmd_repair` + tests.
- `.docs/requirements/REQ-058-router-reparacion-eig.md` — criterios marcados y evidencia.
- `ROADMAP_DETAILED_TABLE.md` / `ROADMAP_STATUS_TABLE.md` — Tema 9: REQ-058
  integrado en el loop real; queda REQ-056 (REQ-057/059 ya integrados).

## Límites honestos (Reglas 12/22/34)

- **Sin medición de tokens con/sin EIG en reparación real** (n=0): no se
  afirma ahorro de tokens; queda pre-registrar la medición (REQ-058 Notas,
  Regla 14).
- `B` identidad en el modelo de sondas: `learn` no puede mover una matriz
  identidad tras normalizar; el mecanismo de recalibración se verifica con `B`
  no trivial en test unitario y se declara aquí.
- Las creencias previas salen de una heurística de palabras clave
  determinista (no entrenada); empate ⇒ `[0.5,0.5]`, sin sesgo inventado.
- `repair_engine.rs`/`diagnostic_engine.rs` (plan de reparación multi-estrategia)
  siguen sin llamada a la ordenación por EIG: el bucle **real** hoy es
  `cmd_repair` (`lai repair`), que es el cableado verificado en este cambio.
