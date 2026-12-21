# Pre-registro: regla de subida de la categoría 13 a 65 (2026-12-21)

**Estado:** congelado **antes** de evaluar un candidato nuevo del servicio.
**Reglas:** 12, 18, 22, 24, 30. **Categoría 13.**

## Contexto

- Nota 13 = 60 tras v10 (base 3/192 → 24/192, p=2,0e-05, Δ+10,9 pp) y el
  control de estilos.
- El candidato del ciclo 2 no se confirmó (L1 +2,1 pp; L3 era selección).
- El candidato del ciclo 9 (v3 multi-banco) se confirmó en L3b (+10,4 pp,
  p=0,0129), L1 dio +6,2 pp (p=0,18); combinado L1+L3b +8,3 pp (p=0,0037,
  IC95 [+3,3, +13,2]). No llegó a Δ≥10 en 192, por eso 13 sigue en 60.

## Regla para 65 (aplicable a un candidato NUEVO, no al ciclo 9)

Un candidato del servicio puede subir la nota 13 de 60 a 65 **solo si**:

1. Fue aceptado por la política vigente del servicio (v3 multi-banco) usando
   solo guardianes disjuntos de L1, L3b y L4.
2. Se confirma en **dos tests externos independientes** (L1 y L3b) frente a
   v10 seed42, con:
   - **Δ≥+10 pp en el combinado L1+L3b (192 pares)**;
   - **McNemar exacto p<0,05** en el combinado;
   - **bootstrap agrupado por familia IC95 con límite inferior ≥ +5 pp**;
   - **dirección positiva (Δ>0) en ambos tests** y **p<0,05 en al menos uno**.
3. **Sin regresión** en el guardián `id` y en los dos de familia (`family`,
   `family_b`).
4. El pre-registro es anterior a la medición y el análisis usa `ood_confirm.py`
   sobre corridas fusionadas.

## Por qué este umbral

- Es **más estricto** que la regla que llevó a 60 (Δ≥10 en 192 sin exigir dos
  tests ni IC95 inferior): exige consistencia en dos bancos, significación
  global y magnitud. El ciclo 9 no lo cumple (IC95 inferior +3,3, L1 p=0,18).
- Reduce el riesgo de selección: los guardianes no comparten familias con L1
  (CANARY) ni L3b (CANARY4).

## Si no se cumple

La nota 13 se queda en 60 y se publica el resultado tal cual. Si un candidato
nuevo cumple, la subida se documenta con los crudos de `ood_confirm.py`, la
revisión humana necesaria y la lección correspondiente.

---

Assisted-by: DeepSeek V4.1 Flash (refuseless) — agente; revisión humana operador (2026-12-20).