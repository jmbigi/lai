# Pre-registro — Routing H5: suites reales/multilingües — 2026-12-19

**Categoría:** 12 — Routing y selección de modelo (70).
**Reglas:** 10, 12, 15, 17, 18, 22, 24, 26.
**Antecedente:** `DOCS/MEDICION_ROUTING_REAL_2026-12-17.md` y
`DOCS/CAMBIOS_2026-12-17_ROUTING_CALIDAD_MEDIDA.md`: benchmark de routing
0.5b vs 3b en CPU con clases sintéticas en español; H4 (extracción disjunta
n=30) 1.5b 29/30 vs 3b 30/30, latencia 0,90 s vs 2,08 s (0,433×) confirmada;
H1/H2/H3 refutadas. Límite del tablero: «una sola clase sintética y dos
modelos locales en CPU; compuerta solo con `LAI_ROUTE_SMALL=1`; sin benchmark
de clases abiertas ni modelos mayores».

## Cambio preparado (offline; ejecución pendiente de lane de modelo)

`scripts/routing_benchmark.py` añade dos suites **multilingües**:
1. `classification_multilingual`: **30 mensajes** (5 por idioma: ES, EN, PT,
   FR, DE, ZH; etiquetas balanceadas **10 facturacion / 10 soporte / 10
   ventas**; mismo prompt de clasificación y `normalize` extendido a
   `cls.startswith("classification")`).
2. `extraction_multilingual`: **30 textos** con código de pedido único
   `P-9101…P-9130` (5 por idioma, mismos 6 idiomas; prompt de extracción con
   ejemplos, `normalize` ya soporta `startswith("extraction")`).
3. `--suite multilingual` ejecuta ambas clases; suites antiguas intactas
   (longitudes 30/30/30/30/30).

## Protocolo previsto (cuando el lane local esté libre)

- Endpoint local Ollama (`127.0.0.1:11434`), temperatura 0, seed 42,
  `num_predict=24` (sin cambios en `call_ollama`); mismos prompts para ambos
  modelos; sin red externa ni API keys (Regla 0).
- Par de modelos locales: **`qwen3:1.7b` (≤3B, modelo pequeño candidato) vs
  `qwen2.5-coder:7b` (escalada local medida, Regla 26)**; ambos instalados en
  Ollama; ejecutar en GPU cuando el productor libere el lane.
- Comando previsto:
  `python scripts/routing_benchmark.py --suite multilingual --models qwen3:1.7b qwen2.5-coder:7b --json-out <json>`
  (n=30 por clase × 2 modelos = 120 llamadas; un solo seed).
- La regla existente de routing por clase (`use_small` si accuracy del
  pequeño ≥ grande−0,05 y latencia ≤ `max_latency_ratio`× grande) se aplica
  con `--max-latency-ratio 0.65` (H4 usó 0,65; no se cambia en caliente).

## Predicciones pre-registradas (antes de ejecutar)

| # | Hipótesis / métrica | Umbral de éxito | Predicción |
|---|---|---|---|
| H5a | Exactitud del modelo mayor (7b) | ≥ 0,85 en ambas suites | clasificación 0,85–0,97; extracción 0,80–0,95 |
| H5b | Exactitud del pequeño (1.7b) | clasificación ≥ 0,75 y extracción ≥ 0,65 | clasificación 0,75–0,90; extracción 0,65–0,85 |
| H5c | Latencia pequeño/mayor en GPU | ≤ 0,65× en ambas (gate) | 0,35–0,60× |
| H5d | Integridad | n=30 por clase, 0 errores de servidor; suites antiguas sin cambio (tests) | cumple |
| H5e | Routing por clase vs always-large | exactitud en rango ≥ 0,90 del mayor y latencia media menor, o se publica que no hay ahorro | por medir |

## Regla de decisión

- Si H5a–H5d se cumplen y el routing por clase mantiene la exactitud del
  modelo mayor (≥90 % de su accuracy) con latencia menor, se registra como
  evidencia real para #12; la subida de nota (hasta el máximo de +10 sobre
  70, es decir ≤80) se fija tras ver los datos, sin inflar y declarando que
  las consultas son autor-escritas y multilingües pero no logs reales.
- Si H5a/H5b/H5c fallan, se publica el resultado negativo y **#12 sigue en
  70**; no se re-ajustan prompts ni umbrales sobre el mismo set.
- No se activa la compuerta por defecto (`LAI_ROUTE_SMALL=1` sigue opt-in)
  sin una auditoría posterior con estos datos.

## Límites previstos

- Consultas **sintéticas autor-escritas** en 6 idiomas (no logs reales de
  usuarios); 5 por idioma y 30 por suite; un solo seed y una corrida; modelos
  locales concretos (qwen3:1.7b y qwen2.5-coder:7b) en este hardware; no mide
  tool calling; latencias GPU dependen de Ollama/carga y del hardware; la
  ejecución se difiere mientras el lane compartido esté ocupado.

## Fuentes

- Reglas 12/15/18/22/24/26; `REQ-007` (routing local), `REQ-054` (tablero);
  mediciones H1–H4 previas (`DOCS/MEDICION_ROUTING_REAL_2026-12-17.md`).
