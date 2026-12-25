# Medición T1a-E8: trayectorias verificadas, guardián y cribado Dev6 (2026-12-25)

**Reglas:** 0, 12, 13, 15, 17, 18, 22, 24, 25, 26, 34, 35.
**Categoría 14:** **45/100 — sin cambio.** Esta medición no supera la puerta
pre-registrada y se publica como resultado negativo.

## 1. Pregunta y pre-registro

¿Un LoRA del 3B local entrenado con trayectorias de reparación verificadas
(`assistant-only loss`, profesor cloud acotado Regla 29) conserva la capacidad
base y resuelve ≥2/6 tareas de Dev6 con el arnés Agentless `edits` sin oráculo
oculto?

Pre-registros:

- `DOCS/PREREGISTRO_T1A_DEV6_2026-12-25.md` (guardián T1c y Gate C).
- `DOCS/PREREGISTRO_T1A_N29_2026-12-25.md` (condicional, no ejecutado).

## 2. Entrenamiento

Misma base (`Qwen2.5-3B-Instruct`), mismo split (14 train / 8 val) y mismos
hiperparámetros; E8 solo aumenta las épocas para corregir el subentrenamiento
de E2.

| Métrica | T1a-E2 | T1a-E8 |
|---|---:|---:|
| Épocas | 2 | **8** |
| Pasos de optimizador | 4 | **16** |
| `train_loss` | 0,4325 | **0,1378** |
| `train_runtime` | 50,2 s | **378,3 s** |
| Parámetros entrenables | 29.933.568 (0,9607 %) | 29.933.568 (0,9607 %) |
| GGUF | `adapter_t1a.gguf` | `adapter_t1a_e8.gguf` (59.902.112 B) |
| SHA-256 del GGUF | `e5662f0d…` | `618d0f7a8c8414552e2eedf2f8f2b3516f5fc4752e1d43ee2025d504779d8c9e` |
| Modelo Ollama | `lai-t1a-3b` | `lai-t1a-e8-3b` |

## 3. Guardián de capacidad (Gate B)

El guardián pre-registrado exigía **L1 ≥5/9**, **retenidos ≥1/8** y no bajar
train. E8 lo cumple.

| Medición | Base | E2 | **E8** |
|---|---:|---:|---:|
| Banco L1, función completa (`run_ladder`, 9 tareas) | 4/9 | 4/9 | **5/9 (56 %)** |
| Banco L1, protocolo edit-JSON (`eval_t1a_bank`, 9 tareas) | 0/9 | 0/9 | **5/9** |
| Trayectorias **retenidas** (8 sitios, edit-JSON) | 0/8 | 1/8 | **3/8** |
| Trayectorias de **entrenamiento** (14 sitios, edit-JSON) | 0/14 | 2/14 | **8/14** |

Lectura honesta: E8 **sí aprende el formato de edición** y mejora sobre la base,
pero los 3 aciertos retenidos son tres mutaciones de `wilson_interval`; falla
`merge` (4/4) y `rank_of_first_gold` (1/1). El banco L1 contiene funciones que
también aparecen en train (`check_tests`, `check_metarules`, `paired_power`,
`osv_audit`), así que **no es un holdout limpio a nivel de función**. El holdout
de trayectorias sí es disjunto por función, pero es estrecho (3 familias).

Artefactos: `experiments/calibration_ladder/eval_t1a_e8_holdout.json`,
`eval_t1a_e8_train.json`, `eval_t1a_bank_e8_l1.json`,
`results-t1a-e8-l1.jsonl`.

## 4. Gate C: cribado Dev6

Protocolo pre-registrado: `swebench/run_eval.py --agentless
--agentless-mode edits --no-oracle-hints`, 6 instancias congeladas, perfil
`full`, `LAI_AGENTLESS_STEPS=3`, timeout 900 s, sin tests ocultos ni parche
gold. Configuración y hash del binario en
`swebench/data/predictions/t1a-e8-edits-dev6.config.json`.

