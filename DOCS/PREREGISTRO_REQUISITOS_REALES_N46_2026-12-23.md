# Pre-registro — Extensión del censo de requisitos reales a n=46 — 2026-12-23

**Reglas:** 10, 15, 18, 22, 24. **Categoría:** 2 (Requisitos y especificación).
**Motivo:** el 2026-12-23 se añadieron cuatro requisitos Borrador de Inferencia
Activa (`REQ-056`…`REQ-059`) para cerrar la trazabilidad que el roadmap y el
código ya citaban. El test pre-registrado
`real_requirements_corpus_document_analysis_n42`
(`lai_rust/tests/requirements_real_corpus.rs`) fijaba el censo en 42 y **falló**
en `make check` al encontrar 46, como guardián legítimo.

Este documento pre-registra la medición del corpus extendido **antes** de
ejecutarla y antes de ajustar el test. No se reescribe el pre-registro original
de n=42 (`DOCS/PREREGISTRO_REQUISITOS_REALES_2026-12-19.md`), que conserva su
validez para su corpus.

## Corpus

- **n=46** documentos `REQ-*.md` reales en `.docs/requirements/` (se excluyen
  `README.md` y `PLANTILLA.md`): los 42 anteriores + `REQ-056`, `REQ-057`,
  `REQ-058` y `REQ-059`, todos en estado Borrador y creados con la plantilla
  (contexto, requisito, criterios de aceptación medibles y trazabilidad).
- Es un **censo interno**, no una muestra aleatoria ni una validación externa.

## Predicciones pre-registradas

| # | Hipótesis / métrica | Umbral para n=46 | Predicción puntual |
|---|---|---|---|
| H1 | Extracción de enunciado no vacío | 46/46 | 46/46 |
| H2 | Sección de criterios detectada | ≥ 44/46 | 46/46 |
| H3 | Sección de trazabilidad/referencias detectada | ≥ 44/46 | 46/46 |
| H5 | `placeholder` después | = 0/46 | 0/46 |
| H6 | `vacio-corto` después | = 0/46 | 0/46 |
| H8 | `sin-objetivo` + `sin-criterio` después | = 0/46 | 0/46 |
| H9 | `vago` después | ≤ 5/46 | 5/46 (mismo absoluto observado en n=42) |
| H10 | Cualquier aviso después | = H9 | dominado por `vago` |
| H11 | Controles de mecanismo | ambiguo avisa; `TODO` real avisa; doc sin criterios avisa | se cumple |

## Regla de decisión (previa a la medición)

- Si falla H1/H2/H3, se corrigen los **documentos nuevos** (no el umbral): deben
  tener criterios y trazabilidad reales.
- Si H5/H6/H8 ≠ 0, se corrige el analizador o el documento culpable.
- **H9/H10:** el umbral absoluto se mantiene en 5 para no relajar el criterio
  del 10 % del pre-registro original. Si se observa 5/46 (10,9 %), se publica
  como **negativo documentado**; no se sube el umbral a 6 ni se elimina el
  aviso. No se ajusta el umbral después de ver el resultado.
- Los umbrales proporcionales H2/H3 se derivan del original (≥40/42 ≈ 95 %):
  ≥44/46 ≈ 95,7 %.

## Medición

```bash
cd lai_rust
cargo test --test requirements_real_corpus -- --nocapture
```

Única ejecución determinista; sin modelo ni cloud.

## Límites

Corpus interno del propio proyecto (validez interna, no generalización);
heurística léxico-estructural; `vago` requiere auditoría manual. Los cuatro
documentos nuevos son Borrador: su calidad de redacción no prueba capacidad del
producto, solo que el lint documental no genera falsos positivos nuevos.

## Fuentes

- ISO/IEC/IEEE 29148:2018 (requisitos no ambiguos y verificables).
- `DOCS/PREREGISTRO_REQUISITOS_REALES_2026-12-19.md` (n=42).
- `DOCUMENTACION_REGLAS.md` (Reglas 10, 15, 18, 22, 24).

Assisted-by: DeepSeek V4.1 Flash (opencode)
Revisado-por: pendiente de revisión humana
