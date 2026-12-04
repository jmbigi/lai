---
id: REQ-003
titulo: Trazabilidad requisito ↔ código
estado: Aprobado
prioridad: P1
version: 1.0
fecha_creacion: 2026-12-03
responsable: Operador de lai
---

# REQ-003 — Trazabilidad requisito ↔ código

## Contexto

better-project exige que cada requisito tenga un identificador estable y que el
código que lo implementa lo referencie. Sin trazabilidad, una auditoría no puede
demostrar que el cambio pedido es el cambio hecho.

## Requisito

Todo requisito aprobado debe vivir en `.docs/requirements/REQ-XXX.md` y tener al
menos una referencia `REQ-XXX` en el código o en un documento de implementación
fuera del propio directorio de requisitos.

## Criterios de aceptación

- [x] Cada archivo `REQ-XXX-*.md` tiene frontmatter con `id`, `titulo`,
      `estado`, `prioridad`, `version`, `fecha_creacion`.
- [x] Cada `REQ-XXX` aprobado tiene al menos una referencia en código/docs.
- [x] No se referencia un requisito `Deprecado`.
- [x] `scripts/check_metarules.py` valida la estructura y la trazabilidad.
- [x] El índice `.docs/requirements/README.md` está actualizado.

## Trazabilidad

- `scripts/check_metarules.py` — validación de requisitos (`REQ-003`).
- `.docs/requirements/README.md` — esquema e índice.
- `DOCS/REGLAS_METAPROYECTOS.md` — P1.24/P1.25.

## Evidencia

| Fecha | Comando | Resultado |
|---|---|---|
| 2026-12-03 | `python scripts/check_metarules.py` | OK: 85 comprobaciones; 8 REQ con referencia de implementación; 1 warning de deuda legacy (`lai.py`/`lai_tools.py`). |

## Notas

Los requisitos `Borrador` pueden no tener referencia todavía; el validador solo
exige referencia para `Aprobado`/`Implementado`.
