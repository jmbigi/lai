# Pre-registro — Validación del lint de requisitos con especificaciones reales (cat. 2) — 2026-12-19

**Reglas:** 12, 15, 17, 18, 22, 24. **Categoría:** 2 (Requisitos y especificación, 80).
**Objetivo:** validar el lint determinista `analyze_requirement_text` sobre las
especificaciones reales del repositorio y medir falsos positivos en uso, tal
como pedía el tablero («Validar con especificaciones reales y medir falsos
positivos en uso»). Sin modelo ni cloud; determinista.

## Corpus (censo, no muestra aleatoria)

- **n=42** documentos `REQ-*.md` reales en `.docs/requirements/` (se excluyen
  `README.md` y `PLANTILLA.md`). Es un censo de los requisitos del proyecto,
  no instancias independientes de terceros.
- Secciones normativas observadas en la caracterización: `## Requisito` (19),
  `## Descripción` (21), `## Objetivo general` (2). Criterios de aceptación:
  42/42 (`Criterios de aceptación`, variante `(MoSCoW)` 12, variantes
  `de REQ-060/061` 2). Referencias de implementación: `## Trazabilidad` (30),
  `## Referencias de implementación` (12).
- Marcadores de plantilla observados: `REQ-XXX` (convención de nombre) y la
  palabra española «Todo» (p. ej. «Todo requisito aprobado…»), que la
  normalización a minúsculas de la heurística actual puede confundir con
  placeholders `TODO`/`XXX`.

## Unidad de análisis y definición de acierto

- **Antes**: `analyze_requirement_text(enunciado)` sobre el enunciado
  extraído (sección `Requisito` > `Descripción` > `Objetivo general`, o primer
  párrafo tras el título H1 si no hay sección; se quita el frontmatter YAML y
  se colapsa el espacio en blanco).
- **Después**: nueva `analyze_requirement_document(markdown)` que extrae el
  enunciado con la misma prioridad, detecta secciones de criterios y
  trazabilidad/referencias, y suprime `sin-criterio`/`sin-objetivo` si el
  documento aporta esos elementos; además corrige el detector de placeholders
  (token exacto `TODO`/`TBD`/`FIXME`/`XXX` o `???`, con sensibilidad a
  mayúsculas y sin marcar `REQ-XXX` ni «Todo» español).
- Los 42 documentos son especificaciones normativas estructuradas con
  criterios; se espera: sin `vacio-corto`, sin `placeholder`, sin
  `sin-criterio`/`sin-objetivo` tras el análisis documental. `vago` se mide y
  audita manualmente caso por caso (puede ser un hallazgo real si el enunciado
  usa términos sin cota).

## Predicciones pre-registradas

| # | Hipótesis / métrica | Umbral de éxito | Predicción puntual |
|---|---|---|---|
| H1 | Extracción de enunciado no vacío | ≥ 40/42 | 42/42 |
| H2 | Sección de criterios detectada | ≥ 40/42 | 42/42 |
| H3 | Sección de trazabilidad/referencias detectada | ≥ 40/42 | 42/42 |
| H4 | `placeholder` antes de corregir | — | ≥ 1/42 (por «Todo» y/o `REQ-XXX`) |
| H5 | `placeholder` después de corregir | = 0/42 | 0/42 |
| H6 | `vacio-corto` después | = 0/42 | 0/42 |
| H7 | `sin-objetivo` + `sin-criterio` antes | — | ≥ 1/42 combinadas |
| H8 | `sin-objetivo` + `sin-criterio` después | = 0/42 | 0/42 |
| H9 | `vago` después | ≤ 4/42 (≤ 0,10) | 1–3/42; se audita manualmente |
| H10 | Cualquier aviso después | ≤ 4/42 (≤ 0,10) | dominado por `vago` |
| H11 | El mecanismo puede fallar (controles) | control ambiguo avisa; `TODO` real avisa; doc sin criterios/trazabilidad con tarea de código avisa | todo se cumple |

Regla de decisión: si falla H1/H2/H3 se corrige el extractor estructural; si
falla H4/H5 se corrige el detector de placeholders; si falla H8 se corrige la
supresión documental. Si falla H9/H10 (>10 % de avisos `vago`/cualquiera), se
**publica el resultado negativo** sin ajustar el umbral post-hoc en el mismo
corpus; la nota no sube por encima de lo que soporte la evidencia.

## Medición y límites previstos

- Ejecución única y determinista; `cargo test --test requirements_real_corpus
  -- --nocapture` (antes con el analizador actual y después con el nuevo).
- Corpus interno del propio proyecto (autores del mismo repo): validez interna,
  no generalización externa; la heurística sigue siendo léxico-estructural y no
  comprende semántica ni dominio; `vago` requiere auditoría manual; no se
  comparan especificaciones de terceros.

## Fuentes

- ISO/IEC/IEEE 29148:2018 (requisitos no ambiguos y verificables).
- `DOCS/MEDICION_REQUISITOS_AMBIGUEDAD_2026-12-17.md` (batería previa n=32).
- `DOCUMENTACION_REGLAS.md` (Reglas 12, 15, 17, 18, 22, 24).
