---
id: REQ-058
titulo: Router de reparación por ganancia de información esperada (EIG)
estado: Implementado
prioridad: P1
version: "1.0"
fecha_creacion: 2026-12-23
responsable: Operador de lai
---

# REQ-058 — Router de reparación por ganancia de información esperada (EIG)

## Contexto

`DOCS/ROADMAP_GAMA_BAJA_2026-12-09.md` §11.2 y `DOCS/PENDIENTES_2026-12-09.md`
R13 piden sustituir la ordenación por heurísticas de incertidumbre (entropía,
AUROC 0,53–0,57 **de terceros**) por **EIG sobre causas raíz**: ejecutar primero
la acción de diagnóstico que maximiza $I(\text{Causa};\text{Evidencia}\mid\pi)$.

Hoy `lai_rust/src/repair_router.rs` ya expone `rank_diagnostic_actions`, que
ordena acciones diagnósticas por EIG exacto usando el mismo funcional
`information_gain` del núcleo (`active_inference.rs`). **Lo que falta** es el
llamador real que conecte esta ordenación con el bucle de reparación
(`repair_engine`/`diagnostic_engine`) y la recalibración tras cada adaptador.

**Relación con REQ-051 (no duplicar):** `REQ-051` decide **si escalar o
abstenerse** según la reparabilidad observada (rescate menos daño, con
recalibración por adaptador). `REQ-058` decide **qué acción de diagnóstico
ejecutar primero** por ganancia de información. Son ortogonales: REQ-051 es la
política de enrutado de modelo; REQ-058 es la política de ordenación de
diagnóstico. Deben integrarse, no fusionarse.

## Requisito

lai debe ordenar las acciones de diagnóstico de reparación por EIG descendente
sobre las causas candidatas, de forma determinista y sin inventar ranking cuando
falta el modelo, y usar ese orden en el bucle real de reparación, con
recalibración del modelo de transición (B) tras desplegar un adaptador.

## Criterios de aceptación

- [x] El bucle real de reparación invoca `rank_diagnostic_actions` (hoy sólo lo
      hacen tests) y ejecuta la acción de mayor EIG antes de gastar tokens en
      adivinar; se verifica con una prueba de integración que falla si se
      ignora el orden. *(2027-01-01: `cmd_repair` →
      `plan_repair_diagnostic_probes` → `initial_repair_error` /
      `run_diagnostic_in_order`; tests `repair_eig_tests` y
      `repair_router::tests` fallan con orden fijo `syntax → tests`.)*
- [x] Sin modelo (`a`/`b`/`beliefs` ausentes): se conserva el orden de entrada y
      `eig = 0.0` declarado; nunca se inventa un ranking (ya cubierto por
      `repair_router::tests`).
- [x] Con modelo: el orden coincide con `active_inference::information_gain`
      para cada acción (mismo funcional, sin heurística de entropía propia).
      *(Con `A` compartida, coincidencia exacta testeada en
      `action_likelihood_eig_reduces_to_shared_a_eig`; para sondas con `A[a]`
      distinta —imposible con una única `A` compartida— se usa
      `information_gain_with_action_likelihood`, la misma fórmula `I(S;O|a)`,
      documentado en `DOCS/CAMBIOS_2027-01-01_REQ058_ROUTER_EIG.md`.)*
- [x] La recalibración tras un adaptador actualiza B vía `learn_parameters` y se
      liga al identificador/hash del adaptador activo (coherente con
      `REQ-051`/`REQ-048`). *(2027-01-01: `recalibrate_after_adapter`, test
      `calibration_is_tied_to_adapter_identity_and_updates_b` con
      `B` no trivial; cambio de adaptador ⇒ `invalidated = true`.)*
- [x] Se declara que el AUROC 0,53–0,57 citado es de terceros y **no** de lai.
- [x] Test que puede fallar: con dos acciones donde una informa más sobre la
      causa, `rank_diagnostic_actions` la pone primera; un cambio que devuelva
      orden de entrada debe romper el test.

## Trazabilidad

- `lai_rust/src/repair_router.rs` — `rank_diagnostic_actions` (implementado) y
  su punto de llamada pendiente en el bucle de reparación (`REQ-058`).
- `lai_rust/src/active_inference.rs` — `information_gain`,
  `ActiveInferenceEngine::expected_information_gain`, `learn_parameters`
  (funcional compartido).
- `lai_rust/src/repair_engine.rs` / `lai_rust/src/diagnostic_engine.rs` —
  integración prevista (aún sin llamada a la ordenación por EIG).
- `.docs/requirements/REQ-051-router-reparabilidad.md` — decisión de
  escalado/abstención por reparabilidad observada (complementaria, no
  equivalente).
- `DOCS/ADR-0015-active-inference-elara.md` — criterio 4 (router por EIG).

## Evidencia

| Fecha | Comando | Resultado |
|---|---|---|
| 2026-12-23 | Lectura de `lai_rust/src/repair_router.rs` (`rank_diagnostic_actions` y tests) | Ordenación por EIG implementada y probada; sin llamador en el bucle de reparación real. |
| 2026-12-23 | Lectura de `lai_rust/src/active_inference.rs` (`information_gain`) | EIG exacto disponible y compartido con el router. |
| 2027-01-01 | `cargo test --lib repair_router` / `repair_eig_tests` / `active_inference` | 7 + 2 + 4 passed: plan por EIG con inversión según pista del error, ejecución que para en la primera evidencia, reducción exacta a `information_gain`. |
| 2027-01-01 | `cargo test --features active-inference --lib repair_router` | 8 passed: `recalibrate_after_adapter` liga `B` aprendida a `adapter_id`/`adapter_sha256` e invalida al cambiar de adaptador. |
| 2027-01-01 | `cargo fmt --check`; `cargo clippy --lib -- -D warnings`; `cargo test --lib` | exit 0 / `No issues found` / 916 passed, 0 failed. |

## Notas

- **Estado (2027-01-01):** los 6 criterios de aceptación están implementados
  y verificados con tests falsables; cableado en el bucle real `cmd_repair`
  (`lai repair`). Detalle y fuentes externas (Reglas 17/25) en
  `DOCS/CAMBIOS_2027-01-01_REQ058_ROUTER_EIG.md`.
- **Sin medición de tokens con/sin EIG en reparación real** (n=0): no se
  afirma ahorro (Reglas 14/22); medición pendiente.
- **No duplica REQ-051**: REQ-051 decide escalar/no escalar; REQ-058 ordena
  acciones de diagnóstico. Se referencian mutuamente.
- Regla 19/Regla 26: la exploración dirigida por EIG reduce tokens (Regla 14);
  medir tokens/tarea con y sin EIG antes de afirmar mejora.
