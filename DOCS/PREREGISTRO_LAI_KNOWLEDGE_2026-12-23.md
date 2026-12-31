# Pre-registro — Conocimiento de LAI con RAG/fine-tuning (confirmatorio)

**Reglas:** 12, 17, 18, 22. **Estado:** escrito antes de la campaña
confirmatoria; el piloto de 20 ejemplos fue exploratorio.

## Pregunta

¿Responder preguntas sobre LAI con un modelo local mejora con (a) RAG sobre la
documentación versionada o (b) fine-tuning con ≥200 Q&A verificados, frente a
la base?

## Diseño

- **Brazos:** base; base + RAG; base + adaptador (si hay datos suficientes).
- **Corpus:** ≥30 preguntas retenidas, disjuntas del material de entrenamiento,
  con respuesta esperada y fuente (documento/sección).
- **Métrica principal:** acierto con rúbrica: definición correcta + cita de
  fuente; el scorer por keywords solo como filtro previo.
- **Secundarias:** tasa de respuestas con cita, alucinaciones detectadas,
  latencia y tokens.
- **Modelo:** local 1.5B–3B; sin cloud.
- **Análisis:** McNemar exacto pareado; Wilson 95 %; n<30 PRELIMINAR.

## Predicción y falsación

- H1: RAG mejora el acierto con cita frente a la base.
- H2: el fine-tuning con ≥200 Q&A mejora o empata sin degradar el control.
- Se rechaza si `adapted_only ≤ base_only` con p≥0,05 o si aumentan las
  alucinaciones. Los negativos se publican.

## Límites

Validez interna; el conocimiento de LAI cambia con el tiempo; RAG debe
versionarse. No se declara capacidad sin medir.

## Fuentes

`DOCUMENTACION_REGLAS.md`, `AGENTS.md`, `README.md`,
`DOCS/ARQUITECTURA_TECNICA_LAI.md`, ADR; LoRA/QLoRA/LIMA/RAG
(arXiv:2005.11401).

Assisted-by: DeepSeek V4.1 Flash (opencode)
Revisado-por: pendiente de revisión humana