| Instancia | Estado | Parche | Resuelta | F2P | P2P |
|---|---|---:|---:|---:|---:|
| `django__django-13417` | evaluada | 409 B | **no** | 0,0 | 0,989 |
| `django__django-15814` | evaluada | 785 B | **no** | 0,0 | 1,000 |
| `matplotlib__matplotlib-13989` | evaluada | 920 B | **no** | 0,0 | 0,985 |
| `scikit-learn__scikit-learn-10297` | vacía | 0 B | **no** | — | — |
| `sphinx-doc__sphinx-10323` | vacía | 0 B | **no** | — | — |
| `sympy__sympy-11618` | evaluada | 337 B | **no** | 0,0 | 0,750 |

Resumen oficial:

- **0/6 resueltas** (0 %; n=6, PRELIMINAR).
- **4/6 con parche no vacío**; 2 vacías.
- 0 errores de infraestructura.
- Ningún parche toca archivos de test.
- `sympy-11618` además rompe PASS_TO_PASS (0,750): el parche no es inocuo.

Informe: `swebench/data/evaluation/t1a-e8-edits-dev6/report.json`.

## 5. Decisión

Gate C exigía **≥2/6 resueltas**. El resultado es **0/6** → **Gate C falla**.
Por el pre-registro:

- **no se ejecuta** la corrida pareada n=29;
- T1a se cierra como **negativo** en su forma actual;
- **la categoría 14 sigue en 45/100**;
- no se selecciona E8 por Dev6 ni se reintenta el mismo adaptador.

## 6. Diagnóstico

1. **La señal aprendida es de edición local, no de resolución de issues.**
   E8 acierta mutaciones de una línea en funciones vistas o de la misma familia
   (`wilson_interval`), pero falla en `merge`/`rank` y en las seis tareas SWE.
2. **El profesor generó tareas de mutación, no trayectorias de repositorio.**
   El prompt contiene una función mutada, un test público y la cola del fallo;
   no enseña a leer un issue, localizar en un repo grande y decidir un cambio
   semántico. Esa brecha no se cierra con más épocas sobre 14 ejemplos.
3. **El arnés Agentless `edits` es de un solo tiro (hasta 3 pasos) sin feedback
   de ejecución.** No comprueba el test del issue; los parches sintácticamente
   válidos pueden ser semánticamente erróneos. E8 produjo 4 parches, pero 0
   resoluciones.
4. **El resultado es coherente con la literatura:** `arXiv:2612.30224`
   (Patel, 2026) sitúa el cuello de los agentes pequeños en la **edición**, no
   solo en la localización; `arXiv:2602.22124` (SWE-Protégé) obtiene 42,4 % con
   Qwen2.5-Coder-7B y ayuda de experto cloud, no con un 3B local. No se presenta
   ninguna cifra externa como medición propia.

## 7. Coste y siguiente paso

- Entrenamiento E8: 378 s. Evaluaciones Gate B: ~5 min. Dev6: ~2 min de agente
  y ~1 min de evaluación. Coste total de esta iteración: **~15 min** de GPU
  local, sin cloud en inferencia.
- La ruta rápida documentada (`DOCS/ESTRATEGIA_14_RAPIDA_2026-12-24.md`) sigue
  estimando **~2–3 h** para un candidato con arnés determinista + Dev6 + n=29,
  pero **no hay camino corto comprobado** para que un ≤3B alcance ≥6/29.
- Antes de otro gasto se debe pre-registrar una hipótesis distinta. Candidatas
  a evaluar, no ejecutadas:
  - **T1b:** autoentrenamiento con feedback de tests **públicos** y selección
    de candidatos por ejecución (sin oráculo oculto).
  - **T1c:** arnés por etapas con reproducción/localización y contexto de
    repositorio, midiendo primero aplicabilidad y luego resolución.
  - **T2:** escalada local medida (modelo local mayor) como excepción explícita,
    nunca como dependencia silenciosa (Reglas 26/27).

No se sube la nota 14 con este resultado. La siguiente decisión requiere
pre-registro, evidencia pareada y revisión humana.

Assisted-by: DeepSeek V4.1 Flash (opencode)
Revisado-por: pendiente de revisión humana
