---
id: REQ-062
titulo: Desafíos ejecutables de IA para evaluar y entrenar modelos locales
estado: Aprobado
prioridad: P1
version: 0.1
fecha_creacion: 2026-12-23
responsable: Operador de lai
---

# REQ-062 — Desafíos ejecutables de IA para evaluar y entrenar modelos locales

## Contexto

La Regla Primera declara que lai debe saber, investigar y entrenar sobre IA,
agentes y arneses. Las pruebas existentes del loop se centran en arreglar
código; faltaba un corpus que obligue a los modelos locales a implementar
funciones de IA reales (redes, optimización, capas, arquitecturas) con oráculo
ejecutable, y un ciclo de entrenamiento/evaluación sobre ese corpus.

## Requisito

lai debe mantener un banco versionado de desafíos ejecutables de IA y usarlo
para evaluar y entrenar modelos locales, con las mismas garantías de oráculo,
pre-registro y medición local que el resto del proyecto.

## Criterios de aceptación

- [ ] El banco cubre al menos 9 tareas de IA: capas/redes (linear, ReLU, MLP),
      optimización (softmax, cross-entropy, SGD), capas (max-pool, layer-norm) y
      arquitecturas (atención escalada).
- [ ] Cada tarea tiene stub + `check` oculto y una solución de referencia; el
      validador exige que el stub **falle** y la referencia **pase**
      (`experiments/ai_challenges/validate.py`, 9/9).
- [ ] El dataset de entrenamiento se deriva **solo** del split `train`; el
      split `test` queda retenido y no se usa para entrenar ni para ajustar
      hiperparámetros en la misma corrida.
- [ ] La evaluación base vs adaptador usa el chat template del modelo y mide
      pass@1 con el `check` oculto, en local y sin cloud.
- [ ] La campaña confirmatoria se pre-registra antes de medir, con n, métrica,
      falsación y control de olvido; los pilotos exploratorios se etiquetan
      como tales.
- [ ] Evidencia registrada en `DOCS/`, `DOCS/AVANCES.md` y lecciones cuando
      haya un fallo.

## Trazabilidad

- `experiments/ai_challenges/bank.py` — tareas, stubs, checks y referencias
  (`REQ-062`).
- `experiments/ai_challenges/validate.py` — stub falla / referencia pasa.
- `experiments/ai_knowledge/build_train.py` — dataset desde `split=train`.
- `experiments/ai_knowledge/eval_adapter.py` — pass@1 base vs adaptador.
- `DOCUMENTACION_REGLAS.md` (Regla Primera) — obligación de evaluar/entrenar
  con desafíos de IA.

## Evidencia

| Fecha | Comando | Resultado |
|---|---|---|
| 2026-12-23 | `python3 experiments/ai_challenges/validate.py` | 9/9: stub falla y referencia pasa |
| 2026-12-23 | `eval_adapter.py` base vs adaptador (piloto exploratorio) | base 2/3; adaptador agresivo 0/3; conservador 2/3 |

## Notas

- El piloto es exploratorio (n=3, 0.5B, 6 ejemplos): no demuestra mejora; el
  adaptador agresivo mostró olvido. La campaña confirmatoria requiere n mayor y
  pre-registro.
- Sin cloud, sin API keys; CPU/GPU local.
