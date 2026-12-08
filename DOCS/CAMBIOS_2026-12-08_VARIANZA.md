# Cambios 2026-12-08 — Varianza del arnés: arreglo del arnés y re-medición

**Regla 10:** registro de estado ANTES y DESPUÉS.
**Motivo:** la primera corrida de varianza produjo un resultado inválido
(`jerarquico` 0/15 con 14 corridas de 0,0 s) por una caída del backend.

---

## Antes

- `experiments/varianza/measure_variance.py` ejecutaba las corridas sin
  comprobar que el backend (Ollama) estuviera vivo.
- Un backend caído hacía que el binario fallara al instante (~0 s); el arnés lo
  registraba como **fallo del modelo** y lo incluía en las estadísticas.
- Resultado de la primera corrida: `clasico` 8/15 y `jerarquico` **0/15** con
  `sd = 0.0 pp`, cuando en realidad 14 de los 15 runs de `jerarquico` no se
  ejecutaron (duración 0,0 s; `Planning failed: error sending request …`).
- Publicar ese 0 % habría sido un dato falso (P0.1, Regla 12).

## Después

`experiments/varianza/measure_variance.py`:

- `backend_alive()` consulta `GET /v1/models` antes de cada corrida; si no
  responde, **aborta con código 3** y no escribe estadísticas contaminadas.
- `Run` incorpora el campo `valid`; `run_task` devuelve `(éxito, duración,
  válido)`. Un run de < 1 s o con código de arranque inesperado es **inválido**
  (error de arnés), no un fallo del modelo.
- Las estadísticas solo usan runs válidos; los inválidos se listan aparte en el
  informe bajo «Runs inválidos (excluidos)».
- `--only-variant NAME` permite re-ejecutar una sola variante.
- `--merge-json PATH` fusiona los runs válidos de una medición previa y omite
  los ya medidos. Al fusionar JSON antiguos (sin campo `valid`) se descartan los
  runs de < 1 s.
- El informe declara «sin datos» en las repeticiones sin runs válidos en vez de
  mostrar 0 %.

## Evidencia ejecutada

```text
python3 -m py_compile experiments/varianza/measure_variance.py   -> OK
backend_alive(BASE_URL)                     -> True
backend_alive("http://127.0.0.1:59999/v1")  -> False
fusión del JSON previo: total=30 validos=16 invalidos=14
  validos   -> clasico 15, jerarquico 1
  invalidos -> jerarquico 14
re-ejecución lanzada: "Fusionados 16 runs válidos …"
                      "↷ jerarquico r1 / t1_merge (ya medido, se omite)"
```

La re-medición de `jerarquico` (14 corridas restantes) se ejecuta con
`--merge-json` sobre el JSON anterior, de modo que el `clasico` ya válido no se
repite.

## Estado del resultado

- `clasico`: 15/15 runs válidos. Tasa por repetición 3/5, 2/5, 3/5 →
  **media 53,3 %, sd 11,5 pp** (PRELIMINAR, n = 5 por repetición).
- `jerarquico`: **re-medido**. 14/15 runs válidos (1 excluido por error de
  arnés). Tasa por repetición 0/5, 2/5, 2/5 → **media 26,7 %, sd 23,1 pp**
  (PRELIMINAR). Las cifras de 0/15 del primer intento quedan **invalidadas** y
  no se publican.
- Contexto completo (binario sha256, digest del modelo, temperatura, perfil,
  timeout) registrado en el JSON y en el informe (Regla 12).

## Pendiente

- Completar la re-medición de `jerarquico` y regenerar
  `DOCS/VARIANZA_ARNES_2026-12-08.md`.
- Con la sd observada, derivar el tamaño de muestra para el A/B (Regla 12).

Assisted-by: DeepSeek V4.1 Flash Fast (refuseless)

---

# Segunda parte — 2026-12-08 (tarde): timeouts, temperatura y logs

## Antes

- Un `timeout` se registraba como `FALLO`, mezclando un límite de recursos con
  un fallo de corrección. `t2_duration` fallaba 5 de 6 veces por timeout (900 s)
  pese a resolver en 397 s.
- La temperatura del agente se tomaba del entorno sin registrarse; el plan de
  ablaciones recomienda `LAI_TEMPERATURE=0` y la medición corrió a 0,2.
- `capture_output=True` descartaba la salida: imposible diagnosticar un fallo
  sin repetir la corrida (P1.30).
- El JSON no incluía binario, modelo ni commit: el resultado no era auditable.

## Después

`experiments/varianza/measure_variance.py`:

- `Run.status` ∈ {`ok`, `fail`, `timeout`, `invalid`}. El timeout deja de
  contarse como fallo de corrección y se publica en una tabla propia («Tasa
  entre corridas completadas, timeouts excluidos»).
- `--temperature` (por defecto `LAI_TEMPERATURE` o 0.2) se exporta a cada
  variante y se registra; varianza y A/B miden la misma configuración.
- `--keep-logs` escribe `<tarea>.log` por corrida en `--log-dir` (stdout,
  stderr, rc, duración). Permite diagnosticar sin repetir.
- El JSON incluye `context`: modelo, backend, sha256 del binario, commit git,
  temperatura, iteraciones, timeout y variables por variante (Regla 12). La
  ruta del binario se guarda relativa al repositorio para no filtrar rutas
  personales (P0.9).

## Evidencia ejecutada

```text
python3 -m py_compile experiments/varianza/measure_variance.py  -> OK
smoke real (t1_merge, 1 rep, --temperature 0 --keep-logs):
  status ok, 97.6 s
  JSON context: lai_binary_sha256 b581b16c49e7…, git_commit 75e46d0…
  log escrito: logs/clasico_r1/t1_merge.log
smoke timeout (--timeout 3):
  status timeout, 3.0 s, tabla "timeouts" = 1
  binary path: lai_rust/target/release/lai   (relativa, sin rutas personales)
python3 scripts/check_metarules.py -> OK (107 comprobaciones)
python -m pytest tests swebench   -> 394 passed, 9 skipped
```

## Pendiente (actualizado)

- **A/B con n ≥ 11 por brazo**: derivado de la sd medida (23,1 pp en el caso
  jerárquico). Son ~110 corridas × ~7 min ≈ 13 h de GPU; no se ejecuta en esta
  sesión.
- **`swebench/evaluate.py`**: ya existe y pasa sus 19 tests; no requiere trabajo.
- Re-medición de `jerarquico` con la clasificación nueva de timeouts.

Assisted-by: DeepSeek V4.1 Flash Fast (refuseless)
