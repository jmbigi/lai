# Pre-registro — multiplicidad del servicio de especialización (bloque 31–42)

**Reglas:** 12, 17, 18, 22, 24, 30. **Requisito:** REQ-054.
**Estado:** propuesta fijada antes de medir; **no activa** hasta aprobación
explícita del operador. No modifica retroactivamente la política v3 ni los
ciclos 1–30.

## 1. Problema

El ciclo 9 reportó `p=0,0129` en L3b y `p=0,0037` en el combinado L1+L3b,
ambos nominales. Con 18 ciclos acumulados, Bonferroni da
`α = 0,05/18 ≈ 0,00278`; ninguno de los dos valores lo supera. La corrección
actual es post-hoc. Para el siguiente bloque hace falta una regla fijada antes
de mirar los datos.

## 2. Alcance

- Ciclos **31–42** (12 ciclos) del servicio local, si el operador los aprueba.
- Se conservan la política v3, los guardianes congelados y los umbrales
  existentes. Este pre-registro solo gobierna el análisis de multiplicidad.
- L1 sigue siendo la confirmación primaria; L3b es secundaria y no promueve por
  sí sola.

## 3. Regla de análisis

1. **Familia de pruebas:** como máximo **12** pruebas confirmatorias, una por
   ciclo, sobre L1.
2. **Umbral:** Bonferroni fijo `α = 0,05/12 ≈ 0,00417` por prueba. Si se
   ejecutan menos de 12 ciclos, se conserva el denominador 12 (conservador).
3. **Reporte:** además del p nominal, se publica el p ajustado por Holm
   usando **m=12 fijo** (no el número de ciclos efectivamente ejecutados) y el
   IC95% pareado. Así el denominador pre-registrado no se reduce si el bloque
   se corta antes.
4. **Sin parada opcional por significación:** el bloque termina por número de
   ciclos, por parada del operador o por fallo de infraestructura; no se alarga
   ni se corta porque un p intermedio cruce un umbral.
5. **L3b y combinado:** se reportan como secundarios/nominales; no se usan para
   promoción ni para declarar confirmación.
6. **Cero promociones:** si ninguna prueba supera el umbral ajustado, se
   publica el resultado negativo y no se sube ninguna nota.

## 4. Predicción y falsación

- **Predicción:** algún candidato del bloque supera L1 con `p_ajustado<0,05` y
  `Δ≥+5 pp`, sin regresión en los guardianes.
- **Falsación:** si ningún candidato lo logra, la hipótesis de mejora
  confirmatoria en este bloque se rechaza; se documenta el negativo.
- **Criterio de éxito operativo:** estado del servicio coherente con
  `state.json`/`kpis.json`, sin promociones por L3b ni por el combinado.

## 5. Qué no cambia

- No se reajustan v3, los umbrales de aceptación, los guardianes ni las notas
  0–100.
- No se reutilizan L2 ni el conjunto que reveló un fallo para confirmar.
- No se ejecuta con systemd/cron sin permiso (Regla 30).
- No se usa cloud, API keys ni modelos propietarios (Regla 0).

## 6. Fuentes

- McNemar, Q. (1947), *Psychometrika* 12(2):153–157,
  DOI:10.1007/BF02295996.
- Brown, Cai y DasGupta (2001), *Statistical Science* 16(2):101–133,
  DOI:10.1214/ss/1009213286.
- Lan y DeMets (1983), *Biometrika* 70(3):659–663, para el principio de gasto
  alfa secuencial si el operador prefiere esa variante en un bloque futuro.
- Evidencia local: `DOCS/SERVICIO_ESPECIALIZACION_2026-12-20.md` §17,
  `DOCS/MEDICION_SERVICIO_CICLO9_2026-12-21.md`.

## 7. Aprobación

Este documento no se considera activo hasta que el operador lo apruebe antes
del ciclo 31. Cualquier cambio posterior se registra como enmienda fechada y
no se aplica hacia atrás.
