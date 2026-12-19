# Pre-registro v9: transferencia OOD con benchmark de 96 tareas (2026-12-19)

**Regla 18.** **Reglas:** 0, 10, 12, 14, 15, 18, 19, 21, 22, 24, 26, 27, 28.
**REQ-013 / REQ-060. Categoría:** 13.
**Autor:** agente. **Revisión humana:** pendiente (operador).
**Estado:** escrito antes de evaluar (el entrenamiento ya estaba definido).

---

## 1. Correcciones metodológicas aplicadas (v10)

1. **Unidad experimental:** la unidad de separación es la **familia**, no el
   enunciado. `canary_v3` tiene 32 familias × 3 tareas = **96 tareas** de
   operaciones **disjuntas** de las 50 familias del flywheel (comprobado en
   `scripts/agentic_family_bank.py`).
2. **Potencia:** se sustituye el umbral fijo de 51 por la fórmula de Connor
   (1987): a Δ=10 pp y 80 % de potencia, 76 pares con q=10 %, 155 con q=20 %.
   `scripts/paired_power.py` imprime la tabla. **Con 96 tareas el estudio es
   suficiente solo si la discordancia observada es ≲15 %.**
3. **Estadística:** McNemar exacto pareado (primario) + intervalo Wilson por
   brazo + **bootstrap agrupado por familia** (10 000 remuestreos de familias).
   Fisher no se usa como sustituto de McNemar.
4. **Loss:** auditada; solo se supervisan tokens de respuesta
   (`labels = -100` en el prompt) — verificado en `train_lora.py`.
5. **Validación por familia:** 5 familias del flywheel (15 filas) quedan fuera
   del entrenamiento para early stopping (`--val`, paciencia 1).
6. **Recuperación:** no se generaron trayectorias `fail→fix` porque el profesor
   acertó a la primera en las 150 tareas; **no se inventan errores**. La
   ablación R0/R10/R20 queda declarada como pendiente con causa.

## 2. Hipótesis

- **H-OOD:** el alumno v9 supera a su base en éxito completo en `canary_v3`
  (familias no vistas), con McNemar p<0,05.
- **H-MEC:** mejora la validez de mutaciones (indicador de mecanismo).
- **H-COSTE:** no empeora p95 ni s/éxito.

## 3. Diseño congelado

| Elemento | Valor |
|---|---|
| Benchmark OOD | `canary_v3.json`, **96 tareas**, 32 familias disjuntas, SHA-256 `c5c37167…` |
| Validez | `validate_agentic_ab_tasks.py --canary3` → 96/96 referencia, 96/96 fallan sin solución |
| Alumno | v9: 953 ejemplos (244 curado + 131 flywheel + 578 transcripciones), LoRA r16, 4 épocas con early stopping |
| Profesor | 7b local; 146/150 trayectorias verificadas (97,3 %) en 49 familias |
| Brazos | base `:18080` vs v9 `:18082` |
| Config | `atomic`, 4 iteraciones, ctx 8192, temp 0,2, `--preflight 4`, gate activo |
| Primaria | éxito completo (aceptación + artefacto + verificador) |
| Secundarias | mutaciones válidas; p50/p95; s/éxito; por familia |

## 4. Regla de decisión (congelada)

1. Si McNemar p<0,05 y la diferencia es ≥10 pp → **subir nota 13 a 60**.
2. Si p<0,05 pero <10 pp → mantener 55 y documentar la magnitud.
3. Si p≥0,05 → mantener 55, publicar el intervalo y el bootstrap; **no**
   declarar límite del 0,5B (no hay comparación de tamaños).
4. Si v9 empeora → publicar negativo y conservar v8.

## 5. Límites

- Benchmark sintético de operaciones simples; no es SWE.
- Una semilla de entrenamiento (el plan pide ≥3; se declara).
- Sin ablación de recuperación (no hubo errores reales del profesor).
- El bootstrap por familia con 32 conglomerados es aproximado.

## 6. Referencias

Connor (1987) Biometrics 43:207-211; COGS (Kim & Linzen 2020,
DOI 10.18653/v1/2020.emnlp-main.731); LoRA (arXiv:2106.09685); Toolformer
(NeurIPS 2023); TRICE (DOI 10.18653/v1/2024.naacl-long.195); TRL SFTTrainer
docs. Cifras externas = contexto.

---

Assisted-by: DeepSeek V4.1 Flash (refuseless) — agente; revisión humana
pendiente. Entrenamiento e inferencia 100 % locales.
