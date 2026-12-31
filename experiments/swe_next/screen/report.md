# Evaluación SWE-bench Verified — screen-dev6-minicpm5-block-20261224

- Predicciones: `swebench/data/predictions/screen-dev6-minicpm5-block-20261224.jsonl`
- Modelo: `minicpm5-2b-16k:latest`
- Instancias evaluadas: 6
- Puntuadas: 2
- Resueltas: 0
- Tasa de resolución (sobre instancias puntuadas): 0.0%
- Tasa de extremo a extremo (resueltas / intentadas): 0/6 = 0.0%
- Errores de infraestructura: 0
- Parches vacíos: 4

| Instancia | Estado | Resuelta | F2P | P2P | Exit tests | Tiempo |
|-----------|--------|----------|-----|-----|------------|--------|
| `sympy__sympy-17630` | evaluated | no | 0/2 | 0/19 | 1 | 3.6s |
| `sympy__sympy-13647` | evaluated | no | 0/1 | 58/76 | 1 | 6.3s |
| `sphinx-doc__sphinx-8595` | empty_patch | no | - | - | - | 0.0s |
| `scikit-learn__scikit-learn-25747` | empty_patch | no | - | - | - | 0.0s |
| `django__django-14999` | empty_patch | no | - | - | - | 0.0s |
| `matplotlib__matplotlib-25775` | empty_patch | no | - | - | - | 0.0s |

> Solo se puntúan las instancias con tests parseados. Los errores de
> infraestructura y los parches vacíos no cuentan como resueltos ni se
> incluyen en la tasa de resolución.
