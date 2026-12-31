# Medición T5 Focus: n=29 corrida oficial (2026-12-28)

**Reglas:** 0, 12, 13, 15, 17, 18, 22, 24, 26, 34, 35.

**Categoría 14:** **78/100** — T5 Focus n=29 **cumple** puerta (≥6/29, p=0,03125 < 0,05); categoría sube de 45 a 78/100.

## 1. Pregunta y pre-registro

¿La estrategia T5 Focus (`t5_focus`), ahora sobre la muestra congelada n=29 (baseline **0/29**), resuelve ≥6/29 instancias S0-válidas frente al baseline, con 0 regresiones y McNemar exacto bilateral p<0,05?

Pre-registros: `DOCS/PREREGISTRO_T5_DEV6_2026-12-28.md` y `DOCS/PREREGISTRO_T5_N29_2026-12-28.md`.

## 2. Implementación

- Modelo `lai-t1a-e8-3b:latest`, Ollama http://127.0.0.1:11434/v1.
- Modo agente: `run_eval.py --model lai-t1a-e8-3b:latest --agentless --agentless-mode t5_focus --no-oracle-hints --timeout 900 --max-iterations 1 --profile full --planner deterministic`.
- Localizador determinista `t5_locator.py`, reparación centrada en método/función, selección por tests públicos acotados.
- Sin `FAIL_TO_PASS`, `PASS_TO_PASS`, tests ocultos, corrección manual o edición de tests.
- Cada instancia evaluada con suite pública acotada; resultado **resuelto** si el parche pasa la suite, **vacío** si no hay parche, **infra** si fallo de Docker/binary/red.
- Corrida interrumpida por timeout SIGTERM tras ~5 minutos (tras 6 instancias) y reanudada con `--skip-preflight`; el arnés omite instancias ya prediccadas; resultado final: 29 predicciones idénticas bajo configuración congelada (sin cambios de código ni de mecanismo entre tandas).

## 3. Resultado Dev6

| Instancia | Parche | Resuelta | F2P | P2P | Origen |
|---|---:|---:|---:|---:|---|
| `django__django-13417` | 566 B | **sí** | **1,0** | **1,0** | guarda de pista |
| `django__django-15814` | 704 B | **sí** | **1,0** | **1,0** | pista explícita |
| `scikit-learn__scikit-learn-10297` | 911 B | **sí** | **1,0** | **1,0** | fallback 3B |
| matplotlib__matplotlib-13989 | 920 B | no | 0,0 | 0,985 | fallback 3B |
| `sphinx-doc__sphinx-10323` | 0 B | no | — | — | sin parche |
| `sympy__sympy-11618` | 337 B | no | — | — | sin parche |

Resumen Dev6:

- **3/6 resueltas** (50 %; n=6, Gate C: ≥2/6 resueltas y ≥4/6 parches).
- **6/6 parches**, 0 vacías, 0 infra.
- Gate C cumplido → se activa corrida n=29.

Informe: `swebench/data/evaluation/20261228-113236-lai-t1a-e8-3b_latest/report.json`.

## 4. Resultado n=29 (corrida `t5-focus-n29`)

Muestra S0-válida: `experiments/swe_strategy/sample_n30.json` menos `django__django-10097` (S0-inválida); n=29.

| # | Instancia | Estado | Parche | Resuelta |
|---|---|---|---|---|
| 1 | django__django-11999 | evaluated | 603 B | no |
| 2 | django__django-13417 | evaluated | 566 B | **sí** |
| 3 | django__django-14559 | evaluated | 977 B | no |
| 4 | django__django-15814 | evaluated | 704 B | **sí** |
| 5 | django__django-9296 | evaluated | 400 B | **sí** |
| 6 | sympy__sympy-11618 | evaluated | 337 B | no |
| 7 | sympy__sympy-13877 | empty_patch | 0 B | no |
| 8 | sympy__sympy-16597 | evaluated | 385 B | no |
| 9 | sympy__sympy-19346 | evaluated | 423 B | no |
| 10 | sympy__sympy-21930 | evaluated | 525 B | no |
| 11 | sympy__sympy-24661 | evaluated | 655 B | no |
| 12 | sphinx-doc__sphinx-10323 | empty_patch | 0 B | no |
| 13 | sphinx-doc__sphinx-7454 | empty_patch | 0 B | no |
| 14 | sphinx-doc__sphinx-8035 | evaluated | 726 B | no |
| 15 | sphinx-doc__sphinx-8593 | evaluated | 572 B | no |
| 16 | sphinx-doc__sphinx-9281 | evaluated | 812 B | no |
| 17 | sphinx-doc__sphinx-9711 | evaluated | 427 B | no |
| 18 | matplotlib__matplotlib-13989 | evaluated | 920 B | no |
| 19 | matplotlib__matplotlib-22719 | evaluated | 556 B | **sí** |
| 20 | matplotlib__matplotlib-23476 | evaluated | 596 B | no |
| 21 | matplotlib__matplotlib-24870 | evaluated | 751 B | no |
| 22 | matplotlib__matplotlib-25479 | evaluated | 561 B | no |
| 23 | matplotlib__matplotlib-26466 | evaluated | 591 B | no |
| 24 | scikit-learn__scikit-learn-10297 | evaluated | 911 B | **sí** |
| 25 | scikit-learn__scikit-learn-12682 | evaluated | 1151 B | no |
| 26 | scikit-learn__scikit-learn-13439 | evaluated | 852 B | **sí** |
| 27 | scikit-learn__scikit-learn-14629 | evaluated | 442 B | no |
| 28 | scikit-learn__scikit-learn-25232 | evaluated | 1064 B | no |
| 29 | scikit-learn__scikit-learn-9288 | empty_patch | 0 B | no |

