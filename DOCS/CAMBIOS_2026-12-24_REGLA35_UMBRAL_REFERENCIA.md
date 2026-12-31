# Cambio — Regla 35: umbral de exigencia anclado a un modelo frontera-adyacente (2026-12-24)

**Reglas:** 0, 10, 12, 15, 17, 18, 21, 22, 24, 25, 29, 34.
**Estado:** implementada y verificada.
**Motivo (orden del operador):** la evaluación de calidad de entrenamientos y
modelos no puede exigir un nivel superior a un modelo frontera-adyacente; el
ancla es `opencode` con `provider/refuseless` / `deepseek-v4.1-flash-fast`.
Aclaración del operador: para **acreditar** capacidad sí se pueden realizar
pruebas o demostraciones que superen ese umbral.

## Antes

- Los umbrales de rechazo (`≥6/29`, `≥2/6`) se usaban sin calibrar contra
  ninguna referencia: un protocolo que ningún modelo cloud supera podía
  declarar "incapaz" a un 3B local.
- Los `0/5` de la batalla (`P_batalla`) se presentaban como señal sobre el
  modelo, aunque la referencia externa free hizo **5/5 parches y 0/5
  resueltas** con el mismo protocolo.
- No existía documento que fijara el ancla, su fecha ni el estado de
  calibración, ni distinción entre "umbral para rechazar" y "prueba para
  acreditar".

## Después

- `DOCUMENTACION_REGLAS.md` incorpora la **Regla 35**:
  - `T(P) ≤ R(P)`: el umbral de rechazo no puede superar la capacidad medida
    del ancla en el mismo protocolo;
  - si `T > R`, o `R` no está medida, el umbral queda **descalibrado** y solo
    vale como resultado descriptivo;
  - **acreditar** capacidad sí puede exigir más que el ancla (pruebas y
    demostraciones por encima del umbral permitidas);
  - re-medición obligatoria al cambiar modelo, proveedor, versión o arnés;
  - el ancla no es oráculo, no decide notas y no autoriza cloud (Reglas 0/29).
- Nueva ficha `DOCS/UMBRAL_REFERENCIA_CALIDAD_2026-12-24.md` con el ancla
  fijada, la evidencia medida y la deuda de calibración declarada.
- `scripts/check_metarules.py`: nuevo `reference_threshold_errors()` +
  `check_reference_threshold()`; exige la Regla 35 en los seis artefactos y
  valida que la ficha fije proveedor, modelo, fecha y re-medición.
- `tests/test_reference_threshold.py`: 8 tests que pueden fallar (cota
  ausente, regla ausente, modelo/proveedor/fecha cambiados, sin re-medición).
- `AGENTS.md`, `README.md`, `CHECKLIST_ENTREGA.md` (sección 13),
  `.docs/knowledge/reglas.md` y `CHANGELOG.md` resumen/exigen la regla.

## Metodología (Regla 22)

- **Antes:** `P_batalla` sin referencia ⇒ 0/5 interpretado como incapacidad.
- **Después:** `R(P_batalla)` = 0/5 con un cloud grande (5/5 parches) ⇒
  protocolo **descalibrado** para rechazar; `P_gate29` marcado **proxy
  pendiente**.
- **Criterio:** el umbral solo puede rechazar si `T ≤ R` medido; si no, se
  reporta descriptivo.

## Investigación (Reglas 17 y 25)

Marco metodológico, no mediciones locales: `arXiv:2310.06770` (SWE-bench,
oráculo ejecutable), OpenAI *Introducing SWE-bench Verified* (2024-08-13,
subconjunto validado), `arXiv:1911.01547` (Chollet: una escala de dificultad
solo es interpretable anclada a un referente explícito) y NIST AI RMF
(AI 100-1, 2023, *measure/validate*). Limitación declarada: la regla es
gobernanza interna; no es una afirmación empírica global y no presenta cifras
externas como resultados de lai. El catálogo de diversidad geográfica sigue en
`DOCS/FUENTES_GLOBALES_2026-12-17.md`.

## Coste de reversión

Bajo: revertir el commit de la Regla 35 y borrar la ficha y los dos bloques
nuevos del verificador. No toca código de producción ni datos.

## Verificación ejecutada

```text
python3 -m pytest tests/test_reference_threshold.py -q   -> 8 passed
python3 scripts/check_metarules.py                       -> (ver salida)
python3 scripts/check_docs_index.py                      -> (ver salida)
python3 scripts/check_autonomy_scores.py                 -> (ver salida)
```

## Efecto en la nota

**Ninguno.** La categoría 14 sigue en **45/100**: la regla acota el mínimo
exigible, no produce evidencia positiva.

Assisted-by: DeepSeek V4.1 Flash (opencode)
Revisado-por: pendiente de revisión humana
