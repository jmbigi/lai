# Pre-registro — batería multiarchivo con tests y rollback (WP2, 2026-12-17)

**Reglas:** 12, 15, 16, 17, 18.
**Requisito:** REQ-054 (categoría 6, nota 78).
**Estado:** escrito antes de implementar y medir.

## 1. Pregunta

¿Las herramientas de edición de lai (`write_file`, `edit`, `replace_lines`,
`apply_patch`) y el rollback de `ChangeEngine` manejan correctamente parches
que tocan 2–5 archivos, con tests reales y restauración exacta al fallar?

## 2. Diseño

- Batería determinista `lai_rust/tests/multi_file_patch_battery.rs`, **n=30**
  tareas sobre repos temporales:
  - 10 tareas con 2 archivos, 10 con 3 archivos, 10 con 5 archivos;
  - patrones: edición + archivo nuevo, renombrado entre módulos, cambio de
    firma propagado, `apply_patch` multi-hunk, edición de manifiesto acotada;
- Por tarea:
  1. crear proyecto con tests que fallan inicialmente;
  2. aplicar cambios con `ToolRegistry::call_tool` (herramientas reales);
  3. ejecutar los tests del proyecto y exigir verde;
  4. tomar checkpoint con `ChangeEngine`, inyectar un cambio roto, verificar
     que el rollback restaura SHA-256 exactos y elimina archivos creados, y
     que los tests vuelven a verde.
- **Mecanismo activo:** verificar que los archivos cambiaron antes del
  rollback (hash distinto) y que vuelven al hash inicial tras el rollback.
- Fuentes: Multi-SWE-bench arXiv:2504.02605 (parches multiarchivo reales),
  SWE-bench Verified <https://www.swebench.com/verified.html>, análisis de
  cambio/rollback de `change_engine.rs` (REQ-039).

## 3. Predicción

- 30/30 tareas: tests verdes tras aplicar los cambios.
- 30/30 rollbacks: hash inicial restaurado y archivos nuevos eliminados.
- 0 corrupciones de archivos fuera del conjunto tocado.

## 4. Falsación

Cualquier caso que falle (aplicación, test o rollback) refuta la predicción:
se documenta el fallo; si es un bug de producto se corrige y se repite la
batería completa. Si quedan fallos sin corregir, no se sube la nota.

## 5. Límites

- Repos temporales pequeños; no mide calidad de parche generado por un LLM.
- Los tests son Python/pytest locales; no cubre todos los lenguajes.
- La evidencia es determinista (sin modelo real), se documenta como tal.
