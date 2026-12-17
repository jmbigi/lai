---
id: REQ-054
titulo: Tablero de 20 categorías para programación autónoma avanzada
estado: Implementado
prioridad: P1
version: 1.0
fecha_creacion: 2026-12-15
responsable: Operador de lai
---

# REQ-054 — Tablero de 20 categorías para programación autónoma avanzada

## Contexto

Las capacidades de programación autónoma se describían en documentos de cambio
y tablas parciales, pero no existía una vista única, honesta y mantenida que
cubriera exactamente 20 dimensiones y justificara las notas bajas. Sin esa
vista, una capacidad podía parecer madura por la existencia de código aunque no
tuviera evidencia de extremo a extremo.

## Requisito

lai debe mantener `DOCS/PUNTAJES_PROGRAMACION_AUTONOMA.md` con exactamente 20
categorías, cada una con una nota entera 0–100, evidencia local verificable,
causa de la nota y siguiente mejora; las notas <80 deben justificarse y las <60
deben declarar un bloqueo.

## Criterios de aceptación

- [x] El tablero tiene exactamente 20 categorías y una escala explícita
      0–20/21–40/41–60/61–79/80–89/90–100.
- [x] Cada fila incluye evidencia local, límite/causa y siguiente mejora.
- [x] Toda nota <80 justifica la causa raíz y la condición de subida.
- [x] Toda nota <60 declara un bloqueo y un experimento falsable.
- [x] La fecha `Última actualización` no supera 30 días y se revisa en cada
      cambio que afecte una categoría.
- [x] `scripts/check_autonomy_scores.py` falla ante filas incompletas, notas
      fuera de rango, duplicados, falta de justificación o revisión vencida.
- [x] `make autonomy-scores` está incluido en `make check` y en pre-commit.
- [x] `DOCUMENTACION_REGLAS.md` contiene la Regla 21; `README.md`, `AGENTS.md`,
      `CHECKLIST_ENTREGA.md` y `CHANGELOG.md` la resumen.

## Trazabilidad

- `DOCS/PUNTAJES_PROGRAMACION_AUTONOMA.md` — tablero canónico (`REQ-054`).
- `scripts/check_autonomy_scores.py` — verificador determinista (`REQ-054`).
- `Makefile` — target `autonomy-scores` y `check`.
- `.pre-commit-config.yaml` — hook `check-autonomy-scores`.
- `DOCUMENTACION_REGLAS.md` — Regla 21.
- `DOCS/INVESTIGACION_EVALUACION_AGENTES_2026-12-15.md` — fuentes externas.
- `DOCS/CAMBIOS_2026-12-15_REGLA21_PUNTAJES.md` — cambio antes/después.

## Evidencia

| Fecha | Comando | Resultado |
|---|---|---|
| 2026-12-15 | `python3 scripts/check_autonomy_scores.py` | OK: 20 categorías, notas 0–100, justificaciones y fecha vigentes |
| 2026-12-15 | `python3 scripts/check_metarules.py` | OK: 122 comprobaciones de gobernanza y trazabilidad |
| 2026-12-15 | `python3 scripts/check_docs_index.py` | OK: 196 documentos indexados |
| 2026-12-15 | `cargo test --quiet` | 756 passed, 0 failed, 14 ignored; integración OK |
| 2026-12-15 | `python3 -m pytest tests/ -q` | 160 passed, 9 skipped |
| 2026-12-15 | `pre-commit run check-autonomy-scores --all-files` | Passed |

## Notas

El tablero es una estimación local y conservadora; no sustituye las mediciones
SWE, los tests ni las campañas pre-registradas. Las cifras externas se citan
solo como marco metodológico.
