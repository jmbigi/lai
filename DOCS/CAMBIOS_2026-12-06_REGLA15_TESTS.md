# Cambios 2026-12-06 — Regla 15: tests que pueden fallar

**Regla 10** — registro antes/después.

## Antes

La suite reportaba `ok` en tests que no comprobaban nada:

```rust
#[test]
fn rapl_monitor_new_works_or_fails_gracefully() {
    let _ = RaplMonitor::new();          // no puede fallar
}
```

```rust
#[test]
fn sandbox_blocks_network_access() {
    if !crate::sandbox::preflight().available {
        return;                          // "ok" sin haber probado nada
    }
    ...
}
```

Auditoría: **23 tests** en esa situación (4 sin aserción, 19 con skip silencioso).

Además, el test de concurrencia del presupuesto usaba `assert!(granted <= 1)`,
que se cumple trivialmente si ningún proceso llega a reservar.

## Después

- **Regla 15** en `DOCUMENTACION_REGLAS.md`: eficientes, veraces, efectivos;
  un test que nunca falla no es un test.
- **`scripts/check_tests.py`**: detecta tests sin aserción y skips silenciosos.
  Falla con código 1 si los hay. Integrado en `make check` y en pre-commit.
- **23 tests corregidos**:
  - Los que solo hacían `let _ = f()` ahora comprueban el valor real
    (`abi_version() >= 1`, RSS > 0 y `vms >= rss`, error de RAPL no vacío).
  - Los que devolvían temprano por falta de entorno usan
    `#[ignore = "motivo"]` y exigen la precondición con `assert!`.
  - Los tests de `wrapped_argv` ya no dependen de que bwrap esté instalado:
    construyen el argv con un `SandboxStatus` simulado disponible, así prueban
    el mismo código en cualquier máquina.
  - `init_git_repo` pasa de `return` a `assert!` (git es requisito real).
  - `assert!(granted <= 1)` → `assert_eq!(granted, 1)`.
- **Targets**: `make tests-check`, `make tests-privileged` (12 tests de
  Landlock/bubblewrap que pasan), `make tests-rapl`, `make tests-services`.

## Evidencia

| Comprobación | Antes | Después |
|---|---|---|
| `scripts/check_tests.py` | 23 hallazgos | **0** |
| `cargo test` | 577 passed, 21 ignored | **577 passed, 35 ignored** |
| `make tests-privileged` | — | **12 passed** (Landlock y sandbox reales) |
| `pytest tests/test_check_tests.py` | — | **12 passed** |

Los 14 tests adicionales ignorados son los que ahora declaran su requisito
(Landlock ×4, bubblewrap ×8, RAPL ×1, helper de hijo ×1); antes fingían pasar.

## Verificación

| Comando | Resultado |
|---|---|
| `cargo fmt --check` | OK |
| `cargo clippy --all-targets -- -D warnings` | OK |
| `cargo test` | 577 passed, 35 ignored, 0 failed |
| `make tests-privileged` | 12 passed |
| `python3 scripts/check_tests.py` | OK (0 hallazgos) |
| `python3 scripts/check_metarules.py` | OK (103) |
| `pytest tests/test_check_tests.py` | 12 passed |

## Límites

- La detección es estática: no detecta una aserción débil que sí existe
  (`assert!(true)`); eso queda para revisión humana.
- `make tests-rapl` falla en este equipo porque `energy_uj` requiere root; es
  intencionado y está documentado.

Assisted-by: DeepSeek V4.1 Flash (opencode)
Revisado-por: pendiente de revisión humana
