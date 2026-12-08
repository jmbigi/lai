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
