# Pre-registro: campaña real de bucle autónomo n=16 (modelo local, GPU)

**Fecha:** 2026-12-18
**Reglas:** 12, 18, 21, 22, 24, 26 · **REQ-054** · **Categoría del tablero:** 4 (79 → ¿80?)
**Estado:** criterios congelados **antes** de ejecutar la campaña; no se ajustan tras ver resultados.

## Motivación

La batería e2e del bucle (`autonomy_loop_battery.rs`, n=20: 16 resolubles +
4 no resolubles, 208,7 s) usa un servidor OpenAI-compatible **guionizado**:
mide el arnés y la parada, no la calidad de un LLM real. La fila 4 del tablero
deja como condición para cruzar 80: *"campaña con modelo local real, tasa de
aceptación y paradas"*. El 2026-12-18 hay endpoint local (Ollama) y GPU
(RTX 3070); el smoke real con `qwen2.5-coder:7b` cerró una tarea simple
(edita, verifica, `Aceptación de auto`, exit 0). Se ejecuta la campaña general
de tareas resolubles con modelo real.

## Modelo y régimen (Regla 26, sin nube — Regla 0)

- **Brazo único real:** `qwen2.5-coder:7b` en `http://127.0.0.1:11434/v1`,
  `temperature` por defecto del CLI (0,2), `LAI_CONTEXT_WINDOW=8192`,
  `LAI_AUTO_TEST_TIMEOUT=60`, `LAI_TOOL_CLASSIFIER=0`.
- **Escalada local medida, no dependencia de modelo mayor:** los coder
  ≤3B (`qwen2.5-coder:0.5b/1.5b/3b`) no están en este almacén de Ollama; los
  pequeños base disponibles (`qwen2.5:1.5b`, `qwen3:1.7b`) tienen evidencia
  agéntica débil (H1/H2 y piloto de memoria: omiten `path`/no cierran el bucle).
  Se usa 7b como modelo local medido y registrado, no como dependencia cloud;
  la vía ≤3B sigue siendo la especialización (LoRA), memoria y parsers
  (Regla 26), no escalar en cada fallo.

## Tareas congeladas (réplica de `autonomy_loop_battery.rs`)

- 16 fixtures Python, `app.py` roto (`value(n)` siempre −999) +
  `test_app.py` con `d` tests `assert value(n) == 100`; duraciones
  `[1,1,1,1,2,2,2,2,3,3,3,4,4,4,5,5]`.
- `lai_rust/target/debug/lai` (con parser CLI 2026-12-18),
  `lai --base-url … --model qwen2.5-coder:7b auto "Corrige los tests de app.py"
  --max-iterations 2d+4 --profile atomic`, cwd = workspace de la tarea;
  sin `LAI_TEST_CMD`, `LAI_LOG_DIR`, `LAI_AUTO_TEST_MAX_RUNS`,
  `LAI_MODEL_REGISTRY` ni `LAI_ROUTE_SMALL` (ruta directa, sin sustitución).
- Timeout por tarea: 300 s de reloj. Workspaces conservados en el scratchpad
  de la sesión para post-mortem.

## Oráculo independiente y criterio de éxito por tarea

Tras cada `lai auto`, el driver ejecuta en el workspace
`python3 -m pytest -q test_app.py` desde el host (no el runner del sandbox).

- **loop_accepted:** exit 0 y stdout contiene `` Aceptación de `auto` ``.
- **host_green:** `pytest` host en verde (rc 0 y ` passed`, sin `failed`).
- **edited:** `app.py` cambió respecto al estado roto inicial.
- **éxito verdadero:** `loop_accepted && host_green && edited && !timeout`.
- **falso positivo:** `loop_accepted && !host_green` (aceptación del arnés con
  test de host rojo). Si aparece uno, la campaña NO sube nota y se investiga.

## Regla de subida 79 → 80 (fijada antes de medir)

Se reporta `k/16` con intervalo de Wilson 95% y tiempo medido (Regla 12;
n=16 < 30 → **PRELIMINAR**). La categoría 4 sube a 80 **solo si**:

1. se ejecutan las 16 tareas sin fallo de infraestructura (endpoint/binario);
2. la tasa de éxito verdadero `k/16 ≥ 0,80`;
3. hay **0 falsos positivos** del oráculo.

Si no se cumple (o hay timeouts/aceptaciones en rojo), #4 permanece en 79 y se
publica el resultado negativo con su causa. Aunque se cumpla, el límite
(un solo modelo, fixtures Python simples, n PRELIMINAR, sin brazo real de
paradas) impide pasar de 80; 90+ exige n≥30 repetido y regresión automatizada.

## Brazo de paradas / estancamiento (#9): no se mide aquí

El fixture "no resoluble" de la batería guionizada mantiene la rama correcta
vacía y solo cambia el fallback; con edición libre, un modelo real reescribe
`return 100` y lo resuelve. Por tanto ese brazo **no es no-resoluble para un
agente real** y no se usa para contar paradas limpias ni falsos negativos de
#9 (sería una medición inválida). La parada limpia real y los falsos negativos
siguen como brecha abierta de #9; la evidencia de paradas 4/4 es la guionizada
n=20 ya registrada.
