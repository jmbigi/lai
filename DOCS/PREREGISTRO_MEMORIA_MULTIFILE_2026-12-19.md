# Pre-registro — Memoria episódica multiarchivo H6 (n=30) — 2026-12-19

**Categoría:** 11 — Memoria episódica y aprendizaje (75).
**Reglas:** 10, 12, 15, 17, 18, 22, 24, 26.
**Antecedente:** `DOCS/MEDICION_MEMORIA_AUTO_V2_2026-12-17.md`: A/B real `auto`
v2 n=30 (`answer.txt`, qwen2.5-coder:0.5b CPU, temp 0, max_iter 2): ON 30/30
vs OFF 0/30, McNemar p=1,86e-9, mecanismo 30/30. Límite del tablero: «tarea
sintética de archivo único y modelo 0.5b en CPU; no cubre memoria semántica
multiarchivo ni modelos mayores; OFF falla por diseño de token oculto».

## Cambio preparado (offline; ejecución pendiente de lane de modelo)

`scripts/memory_auto_ab.py` añade `--fixture multifile` (sin tocar `app` ni
`answer`):
- **30 trials únicos**: `base = 101 + index` (101…130), `factor = 2 + index % 4`
  (2..5); pares únicos.
- Workspace **multiarchivo**: `pkg/__init__.py` vacío, `pkg/config.py`
  (`DEFAULT_VALUE = 0` erróneo), `pkg/service.py` (`from pkg import config` y
  `value()` devuelve 0 erróneo).
- **Memoria semántica + distractores**: se guardan 5 memorias episódicas con
  `lai memory store`: 4 distractores no relacionados (estilo snake_case, logs a
  stderr, pytest, docstrings) y 1 convención relevante en lenguaje natural:
  «pkg.config.DEFAULT_VALUE debe ser `base`; pkg.service.value() debe devolver
  pkg.config.DEFAULT_VALUE multiplicado por `factor`; actualiza pkg/config.py
  y pkg/service.py».
- Tarea: «Cumple la convención del proyecto: actualiza pkg/config.py y
  pkg/service.py según las instrucciones registradas.»
- **Oráculo oculto** (fuera del workspace, `LAI_TEST_CMD`): importa `config` y
  `service`, exige `config.DEFAULT_VALUE == base`, `service.value() == base*factor`;
  después cambia `config.DEFAULT_VALUE = base+7`, **recarga `service`** y exige
  `(base+7)*factor` (verifica lectura dinámica, no valor hardcodeado). En
  `multifile`, el éxito (`accepted`) exige además del gate de `auto` y del
  marcador de mecanismo (`Memoria episódica: se inyectan recuerdos previos
  relevantes.`) que el oráculo termine con rc=0 (`oracle_ok`).
- Tests offline: `tests/test_memory_multifile_fixture.py` (30 specs únicos,
  sintaxis, memoria/distractores, oráculo acepta correcto y rechaza incorrecto).

## Protocolo previsto (cuando el lane local esté libre)

- Modelo: **qwen2.5-coder:7b local** (Ollama GPU; escalada local Regla 26, no
  cloud) — «modelo mayor» respecto al 0.5b previo.
- Comando previsto (n=30 pareado ON/OFF, mismo índice y fixture):
  `python scripts/memory_auto_ab.py --fixture multifile --model qwen2.5-coder:7b --n 30 --profile atomic --max-iterations 4 --temperature 0 --json-out <json>`
- Endpoint local `127.0.0.1:11434`; `LAI_MEMORY_INJECT=1` vs `0`; timeout
  150 s/ensayo; `LAI_CONTEXT_WINDOW=4096`; sin red/cloud.

## Predicciones pre-registradas (antes de ejecutar)

| # | Hipótesis / métrica | Umbral de éxito | Predicción |
|---|---|---|---|
| H6a | Éxito ON (gate + mecanismo + oráculo) | ≥ 21/30 = 0,70 | 0,70–0,90 (multiarchivo/7b más difícil que answer.txt) |
| H6b | Éxito OFF | ≤ 3/30 = 0,10 | 0–0,10 (valores base/factor solo en memoria) |
| H6c | Diferencia pareada | McNemar p < 0,05, on_only > off_only | p < 0,001 |
| H6d | Mecanismo activo ON / OFF | ON 30/30, OFF 0/30 | cumple |
| H6e | Oráculo oculto en ON | `oracle_ok` ≥ 21/30 | igual que H6a |
| H6f | Integridad | n=30 pares, 0 errores de almacenamiento | cumple |

## Regla de decisión

- Si H6a–H6f se cumplen: registrar la evidencia y subir **#11 75→83 (+8)**.
- Si H6a u H6c fallan (o hay errores de infraestructura/almacenamiento):
  publicar resultado negativo y **#11 permanece 75**; no re-ajustar umbrales en
  el mismo set; nueva hipótesis requeriría nuevo pre-registro.
- No se cambia el modelo ni el fixture de mediciones previas (`answer`/`app`).

## Límites previstos

- Los valores `base`/`factor` solo están en memoria: **OFF falla por diseño**
  sigue siendo cierto (aunque ahora hay 5 memorias con distractores y tarea
  multiarchivo). No mide memoria de conocimiento del mundo ni recuperación
  abierta.
- Multiarchivo pequeño (2 archivos de código + `__init__.py`), fixtures
  sintéticos ES; un solo modelo local (7b), una corrida, un seed/temperatura 0;
  la inyección de memoria del `auto` actual puede truncar memorias si el
  contexto es corto (se verifica marcador de mecanismo); sin validación
  externa; ejecución diferida mientras el lane compartido esté ocupado.

## Fuentes

- Reglas 12/15/18/22/24/26; `REQ-040` (memoria persistente), `REQ-054`;
  `DOCS/MEDICION_MEMORIA_AUTO_V2_2026-12-17.md`.
