# Medición — TLC real (TLA+) en Linux, 10 casos + fix de parser — 2026-12-19

**Categoría:** 18 — Verificación formal externa (86→89).
**Reglas:** 10, 12, 15, 16, 17, 18, 22, 24.
**Alcance:** `TlaPlusVerifier` (`external_verifiers.rs`) con TLC real local
(`tla2tools.jar` + Java 17) y nueva batería
`lai_rust/tests/tlc_real_battery.rs`; sin modelo ni cloud.

## Entorno real (instalación local fuera del repo)

- `java -version`: OpenJDK 17.0.21.1; `javac` presente.
- `~/.lai/tools/tla2tools.jar`: **4,4 MB**, release v1.8.0 de `tlaplus/tlaplus`,
  SHA-256 `b6cd3c359d6b9f5ee8af6699fb8e0e87606cbbff644954fbe79fd8f4b68da6f7`.
- `TLC2 Version 2026.12.16.022133` (impreso por TLC al ejecutar).
- Antes: TLC figuraba como ausente; el adaptador lo busca en
  `~/.lai/tools/tla2tools.jar` o `LAI_TLC_JAR`.

## Batería real y resultado (2026-12-19)

`cargo test --test tlc_real_battery -- --ignored --nocapture` →
**1 passed; 10/10 casos correctos; 0 falsos rechazos, 0 falsos aceptados,
0 errores; total 5 171 ms**:

| Caso | Válido | Esperado | Verdicto | Exit | Tiempo |
|---|---:|---|---|---:|---:|
| `counter_safe` | sí | Safe | safe | 0 | 489 ms |
| `bool_safe` | sí | Safe | safe | 0 | 476 ms |
| `pair_safe` | sí | Safe | safe | 0 | 486 ms |
| `cycle_safe` | sí | Safe | safe | 0 | 492 ms |
| `flag_safe` | sí | Safe | safe | 0 | 529 ms |
| `counter_bad` | no | Unsafe | unsafe | 12 | 509 ms |
| `bool_bad` | no | Unsafe | unsafe | 12 | 533 ms |
| `pair_bound_bad` | no | Unsafe | unsafe | 12 | 547 ms |
| `cycle_bad` | no | Unsafe | unsafe | 12 | 552 ms |
| `flag_bad` | no | Unsafe | unsafe | 12 | 558 ms |

Agregado: media 517,1 ms; mediana 519,0 ms; p95 558,0 ms; máx 558 ms.
Cada caso es un módulo TLA+ finito con `.tla` + `.cfg` (`SPECIFICATION Spec`,
`INVARIANT Inv`, `EXTENDS Integers`); 5 válidos con invariante que se cumple y
5 con invariante violada en un estado alcanzable.

Artefacto **malformado** (`Init == x =`): verdicto **Unknown** en 224 ms —
nunca `Safe` (ni `Unsafe`).

## Bug de honestidad encontrado y corregido

La primera ejecución real de TLC expuso que `parse_tlc_output` mapeaba
cualquier aparición de `error`/`exception` a **`Unsafe`**. Como los módulos
TLA+ iniciales de comparaciones no declaraban `EXTENDS Integers`, TLC daba
error de parseo (exit 150) y 3 casos **válidos** se clasificaban `Unsafe`
(falsos rechazos). Además, un fallo de parseo de un caso inválido habría
contado como contraejemplo (`false accept` de la métrica de detección).

Corrección en `external_verifiers.rs::parse_tlc_output`:
- `Safe` solo con `no error has been found` / `all invariants hold`;
- `Unsafe` solo con invariante violada (`invariant` + `violated`) o
  `temporal properties were violated`;
- errores de parseo/análisis/semánticos (`Parsing or semantic analysis
  failed`, `Fatal errors while parsing`, `Semantic errors`, `couldn't
  resolve`, `could not find declaration`) y errores internos genéricos →
  **`Unknown`** (nunca `Safe`/`Unsafe`).

Test de regresión nuevo:
`tlc_parse_errors_are_unknown_never_safe_or_unsafe` (4 salidas reales de error
→ `Unknown`), más los tests existentes `test_parse_tlc_safe`/`unsafe`.
En la batería se corrigieron los módulos TLA+ (`EXTENDS Integers`;
`vars == <<a, b>>` + `[][Next]_vars` en variables múltiples) tras leer la
salida real de TLC; corrida final: 0/0/0.

## Integración con la batería formal existente

- `cargo test --test formal_verifier_battery -- --ignored --nocapture` con
  TLC instalado → **1 passed; 42/42 casos, 0 falsos rechazos, 0 falsos
  aceptados** (z3 16 casos 265 ms; cvc5 16 casos 79 ms; dafny 10 casos
  10 759 ms); `UNAVAILABLE (fail-closed OK): ["crown", "marabou", "eran"]`
  (TLC ya no falta).
- **Combinado**: 42 + 10 = **52 invocaciones reales**, 0/0.
- `cargo test --lib external_verifiers` → **17 passed** (incluye el test de
  parseo nuevo); `cargo clippy --all-targets -- -D warnings` y
  `cargo fmt --check` OK.
- Test activo `cargo test --test tlc_real_battery` →
  `tlc_cases_are_balanced_and_well_formed` passed (5/5, módulos y `.cfg`
  consistentes).

## Límites honestos (por qué #18 sube 86→89, no a 90)

- **Crown/Marabou/ERAN siguen sin instalarse** (solo fail-closed verificado de
  su ausencia).
- Casos TLA+ curados y pequeños/finitos (5+5), no una suite formal externa
  (p. ej. specs TLA+ de bibliotecas o desafíos); el malformado solo prueba
  `Unknown`, no una campaña de errores.
- `TlaPlusVerifier::verify` ignora el parámetro `_timeout_secs` (no impone
  timeout real a TLC; los casos acotados terminan en ~0,5 s); TLC usa
  configuración/heap por defecto (16 cores, 3850 MB) y un solo host/kernel.
- La batería formal no se ejecuta con modelo real sobre tareas de `auto` ni
  tiene validación externa; `tests live` siguen fuera de `make check`
  (ignorados explícitamente).
- 90 exige medición repetida, baja varianza y validación externa: no alcanzado.

## Decisión

**#18 86→89 (+3)**: TLC real instalado y medido (10 casos + malformado),
batería formal combinada 42+10=52 invocaciones 0/0, y bug real de honestidad
en `parse_tlc_output` corregido con test de regresión. Límites declarados.

## Archivos

- `lai_rust/src/external_verifiers.rs` (`parse_tlc_output` + test)
- `lai_rust/tests/tlc_real_battery.rs` (batería real, `#[ignore]`)
- `DOCS/PUNTAJES_PROGRAMACION_AUTONOMA.md` (#18 86→89 + historial)
- `DOCS/CAMBIOS_2026-12-18_REGLA26_MODELO_PEQUENO_INTELIGENTE.md` (Addendum 13)
- `DOCS/README.md` (índice)
