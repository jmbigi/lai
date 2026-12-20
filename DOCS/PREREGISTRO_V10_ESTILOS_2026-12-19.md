# Pre-registro v10: diversidad de estilos y transferencia en L1 (2026-12-19)

**Regla 18.** **Reglas:** 12, 14, 15, 17, 18, 19, 21, 22, 24, 26, 27, 28.
**REQ-013 / REQ-060. Categoría:** 13.
**Estado:** escrito **antes** de evaluar; el entrenamiento ya estaba lanzado con el
diseño que se describe (no se cambia nada tras ver resultados).

---

## 1. Punto de partida (medido, no supuesto)

El control L1 demostró que la «transferencia» de v9 era **adaptación al estilo del
enunciado**: 7/96 en el estilo visto (`canary_v3`) y **4/96 vs 3/96** (p=1,0) con
5 estilos nuevos (`canary_L1`). El alumno había visto **un solo estilo** de
enunciado en el flywheel.

Hipótesis operativa: la diversidad de estilos en el **entrenamiento** es la
palanca que falta. Si el alumno ve 8 redacciones distintas, debería dejar de
depender de una en concreto.

## 2. Cambio (una variable)

`scripts/data_flywheel.py` pasa de **1–3 estilos** a **8 estilos** de enunciado
por tarea. Los 8 estilos son **disjuntos** de los 5 de `canary_L1` (comprobado
por script contra subcadenas distintivas: `dado x, entregue`, `debe retornar`,
`recibe x y su resultado`, `cuya salida sea`, `(x) ->`). Los estilos 1–3
coinciden con `canary_v3` a propósito: `canary_v3` deja de ser OOD de estilo y
pasa a ser **control de estilo visto**.

Distribución obtenida en `flywheel_v10.jsonl` (194 trayectorias verificadas,
49 familias):

| Estilo | n |
|---|---:|
| Para | 34 |
| Dentro | 33 |
| Implementa | 25 |
| Escribe | 24 |
| Programa | 23 |
| Incluir | 22 |
| Codifica | 17 |
| Crea | 16 |

## 3. Diseño congelado

| Elemento | Valor |
|---|---|
| Alumno | v10: 996 ejemplos (244 curado + 174 flywheel train + 578 transcripciones), LoRA r16, 4 épocas con early stopping |
| Validación | 5 familias del flywheel (20 filas) fuera del entrenamiento |
| Profesor | 7b local; **194/200** trayectorias verificadas (97 %) |
| Semillas | 3 (`--seed 42/43/44`), mismo dataset |
| Test primario | `canary_L1.json` (96 tareas, estilos no vistos) — McNemar exacto pareado |
| Test secundario | `canary_v3.json` (96 tareas, estilos vistos) |
| Brazos | base `:18080` vs v10 `:18082` |
| Config | `atomic`, 4 iteraciones, ctx 8192, temp 0,2, `--preflight 4` |
| Primaria | éxito completo (aceptación + artefacto + verificador) |
| Secundarias | mutaciones válidas, p50/p95, por familia, varianza entre semillas |

## 4. Hipótesis y regla de decisión (congelada)

- **H-DIV:** v10 supera a la base en `canary_L1` con McNemar p<0,05.

| Resultado en L1 | Acción |
|---|---|
| p<0,05 y ≥10 pp en las 3 semillas | **nota 13 sube a 60** (con IC y varianza) |
| p<0,05 y 3–10 pp (o no en las 3 semillas) | **nota 13 sube a 55**; no a 60 |
| p≥0,05 en la semilla principal | **nota 13 sigue en 50**; publicar negativo |
| v10 empeora L1 | nota 13 sigue 50 y se conserva v9/v8 como referencia |

Nota: el umbral sigue siendo la **magnitud práctica** además de la significación;
un p<0,05 con <3 pp no mueve la nota.

## 5. Límites declarados

- Benchmark sintético de operaciones simples; no es SWE.
- 32 familias OOD ⇒ bootstrap por familia aproximado.
- Tres semillas de entrenamiento; sin comparación de tamaños (0,5B vs 1,5B/3B).
- La latencia solo es interpretable si la evaluación corre sin entrenamiento
  concurrente en la GPU; si coinciden, se declara no comparable.

## 6. Referencias

COGS (Kim & Linzen 2020, DOI 10.18653/v1/2020.emnlp-main.731); Deng et al. 2024
(DOI 10.18653/v1/2024.naacl-long.482); LoRA (arXiv:2106.09685); Distilling
Step-by-Step (arXiv:2305.02301); Connor (1987) Biometrics 43:207-211. Cifras
externas = contexto, no resultados de lai.

---

Assisted-by: DeepSeek V4.1 Flash (refuseless) — agente; revisión humana
pendiente. Entrenamiento e inferencia 100 % locales.
