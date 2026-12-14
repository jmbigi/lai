# Medición: especialista agéntico v2 (entrenamiento rápido, 2026-12-14)

**Pre-registro:** `DOCS/PREREGISTRO_ENTRENAMIENTO_AGENTICO_2026-12-14.md`.
**Reglas:** 6, 12, 17, 18, 19 · REQ-013, REQ-048.

---

## 1. Qué se entrenó

LoRA r16/α32 sobre Qwen2.5-0.5B-Instruct con `train.jsonl` (664) +
24 trayectorias multi-turno generadas y **verificadas por ejecución**
(contenido exacto o `py_compile` en sandbox; manifiesto con hashes en
`experiments/forgetting/runs/peft-agentic-v2-trajectories-manifest.json`).
GPU RTX 3070, lr 5e-5, 3 épocas, 688 ejemplos: **427 s**, loss final
0,076, 8,8 M parámetros entrenables (1,75 %). Adaptador:
`experiments/especializacion/out/toolcall_agentic_v2/`.

## 2. Resultados (mismo arnés y régimen equitativo que v1)

| Eje | Base 0.5B | v1 (solo formato) | **v2 (formato + trayectorias)** |
|---|---:|---:|---:|
| Dominio EM (n=83) | 28,9 % | 91,6 % | 74,7 % |
| Dominio F1 | 0,289 | 0,988 | 0,871 |
| Olvido REQ-048 (n=5224) | — | +5,34 pp Deployable | **+4,54 pp Deployable** (p=3,6e-16, umbral 2,0 pp) |
| Agéntico `auto` (n=6) | 4/6 | 2/6 (H1 falsada) | **5/6** |

Detalle agéntico v2: acierta t1, t2, t3, t5, t6 con artefacto correcto;
falla t4 con rechazo honesto (sin falso positivo). La base en esta
corrida: 4/6 con artefacto correcto (t4 además rechazada ahora por el
gate corregido, no aceptada como antes).

## 3. Interpretación honesta

- **El entrenamiento multi-turno funcionó en su objetivo:** el v2
  cierra el bucle (5/6) donde el v1 no podía (2/6), sin olvidar
  (+4,54 pp, Deployable) y manteniendo dominio muy por encima de la
  base. Entreno en ~7 minutos de GPU.
- **Coste en dominio de formato:** EM 91,6 % → 74,7 % y F1 0,988 →
  0,871 frente a v1. Las trayectorias desplazan algo de pureza de
  formato; aun así supera a la base por goleada (McNemar p≈0).
- **n=6 agéntico es PRELIMINAR** (Regla 12): no se afirma superioridad
  poblacional. Lo falsable ya quedó falsado para v1; para v2 la
  evidencia es consistente en los tres ejes.
- Registrado como `peft-agentic-0.5b-v2` vía `register_trained`.
  **Sigue sin desplegarse en `auto` por defecto** (sin `measured:true`
  nuevo): el siguiente nivel es batería agéntica n≥20.

## 4. Evidencia archivada

`experiments/forgetting/runs/peft-agentic-v2-*` (dominio, olvido,
nulo, agéntico y manifiesto de trayectorias).

Assisted-by: Muse Spark (cloud) — código propio de lai (Regla 5).
Revisado-por: pendiente (operador).
