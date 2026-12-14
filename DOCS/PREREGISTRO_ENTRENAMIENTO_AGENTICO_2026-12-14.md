# Pre-registro: entrenador rápido del especialista agéntico (2026-12-14)

**Regla 18.** Antes de entrenar. Autor: agente. Revisión humana: pendiente.

## Motivación (medida, no opinada)

El adaptador vigente gana clasificación (F1 0,988) pero **pierde en
agéntico** (2/6 vs 4/6 de su base) porque fue entrenado solo a *emitir*
la primera tool call: nunca vio resultados de herramientas, errores ni
terminación. Hipótesis de este entrenamiento: añadir trayectorias
multi-turno verificadas (prompt → tool call → resultado → siguiente
acción correcta → fin) enseña el cierre del bucle sin perder formato.

## Diseño congelado antes de entrenar

| Elemento | Valor |
|---|---|
| Base | Qwen2.5-0.5B-Instruct local (Apache-2.0), GPU RTX 3070 8 GB |
| Método | LoRA r=16, α=32, dropout 0,05, all-linear (script existente) |
| Datos | `train.jsonl` actual (664) + trayectorias sintéticas verificadas por contrato (nuevo, generado y auditado por script: cada trayectoria se ejecuta contra su contrato antes de entrar) |
| lr / épocas | 5e-5, 3 épocas (receta que no olvidó: REQ-048 previa Δ+5,34 pp) |
| Éxito de dominio | test.jsonl n=83, EM y F1 ≥ adaptador anterior (no regresión) |
| Éxito agéntico | batería 6 tareas: ≥ base (4/6); si no, H1 falsada y no se despliega |
| Olvido | REQ-048 completo antes de cualquier registro |

## Falsación

- Si agéntico < base: se publica y el adaptador anterior sigue siendo
  el registrado (clasificador, no agente).
- Si olvido REQ-048 rechaza: idem, sin registro nuevo.

## Referencias

Biderman 2024 arXiv:2405.09673 · Hu 2021 arXiv:2106.09685 ·
ReAct (Yao et al. 2022, arXiv:2210.03629: trayectorias acción-observación).
