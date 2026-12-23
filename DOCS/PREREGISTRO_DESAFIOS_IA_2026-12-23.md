# Pre-registro — Desafíos de IA para modelos locales (confirmatorio) — 2026-12-23

**Reglas:** 12, 15, 17, 18, 22, 24, 30. **Requisito:** REQ-062.
**Estado:** escrito antes de la campaña confirmatoria. El piloto del
2026-12-23 fue **exploratorio** y se etiqueta como tal; no cuenta como
confirmación.

## 1. Pregunta

¿El fine-tuning de un modelo local con desafíos de IA (implementar capas,
optimización, redes y arquitecturas) mejora su pass@1 en tareas de IA
**retenidas**, sin degradar el conocimiento previo?

## 2. Diseño

- **Corpus:** banco `experiments/ai_challenges/` con split `train` y `test`
  disjuntos. Para el confirmatorio se exige **n ≥ 30 tareas de test** con
  oráculo ejecutable (hoy hay 9; se ampliará antes de medir).
- **Brazos pareados:** base vs adaptador LoRA entrenado solo con `train`.
  Mismo prompt, chat template, semilla y presupuesto de generación.
- **Modelo:** local (0.5B–3B), sin cloud. Se registra modelo, cuantización,
  adaptador (SHA-256), dataset (SHA-256) y versión del banco.
- **Métrica principal:** pass@1 con `check` oculto (stub falla, referencia
  pasa; validado por `validate.py`).
- **Secundarias:** tasa de código válido, longitud, y control de olvido
  (Q&A/conocimiento general) con el mismo modelo.
- **Análisis:** McNemar exacto sobre pares; Wilson 95 % por brazo; n<30 =
  PRELIMINAR.

## 3. Predicción y falsación

- **H1:** el adaptador supera a la base en pass@1 en tareas de IA retenidas.
- **Falsación:** si `adapted_only ≤ base_only` con p ≥ 0,05, o si el control de
  olvido empeora >1 pp, **se rechaza** la hipótesis y se publica el resultado
  negativo. No se re-ajusta el umbral ni se elige el mejor checkpoint mirando
  el test.
- **H0:** sin diferencia; un resultado no concluyente se publica como tal.

## 4. Control de olvido y sanidad

- El adaptador no puede usar el split test para entrenar ni para early
  stopping.
- Se compara también contra el adaptador agresivo (más lr/épocas) para medir
  olvido; si degrada, se documenta.
- Se verifica que el stub del banco falla y la referencia pasa antes de
  cualquier corrida.

## 5. Límites

- El banco es de tareas pequeñas de un archivo; mide implementación de
  funciones de IA, no entrenamiento de modelos grandes ni investigación
  abierta.
- Validez interna (tareas del propio proyecto), no generalización externa.
- Con n=9 y 6 ejemplos de train, los pilotos son PRELIMINAR/exploratorios.

## 6. Fuentes

- Regla Primera (objeto IA/agentes/arneses) y REQ-062.
- LoRA (arXiv:2106.09685), QLoRA (arXiv:2305.18403), LIMA (arXiv:2305.11206),
  Deduplicating Training Data (arXiv:2107.06499).
- `experiments/ai_challenges/`, `experiments/ai_knowledge/`.

Assisted-by: DeepSeek V4.1 Flash (opencode)
Revisado-por: pendiente de revisión humana
