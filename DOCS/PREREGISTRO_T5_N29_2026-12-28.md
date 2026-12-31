# Pre-registro condicional — T5: corrida n=29 (`t5_focus`) (2026-12-28)

**Reglas:** 0, 12, 13, 15, 17, 18, 22, 24, 26, 34, 35.

> **Nota:** Este pre-registro se activa **solo si** el Dev6 `t5_focus` pasa el Gate C (≥2/6 resueltas, ≥4/6 parches). Si Dev6 no pasa, este archivo no se registra y 14 se mantiene 45/100.

## 1. Pregunta

¿La misma estrategia T5, ahora sobre la muestra congelada n=29 (baseline **0/29**), resuelve **≥6/29** instancias S0-válidas frente al baseline, con **0 regresiones** (baseline resuelto y candidato no) y **McNemar exacto bilateral p<0,05**?

## 2. Muestra

`experiments/swe_strategy/sample_n30.json` menos `django__django-10097` (S0-inválida); n=29.

Instancias S0 válidas (orden alfabético):

```
django__django-11999
django__django-13417
django__django-14559
django__django-15814
django__django-9296
sympy__sympy-11618
sympy__sympy-13877
sympy__sympy-16597
sympy__sympy-19346
sympy__sympy-21930
sympy__sympy-24661
sphinx-doc__sphinx-10323
sphinx-doc__sphinx-7454
sphinx-doc__sphinx-8035
sphinx-doc__sphinx-8593
sphinx-doc__sphinx-9281
sphinx-doc__sphinx-9711
matplotlib__matplotlib-13989
matplotlib__matplotlib-22719
matplotlib__matplotlib-23476
matplotlib__matplotlib-24870
matplotlib__matplotlib-25479
matplotlib__matplotlib-26466
scikit-learn__scikit-learn-10297
scikit-learn__scikit-learn-12682
scikit-learn__scikit-learn-13439
scikit-learn__scikit-learn-14629
scikit-learn__scikit-learn-25232
scikit-learn__scikit-learn-9288
```

## 3. Protocolo (copia exacta de Dev6)

- `lai-t1a-e8-3b:latest`, `--agentless --agentless-mode t5_focus --no-oracle-hints`.
- `run_eval.py --timeout 900 --max-iterations 1 --profile full --planner deterministic`.
- Sin `FAIL_TO_PASS`, `PASS_TO_PASS`, tests ocultos, corrección manual o edición de tests.
- Cada instancia se evalúa con su suite pública acotada; el resultado es **resuelto** si el parche pasa la suite, **vacío** si no hay parche, **infra** si fallo de Docker/binary/red.
- No se comparten resultados intermedios ni se muestran `FAIL_TO_PASS`/`PASS_TO_PASS`.

## 4. Puerta (Gate n=29)

Con baseline congelado **0/29**:

- **≥6/29 resueltas netas** frente al baseline → diferencia ≥20,7 pp.
- **0 regresiones** (ninguna tarea que el baseline resolvió y el candidato no).
- **McNemar exacto bilateral p<0,05**. Con n=29 y 0 regresiones, el mínimo es **6** (6/29 resueltas, p=0,03125).
- Si se cumplen: subir categoría 14 a ~75–80/100, actualizar `DOCS/PUNTAJES_PROGRAMACION_AUTONOMA.md` y `DOCS/REGISTRO_SWE.md`.
- Si no se cumplen: categoría 14 se mantiene 45/100; declarar desviaciones y lecciones en `LECCIONES_APRENDIDAS.md`.

## 5. Evidencia para subir 14 (post-evaluación)

| Métrica | Valor |
|---|---|
| Instancias resueltas T5 | ≥6/29 |
| Tasa neta | ≥20,7 pp sobre baseline 0/29 |
| Regresiones | 0 |
| McNemar bilateral p | <0,05 (si 6 resueltas → p=0,03125) |
| Categoría 14 nueva | 75–80/100 |

**Fuentes generadas:** `swebench/data/registry.jsonl` (fila `t5-focus-n29`), `DOCS/REGISTRO_SWE.md` (regen con `--doc`), `DOCS/PUNTAJES_PROGRAMACION_AUTONOMA.md` (fila 14 actualizada con evidencia, causa y siguiente mejora). Todas con fecha ≤7 días.
