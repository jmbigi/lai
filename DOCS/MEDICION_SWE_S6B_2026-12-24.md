# Medición — S6b multi-tarea y destilación 7B (2026-12-24)

**Reglas:** 12, 15, 18, 21, 22, 24. **Pre-registro:** `DOCS/PREREGISTRO_SWE_S6_2026-12-23.md` (pilot).
**Categoría:** 14 (piloto; **no cambia la nota**).

## 1. Datos

- S6 módulos reales: 54 train / 6 val / 20 held-out (G0 20/20 válido).
- Multi-tarea: S5a 240 + S6 54 = **294 train / 30 val**.
- Split piloto S6b: 10 tareas para profesor/entrenamiento y **10 held-out distintas** para evaluar.

## 2. Profesor 7B (destilación)

- `qwen2.5-coder:7b` local, archivo **buggy completo**, 10 tareas.
- Parches aplicables parcialmente, pero **0/10 verificados** (tests en rojo).
- No se generó dataset de destilación; no se entrenó con datos no verdes.

## 3. Entrenamiento multi-tarea

- Qwen2.5-3B-Instruct, QLoRA NF4 r16/α32, lr 2e-5, 2 épocas,
  `max_seq_len` 1024, eval batch 1, seed 42.
- 293/294 usadas, 1 truncada.
- `train_loss` **0,0737**; `eval_loss` **0,0782 → 0,0699**.

## 4. Resultado held-out S6b

| Brazo | Pass@1 |
|---|---:|
| Base 3B 4-bit | **0/10** |
| Adaptador multi-tarea | **0/10** |

- McNemar: 0 discordancias, **p=1,0**.
- Fallos: diffs que no aplican, hunk/contexto incorrecto o cambio semántico erróneo.
- **H1 no se cumple.** No se pasa a SWE n=30 ni se toca la nota 14.

## 5. Lectura

- El 3B entrenado con datos sintéticos y módulos pequeños **no generaliza** a
  reparación real, ni con 294 ejemplos multi-tarea.
- El profesor 7B local tampoco produjo trayectorias verdes en estas 10 tareas.
- El bloqueo actual es **capacidad semántica + datos reales verificados**, no
  formato ni localización.
- **14 sigue en 45.** No se infla la nota.

## 6. Siguiente paso realista

1. No repetir 3B con los mismos datos.
2. Opción A: base **Qwen2.5-Coder-7B/14B** local y QLoRA con contexto corto
   (requiere descarga/VRAM y más tiempo).
3. Opción B: conseguir trayectorias reales verificadas (profesor mayor o datos
   públicos locales) y destilar; sin datos verdes no hay entrenamiento útil.
4. Confirmar en SWE real n=30 solo si hay G1.

## 7. Artefactos

`experiments/swe_train_s6/{train_s6b.jsonl,train_multi.jsonl,adapter_multi/,teacher_generate.py,eval_swe.py,results/}`.

Assisted-by: DeepSeek V4.1 Flash (opencode)
Revisado-por: pendiente de revisión humana
