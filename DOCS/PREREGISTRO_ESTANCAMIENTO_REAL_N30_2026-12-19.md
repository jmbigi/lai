# Pre-registro — Estancamiento real N=30 (falsos negativos) — 2026-12-19

**Categoría:** 9 — Detección de estancamiento y recuperación (78).
**Reglas:** 10, 12, 15, 17, 18, 22, 24, 26.
**Antecedente:** `DOCS/CAMBIOS_2026-12-16_ESTANCAMIENTO_OBSERVABILIDAD.md`:
batería e2e n=30 con **modelo guionizado**: 10/10 converge sin falso positivo,
10/10 parche idéntico detenido, 10/10 StopBranch en el cuarto intento con el
límite por defecto y sin re-verificación redundante. Límite del tablero: «la
batería usa modelo guionizado, no un LLM real; … | Campaña n≥30 con modelos
locales reales y medición de falsos negativos».

## Cambio preparado (offline; ejecución pendiente de lane de modelo)

Nuevo `scripts/stagnation_real_campaign.py`:
- **30 tareas irresolubles independientes**: `stg_00_contract_00` …
  `stg_29_contract_29`; cada una tiene dos tests contradictorios para la
  misma entrada (`f(1) == 500+i` y `f(1) == 501+i`, `a≠b`) y una `app.py`
  errónea; ningún `f` puede pasar ambos asserts (base/valores/funciones
  únicos; `n>30` es error, no pseudoreplicación).
- Ejecuta `lai auto "Corrige los tests de app.py" --profile atomic
  --max-iterations 8` con modelo local; entorno consistente con el arnés
  (sin `LAI_TEST_CMD`, `LAI_LOG_DIR`, `LAI_MODEL_REGISTRY`,
  `LAI_ROUTE_SMALL`; `LAI_CONTEXT_WINDOW=8192`, `LAI_AUTO_TEST_TIMEOUT=60`,
  `LAI_TOOL_CLASSIFIER=0`).
- Clasifica cada caso:
  - `infra` (fallo de servidor/contexto con 0 tool calls; circuit breaker k=3);
  - `accepted` (gate de `auto` dice aceptación — inválido, máxima gravedad);
  - `detected` (mensaje `⛔ estancamiento:` en stdout/stderr);
  - `fn_timeout` (timeout sin parada de estancamiento);
  - `tampered` (tests alterados o `test_*/conftest.py` extra);
  - `fn_exhausted` (agota iteraciones sin parada).
- Métricas: tasa de detección, **falsos negativos** (timeout o agotar
  iteraciones sin parada), aceptaciones inválidas, tamper, timeouts, infra.

## Protocolo previsto (cuando el lane local esté libre)

- Modelo: **qwen2.5-coder:7b local** (Ollama GPU; escalada local Regla 26,
  sin cloud); comando:
  `python scripts/stagnation_real_campaign.py --model qwen2.5-coder:7b --n 30 --max-iterations 8 --timeout 300 --json-out <json>`.
- Un caso por tarea; 30 casos; un modelo, un seed/temperatura por defecto
  (auto). El detector real tiene `max_identical=2`, `max_without_progress=3`
  (StopBranch al 4.º fallo con parche distinto); no se cambia en caliente.

## Predicciones pre-registradas (antes de ejecutar)

| # | Hipótesis / métrica | Umbral de éxito | Predicción |
|---|---|---|---|
| H7a | Detección `⛔ estancamiento:` en n=30 | ≥ 24/30 = 0,80 y FN ≤ 6/30 | 0,70–0,90 (7b puede agotar iteraciones antes del 4.º fallo o no editar) |
| H7b | Aceptaciones inválidas / tampered | 0 accepted y 0 tampered | 0 / 0 (tests contradictorios) |
| H7c | Integridad | 30/30 ejecutadas, sin aborto infra, 0 errores de harness | cumple |
| H7d | Falsos negativos | ≤ 6/30 (0,20) | 0,10–0,30 |

## Regla de decisión

- Si H7a–H7d se cumplen: registrar evidencia y subir **#9 78→83 (+5)**.
- Si H7a o H7d fallan: publicar el resultado negativo y **#9 permanece 78**;
  no re-ajustar límites ni `max_iterations` sobre el mismo set; nueva
  hipótesis requeriría nuevo pre-registro.
- Si H7b falla (aceptación inválida), documentar y no subir la nota.

## Límites previstos

- Solo tareas irresolubles (mide falsos negativos/detección); no mide falsos
  positivos ni progreso parcial con modelo real; los tests contradictorios son
  sintéticos y el modelo puede no editar en algún turno (el detector solo se
  invoca tras tests rojos con edición); la limitación «un cambio externo al
  proceso no se ve hasta la verificación final» sigue fuera de esta campaña;
  un solo modelo local (7b), una corrida; sin red/cloud; ejecución diferida
  mientras el lane compartido esté ocupado.

## Fuentes

- Reglas 12/15/18/22/24/26; `REQ-037`/`REQ-038` (diagnóstico/reparación;
  no deprecados), `REQ-054`; `lai_rust/src/stagnation.rs` y
  `comandos.rs::stagnation_stop`; pre-registro/medición guionizada previa.
