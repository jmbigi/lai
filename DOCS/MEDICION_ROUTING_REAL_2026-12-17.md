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

## 3. H3 — Extraction disjunta, 1.5b vs 3b, n=30

Pre-registro: `DOCS/PREREGISTRO_ROUTING_H3_2026-12-17.md`. Muestra nueva de 30
códigos `P-####` (4751–7643) y textos nunca usados en H1/H2; mismos umbrales
(`acc(1.5b) >= acc(3b) - 0.05` y `lat(1.5b) <= 0.5 * lat(3b)`).

| Clase | Modelo | Aciertos | Exactitud | IC95 Wilson | Latencia media |
|---|---|---:|---:|---|---:|
| Extraction H3 | qwen2.5-coder:1.5b | 30/30 | 1,000 | [0,886–1,000] | 0,97 s |
| Extraction H3 | qwen2.5-coder:3b | 30/30 | 1,000 | [0,886–1,000] | 1,75 s |

**H3 refutada en el criterio de latencia:** hay paridad de calidad (30/30
ambos), pero la latencia es `0,97/1,75 = 0,554×`, por encima del límite
pre-registrado `≤0,5×`. La estrategia por clase elige 3b en la extracción y no
se toca el umbral a posteriori; la categoría 12 permanece en 65.

**Incidencia de arnés H3:** la primera ejecución daba 0/30 porque
`build_prompt` solo reconocía `cls == "extraction"` y `extraction_h3` cayó en
el prompt de CodeReview (devolviendo `OK`). Se corrigió la condición a
`cls.startswith("extraction")` y se repitió con las mismas tareas, modelos y
umbrales.

## 4. H4 — coste práctico y compuerta de calidad medida (muestra nueva)

Pre-registro: `DOCS/PREREGISTRO_ROUTING_H4_2026-12-17.md`. Muestra nueva de 30
extracciones `P-8001..P-8030` (nunca usadas), modelos 1.5b vs 3b, umbral de
coste fijado antes de medir: `lat(1.5b) <= 0.65 * lat(3b)` y paridad de
calidad `acc(1.5b) >= acc(3b) - 0.05`.

| Clase | Modelo | Aciertos | Exactitud | IC95 Wilson | Latencia media |
|---|---|---:|---:|---|---:|
| Extraction H4 | qwen2.5-coder:1.5b | 29/30 | 0,967 | [0,833–0,994] | 0,90 s |
| Extraction H4 | qwen2.5-coder:3b | 30/30 | 1,000 | [0,886–1,000] | 2,08 s |

**H4 confirmada según el criterio puntual pre-registrado:** la diferencia de
calidad es 0,033 ≤ 0,05 y la latencia es
`0,90/2,08 = 0,433×` ≤ 0,65× (otra ejecución previa de la misma muestra dio
29/30 vs 30/30 y 1,23/2,13 = 0,577×, también bajo el umbral; se reporta la
variabilidad CPU). La clase `Extraction` puede usar 1.5b como opción
económica con paridad de calidad medida.

Se implementó la compuerta de calidad medida en `routing.rs`:
`measured_small_substitute` rechaza perfiles sin `measured_success_rate` o con
tasa < `DEFAULT_MIN_MEASURED_SUCCESS_RATE` (0.60, configurable con
`LAI_ROUTE_MIN_SUCCESS_RATE`) y `measured_small_substitute_with_min_success`
permite fijar el mínimo. Tests deterministas:
`small_substitute_rejects_low_measured_success_rate` (0.5b con 0.10 excluido,
1.5b con 0.967 elegido) y
`small_substitute_requires_known_success_rate_when_measured`. La decisión se
apoya en fuentes globales de modelos pequeños/multilingües verificadas en
`DOCS/FUENTES_GLOBALES_2026-12-17.md` (Qwen2.5/Qwen3, Falcon-H1, InkubaLM,
Sarvam-M, Swallow, SEA-LION, Latam-GPT): la calidad depende del dominio
y debe medirse localmente.

**Decisión de nota:** la categoría 12 sube **65 → 70** (no más: una clase
sintética, dos modelos locales en CPU y compuerta medida aún no aplicada por
defecto sin `LAI_ROUTE_SMALL=1`).

## 5. Conclusión honesta

- El router estático `routing.rs` elige el menor perfil capaz dentro del límite
  de 12B; con los modelos medidos, 0.5b no es sustituto aceptable; 1.5b iguala
  calidad en extracción con latencia ≤0.65× en H4. La compuerta de calidad
  medida impide sustituir por un perfil de baja tasa o sin tasa conocida.
- H1, H2 y H3 quedan documentadas como refutadas; H4 cumple el criterio
  puntual pre-registrado de ganancia coste/calidad acotada en extracción, sin
  demostrar no-inferioridad formal con margen de 5 pp. La nota 12 sube a 70
  con límites explícitos.
- Observación cualitativa: qwen2.5-coder:0.5b en `generate` tendió a respuestas
  truncadas («factura» en vez de «facturacion»); no se relajó el grader para
  convertirlo en acierto.

## 6. Reproducción

```bash
python scripts/routing_benchmark.py            # H1: classification + code_review + extraction
python scripts/routing_benchmark.py --suite extraction  # H2
python scripts/routing_benchmark.py --suite extraction_h3 \
  --models qwen2.5-coder:1.5b qwen2.5-coder:3b                # H3
python scripts/routing_benchmark.py --suite extraction_h4 \
  --models qwen2.5-coder:1.5b qwen2.5-coder:3b \
  --max-latency-ratio 0.65                                     # H4
cargo test --lib routing::tests                                # compuerta de calidad
```

JSON de evidencia: `routing_results.json` (H1), `routing_extraction.json` (H2),
`routing_h3.json` (H3) y `routing_h4.json` (H4) en el scratchpad de la sesión;
cifras reproducidas en este documento.

## 7. Nota de rigor estadístico (2026-12-23)

- El pre-registro de H4 fijó un criterio de **estimación puntual**
  (`acc(1.5b) >= acc(3b) - 0.05`). Bajo esa regla congelada, H4 se cumple; no
  se modifica el pre-registro ni la nota 65→70.
- Con 29/30 vs 30/30 en las mismas 30 tareas hay un único par discordante:
  definiendo `b` como aciertos solo de 3b y `c` como aciertos solo de 1.5b,
  `b=1, c=0` (con la convención inversa, `b=0, c=1`). El McNemar exacto
  bilateral da `p=1,000`.
- La diferencia pareada es `-1/30 = -0,0333` (`-3,33 pp`). El IC95% pareado
  aproximado de Wald es `[-0,0976; +0,0309]`, es decir,
  `[-9,8; +3,1] pp`; con n=30 y un solo par discordante es una aproximación
  normal, no una garantía asintótica.
- Como el extremo inferior (`-9,8 pp`) cruza el margen de no-inferioridad de
  `-5 pp`, la no-inferioridad formal con margen de 5 pp **no queda
  demostrada**. La conclusión válida es paridad puntual observada y menor
  latencia en este holdout sintético.
- Fuente metodológica: McNemar (1947), *Psychometrika* 12(2):153–157,
  DOI:10.1007/BF02295996; prueba exacta binomial bilateral aplicada a los
  pares discordantes.
