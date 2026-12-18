# Medición — multiarchivo + rollback (WP2, n=30) — 2026-12-17

**Reglas:** 12, 15, 17, 18, 22. **Requisito:** REQ-039 / REQ-054 (categoría 6, 78→80).

## Implementación

- Batería `lai_rust/tests/multi_file_patch_battery.rs`, n=30:
  10 tareas con 2 archivos, 10 con 3, 10 con 5; patrones `write_file`,
  `edit`, `replace_lines`, `apply_patch` multiarchivo y cambio acotado de
  `pyproject.toml`.
- Cada caso: proyecto temporal con test que falla al inicio; cambios con
  `ToolRegistry::call_tool`; ejecución del test; checkpoint post-apply con
  `ChangeEngine`; rollback de archivo creado; cambio roto inducido; rollback
  con `rollback_paths` y comparación de SHA-256 de todos los archivos; test
  verde final.
- Apoyo de producto: `ToolRegistry::set_workspace_root` /
  `PolicyEngine::set_workspace_root` para ejecutores aislados sobre directorios
  temporales (antes el PolicyEngine tomaba el cwd del proceso).

## Resultado (comando real)

`cargo test --test multi_file_patch_battery -- --nocapture`:

```
multiarchivo n=30: 30/30 casos aplican, pasan tests y hacen rollback exacto
test result: ok. 1 passed; 0 failed; 0 ignored; finished in 15.17s
```

## Predicción pre-registrada

30/30 tests verdes tras aplicar; 30/30 rollback exacto con archivos creados
eliminados; 0 corrupción fuera del conjunto: **cumple**.

## Límites

- Repos temporales pequeños; no mide calidad de parche generado por un LLM.
- El oráculo es Python (`test_total.py`); no cubre todos los lenguajes.
- Evidencia determinista (sin modelo real), documentada como tal.

## Fuentes

Multi-SWE-bench arXiv:2504.02605; SWE-bench Verified
<https://www.swebench.com/verified.html>; `change_engine.rs` (REQ-039).
