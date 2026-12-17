# Medición — routing real de modelos locales 0.5b vs 3b (2026-12-17)

**Reglas:** 12, 15, 17, 18. **Requisitos:** REQ-007 / REQ-054.
**Pre-registros:** `DOCS/PREREGISTRO_ROUTING_REAL_2026-12-17.md` (H1),
`DOCS/PREREGISTRO_ROUTING_EXTRACCION_2026-12-17.md` (H2).
**Ejecución:** Ollama local `127.0.0.1:11434`, CPU, `temperature=0`, `seed=42`,
`num_predict=24`; binario `lai` en commit `a29a004` + scripts de esta ronda.

## 1. H1 — Classification y CodeReview, n=30 por clase

| Clase | Modelo | Aciertos | Exactitud | IC95 Wilson | Latencia media |
|---|---|---:|---:|---|---:|
| Classification | qwen2.5-coder:0.5b | 3/30 | 0,100 | [0,035–0,256] | 0,22 s |
| Classification | qwen2.5-coder:3b | 21/30 | 0,700 | [0,521–0,833] | 0,85 s |
| CodeReview | qwen2.5-coder:0.5b | 15/30 | 0,500 | [0,332–0,668] | 0,34 s |
| CodeReview | qwen2.5-coder:3b | 26/30 | 0,867 | [0,703–0,947] | 1,36 s |

Estrategias sobre 60 tareas:

| Estrategia | Aciertos | Exactitud | Latencia media |
|---|---:|---:|---:|
| siempre 0.5b | 18/60 | 0,300 | 0,28 s |
| siempre 3b | 47/60 | 0,783 | 1,10 s |
| routing por clase | 47/60 | 0,783 | 1,10 s |

Selección por clase: 3b en ambas (ninguna cumple `acc(0.5b) >= acc(3b) - 0,05`
ni `lat(0.5b) <= 0,5·lat(3b)`). **H1 refutada:** no hay clase donde el modelo
pequeño iguale calidad al mayor; el routing no logra ahorro con paridad.

**Incidencia de arnés:** el primer run comparaba `expected` sin normalizar
(`"BUG"`/`"OK"` mayúsculas) contra `got` normalizado y daba 0/30 en CodeReview;
se corrigió normalizando ambos lados, sin cambiar tareas, prompts ni modelos, y
se repitió completo (tabla arriba).

## 2. H2 — Extraction (muestra disjunta), n=30

Pre-registrada después de H1, con clase y muestra nuevas y los mismos umbrales
(no se ajustó nada sobre la muestra de H1). Few-shot de 2 ejemplos, código
`P-####`.

| Clase | Modelo | Aciertos | Exactitud | IC95 Wilson | Latencia media |
|---|---|---:|---:|---|---:|
| Extraction | qwen2.5-coder:0.5b | 19/30 | 0,633 | [0,455–0,781] | 0,44 s |
| Extraction | qwen2.5-coder:3b | 30/30 | 1,000 | [0,886–1,000] | 1,59 s |

**H2 refutada:** 0.5b queda 36,7 pp por debajo de 3b (fuera del margen de
0,05); la estrategia combinada sobre 90 tareas (30 por clase) usa 3b en las
tres clases y su latencia no baja de 0,85× la de siempre-3b.

## 3. Conclusión honesta

- El router estático `routing.rs` elige el menor perfil capaz dentro del límite
  de 12B; con estos dos modelos, **el modelo pequeño no es un sustituto
  aceptable** en ninguna de las tres clases medidas.
- El resultado **no sube la categoría 12** (permanece en 65): ambas hipótesis
  pre-registradas se refutaron. Sirve como evidencia real de coste/calidad
  n=30 por clase y como límite documentado.
- Observación cualitativa: qwen2.5-coder:0.5b en `generate` tendió a respuestas
  truncadas («factura» en vez de «facturacion»); no se relajó el grader para
  convertirlo en acierto.

## 4. Reproducción

```bash
python scripts/routing_benchmark.py            # H1: classification + code_review + extraction
python scripts/routing_benchmark.py --suite extraction  # H2
```

JSON de evidencia: `routing_results.json` (H1) y `routing_extraction.json` (H2)
en el scratchpad de la sesión; cifras reproducidas en este documento.
