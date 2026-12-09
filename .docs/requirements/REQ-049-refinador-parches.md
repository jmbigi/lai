---
id: REQ-049
titulo: Refinador determinista de parches post-generación
estado: Implementado
prioridad: P0
version: 1.0
fecha_creacion: 2026-12-09
responsable: Operador de lai
---

# REQ-049 — Refinador determinista de parches post-generación

## Contexto

Luo et al. (2026, `arXiv:2608.13292`) muestran que incluso los parches que
resuelven la tarea son más grandes que los del desarrollador (+242,14 % de
cambios totales de media) y que reducirlos con prompting cuesta 49–217
instancias resueltas. lai genera parches con `change_engine`/`repair_engine`
pero no los refina ni los compara contra una referencia de minimalidad.

## Requisito

lai debe refinar cada parche generado **sin modelo** (transformaciones
deterministas y reversibles) y aceptar el resultado solo si preserva la
verificación y el alcance autorizado, conservando siempre el parche original.

## Criterios de aceptación

- [x] Existe un refinador determinista que, como mínimo: elimina hunks fuera del
      alcance autorizado, colapsa cambios redundantes y no toca pruebas.
- [x] Existe un comparador que reporta líneas añadidas/borradas, cambios totales
      y complejidad ciclomática antes/después.
- [x] La aceptación sigue la regla del roadmap: se adopta `p'` solo si
      `(P ⊕ p') ⊨ T`, el alcance es subconjunto del autorizado y no empeora la
      verificación; en caso contrario se conserva `p`.
- [x] Reversión atómica verificada: el parche original se recupera byte a byte.
- [x] Un test comprueba que un refinador que rompe una prueba es rechazado.
- [x] Se reporta la reducción medida en al menos un caso real del repositorio.

## Trazabilidad

- `lai_rust/src/patch_refiner.rs` — `parse`, `refine`, `compare`, `stats`,
  `RefinePolicy`, `RefineOutcome` (REQ-049).
- `lai_rust/src/commands.rs` — `cmd_patch_refine`, `cmd_patch_compare`
  (REQ-049).
- `lai_rust/src/main.rs` — `Commands::Patch` / `PatchCommands`
  (`lai patch refine|compare`).
- `lai_rust/src/change_engine.rs` — aplicación de cambios y checkpoints
  (REQ-039).
- `lai_rust/src/repair_engine.rs` — estrategias de reparación (REQ-038).
- `lai_rust/src/repair_router.rs` — clasificación de fallos (REQ-049,
  propuesto como consumidor del refinador).
- Módulo propuesto: `lai_rust/src/patch_refiner.rs`.

## Evidencia

| Fecha | Comando | Resultado |
|---|---|---|
| 2026-12-09 | `grep -r "patch_refiner" lai_rust/src` (antes) | Sin resultados: no existía. |
| 2026-12-09 | `cargo test --lib patch_refiner` | 23 tests pasan. |
| 2026-12-09 | `lai patch refine /tmp/t2.diff --scope src/` | Descarta `docs/x.md`, conserva `src/lib.rs`, reduce 50 % de cambios. |
| 2026-12-09 | `lai patch refine` sobre un parche que toca `tests/` | Rechazado con código 2; no se devuelve parche. |
| 2026-12-09 | `lai patch refine` sobre `git diff b93c6e2~1 b93c6e2` (16 archivos, 89 hunks, 979 cambios) | **0,0 % de reducción y salida idéntica byte a byte** (`diff -q`): un diff limpio se preserva. El valor del refinador está en parches del modelo con hunks fuera de alcance o duplicados, no en `git diff`. |
| 2026-12-09 | Medición que destapó un bug | La primera pasada descartaba 4 hunks válidos por contar `\ No newline at end of file` como línea de contexto. Corregido y cubierto por `hunk_with_no_newline_marker_is_consistent`. |

## Notas

- **Límite declarado:** sobre un `git diff` limpio la reducción es 0 % por
  diseño. El refinador no «acorta» código; descarta lo que no debería estar.
  Atribuirle una reducción de +242 % a +4,24 % (RECAP) sería falso: RECAP
  reescribe el parche con un modelo; esto solo filtra.

- Es el primer paso del roadmap porque **no necesita GPU ni entrenamiento** y su
  efecto es medible de inmediato.
- El adaptador RECAP queda como segunda etapa (P1, requiere decisión sobre
  Regla 0: entrenar en local o aceptar un artefacto de terceros con procedencia
  documentada).
