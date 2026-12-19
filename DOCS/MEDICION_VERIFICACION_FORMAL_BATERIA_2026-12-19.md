# Medición — Batería de verificadores formales externos reales (2026-12-19)

**Categoría:** 18 — Verificación formal externa
**Reglas:** 10, 12 (denominador/contexto), 18 (hipótesis y falsación), 22 (mejora
verificable), 24 (verificación en la realidad, sin inventar mediciones)
**Alcance:** adaptadores locales de `lai_rust/src/external_verifiers.rs`
ejecutados con binarios reales instalados en esta máquina.

## Objetivo

Medir, sobre una batería determinista de artefactos formales válidos e inválidos:

1. **falsos rechazos**: artefacto válido que el verificador no declara `Safe`;
2. **falsos aceptados**: artefacto inválido declarado `Safe`;
3. **coste**: latencia de pared (ms) por invocación (media, mediana, p95, máx);
4. **fail-closed**: verificador ausente/desconocido o binario forzado a no
   existir no puede devolver `Ok`/`Safe`; un artefacto malformado tampoco puede
   ser `Safe`.

## Metodología

- Artefactos generados por el propio test en directorios temporales
  (`lai_rust/tests/formal_verifier_battery.rs`), sin estado compartido:
  - **SMT-LIB** (`z3`, `cvc5`): 8 casos válidos (`unsat`, sin contraejemplo) +
    8 inválidos (`sat`, con contraejemplo).
  - **Dafny** (`dafny verify`): 5 válidos (`N verified, 0 errors`) + 5 inválidos
    (`0 verified, M errors`).
- Cada artefacto se ejecuta una vez con el adaptador real del proyecto
  (`ExternalVerifier::verify`), con timeout de 60 s.
- Criterio de éxito por caso: válido ⇔ veredicto `Safe`; inválido ⇔ veredicto
  `Unsafe`. Cualquier `Unknown`/`Timeout`/error en un válido cuenta como falso
  rechazo; un `Safe` en un inválido cuenta como falso aceptado.
- Binarios usados: `z3` 4.16.0, `cvc5` (local, `--lang=smt2`), `dafny` 4.11.0.
- Comando reproducible:

```bash
cd lai_rust
cargo test --test formal_verifier_battery -- --nocapture
cargo test --test formal_verifier_battery -- --ignored --nocapture
# opcional: LAI_FORMAL_BATTERY_JSON=<ruta> para volcar el resumen JSON
```

## Resultados (corrida 2026-12-19, tras corregir `is_available` de Crown/ERAN)

| Verificador | n (válidos/inválidos) | Falsos rechazos | Falsos aceptados | Errores | Total ms | Media ms | Mediana ms | p95 ms | Máx ms |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| z3 | 16 (8/8) | 0 | 0 | 0 | 348 | 21,8 | 21,0 | 38,0 | 38 |
| cvc5 | 16 (8/8) | 0 | 0 | 0 | 94 | 5,9 | 6,0 | 7,0 | 7 |
| dafny | 10 (5/5) | 0 | 0 | 0 | 14 717 | 1 471,7 | 1 469,5 | 1 589,0 | 1 589 |
| **Total** | **42** | **0** | **0** | **0** | 15 159 | — | — | — | — |

- Válidos: `z3`/`cvc5` todos `safe` (`unsat`, exit 0); `dafny` todos `safe`
  (exit 0). Inválidos: `z3`/`cvc5` todos `unsafe` (`sat`, exit 0); `dafny`
  todos `unsafe` (exit 4, `0 verified, M errors`).
- Coste relativo: `cvc5` ≈ 3,7× más rápido que `z3` en esta batería (media
  5,9 ms vs 21,8 ms); `dafny` domina el coste (~1,47 s/invocación).
- **Malformados** (SMT-LIB con paréntesis sin cerrar): `z3` → `unknown`,
  `cvc5` → `unknown`; nunca `Safe`.
- **Fail-closed**: verificadores ausentes en esta máquina (`tlc`, `crown`,
  `marabou`, `eran`): `run_external_verification` devuelve `Err` (no `Ok`).
  Verificador desconocido → `Err`. Binario forzado a inexistente
  (`LAI_Z3_BIN=<archivo que no existe>`) → `is_available() == false` y
  `verify()` devuelve `BinaryNotFound`.
- **Corrección incluida**: `CrownVerifier`/`EranVerifier` no sobrescribían
  `is_available` y se reportaban «disponibles» solo porque existía `python3`,
  aunque faltara `alpha_beta_crown.py`/`eran.py`. Ahora exigen el script
  (`CROWN_PATH`/`ERAN_PATH` o búsqueda en PATH/`~/.lai/tools`); test
  `crown_and_eran_require_their_script_not_just_python3`.

## Evidencia de regresión y suite

- `lai_rust/tests/formal_verifier_battery.rs`:
  - `battery_cases_are_balanced_and_well_formed` (16 SMT2 = 8+8; 10 Dafny =
    5+5; todo SMT2 termina en `(check-sat)`).
  - `missing_or_unknown_verifier_is_fail_closed` (verificador desconocido y
    binario inexistente por `LAI_Z3_BIN`).
  - `real_verifiers_battery_measures_false_reject_and_cost` (`#[ignore]`;
    requiere binarios reales; 42 casos; asserts de 0 falsos rechazos/aceptados).
- `lai_rust/src/external_verifiers.rs`: helper `python_script_available` +
  overrides `CrownVerifier::is_available` / `EranVerifier::is_available` +
  test; `cargo test --lib external_verifiers` → **16 passed, 0 failed**.
- `cargo clippy --all-targets -- -D warnings` → OK; `cargo fmt --check` → OK.

## Límites honestos (por qué #18 sube 82→86 y no a 90+)

- TLC, α,β-CROWN, Marabou y ERAN **no están instalados**; solo se verificó su
  fail-closed, no su precisión/coste reales.
- La batería es curada y pequeña (42 invocaciones de fórmulas/lemas cortos),
  no benchmarks formales externos a escala.
- La puerta de aceptación de `auto` conserva su e2e de 2 escenarios Z3
  (`formal_gate_e2e`); no hay campaña con modelos reales sobre tareas formales.
- Los tiempos dependen de la máquina y del estado de caché del SO; no se
  declara validación externa ni varianza entre repeticiones.

## Archivos

- `lai_rust/tests/formal_verifier_battery.rs` (batería + tests)
- `lai_rust/src/external_verifiers.rs` (fix `is_available` Crown/ERAN + test)
- `DOCS/PUNTAJES_PROGRAMACION_AUTONOMA.md` (fila #18 82→86 + historial)
- `DOCS/CAMBIOS_2026-12-18_REGLA26_MODELO_PEQUENO_INTELIGENTE.md` (Addendum 7)
