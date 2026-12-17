# Pre-registro — routing H4: coste práctico y compuerta de calidad (2026-12-17)

**Reglas:** 12, 15, 17, 18. **Requisito:** REQ-007 (categoría 12).
**Estado:** escrito antes de ejecutar H4; H3 ya refutada y documentada.

## 1. Contexto y separación

H1/H2 refutaron que 0.5b iguale calidad al 3b. H3 encontró paridad 30/30 de
1.5b con 3b en extracción, pero la latencia fue 0,554× (no cumplió el umbral
pre-registrado 0,5×) y por eso no se subió la nota.

H4 usa **muestra nueva y disjunta** (30 códigos `P-8001..P-8030`, nunca usados)
y fija **antes de medir** un umbral de coste práctico `lat(1.5b) <= 0.65 *
lat(3b)`, motivado por el requisito operativo de ahorro de al menos un tercio
en CPU, no ajustado sobre la muestra de H3. Si H4 se cumple, se implementará
una compuerta `min_measured_success_rate` para que `LAI_ROUTE_SMALL` no pueda
elegir un perfil medido con baja calidad por ser más pequeño.

## 2. Diseño

- 30 extracciones nuevas `P-8001..P-8030` con few-shot de extracción; respuesta
  solo el código; grading exacto.
- Modelos locales: `qwen2.5-coder:1.5b` y `qwen2.5-coder:3b` (Ollama,
  `temperature=0`, `seed=42`, `num_predict=24`, CPU).
- Predicción: `acc(1.5b) >= acc(3b) - 0.05` **y**
  `lat(1.5b) <= 0.65 * lat(3b)`.
- Si se cumple, implementar y probar:
  - `RoutingPolicy`/`measured_small_substitute` con umbral de calidad medido
    (por defecto 0.60, configurable con `LAI_ROUTE_MIN_SUCCESS_RATE`);
  - test determinista: 0.5b medido 0.10 queda excluido; 1.5b medido 1.00 es
    elegido frente a 3b; perfil sin tasa medida no sustituye.
- Si se cumple, evaluar subir categoría 12 de 65 a 70 (no más: una clase
  sintética y dos modelos locales).

## 3. Falsación

Si falla la calidad o la latencia, H4 se refuta, se documenta y la categoría 12
permanece en 65; no se cambia el umbral a posteriori.

## 4. Límites

- Una clase sintética (`Extraction`) y dos modelos locales en CPU; la latencia
  es proxy de coste local (coste USD 0).
- La compuerta mide calidad observada de perfiles ya registrados; no inventa
  tasas si faltan (`measured_success_rate=None` no sustituye).

## 5. Referencias

RouteLLM arXiv:2406.18665; FrugalGPT arXiv:2305.05176; `routing.rs`;
resultado H3 en `DOCS/MEDICION_ROUTING_REAL_2026-12-17.md`.
