---
id: REQ-006
titulo: Verificación automática de metarreglas
estado: Aprobado
prioridad: P1
version: 1.0
fecha_creacion: 2026-12-03
responsable: Operador de lai
---

# REQ-006 — Verificación automática de metarreglas

## Contexto

Una adopción de reglas sin verificación se degrada en documentación muerta. El
proyecto necesita un chequeo reproducible que falle si falta un artefacto, una
regla, una referencia o si aparece un secreto/placeholder.

## Requisito

`scripts/check_metarules.py` debe validar los artefactos de gobernanza y
ejecutarse en `make check` y en pre-commit.

## Criterios de aceptación

- [x] Verifica la existencia de reglas, checklist, `opencode.json`, agentes,
      requisitos, lecciones, ADR y documento de cambio.
- [x] Verifica que el ruleset tenga 20 P0 y 38 P1.
- [x] Verifica que `AGENTS.md` enlace las metarreglas y que `CHECKLIST.md`
      apunte a `CHECKLIST_ENTREGA.md`.
- [x] Verifica que `Makefile` tenga `metarules` y que `check` lo incluya.
- [x] Verifica que `.pre-commit-config.yaml` tenga el hook.
- [x] Falla ante secretos de alta señal y `TODO:`/`FIXME:` en archivos de
      producción modificados; la deuda legacy se reporta como warning.
- [x] `pre-commit run check-metarules --all-files` pasa. El target
      `make metarules` queda cableado, pero no se ejecutó en este entorno
      Windows porque `make` no está instalado.

## Trazabilidad

- `scripts/check_metarules.py` (`REQ-006`).
- `Makefile` — target `metarules`.
- `.pre-commit-config.yaml` — hook `check-metarules`.
- `CHECKLIST_ENTREGA.md` — uso obligatorio.

## Evidencia

| Fecha | Comando | Resultado |
|---|---|---|
| 2026-12-03 | `python scripts/check_metarules.py` | OK: 85 comprobaciones; 1 warning de deuda legacy preexistente. `python -m py_compile` también pasó. |
| 2026-12-03 | `pre-commit run check-metarules --all-files` | Passed. Requirió corregir `--min-confidence 90` (int) a `"90"` (string) en el hook `vulture`, que impedía validar toda la configuración. |

## Notas

El script no sustituye los tests de Rust/Python: solo comprueba la gobernanza.
La verificación completa sigue siendo `make check`.
