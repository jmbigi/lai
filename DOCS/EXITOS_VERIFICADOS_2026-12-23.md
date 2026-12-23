# Éxitos verificados — 2026-12-23 (sin exagerar)

**Reglas:** 12, 18, 21, 22, 24. **Criterio:** solo se lista como éxito lo que
tiene medición local con denominador y comparación; los empates y negativos se
listan aparte.

## 1. Éxito principal: currículo de IA (adaptador 1.5B)

- **Antes:** base 1.5B **14/40** en 40 instancias retenidas de 4 familias de
  funciones de IA (evaluación 4-bit NF4 emparejada con el entrenamiento).
- **Después:** adaptador QLoRA **40/40** (+26, +65 pp).
- **McNemar exacto:** base-only 0, adaptador-only 26, **p = 2,98e-8**;
  IC 95 % Wilson para 40/40: [0,912, 1,000].
- Por familia (4-bit): linear 0→10, relu 4→10, sgd 10→10, mlp 0→10.
- **Corrección honesta:** la medición inicial en fp16 dio 15/40 → 31/40 con
  “regresión” mlp 5→1; era un **artefacto de precisión** (base fp16 vs
  adaptador entrenado sobre base 4-bit). Con 4-bit el adaptador da 40/40.
  También se reforzaron los checks (`isinstance(list)` + longitud exacta) y se
  re-midió: mismos 14/40 y 40/40.
- **OOD (test nuevo, 60 tareas):** en las 4 familias entrenadas con formas
  mayores, base **16/40** → adaptador **40/40** (p=1,19e-7; incluye MLP 3–5
  entradas/3–5 ocultas/1–3 salidas, nunca visto en train). En 2 familias
  nuevas, base **8/20** → adaptador **0/20** (p=0,0078): **negativo de
  transferencia** publicado.
- **Corrección v2 (6 familias):** al añadir `softmax` y `layernorm_forward` y
  ampliar formas, el OOD-B (60 tareas nuevas) dio base **24/60** → v1
  **40/60** → **v2 60/60**; v2 vs v1 McNemar **p=1,91e-6**; sin regresión en
  las 4 familias originales y `softmax`/`layernorm` 10/10. El olvido de v1 se
  corrige ampliando el currículo.
- **Alcance:** capacidad de implementar las familias entrenadas (incluso OOD
  de formas); **no** es generalización a funciones arbitrarias ni a SWE.
- Evidencia: `DOCS/MEDICION_CURRICULUM_IA_2026-12-23.md`,
  `DOCS/MEDICION_CURRICULUM_OOD_2026-12-23.md`,
  `DOCS/MEDICION_CURRICULUM_V2_2026-12-23.md`,
  `experiments/ai_curriculum/results/{base_4bit,adapter_4bit,base_ood_4bit,adapter_ood_4bit,base_oodb_4bit,v1_oodb_4bit,v2_oodb_4bit}.json`.

## 1b. Éxito de conocimiento avanzado de IA (nota 13: 60→65)

- **Antes:** base 1.5B 4-bit **30/96** en 96 tareas retenidas de **12 familias
  de IA/Deep Learning** (atención, cross-entropy, conv2d, pooling, métricas,
  positional encoding y primitivas).
- **Después:** adaptador QLoRA **96/96** (+68,8 pp).
- McNemar exacto: base-only **0**, adaptador-only **66**, **p=2,71e-20**;
  IC 95 % Wilson [0,962–1,000]; sin regresión (`softmax` 7→8,
  `sgd_step` 8→8).
- **Alcance:** capacidad sintética de esas 12 familias, un modelo y un seed;
  **test saturado 96/96**; no es SWE (categoría 14 sigue en 45).
- Evidencia: `DOCS/MEDICION_IA_AVANZADA_2026-12-23.md`,
  `experiments/ai_advanced/results/{base_test,adapter_test}.json`.

## 2. Éxito de mecanismo: jerarquía n=30

- A/B pre-registrado plano vs jerárquico: **30/30 en ambos**, 240 vs 60
  peticiones, **0 fallbacks**; el árbol se ejecuta completo.
- **No** hubo ventaja de calidad en tareas de un archivo; se declara como
  mecanismo verificado, no como superioridad.
- Evidencia: `DOCS/MEDICION_PLANIFICACION_AB_N30_2026-12-23.md`.

## 3. Éxito de medición: evaluar bien cambió el resultado

- Base 1.5B pasó de **1/3 a 3/3** al usar el chat template, mover los tensores
  al device y aclarar la especificación (Python estándar, listas, fórmula).
- Es una mejora de **validez de evaluación**, no de capacidad del modelo.
- Evidencia: `DOCS/MEDICION_DESAFIOS_IA_2026-12-23.md`.

## 4. Éxito de eficiencia: preflight de capacidad

- `attn_only` (2 162 688 parámetros) se omitió antes de gastar GPU
  (<50 % de 8 798 208 del mejor).
- Evitó repetir el fallo del ciclo 21 (2,93 M → id 13→3, p=0,002).
- Evidencia: `DOCS/CAMBIOS_2026-12-23_ESTRATEGIA_CAPACIDAD.md`.

## 5. Evidencia previa (no de esta sesión)

- v10 de especialización: **3/192 → 24/192** OOD, McNemar p=2e-5, 3/3 semillas
  en L2. Es el antecedente fuerte; no se mezcla con las corridas de hoy.

## 6. Negativos y empates (también documentados)

- Conocimiento LAI (20 Q&A, 200 pasos): base **1/8** → adaptador **0/8**.
- Especialización mixta/receta (24 ejemplos): base, adaptador, enfocado y 3B =
  **4/21**, 0 discordancias.
- Transferencia OOD a familias nuevas: base **8/20** → adaptador v1 **0/20**
  (`softmax` 8→0, `layernorm` 0→0); la especialización estrecha degrada
  funciones no entrenadas.
- **Corrección con v2:** el mismo tipo de test (OOD-B) da v1 40/60 → v2 60/60,
  con `softmax` y `layernorm` 10/10; el negativo se corrige ampliando el
  currículo, no ocultándolo.
- Servicio: 2 aceptados / 19 rechazados; casi-acierto ciclo 22 no promovido;
  hipótesis agotadas y bug `NoneType.get` corregido; servicio detenido para
  revisión.

## 7. ¿Se está entrenando IA en modelos locales ahora?

- **Sí se entrenó** un adaptador local sobre funciones de IA (currículo) y dio
  la mejora de §1.
- **Ahora mismo no hay entrenamiento continuo**: el servicio se detuvo tras
  agotar hipótesis y corregir el bug; requiere nuevas hipótesis/revisión.
- **No** se entrenó conocimiento factual con éxito: ese brazo falló (§6).

## 8. Qué falta para no exagerar

- Repetir el currículo con **3 semillas**, ampliar familias y usar un **OOD-C
  más difícil** (OOD-B quedó saturado 60/60).
- n≥30 por familia y IC; publicar también los negativos (transferencia v1
  8/20 → 0/20 ya publicado y corregido por v2).
- No declarar capacidad general ni SWE a partir de este currículo.

Assisted-by: DeepSeek V4.1 Flash (opencode)
Revisado-por: pendiente de revisión humana
