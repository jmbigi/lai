# Medición — Lint de requisitos con especificaciones reales (censo n=42) — 2026-12-19

**Categoría:** 2 — Comprensión de requisitos y especificación (80→83).
**Reglas:** 10, 12, 15, 17, 18, 22, 24.
**Pre-registro:** `DOCS/PREREGISTRO_REQUISITOS_REALES_2026-12-19.md`.
**Alcance:** `planner.rs` (`analyze_requirement_document`, placeholders por
token) sobre `.docs/requirements/REQ-*.md`; sin modelo ni cloud; determinista.

## Corpus real (censo n=42)

- **n=42** documentos `REQ-*.md` de `.docs/requirements/` (excluidos `README.md`
  y `PLANTILLA.md`). No es una muestra aleatoria: es el censo de requisitos
  del proyecto.
- Enunciado normativo: `## Requisito` 19, `## Descripción` 21,
  `## Objetivo general` 2.
- Criterios de aceptación: sección en **42/42** (`Criterios de aceptación` 28,
  variante `(MoSCoW)` 12, `de REQ-060` 1, `de REQ-061` 1); **criterios
  medibles con lista 39/42** — 3 requisitos en estado `Deprecado` (ver
  `.docs/requirements/README.md`) declaran `N/A - Requisito deprecado`.
- Trazabilidad/referencias de implementación: **42/42** (`Trazabilidad` 30,
  `Referencias de implementación` 12).

## Cambio realizado

1. `analyze_requirement_text`: placeholders por **token exacto**
   (`TODO` en mayúsculas, `TBD`/`tbd`, `FIXME`/`fixme`, `XXX` en mayúsculas,
   `???`). Evita falsos positivos reales: la palabra española «Todo»
   (p. ej. «Todo requisito aprobado…») y la convención `REQ-XXX.md`/`REQ-XXX`.
2. Nueva API pública `analyze_requirement_document(markdown) ->
   RequirementDocumentAnalysis`: quita frontmatter YAML, extrae el enunciado
   (`Requisito` > `Descripción` > `Objetivo general` > primer párrafo tras H1),
   detecta sección de criterios y de trazabilidad/referencias.
   - `has_acceptance_criteria`: sección de criterios presente y no vacía
     (42/42; incluye deprecados con N/A).
   - La supresión de `sin-criterio` exige **criterios medibles** (elementos de
     lista/checkbox, 39/42); un «N/A - Requisito deprecado» no silencia el
     aviso. La supresión de `sin-objetivo` exige sección de
     trazabilidad/referencias con rutas o símbolos.
3. Tests nuevos: `lai_rust/tests/requirements_document_analysis.rs` (9 tests) y
   `lai_rust/tests/requirements_real_corpus.rs` (censo real n=42 con H1–H11).

## Resultado antes / después (comandos reales, 2026-12-19)

- **Antes** (`analyze_requirement_text` sobre el enunciado extraído; primera
  versión de `requirements_real_corpus`):
  `n=42 empty_stmt=0 any_warning=8/42=0,190`,
  `codes={"placeholder":1,"sin-criterio":2,"sin-objetivo":1,"vago":5}`:
  - `placeholder` (1): `REQ-003` (`Todo requisito … REQ-XXX.md … REQ-XXX`).
  - `sin-objetivo` (1) + `sin-criterio` (1): `REQ-012`.
  - `sin-criterio` (1): `REQ-016`.
  - `vago` (5): `REQ-047`, `REQ-052`, `REQ-054`, `REQ-060`, `REQ-061`.
- **Después** (`analyze_requirement_document`):
  `AFTER resumen n=42 empty_stmt=0 criteria=42 trace=42 any_warning=5 codes={"vago":5}`.
  `placeholder=0`, `vacio-corto=0`, `sin-objetivo=0`, `sin-criterio=0`;
  `any_warning=5/42=0,119` (todos `vago`).
  - Reducción: 8/42 → 5/42 (19,0 % → 11,9 %); eliminados 4 avisos
    estructurales/placeholder en 3 documentos reales.

## Predicciones pre-registradas vs observado

| # | Hipótesis | Predicción / umbral | Observado | Veredicto |
|---|---|---|---|---|
| H1 | Extracción no vacía | 42/42 (≥40) | 42/42 | CUMPLE |
| H2 | Sección de criterios detectada | 42/42 (≥40) | 42/42 (medibles 39/42) | CUMPLE |
| H3 | Trazabilidad/referencias detectada | 42/42 (≥40) | 42/42 | CUMPLE |
| H4 | `placeholder` antes ≥1 | ≥1/42 | 1/42 (REQ-003) | CUMPLE |
| H5 | `placeholder` después =0 | 0/42 | 0/42 | CUMPLE |
| H6 | `vacio-corto` después =0 | 0/42 | 0/42 | CUMPLE |
| H7 | `sin-*` antes ≥1 | ≥1/42 | 3 instancias / 2 docs | CUMPLE |
| H8 | `sin-*` después =0 | 0/42 | 0/42 | CUMPLE |
| H9 | `vago` después ≤4/42 | 1–3, umbral ≤4 | **5/42 = 0,119** | **NO CUMPLE (negativo)** |
| H10 | Cualquier aviso después ≤4/42 | ≤4/42 | **5/42 = 0,119** | **NO CUMPLE (negativo)** |
| H11 | Controles de mecanismo | todos avisan/no avisan según caso | cumple | CUMPLE |

