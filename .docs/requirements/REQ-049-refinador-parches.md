---
id: REQ-049
titulo: Refinador determinista de parches post-generación
estado: Borrador
prioridad: P0
version: 0.1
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

- [ ] Existe un refinador determinista que, como mínimo: elimina hunks fuera del
      alcance autorizado, colapsa cambios redundantes y no toca pruebas.
- [ ] Existe un comparador que reporta líneas añadidas/borradas, cambios totales
      y complejidad ciclomática antes/después.
- [ ] La aceptación sigue la regla del roadmap: se adopta `p'` solo si
      `(P ⊕ p') ⊨ T`, el alcance es subconjunto del autorizado y no empeora la
      verificación; en caso contrario se conserva `p`.
- [ ] Reversión atómica verificada: el parche original se recupera byte a byte.
- [ ] Un test comprueba que un refinador que rompe una prueba es rechazado.
- [ ] Se reporta la reducción medida en al menos un caso real del repositorio.

## Trazabilidad

- `lai_rust/src/change_engine.rs` — aplicación de cambios y checkpoints
  (REQ-039).
- `lai_rust/src/repair_engine.rs` — estrategias de reparación (REQ-038).
- `lai_rust/src/repair_router.rs` — clasificación de fallos (REQ-049,
  propuesto como consumidor del refinador).
- Módulo propuesto: `lai_rust/src/patch_refiner.rs`.

## Evidencia

| Fecha | Comando | Resultado |
|---|---|---|
| 2026-12-09 | `grep -r "patch_refiner\|refine_after" lai_rust/src` | Sin resultados: no existe. |

## Notas

- Es el primer paso del roadmap porque **no necesita GPU ni entrenamiento** y su
  efecto es medible de inmediato.
- El adaptador RECAP queda como segunda etapa (P1, requiere decisión sobre
  Regla 0: entrenar en local o aceptar un artefacto de terceros con procedencia
  documentada).
