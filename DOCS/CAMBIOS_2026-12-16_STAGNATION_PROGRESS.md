# Cambio 2026-12-16 — Estancamiento con progreso verificado

**Regla 10:** registro antes/después.
**Regla 17:** referencia externa citada.
**Requisitos relacionados:** REQ-006, REQ-014, REQ-054.
**Estado:** implementado y testeado; sin campaña e2e n≥30.

---

## 1. Problema

`stagnation.rs` detectaba bien el caso «mismo fallo + mismo parche», pero no
distinguía entre:

- repetir el mismo fallo **sin progreso**, y
- repetir un mensaje de error parecido **mientras disminuye el número de tests
  fallidos**.

El segundo caso es progreso real. Detenerlo por una huella de error parecida
puede abortar una rama que está convergiendo.

## 2. Antes

- `StagnationDetector::observe` solo miraba huella, parche e hipótesis.
- No había señal de progreso verificable.
- Un fallo con 5 tests rojos y otro con 1 test rojo podían tratarse como el
  mismo estado si el mensaje normalizado coincidía.

## 3. Decisión

1. Añadir `verification_engine::count_test_failures(text) -> Option<usize>`:
   - reconoce resúmenes de cargo y pytest;
   - devuelve `None` si no hay un resumen reconocible;
   - nunca inventa un cero que simule progreso.
2. Añadir `StagnationDetector::observe_with_progress(...)`:
   - si el número de fallos baja respecto a la verificación anterior, limpia el
     historial de estancamiento y devuelve `Continue`;
   - si el número no baja o no se conoce, aplica la lógica anterior.
3. `commands.rs::stagnation_stop` pasa el conteo real de fallos al detector.

## 4. Investigación externa (Regla 17)

- Cao, Y., Sathe, S., Wang, H., Yin, Z., Ma, F., & Chen, J. (2026).
  *Progress-Aware Distillation for Mitigating Stagnation in Small Language
  Model Agents*. NeurIPS 2026. arXiv:2610.19439.
  <https://arxiv.org/abs/2610.19439> — documenta el estancamiento de progreso en
  agentes SLM: no repiten exactamente la misma acción, pero persisten en
  estrategias fallidas sin progreso semántico.

El paper motiva la señal; **LAI no reproduce sus cifras** ni afirma una mejora
de éxito sin campaña local.

## 5. Después

Archivos modificados:

- `lai_rust/src/verification_engine.rs`:
  - `count_test_failures`;
  - test unitario que distingue progreso de salida desconocida.
- `lai_rust/src/stagnation.rs`:
  - `last_failure_count`;
  - `observe_with_progress`;
  - tests de progreso y de salida desconocida.
- `lai_rust/src/commands.rs`: `stagnation_stop` usa la señal de progreso.
- `DOCS/README.md`, `CHANGELOG.md`, tablero de autonomía: trazabilidad.

## 6. Verificación

| Fecha | Comando | Resultado |
|---|---|---|
| 2026-12-16 | `cargo test --lib stagnation::tests --quiet` | 10 passed |
| 2026-12-16 | `cargo test --lib verification_engine::tests::count_test_failures --quiet` | 1 passed |
| 2026-12-16 | `cargo fmt --check` | OK |
| 2026-12-16 | `cargo clippy --all-targets -- -D warnings` | OK |
| 2026-12-16 | `cargo test --quiet` | OK |
| 2026-12-16 | `make check` | EXIT 0 |

## 7. Límites

- La señal solo reconoce resúmenes de cargo/pytest; otros frameworks devuelven
  `None` y no resetean el historial.
- No se ha ejecutado una campaña `auto` n≥30 con/sin la señal. La nota de
  Estancamiento se mantiene en **75**, no se sube por decreto.
- La señal mide tests fallidos, no cobertura ni calidad semántica del diff.

## 8. Coste de reversión

Bajo: quitar el campo y volver a `observe`. No hay migraciones ni datos. El coste
de no revertir es que una rama que reduce fallos puede detenerse antes de tiempo.

## 9. Autoría y uso de IA

Assisted-by: DeepSeek V4.1 Flash 1214 Free (opencode)
Revisado-por: pendiente de revisión humana
