# Éxitos verificados — 2026-12-23 (sin exagerar)

**Reglas:** 12, 18, 21, 22, 24. **Criterio:** solo se lista como éxito lo que
tiene medición local con denominador y comparación; los empates y negativos se
listan aparte.

## 1. Éxito principal: currículo de IA (adaptador 1.5B)

- **Antes:** base 1.5B **15/40** en 40 instancias retenidas de 4 familias de
  funciones de IA.
- **Después:** adaptador QLoRA **31/40** (+16, +40 pp).
- **McNemar exacto:** base-only 4, adaptador-only 20, **p = 0,00154**.
- Por familia: linear 0→10, relu 0→10, sgd 10→10, **mlp 5→1** (regresión
  publicada).
- **Alcance:** mismas familias con valores/instancias ocultas; **no** es
  generalización a funciones nuevas ni a SWE.
- Evidencia: `DOCS/MEDICION_CURRICULUM_IA_2026-12-23.md`,
  `experiments/ai_curriculum/results/{base,adapter}.json`.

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

- Repetir el currículo con **3 semillas**, retener **familias completas** y
  balancear por familia (corregir mlp 5→1).
- n≥30 por familia y IC; publicar también los negativos.
- No declarar capacidad general ni SWE a partir de este currículo.

Assisted-by: DeepSeek V4.1 Flash (opencode)
Revisado-por: pendiente de revisión humana
