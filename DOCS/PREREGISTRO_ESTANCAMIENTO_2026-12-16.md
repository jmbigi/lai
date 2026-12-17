# Pre-registro — batería de estancamiento 2026-12-16

**Regla 18:** predicción escrita **antes** de la campaña formal.
**Regla 12:** n declarado, sin extrapolar más allá de lo medido.
**Estado:** predicción registrada antes de ejecutar
`cargo test --test stagnation_battery`.

## 1. Pregunta

¿La detección de estancamiento de `auto` distingue progreso real de un bucle,
sin detener una rama que reduce el número de tests fallidos?

## 2. Cambios que se miden

- `tool_batch_hash` ignora el `id` de la tool call (solo nombre + argumentos).
- `FailureFingerprint::key` identifica el fallo, no el intento (sin
  `patch_hash` ni `modified_files`); el parche se compara aparte.
- La verificación posterior al cierre del modelo ya no registra un segundo
  intento del mismo estado; los intentos se cuentan tras cada edición.
- `count_test_failures` aporta la señal de progreso (tests fallidos).

## 3. Diseño

Modelo guionizado local (servidor HTTP OpenAI-compatible, sin GPU) sobre un
proyecto pytest mínimo con tres tests. Cada corrida es un `lai auto` real con
`--max-iterations 10`.

| Escenario | Guion | Predicción |
|---|---|---|
| `converge` | 3 → 2 → 1 → 0 tests fallidos | 10/10 exit 0, tests en verde, sin mensaje de estancamiento |
| `identical` | mismo `write_file` dos veces; tests siguen en rojo | 10/10 detenido (guard de edición duplicada o estancamiento) |
| `different` | cuatro parches irrelevantes (a.py…d.py); el fallo no cambia | 0/10 detenidos por estancamiento; terminan por presupuesto |

n = 30 corridas (10 por escenario).

## 4. Criterio de falsación

- Si `converge` se detiene por estancamiento en ≥1/10 corridas → **regresión**
  (falso positivo): se revierte el cambio de doble conteo.
- Si `identical` no se detiene en ≥1/10 corridas → falso negativo: la detección
  no cumple su función mínima.
- Si `different` se detiene por estancamiento en ≥1/10 corridas con menos de
  cuatro intentos → falso positivo de `StopBranch`.

## 5. Límites declarados

- No mide modelos reales ni calidad de reparación; mide las decisiones del
  arnés con un modelo determinista.
- El guard de edición duplicada puede detener antes que el detector; se reporta
  cuál de los dos actuó.
- `StopBranch` con parches distintos puede quedar limitado por
  `LAI_AUTO_TEST_MAX_RUNS` (4 verificaciones periódicas por sesión).

## 6. Enmienda 2026-12-16 (antes de la segunda campaña)

La primera campaña (n=30) se ejecutó con `LAI_AUTO_TEST_MAX_RUNS` por defecto
(4). Cada intento consume dos verificaciones (tras la edición y tras el cierre),
así que solo se observan dos intentos y `StopBranch` (que exige cuatro) no es
alcanzable. Por eso el escenario `different` se midió como «sin paradas
prematuras», no como parada esperada.

Se añade una segunda campaña, n=10, con `LAI_AUTO_TEST_MAX_RUNS=8` (cuatro
intentos completos) para el mismo escenario `different`.

**Predicción:** 10/10 corridas detienen la rama en el cuarto intento con el
mensaje «sin progreso; se detiene la rama», y ninguna se detiene antes.

**Falsación:** cualquier corrida que no pare, o que pare antes del cuarto
intento, refuta la acumulación cross-parche.

## 7. Enmienda 2026-12-16 (segunda) — sin re-verificación redundante

La re-verificación al cierre solo se ejecutaba cuando el modelo no había hecho
nada desde la última suite; aun así consumía una de las cuatro verificaciones y
duplicaba el coste. Ahora, si no hubo ediciones **ni** tool calls desde la
última verificación, se reutiliza el fallo y no se relanza la suite.

**Predicción (n=30, configuración por defecto):** `converge` 10/10 en verde;
`identical` 10/10 detenido; `different` 10/10 con `StopBranch` en el cuarto
intento («4 intentos con el mismo fallo») y 0 paradas previas.

**Falsación:** cualquier corrida de `different` que no pare en el cuarto
intento, o cualquier parada de `converge`, refuta la mejora.