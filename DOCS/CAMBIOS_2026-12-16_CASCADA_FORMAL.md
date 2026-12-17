# Cambio 2026-12-16 — Cascada formal en la puerta de aceptación de `auto`

**Regla 10:** registro antes/después.
**Regla 17:** fuentes externas citadas.
**Requisitos relacionados:** REQ-036, REQ-054.
**Origen:** `DOCS/PLAN_MEJORAS_2026-12-16_AGENTES_LOCALES.md` §4.2 (cascada
formal) y REQ del tablero categoría 18.
**Estado:** implementado y medido; sin campaña con modelos reales.

---

## 1. Problema

`external_verifiers.rs` sabía ejecutar Dafny, TLC, Z3 y cVC5, pero **ningún
flujo automático los usaba**: la verificación formal solo se podía invocar a
mano con `lai verify-external`. Una sesión `auto` podía editar un `.dfy` o un
`.smt2` roto, ver los tests en verde y declarar éxito sin que nadie ejecutara el
verificador.

## 2. Antes

- `lai auto` aceptaba la corrida con tests/sintaxis/contrato, ignorando los
  artefactos formales tocados.
- La categoría 18 del tablero decía «no está integrado en el gate de `auto`».

## 3. Después

- Nuevo helper `verify_formal_artifacts(cwd, session_edited)`:
  - `.dfy` → Dafny; `.smt2`/`.smt` → Z3; `.tla` → TLC.
  - `None` si no se tocó ningún artefacto formal.
  - `Some(Ok(n))` si los `n` artefactos verifican.
  - `Some(Err)` si el verificador falla **o no está disponible**: fail-closed.
- `AutoEvidence` gana `formal_ok: Option<bool>`; `decide_auto` rechaza con
  motivo explícito cuando `Some(false)`.
- La verificación se ejecuta antes del gate final de `auto`; el mensaje de
  rechazo dice «la verificación formal de los artefactos tocados falló o no está
  disponible».

## 4. Investigación externa (Regla 17)

- SMT-LIB, *The Satisfiability Modulo Theories Library*:
  <https://smtlib.cs.uiowa.edu/> — semántica de `sat`/`unsat`/`unknown` de un
  archivo `(check-sat)`; `unsat` significa que no existe contraejemplo.
- Z3 (Microsoft Research): <https://github.com/Z3Prover/z3> — intérprete
  SMT-LIB 2 usado por el verificador.
- OpenTelemetry no aplica aquí; la trazabilidad formal se registra en el gate.
- `DOCS/PLAN_MEJORAS_2026-12-16_AGENTES_LOCALES.md` §4.2: orden
  sintaxis → tipos → tests → contrato → Dafny/Z3/TLC y cortocircuito en el
  primer fallo.

La semántica `unsat` = propiedad demostrada ya estaba implementada y probada en
`external_verifiers.rs`; este cambio la conecta a la aceptación.

## 5. Evidencia

| Fecha | Comando | Resultado |
|---|---|---|
| 2026-12-16 | `cargo test --lib formal_gate_tests` | mapeo de extensiones OK |
| 2026-12-16 | `cargo test --lib formal_gate_tests -- --ignored` | Z3 real: `unsat` acepta, `sat` rechaza |
| 2026-12-16 | `cargo test --test formal_gate_e2e -- --ignored` | **2/2**: `auto` acepta `.smt2` con `(assert false)` y rechaza con `(assert true)` |
| 2026-12-16 | `cargo test --lib acceptance::tests` | 7/7 |

El e2e usa un modelo guionizado que escribe `app.py` válido y `proof.smt2`; los
tests pasan en ambos casos y la diferencia es solo el verificador formal.

## 6. Archivos modificados

- `lai_rust/src/commands.rs`: helper, mapeo, test unitario y e2e del gate.
- `lai_rust/src/acceptance.rs`: `formal_ok` + rechazo + tests.
- `lai_rust/tests/formal_gate_e2e.rs`: dos escenarios e2e con Z3 real.
- Documentación: este registro, tablero, CHANGELOG, roadmap, lecciones.

## 7. Límites

- Solo cubre `.dfy`, `.smt2`/`.smt` y `.tla`; no integra Crown, Marabou ni ERAN.
- `.tla` requiere TLC en PATH; en este equipo no está instalado y el gate
  rechazaría (fail-closed) si se toca un `.tla`.
- Solo mira archivos tocados por la sesión (`session_edited`), no artefactos
  preexistentes no modificados.
- No hay campaña con modelos reales que mida falsos rechazos o coste extra.
- Z3 es el verificador por defecto para SMT-LIB; cVC5 no se selecciona
  automáticamente.

## 8. Coste de reversión

Bajo: quitar la llamada a `verify_formal_artifacts` y el campo `formal_ok`
restaura el comportamiento anterior. No hay migraciones ni datos.

## 9. Autoría y uso de IA

Assisted-by: DeepSeek V4.1 Flash 1214 Free (opencode)
Revisado-por: pendiente de revisión humana