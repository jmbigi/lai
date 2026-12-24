# Plan efectivo para la categoría 14 (2026-12-23)

**Reglas:** Primera, 12, 15, 17, 18, 21, 22, 24, 28.
**Requisitos:** REQ-013, REQ-060, REQ-062.
**Objetivo:** mejorar la reparación SWE con modelos locales **entrenados** y
evidencia verificable, sin inflar la nota.

## 1. Diagnóstico real (sin adornos)

- **14 sigue en 45.**
- Baseline SWE real n=30: **0/30 parches** con `lai-v10-3b-chat`.
- S4/S5a sintéticos: **60/60**, pero **no transfieren** la semántica a SWE real;
  S5a solo transfirió formato (diff válido, cambio incorrecto).
- El cuello no es localización ni formato: es **corrección semántica** y
  **feedback de tests** en repositorios reales.
- Un 3B general entrenado con funciones pequeñas no basta para SWE.

## 2. Decisión estratégica

**Parar el entrenamiento sintético aislado.** Un solo ciclo S6:

1. Datos de **módulos Python reales del repo** con tests ejecutables.
2. Inyección AST de bugs; solo tareas donde el test falla y la referencia pasa.
3. Split **por módulo** (train: estimate/compare/registry; held-out:
   bestof_metrics/locate_hint).
4. Rejection sampling local con `qwen2.5-coder:7b` (solo parches verdes).
5. Entrenar QLoRA sobre **Qwen2.5-Coder-3B** si está local; fallback
   `Qwen2.5-3B-Instruct`.
6. Evaluar held-out real y, solo si mejora, SWE real n=30.

## 3. Puertas go/no-go

| Puerta | Criterio | Si falla |
|---|---|---|
| **G0 Datos** | ≥80 tareas verificadas; 20/20 mutación falla y referencia pasa; split por módulo | No entrenar; corregir generador |
| **G1 Componente** | Adaptador ≥10 pp sobre base en 60 held-out reales, McNemar p<0,05 | No integrar; publicar negativo y probar una sola variante (7B/feedback) |
| **G2 SWE real** | Intervención ≥6/30 resueltas vs baseline 0/30; McNemar p<0,05; oráculo íntegro | **14 se queda en 45**; publicar negativo |
| **G3 Confirmación** | Si G2 pasa, ampliar/registrar y decidir 45→50 con revisión humana | No declarar capacidad general |

## 4. Presupuesto de 3 horas (gradual)

| Bloque | Trabajo | Salida |
|---|---|---|
| 0–20 min | Cerrar campaña n=30 actual y validar S6.1 | baseline 0/30 documentado; 20 tareas S6 válidas |
| 20–50 min | Generar 200 train/60 held-out por módulo | dataset verificado, sin fuga |
| 50–110 min | Rejection sampling + entrenamiento S6 3B | adaptador y métricas |
| 110–140 min | Evaluación held-out real | Δ, McNemar, fallos |
| 140–170 min | Si G1 pasa: SWE real n=30 | resultado pareado |
| 170–180 min | Documentar y decidir | nota 45 o 50, con evidencia |

## 5. Qué se mide

- Componente: parches aplicables+correctos en 60 held-out reales.
- SWE: resueltas/30, McNemar exacto, Wilson, tasa de aplicación, coste.
- Fallos por categoría: localización, formato, sintaxis, test, semántica.
- Registro en `swebench/data/registry.jsonl` y RP-2026-005.

## 6. Reglas de seguridad y honestidad

- Local-only; sin cloud/API keys (Regla 0).
- No se modifican tests ni el oráculo; split por módulo; tests congelados.
- No se cambia la receta mirando el test; una variable por ciclo.
- Un éxito sintético **no** cambia la nota; solo SWE real n=30 con Δ≥10 pp,
  McNemar p<0,05 y oráculo íntegro.
- Si G1/G2 fallan, se publica el negativo y se mantiene 45.

## 7. Estado de ejecución

- Generador S6.1 implementado y smoke OK (diffs mínimos ~350 B).
- Generación completa corriendo en `experiments/swe_train_s6/`.
- Siguiente: validar G0 y, si pasa, entrenar.

Assisted-by: DeepSeek V4.1 Flash (opencode)
Revisado-por: pendiente de revisión humana
