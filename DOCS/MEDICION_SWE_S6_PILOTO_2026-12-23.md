# Medición — Piloto S6 en repos reales (2026-12-23)

**Reglas:** 12, 15, 18, 21, 22, 24. **Pre-registro:** `DOCS/PREREGISTRO_SWE_S6_2026-12-23.md`.
**Categoría:** 14 (piloto exploratorio; **no cambia la nota**).

## 1. Datos y G0

- Módulos reales con tests: train `estimate`, `compare`, `registry`; held-out
  `bestof_metrics`, `locate_hint`.
- **54 train / 6 val / 20 held-out** (cap reducido para obtener señal rápida;
  no es la muestra confirmatoria de 200/60).
- G0: **20/20 held-out** aplican el diff de referencia y pasan `pytest`; el
  buggy falla. Validación correcta.

## 2. Entrenamiento

- Qwen2.5-3B-Instruct, QLoRA NF4 r16/α32, lr 2e-5, 3 épocas,
  `max_seq_len` 1024, eval batch 1, seed 42.
- 53/54 usadas (1 truncada); `train_loss` 0,297; `eval_loss`
  0,352 → **0,348** (no converge como S4/S5a).

## 3. Resultado

| Brazo | Pass@1 |
|---|---:|
| Base 3B 4-bit | **0/20** |
| Adaptador 4-bit | **0/20** |

- McNemar: 0 discordancias, **p=1,0**.
- Fallos observados: diffs truncados, hunk que no aplica, contexto incorrecto y
  cambios semánticos erróneos (p. ej. `_comb` recursivo o `c <= k`).
- **H1 no se cumple en el piloto.** No se pasa a SWE n=30 ni se toca la nota.

## 4. Lectura

- Con 53 ejemplos y módulos held-out distintos, el adaptador no generaliza; el
  formato mejora en algunos casos, pero no la corrección.
- El split por módulo es correcto, pero la muestra es demasiado pequeña y los
  módulos held-out son distintos en estructura.
- La nota 14 sigue en **45**.

## 5. Siguiente paso

1. Ampliar S6 a 200–400 train/60 held-out con más módulos y familias.
2. Incluir feedback de tests y rejection sampling; no entrenar con diffs
   truncados.
3. Evaluar G1; solo si mejora, SWE real n=30.
4. No reutilizar este piloto como confirmación.

Assisted-by: DeepSeek V4.1 Flash (opencode)
Revisado-por: pendiente de revisión humana
