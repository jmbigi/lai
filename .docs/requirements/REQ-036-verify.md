---
id: REQ-036
titulo: Verificación multi-nivel de código
estado: Aprobado
prioridad: P0
version: "1.0"
fecha_creacion: "2026-12-03"
responsable: "lai-core"
---

# REQ-036: Verificación multi-nivel de código

## Descripción
El comando `lai verify` ejecuta verificaciones en cascada (syntax, types, tests, contracts) y produce un veredicto acotado (PASS/FAIL/UNKNOWN) con evidencia.

## Criterios de aceptación (MoSCoW)

### Must Have
- Nivel 1: Syntax check (`cargo check`)
- Nivel 2: Type check (`cargo check --all-targets`)
- Nivel 3: Lint (`cargo clippy -D warnings`)
- Nivel 4: Unit tests (`cargo test --lib`)
- Nivel 5: Integration tests (`cargo test --test integration`)
- Nivel 6: Property-based tests (si existen)
- Nivel 7: Contract verification (Dafny/TLA+ si configurado)
- Nivel 8: Formal proofs (si configurado)
- Veredicto final: `PASS` (todos ok), `FAIL` (algún nivel falla), `UNKNOWN` (no ejecutable)
- Exit code: 0=PASS, 1=FAIL, 2=UNKNOWN

### Should Have
- Modo `--level N` para ejecutar solo hasta nivel N
- Output JSON para integración CI
- Caché de resultados entre runs (incremental)

### Could Have
- Paralelización de niveles independientes
- Profiling de tiempo por nivel

### Won't Have
- Verificación de código no-Rust (delegado a herramientas externas)

## Referencias de implementación
- `lai_rust/src/verification_engine.rs` - `VerificationEngine::verify()`
- `lai_rust/src/commands.rs` - `cmd_verify()`
- `lai_rust/src/contracts.rs` - External verifier contracts

## Evidencia
| Fecha | Comando | Resultado |
|-------|---------|-----------|
| 2026-12-03 | `cargo test --lib` | Tests pasan |

## Notas
Núcleo de la garantía de calidad. Usado por `lai auto --verify` y `lai repair`.