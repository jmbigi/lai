# Matriz de evidencia y estados

**Reglas:** 10, 12, 17, 18, 21, 22, 24. **Requisito:** REQ-054.
**Fuente canónica:** `DOCS/EVIDENCIA_ESTADOS.json`.
**Verificación:** `python3 scripts/check_claims.py` (incluido en
`make docs-check`).

## Para qué sirve

Cada afirmación de estado debe poder rastrearse a una medición local, un
pre-registro y un criterio. La matriz evita que una misma evidencia aparezca
como «confirmada» en un documento y como «criterio puntual» en otro.

Estados permitidos:

| Estado | Significado |
|---|---|
| `concedida` | Hecho documentado o proposición aceptada; no es una confirmación estadística |
| `criterio_cumplido` | Se cumplió el criterio pre-registrado, que puede ser puntual o marginal |
| `nominal` | p-valor nominal, sin corrección de multiplicidad y sin ser confirmación primaria |
| `invalidada` | La medición no mide lo que decía medir; no se usa como límite de capacidad |
| `no_medida` | La capacidad no se ha medido; no se declara éxito |
| `refutada` | La hipótesis o el criterio de superioridad no se sostiene con los datos |

«Confirmada» no es un estado válido: si se usa en prosa, debe llevar el
calificador que corresponda (`criterio puntual`, `marginal`, `nominal`) o
remitir a esta matriz.

## Reglas de edición

1. Cada entrada necesita `id`, `claim`, `scope`, `source` y `status`.
2. `source` y `prereg` deben ser rutas relativas existentes dentro del repo.
3. `criterio_cumplido`, `nominal` y `refutada` exigen `n`, `criterion` y
   `estimate`; `nominal` exige además `p_value`.
4. `invalidada` exige `notes` con la causa concreta.
5. No se cambian notas, reglas ni pre-registros al actualizar la matriz.

## Dos registros, un puente

No se fusionan porque tienen granularidades distintas:

- **`DOCS/EVIDENCIA_ESTADOS.json`** es una foto del **estado actual** de cada
  afirmación.
- **`experiments/research/registry.jsonl`** es un registro **append-only** de
  eventos `registered`/`result` del programa de investigación.

`scripts/check_evidence_bridge.py` valida las referencias entre ambos:

- si una afirmación declara `research_id`, el id debe existir en el registro;
- una afirmación `criterio_cumplido`, `nominal` o `refutada` exige que la
  investigación asociada tenga resultado final (`confirmed`, `refuted` o
  `inconclusive`);
- la evidencia de un resultado debe existir y `score_change` exige
  `confirmed`.

El puente es opcional: si el registro de investigación no está presente en el
checkout, `make docs-check` muestra `[SKIP]` en vez de fallar. No crea un tercer
registro ni duplica datos.

## Límites

- La matriz es un índice de afirmaciones, no una sustitución de las mediciones
  primarias.
- No convierte un resultado nominal en confirmatorio ni una aritmética en KPI
  de capacidad.
- Las fuentes externas son metodológicas; los resultados son locales.
