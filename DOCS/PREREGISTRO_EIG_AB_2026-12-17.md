# Pre-registro — A/B inferencia activa vs heurística estática (WP3, 2026-12-17)

**Reglas:** 12, 15, 16, 17, 18.
**Requisito:** REQ-054 (categoría 15, nota 78).
**Estado:** escrito antes de implementar y medir.

## 1. Pregunta

En la selección de herramientas para consultas etiquetadas, ¿la selección
basada en inferencia activa (EIG exacto sobre POMDP binario por herramienta)
incluye la herramienta esperada al menos tan bien como una heurística estática
de palabras clave, con un conjunto seleccionado igual o más pequeño?

## 2. Diseño

- **Muestra:** 80 prompts etiquetados (16 herramientas de `TOOL_LABELS` × 5; subconjunto
  de `lai_rust/tests/tool_call_accuracy.rs`), sin modelo ni red.
- **Baseline estático:** top-k por `tool_relevance_prior` (misma función de
  relevancia léxica), con k = tamaño medio del tratamiento (o k=5 fijo,
  pre-registrado: **k=5**).
- **Tratamiento:** `ToolRAGService` con clasificador deshabilitado y
  `enable_active_inference=true` (EIG exacto + umbral/relevancia actual).
- **Métricas:** hit@k de la herramienta esperada; tamaño medio de selección;
  IC95 de Wilson para hit.
- **Mecanismo activo:** `used_active_inference == true` y `eig_values` con
  valor finito para las 16 herramientas en los 80 casos; el test falla si el
  tratamiento no ejecuta EIG.
- Fuentes: Friston et al. 2017 (DOI:10.1162/NECO_a_00912), Da Costa et al.
  2020 (DOI:10.1016/j.jmp.2020.102447), TinyAgent arXiv:2409.00608.

## 3. Predicción

- `hit@5(tratamiento) >= hit@5(baseline)`.
- `tamaño_medio(tratamiento) <= tamaño_medio(baseline)` o el tratamiento
  iguala hit con un conjunto no mayor.
- Si el tratamiento falla en herramientas fuera de `TOOL_LABELS`, se reporta
  la cobertura como límite (no se oculta).

## 4. Falsación

Si el tratamiento obtiene menor hit@5 que el baseline o requiere más
herramientas para igualar, se refuta H1: no se cambia la configuración actual
de inferencia activa y no se sube la nota; se documenta el resultado.

## 5. Límites

- Prompts sintéticos escritos por el autor; no es tráfico real.
- Evalúa selección de subconjunto de 16 herramientas, no tool calling del LLM
  (medido aparte en n=105).
