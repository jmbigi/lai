# Pre-registro: continuación desde el mejor adaptador (2026-12-21)

**Estado:** congelado antes de entrenar/medir. **Reglas:** 12, 18, 22, 24, 30.
**Categoría 13.**

## Motivo

El mejor candidato (ciclo 9) está a ~2 aciertos de la regla 65: L3b +10,4 pp
(p=0,0129), L1 +6,2 pp (p=0,18), combinado +8,3 pp (p=0,0037), IC95 inferior
+3,3. En vez de partir de cero, se **continúa** desde ese adaptador con el
dataset acumulado (entrenamiento incremental, Regla 30).

## Diseño

- Base: Qwen2.5-0.5B-Instruct. Adaptador inicial: candidato del ciclo 9
  (`service/candidates/cycle_0009`, `adapter_config.json` incluido).
- Datos: `service/dataset.jsonl` (1.362 filas únicas; incluye recuperación
  real y flywheel de ciclos previos).
- Entrenamiento: `--resume-adapter`, QLoRA 4-bit, 2 épocas, lr 3e-5, seed 12,
  max-seq-len 256, grad-accum 8. Una sola variable: continuar vs partir del base.
- **Etapa 1 (interna):** candidato vs **ciclo 9** en los 5 guardianes
  (id/style/ood/family/family_b), base medida en la misma corrida. Se aplica la
  política **v3**: no-regresión en los 5 y evidencia (p<0,05 o +6) en ≥2 bancos.
- **Etapa 2 (externa):** si v3 acepta, candidato vs **v10** en L1 (96) y L3b
  (96); análisis combinado (192) con `ood_confirm.py`. Para subir 13 a 65 debe
  cumplir la regla pre-registrada `PREREGISTRO_NOTA13_65_2026-12-21.md`:
  Δ≥+10 pp, McNemar p<0,05, IC95 inferior ≥+5, dirección positiva en ambos y
  p<0,05 en al menos uno.
- **Falsación:** si v3 no acepta o la etapa 2 no cumple, se publica y la nota
  13 sigue en 60.

## Qué NO se hace

- No se entrena con L1/L3b ni con los guardianes (solo dataset del servicio).
- No se cambia el umbral después de ver el resultado.
- No se declara capacidad SWE.

---

Assisted-by: DeepSeek V4.1 Flash (refuseless) — agente; revisión humana operador (2026-12-20).