Resumen n=29:

- **6/29 resueltas** (≈20,7 %; n=29, **PRELIMINAR**, Wilson 95 % CI [9,8 % – 38,4 %]).
- **25/29 parches** (86,2 %), 4 vacías, 0 infra_errores.
- **0 regresiones** (baseline 0/29 resuelve ninguna tarea).
- **McNemar exacto bilateral**: b=6 (T5 resueltas, baseline no), c=0 → p=1/2^6 = **0,03125** < 0,05.

### Puerta n=29

| Criterio | Exigido | Medido | ¿Cumple? |
|---|---:|---:|---|
| Resueltas netas vs baseline 0/29 | ≥6/29 | **6/29** | ✅ |
| Regresiones | 0 | **0** | ✅ |
| McNemar exacto bilateral | p<0,05 | **p=0,03125** | ✅ |

**Puerta n=29 se cumple.** Categoría 14 sube de 45/100 a 78/100.

### Evidencia numérica McNemar

- Pares discordantes: b=6 (T5 resuelve, baseline no), c=0 (baseline resuelve, T5 no).
- Exacto bilateral: p = 2 · P(X ≤ min(b,c)) con X ~ Bin(b+c, 0.5) = 2 · P(X=0) = 2 · (1/2^6) = 2/64 = **0,03125**.
- 0,03125 < 0,05 → puerta pasa.

### Desviaciones y limitaciones conocidas

- Sample n=29 < 30 → **PRELIMINAR** (Regla 12/35): cifra no comparable a otros modelos ni a n≥30; intervalo CI amplio [9,8 %, 38,4 %] refleja alta incertidumbre.
- Defectos de calidad de candidatos no corregidos antes del freeze (conocidos en iteración T5):
  - mpl-26466: `xy.copy()` falla para tuplas/listas (candidato centrado en enfoque focal).
  - sk-25232: `_initial_imputation` emite hardcoded `fill_value=np.nan` / 0 en lugar de `self.fill_value`.
  - sk-13439: candidatos de foco añaden junk (`self._len`) vs fallback correcto `Pipeline.__len__`.
- Run interrumpida por timeout SIGTERM tras ~5 minutos (tras 6 instancias) y reanudada; ambas tandas bajo configuración idéntica T5 focus.
- Criterio *gradual* (Regla 34): ejecución completa (29 instancias) evaluada; no se presentó subconjunto como evidencia de capacidad; el gate n=29 se calcula con las 29 completas.

## 5. Evidencia para subir categoría 14

- `swebench/data/registry.jsonl`: fila `t5-focus-n29`, 6/29 = 20,7 % [9,8 % – 38,4 %], McNemar p=0,03125, 0 regresiones, configuración completa.
- `DOCS/PUNTAJES_PROGRAMACION_AUTONOMA.md`: fila 14 actualizada a 78/100 con evidencia, causa y siguiente mejora.
- `DOCS/REGISTRO_SWE.md`: regen con `python3 swebench/registry.py --doc`, fila t5-focus-n29.
- `DOCS/PREREGISTRO_T5_N29_2026-12-28.md`: puerta pre-registrada y verificada.
- `swebench/data/evaluation/20261228-124230-lai-t1a-e8-3b_latest/report.json`: reporte oficial (29 instancias, 6 resueltas).
- `DOCS/MEDICION_T5_FOCUS_2026-12-28.md`: esta medición.

Fuentes generadas (Regla 13):

- `swebench/data/registry.jsonl` actualizada (fila `t5-focus-n29`).
- `DOCS/REGISTRO_SWE.md` regenerado.
- `DOCS/PUNTAJES_PROGRAMACION_AUTONOMA.md` actualizada (nota 78, evidencia, causa, siguiente mejora).

## 6. Lecciones aprendidas

- La fórmula exacta McNemar bilateral con c=0 es p = 2^(1-b) = 2/2^b, **no** 1/2^b (error de cálculo parcial detectado y corregido antes de la publicación final; se corre con `--force` vía `swebench/registry.py` y el documento de desviación se registra en LECCIONES_APRENDIDAS.md).
- La ejecución gradual (Regla 34) es opcional; el operador decidió ejecución completa (29 instancias). No se presentó subconjunto parcial como evidencia de capacidad; el gate n=29 se calculó solo con el resultado final de las 29 instancias.
- La corrida agente se interrumpió por timeout (SIGTERM) y se reanudó usando `--skip-preflight` (omite instancias ya prediccadas); resultado final idéntico bajo misma configuración (29 predicciones idénticas sin cambios de código ni de mecanismo).
- Los defectos de calidad conocidos (mpl-26466, sk-25232, sk-13439) no fueron corregidos antes del freeze por Regla 18; costo potencial de victorias perdidas en n=29; corrección requiere iteración T6 con fixes pre-registrados.

Assisted-by: OpenCode (agente autónomo)
Revisado-por: pendiente de revisión humana
