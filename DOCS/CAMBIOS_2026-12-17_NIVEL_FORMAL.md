# Cambio 2026-12-17 — Nivel 10: verificación formal en el motor de capas

**Reglas:** 10, 17 y 22.
**REQ:** REQ-036, REQ-054.
**Estado:** implementado y probado; el nivel es opt-in (fuera del scope por defecto).

---

## 1. Problema

La cascada de verificación tenía 9 niveles (sintaxis → validación semántica) y
la verificación formal solo existía en la puerta de `auto`. `VerificationEngine`
no podía ejecutar Dafny/Z3/TLC, así que un plan o un `verify` con artefactos
formales no los comprobaba.

## 2. Antes → después (fechado 2026-12-17)

| Estado | Comportamiento |
|---|---|
| Antes | 9 niveles; formal solo en el gate de `auto` |
| Después | Nivel 10 `Formal`: descubre `.dfy`/`.smt2`/`.smt`/`.tla`, ejecuta Dafny/Z3/TLC y falla cerrado si el verificador falta o falla |

Sin artefactos formales el nivel **pasa** (no se inventa trabajo) y se declara
en `details`. Se añade a `out_of_scope` por defecto para no cambiar el coste de
las verificaciones existentes; se activa incluyéndolo en el scope.

## 3. Investigación aplicada (Regla 17)

- SMT-LIB (`smtlib.cs.uiowa.edu`): `unsat` = no existe contraejemplo, semántica
  ya usada por `external_verifiers`.
- Z3 (Microsoft Research) y Dafny: verificadores locales; el coste es cero si no
  hay artefactos.
- Cascada de verificación por capas: cortocircuito en el primer fallo crítico
  (`cascade_fail_fast`), ya existente.

## 4. Funcionalidad

- `lai_rust/src/planner.rs`: `VerificationLevel::Formal = 10` (from_u32, name,
  description, scope por defecto).
- `lai_rust/src/verification_engine.rs`: `collect_formal_artifacts` (walkdir,
  salta `.git`/`target`/`node_modules`/`.venv`), `verify_formal`, nivel en el
  rango `1..=10`.
- `lai_rust/src/repair_router.rs`: `FormalProofError` (crítico, regenerar).
- Tests: descubrimiento por extensión y nivel sin artefactos.

## 5. Evidencia

| Comando | Resultado |
|---|---|
| `cargo test --lib verification_engine::tests` | **6/6 passed** |
| `cargo test --lib repair_router` | **5/5 passed** |
| `cargo clippy --all-targets -- -D warnings` | OK |
| `cargo build` | OK |

## 6. Límites

- El nivel es opt-in (fuera del scope por defecto); no cambia el coste de
  `lai verify` salvo que se incluya.
- TLC no está instalado en este equipo: un `.tla` haría fallar el nivel
  (fail-closed), que es el comportamiento declarado.
- No hay campaña con modelos reales que mida falsos rechazos por este nivel.
- El descubrimiento se limita a profundidad 6 y a las extensiones mapeadas.

## 7. Coste de reversión

Bajo: quitar la variante `Formal` y su brazo del motor restaura los 9 niveles.

## 8. Autoría y uso de IA

Assisted-by: DeepSeek V4.1 Flash 1214 Free (opencode)
Revisado-por: pendiente de revisión humana