Notas de ejecución: el primer detector de criterios exigía lista y dio 39/42
(H2 falló por los 3 deprecados con `N/A`); se separó «sección presente» de
«criterios medibles» y se documentó (H2 42/42; supresión solo con criterios
medibles 39/42). **H9/H10 no se ajustaron post-hoc** (Regla 18): el negativo se
publica tal cual.

## Auditoría manual de los 5 `vago` (no se ajustó el heurístico)

| Doc | Término | Contexto real | Juicio |
|---|---|---|---|
| REQ-047 | `etc` | `(read_file, write_file, edit, bash, grep, repo_map, etc.)` | señal léxica; lista de ejemplos, dudoso |
| REQ-052 | `mejora` | «sin presentar el resultado como mejora del benchmark» | **FP contextual** (sustantivo en cláusula negativa) |
| REQ-054 | `mejora` | columna obligatoria «siguiente mejora» | **FP contextual** (etiqueta de campo) |
| REQ-060 | `mejora` | «mejora o iguala de forma no inferior…» con latencia/coste medidos | borderline / FP parcial |
| REQ-061 | `mejorar` | «Medir y mejorar de forma honesta…» con campaña n≥30 y criterios | TP parcial (objetivo abierto) |

Al menos **2 FP contextuales claros** (REQ-052, REQ-054) y 1 borderline
(REQ-060) son la causa principal de H9/H10 > 0,10: el heurístico léxico no
distingue «mejora» como etiqueta/negación de un objetivo vago. No se parchea
sobre el mismo corpus sin holdout pre-registrado.

## Validación (comandos ejecutados, 2026-12-19)

- `cargo test --test requirements_ambiguity_battery -- --nocapture` → **2
  passed**; `requisitos n=32: recall=1.000 (16/16) IC95=[0.806,1.000]
  fpr=0.000 (0/16) accuracy=1.000`.
- `cargo test --test requirements_document_analysis` → **9 passed** (incluye
  `TODO/TBD/FIXME/XXX/???` exactos, no «Todo»/`REQ-XXX`, fallback Descripción/H1,
  variantes MoSCoW/de REQ-060 y `Referencias de implementación`, N/A deprecado
  no medible, controles).
- `cargo test --test requirements_real_corpus -- --nocapture` → **1 passed**;
  `AFTER resumen … criteria=42 trace=42 any_warning=5 codes={"vago":5}`;
  imprime `H9/H10 pre-registrado (<=4/42): observado 5/42 → NO CUMPLE — negativo documentado`.
- `cargo test --lib planner` → **17 passed** (812 filtered).
- `cargo clippy --all-targets -- -D warnings` → OK; `cargo fmt --check` → OK.

## Límites honestos (por qué #2 sube 80→83, no más)

- Corpus del propio proyecto (42 docs, autores del mismo repo): validez
  interna; no generalización externa ni a especificaciones de terceros.
- Heurística léxico-estructural: sin comprensión semántica; persiste
  desambiguación contextual (`vago` 5/42 con ≥2 FP claros) y H9/H10 falló.
- Extracción dependiente de convenciones markdown (encabezados `##`); 3
  requisitos deprecados con criterios `N/A` (no medibles).
- Sin modelo/LLM por diseño (Regla 0/27); el corpus no incluye `SPEC.md`
  generado ni specs externas.
- Siguiente: desambiguación contextual de términos vagos con holdout
  separado/externo y pre-registro; ampliar a `SPEC.md`/terceros y comprobar
  criterios por contenido, no solo por lista.

## Archivos

- `lai_rust/src/planner.rs` (`RequirementDocumentAnalysis`,
  `analyze_requirement_document`, `find_placeholders`, detección documental)
- `lai_rust/tests/requirements_document_analysis.rs` (9 tests)
- `lai_rust/tests/requirements_real_corpus.rs` (censo n=42, H1–H11)
- `DOCS/PREREGISTRO_REQUISITOS_REALES_2026-12-19.md` (pre-registro)
- `DOCS/PUNTAJES_PROGRAMACION_AUTONOMA.md` (#2 80→83 + historial)
- `DOCS/CAMBIOS_2026-12-18_REGLA26_MODELO_PEQUENO_INTELIGENTE.md` (Addendum 10)
- `DOCS/README.md` (índice)
