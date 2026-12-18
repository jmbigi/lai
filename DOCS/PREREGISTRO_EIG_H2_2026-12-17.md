# Pre-registro H2 — política EIG top-k por utilidad (2026-12-17)

**Reglas:** 12, 15, 16, 17, 18. **Requisito:** REQ-054 / REQ-055 (categoría 15, nota 78).
**Estado:** escrito antes de evaluar la muestra holdout.

## 1. Contexto (sin ocultar)

H1 (umbral `eig > 0.3 || relevancia >= 0.5`) fue falsada en n=80 de
desarrollo (`DOCS/MEDICION_EIG_AB_2026-12-17.md`: 47/80 vs baseline 59/80).
En un escaneo exploratorio de desarrollo (declarado, no confirmatorio) se
observó que ordenar las 16 herramientas por utilidad
`U = relevancia + λ·EIG` con λ∈[0,1,2] daba el mismo top-5 y superaba al top-5
léxico en esa muestra (equivalente puro 63/80 vs 61/80; con esenciales
75/80 vs 71/80). λ=0.25 se fija antes de mirar el holdout.

## 2. Hipótesis H2

Reemplazar en `ToolRAGService::select_tools` (rama Active Inference) el
umbral por: ordenar las herramientas de `TOOL_LABELS` por
`U = P(relevante|consulta) + 0.25 * EIG` (empates: mayor relevancia, luego
nombre), seleccionar las `min(max_tools, 5)` mejores y mantener la unión
posterior con las herramientas esenciales y el límite `max_tools`.

**Mecanismo activo:** `used_active_inference == true`, `eig_values` finitos para
las 16 herramientas en todos los casos.

## 3. Muestra de confirmación (holdout)

- **n=80 prompts nuevos** (16 herramientas × 5, ES/EN, redacción distinta a la
  muestra de desarrollo), escritos antes de ejecutar la evaluación en
  `tests/active_inference_h2.rs`; no se usan para elegir hiperparámetros.
- **Baseline estático:** top-5 por `probabilities` (relevancia léxica) sobre
  las mismas 16 herramientas, unido con las 5 esenciales.
- **Tratamiento:** `select_tools` con la nueva política (top-5 utilidad unido
  con esenciales).
- **Métricas:** hit sobre el conjunto ofrecido (incluye esenciales), tamaño
  medio del conjunto ofrecido, IC95 Wilson de hit.

## 4. Predicción y falsación

- `hit(tratamiento) >= hit(baseline)` en el holdout n=80.
- `tamaño_medio(tratamiento) <= tamaño_medio(baseline) + 0.5` (misma
  construcción top-5 + esenciales; no se acepta ganar a costa de inflar).
- Mecanismo activo 80/80.
- **Falsación:** si el tratamiento pierde contra el baseline o infla el tamaño
  más allá del margen, se revierte la política y se documenta el resultado
  negativo sin subir la categoría 15.

## 5. Límites

- Prompts sintéticos escritos por el autor; no es tráfico real.
- Evalúa selección sobre 16 herramientas, no tool calling del LLM.
- Si H2 confirma, la categoría 15 puede subir 78→80 (A/B pre-registrado n=160
  dev+holdout con mecanismo activo); se documentará el límite sintético.

## 6. Fuentes

Friston et al. 2017 DOI:10.1162/NECO_a_00912; Da Costa et al. 2020
DOI:10.1016/j.jmp.2020.102447; TinyAgent arXiv:2409.00608.
