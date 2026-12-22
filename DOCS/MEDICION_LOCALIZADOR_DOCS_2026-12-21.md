# Medición 2026-12-21 — Localizador SWE: documentación fuera del ranking

**Regla 12:** n, IC de Wilson, McNemar pareado.
**Regla 17:** medido sobre instancias SWE-bench reales en sus contenedores.
**Regla 22:** antes/después con artefacto reproducible.
**Estado:** A/B pareado completo. Sube la nota 1.

---

## 1. Defecto

`swebench/locate_hint.py` incluía `.md`, `.rst` y `.txt` **sin penalización**
junto a `.py`. Consecuencia medida en la campaña SWE del 2026-12-21: cuando el
issue mencionaba un término que solo aparecía en documentación, el localizador
elegía un `.txt` de docs y el parche se aplicaba al fichero equivocado.

Segundo defecto asociado, en `swebench/agentless_repair.py`:
`extract_json_object` cortaba del primer `{` al último `}`, lo que no es un
objeto válido si la respuesta contiene más de uno; y `str(data["new_content"])`
convertía un `new_content` anidado en su repr Python.

## 2. Cambio

`locate_hint.py`:
- `.py` recibe un bonus (`CODE_BONUS = 1.0`).
- `.md`/`.rst`/`.txt` se penalizan (`DOC_PENALTY = 0.35`) pero **siguen**
  apareciendo si no hay código que puntúe (dan contexto).
- Constantes explícitas `CODE_EXTS` / `DOC_EXTS`.

`agentless_repair.py`:
- `extract_json_object` prueba **objetos balanceados** y prefiere el que tiene
  `start_line`/`end_line`/`new_content`.
- `_as_source_text` rechaza `new_content` anidado (antes lo stringificaba) y
  acepta lista de líneas; acota a 400 líneas.

## 3. Medición (A/B pareado, mismas instancias)

Arnés: `swebench/measure_localizer_hit.py`. Arranca cada imagen local de
SWE-bench, inyecta `locate_hint` con la variante correspondiente, extrae los
términos del issue y comprueba si el fichero del parche oficial está en el top-k.

n = **58 instancias comunes** (astropy, django; imágenes locales, `--network none`).

| métrica | antes | después | IC95 después | gana solo después | pierde solo después | McNemar |
|---|---|---|---|---|---|---|
| **hit@1** | 6/58 = **10,3 %** | 12/58 = **20,7 %** | [12,3 %, 32,8 %] | 6 | **0** | **p = 0,031** |
| hit@5 | 26/58 = 44,8 % | 31/58 = **53,4 %** | [40,8 %, 65,7 %] | 5 | **0** | p = 0,063 |
| **hit@8** | 28/58 = 48,3 % | 35/58 = **60,3 %** | [47,5 %, 71,9 %] | 7 | **0** | **p = 0,016** |

**Cero regresiones**: ninguna instancia empeoró. Las 6/5/7 ganancias son
unidireccionales.

## 4. Límites

- Solo astropy y django (las imágenes ya descargadas); no cubre sympy, matplotlib,
  sphinx ni repos grandes.
- Los términos clave se extraen con una heurística léxica, no con el modelo.
- Medido con el parser de texto plano de `locate_hint`; no incluye embeddings
  (la nota 1 lo declara pendiente).
- n=58: suficiente para hit@1 y hit@8 al 5 %; hit@5 queda en p=0,063
  (no significativo por sí solo).

## 5. Consecuencia para el tablero

Nota 1 sube de **84 a 86**: el defecto documentado («localización de archivo
top-5 0,725 pero línea/hunk débil», y el fallo de localizar docs) tiene un
arreglo medido con **+10,4 pp en hit@1** (p=0,031), **+11,9 pp en hit@8**
(p=0,016) y **cero regresiones**. No sube más porque la métrica de línea/hunk
sigue débil y el corpus es de dos repositorios.

**Assisted-by:** DeepSeek V4.1 Flash Fast (refuseless)
