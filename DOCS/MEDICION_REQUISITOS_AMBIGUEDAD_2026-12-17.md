# Medición — lint deterministic de requisitos (WP1, n=32) — 2026-12-17

**Reglas:** 12, 15, 17, 18, 22. **Requisito:** REQ-054 (categoría 2, 75→80).

## Implementación

- `planner.rs::analyze_requirement_text` + `Spec::requirement_warnings`:
  avisos `vacio-corto`, `placeholder`, `vago`, `sin-objetivo`, `sin-criterio`.
- Integrado en `Spec::to_markdown` (sección `## Requirements Warnings` solo si
  hay avisos) y en `create_plan_from_task` (aviso en consola).
- Batería: `lai_rust/tests/requirements_ambiguity_battery.rs` (32 especificaciones
  etiquetadas: 16 ambiguas y 16 claras, ES/EN).

## Resultado (comando real)

`cargo test --test requirements_ambiguity_battery -- --nocapture`:

```
requisitos n=32: recall=1.000 (16/16) IC95=[0.806,1.000] fpr=0.000 (0/16) accuracy=1.000
test result: ok. 2 passed; 0 failed
```

E2E CLI en directorio temporal:
`lai plan generate "Mejorar el codigo del proyecto" --planner deterministic`
imprimió `Aviso de requisito [vago]` y escribió `## Requirements Warnings` en
`SPEC.md`.

## Predicción pre-registrada

| Métrica | Predicción | Observado | Veredicto |
|---|---:|---:|---|
| Recall ambiguas | ≥0,85 | 1,000 (16/16) | cumple |
| Falsos positivos | ≤0,10 | 0,000 (0/16) | cumple |
| Exactitud | ≥0,85 | 1,000 (32/32) | cumple |

## Límites

- Heurística léxica ES/EN; no comprende semántica ni dominio.
- Batería escrita por el autor; los límites se declaran en la fila del tablero.

## Fuentes

ISO/IEC/IEEE 29148:2018 (requisitos no ambiguos y verificables).
