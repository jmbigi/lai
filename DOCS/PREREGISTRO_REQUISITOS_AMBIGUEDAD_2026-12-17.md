# Pre-registro — lint de ambigüedad de requisitos (WP1, 2026-12-17)

**Reglas:** 12, 15, 16, 17, 18.
**Requisito:** REQ-054 (categoría 2, nota 75).
**Estado:** escrito antes de implementar y medir.

## 1. Pregunta

¿Puede un analizador determinista (sin LLM) detectar requisitos ambiguos o no
verificables antes de planificar, con alta sensibilidad y baja tasa de falsos
positivos en una batería etiquetada?

## 2. Mecanismo propuesto

Función determinista `analyze_requirement_text(task) -> Vec<RequirementWarning>`
en `planner.rs` que marca: texto vacío/corto; términos vagos ES/EN
(`mejorar`, `adecuado`, `rápido`, `etc`, `some`, `maybe`, `optimize`, ...);
ausencia de criterio de aceptación/ejemplo verificable en tareas de código;
falta de archivo/símbolo objetivo; placeholders (`TBD`, `TODO`, `???`).
Se integra en `Spec::to_markdown` (sección de avisos solo si existen) y en
`create_plan_from_task` para mostrar avisos en modo determinista.

**Justificación:** ISO/IEC/IEEE 29148 exige requisitos no ambiguos y
verificables; la detección determinista evita que un modelo invente supuestos
sobre un enunciado vago. Referencia: ISO/IEC/IEEE 29148:2018.

## 3. Diseño y métricas

- Batería etiquetada de **n=32** especificaciones (16 ambiguas, 16 claras; ES
  e EN) en `lai_rust/tests/requirements_ambiguity_battery.rs`.
- Métricas: sensibilidad/recall sobre ambiguas, tasa de falsos positivos sobre
  claras, exactitud global.
- Test e2e adicional: `Spec::new("mejorar el código").to_markdown()` incluye la
  sección de avisos; un requisito claro y completo no incluye avisos.
- Comprobación de mecanismo: el test falla si el analizador devuelve siempre
  vacío (para eso exige recall>0).

## 4. Predicción

- Recall de ambiguas ≥ 0.85 (≥ 14/16).
- Falsos positivos sobre claras ≤ 0.10 (≤ 2/16).
- Exactitud ≥ 0.85 (≥ 28/32).

## 5. Falsación

Si no se cumple alguna de las tres predicciones, no se sube la nota de la
categoría 2 y se documenta el resultado; no se ajustan los umbrales tras ver
los resultados.

## 6. Límites

- Heurística léxica ES/EN; no comprende semántica ni dominio.
- La batería la escribe el autor (posible sesgo de vocabulario).
- No sustituye revisión humana; solo señala riesgo antes de planificar.
