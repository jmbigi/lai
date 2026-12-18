# Medición: refinador determinista sobre SWE n=32 (2026-12-18)

**Pre-registro:** `DOCS/PREREGISTRO_SWE_REFINADOR_N32_2026-12-18.md`.
**Reglas:** 10, 12, 13, 17, 18, 22, 24, 25, 26. **Requisitos:** REQ-061,
REQ-049. **Categoría:** 14 (sigue en 45; ver §6).

---

## 1. Diseño ejecutado

| Elemento | Valor |
|---|---|
| Conjunto | primeras **32** instancias de `swebench/data/sample62.txt` (orden del archivo) |
| Predicciones | `swebench/data/predictions/qwen3-8b.jsonl` (63 filas; 32 del subconjunto), SHA-256 del archivo registrado en el informe |
| Brazo A | predicciones sin tocar → `refiner-n32-baseline-20261218` |
| Brazo B | mismo parche pasado por `lai patch refine --json` → `refiner-n32-tratamiento2-20261218` |
| Evaluador | `swebench/evaluate.py` oficial, contenedores limpios, `--timeout 1800`, `--network none` |
| Registro | 3 filas en `swebench/data/registry.jsonl`; `DOCS/REGISTRO_SWE.md` regenerado |

Script reproducible: `scripts/swe_refine_predictions.py`; informe por
instancia en `experiments/swe_refiner/refine-n32-v2.json`.

## 2. Resultado

| Brazo | Resueltas | Tasa | IC95 Wilson | Evaluables | Parches vacíos |
|---|---:|---:|---|---:|---:|
| Baseline | **5/32** | 15,6 % | [6,9 – 31,8] % | 28 | 4 |
| Refinado | **5/32** | 15,6 % | [6,9 – 31,8] % | 26 | 6 |

- Discordantes: `base_only=0`, `trat_only=0` → **McNemar p=1,0**; la muestra
  pareada no tiene ninguna discordancia, así que el resultado es **empate
  exacto**, no superioridad ni degradación.
- H14a (no degradación) **se cumple**.
- H14b (higiene) **se cumple**: el refinador rechazó íntegramente
  `django__django-11740` (toca `tests/.../0001_initial.py`) y
  `django__django-14007` (toca `tests/custom_pk/fields.py`); ambos eran
  `evaluated` en el baseline y quedan `empty_patch` (no evaluables, no
  resueltos). Ninguno estaba resuelto.
- H14c (reducción de cambios) **se falsa**: 26/28 parches aceptados quedan
  idénticos y `django__django-11433` no gana reducción (0,0 %).

## 3. Fallo real encontrado y corregido (Regla 24)

La primera versión del script aplicaba la salida de `render()` tal cual. El
refinador había reubicado el marcador `\ No newline at end of file`, añadiendo
un byte (`4376 → 4377`), y `django__django-11433` pasó de `evaluated` a
**`apply_failed`**. Medido en `refiner-n32-tratamiento-20261218`:
`base_only=0`, pero **una instancia dejó de ser evaluable sin que el contenido
del parche cambiara**.

Corrección: si el refinador no ejecuta ninguna acción (`actions` vacío), el
script conserva **el parche original byte a byte**. Con esa corrección
(`tratamiento2`) el parche aplica de nuevo y el resultado vuelve a 5/32 con 26
evaluables.

Esto es un hallazgo útil: **el refinador no debe reescribir un parche que no
cambia**; la normalización de fin de archivo no es inocua para `git apply`.

## 4. Coste

- Evaluación Docker de 32 instancias por brazo: ≈5–6 min por brazo en este
  equipo (≈1–1,5 h de CPU/Docker en total con reintentos).
- **No se ejecutó inferencia nueva**: la intervención es post-generación sobre
  predicciones congeladas. Este ahorro es deliberado; el cuello de la
  categoría 14 no está en el refinador.

## 5. Limitaciones

- Muestra **por disponibilidad** (primeras 32 de `sample62.txt`), no aleatoria;
  no se extrapola a SWE-bench completo.
- Mide el refinador, **no** la capacidad del modelo ni el bucle agéntico.
- `n=32` con 0 discordancias: el intervalo de la diferencia es amplio; un
  empate exacto no demuestra equivalencia en otra muestra.
- El refinador mejora **higiene** (no evaluar parches que tocan tests), no
  resolución.

## 6. Decisión sobre la categoría 14

- **La nota 14 permanece en 45.** No hay mejora de resolución y el refinador no
  la aporta por diseño. Lo que sí queda demostrado con evidencia ejecutada:
  1. el evaluador y el pipeline son reproducibles a n=32 con registro inmutable;
  2. el refinador detecta parches que tocan el oráculo (2/32) y evita
     puntuarlos;
  3. una normalización aparentemente inocua (fin de archivo) puede romper un
     parche — documentado para no repetirlo.
- Cuello declarado: **capacidad de generación del modelo local** en un
  benchmark donde el 59 % de las tareas no resueltas auditadas por terceros
  tienen defectos de test (contexto externo, no resultado propio). Por eso el
  siguiente paso no es más refinamiento: es una intervención de **localización
  + generación guiada por verificador** con split dev/test y oráculo auditado,
  o una campaña n≥30 con un modelo local mayor registrado como escalada
  medida (Regla 26).

## 7. Reproducir

```bash
python3 scripts/swe_refine_predictions.py \
  --predictions swebench/data/predictions/qwen3-8b.jsonl \
  --out swebench/data/predictions/qwen3-8b-refined-n32-v2.jsonl \
  --report experiments/swe_refiner/refine-n32-v2.json --limit 32
python3 swebench/evaluate.py --predictions swebench/data/predictions/qwen3-8b.jsonl \
  --run-id refiner-n32-baseline-20261218 --limit 32 --keep-going --force
python3 swebench/evaluate.py --predictions swebench/data/predictions/qwen3-8b-refined-n32-v2.jsonl \
  --run-id refiner-n32-tratamiento2-20261218 --limit 32 --keep-going --force
python3 swebench/registry.py --doc > DOCS/REGISTRO_SWE.md
```

---

Assisted-by: DeepSeek V4.1 Flash (refuseless) — agente; revisión humana
pendiente. Evaluación local con Docker; sin cloud ni API keys.
