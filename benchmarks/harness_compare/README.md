# Comparación de harness: lai vs OpenCode

Medición **experimental** de cómo ejecuta cada harness las mismas tareas con el
**mismo modelo cloud**. Mide el harness, no la capacidad de lai.

> lai se ejecuta aquí con `--allow-remote`, una **excepción explícita a la
> Regla 4** autorizada por el operador para este experimento. Ver
> `DOCS/CAMBIOS_2026-12-01_BENCHMARK_HARNESS_CLOUD.md`.

## Contenido

| Ruta | Qué es |
|---|---|
| `bench_runner.py` | Ejecuta las tareas con uno o ambos harness y verifica con pytest |
| `audit_runs.py` | Reproduce los tool calls de cada log sobre el fixture y comprueba que el resultado coincide con lo que quedó en disco |
| `summarize.py` | Resume `results.jsonl` en tablas markdown con IC95 % (Wilson) |
| `fixtures/` | Proyectos de partida; los tests **fallan antes** de la corrida |
| `results.jsonl` | Una fila por corrida (la evidencia que se conserva) |
| `logs/`, `runs/` | Artefactos locales, ignorados por git (se regeneran) |

## Uso

```bash
export LAI_API_KEY="..."          # clave de OpenRouter
python benchmarks/harness_compare/precheck.py       # los 6 fixtures deben fallar
python benchmarks/harness_compare/check_solvable.py # y deben ser resolubles
python benchmarks/harness_compare/bench_runner.py --reps 2
python benchmarks/harness_compare/audit_runs.py              # integridad: 24/24
python benchmarks/harness_compare/summarize.py
```

Rutas configurables: `LAI_BIN` (por defecto `lai_rust/target/release/lai`),
`OPENCODE_BIN` (por defecto `opencode`), `LAI_AUTH_JSON` (de donde se lee la
clave de OpenRouter si no se exporta `LAI_API_KEY`), `LAI_BENCH_RUNS`.

> **Los directorios de corrida van fuera del repositorio**
> (`%TEMP%/lai_harness_compare/runs/`), y no es un detalle de comodidad:
> OpenCode resuelve la raíz del proyecto subiendo hasta el `.git` más cercano.
> Si la corrida ocurre dentro del repo, OpenCode trabaja sobre el árbol del repo
> —llegó a editar los fixtures— en lugar del directorio de trabajo. Por eso
> `bench_runner.py` llama a `assert_fixture_pristine()` antes de cada corrida y
> aborta si el fixture ya pasa sus tests.

## Tareas

Primera tanda — **fáciles**, con efecto techo (las resuelven ambos harness):

| Tarea | Tipo | Archivo a tocar |
|---|---|---|
| `task1_bug` | bug fix local (2 bugs) | `calc.py` |
| `task2_feature` | implementar `slugify()` con folding Unicode | `textutil.py` |
| `task3_refactor` | bug multi-archivo | `pkg/utils.py` |

Segunda tanda — **duras**, añadidas para romper el techo:

| Tarea | Tipo | Archivos a tocar |
|---|---|---|
| `task4_bug_hidden` | dos defectos en archivos distintos, uno contradice el docstring | `pkg/registry.py` + `pkg/handlers.py` |
| `task5_algo` | orden topológico determinista con ciclos y deps desconocidas | `scheduler.py` |
| `task6_state` | token bucket con reloj inyectable (refill acotado, `n > capacity`) | `ratelimit.py` |

En todas está prohibido modificar el archivo de tests, y el runner comprueba
que no se modificó (`tests_modified`).

`precheck.py` verifica que cada fixture **falla** antes de la corrida y
`check_solvable.py` que cada fixture **es resoluble** con una solución de
referencia. Ambas cosas se comprueban antes de gastar corridas.

## Resultado registrado (2026-12-01, n = 12 por harness, 24 corridas)

| Harness | Resueltas | IC95 % | Tiempo medio | Pasos (med) | Prompt tok/paso |
|---|---|---|---|---|---|
| lai | 11/12 (92 %) | 65–99 % | 41,6 s | 8 | **17 343** |
| opencode | 12/12 (100 %) | 76–100 % | 38,4 s | 6 | **2 294** |

Por nivel: en las **duras** ambos 6/6 y prácticamente el mismo tiempo (51,1 s vs
51,6 s). En las **fáciles** lai 5/6 y OpenCode 6/6, pero la única falla de lai es
un `IndentationError` que dejó en el archivo y no detectó (el bucle `auto` no
valida sintaxis tras editar).

**PRELIMINAR**: `n = 12` no permite afirmar superioridad de un harness sobre otro
(Regla 12), y los intervalos de Wilson se solapan. Lo que sí es claro es el
consumo: **~8,6× más tokens de prompt** en lai, causado por el prompt base
(contexto de proyecto precargado, 17 esquemas de herramientas y el preámbulo de
refinamiento de bug que se dispara en toda tarea). Detalle y limitaciones en
`DOCS/CAMBIOS_2026-12-01_BENCHMARK_HARNESS_CLOUD.md`.

Una tanda anterior, ejecutada con el directorio de trabajo dentro del repo,
quedó archivada en `results_archive_inrepo.jsonl` y **no se usa**: OpenCode
editaba los fixtures originales y el resultado daba una ventaja falsa a lai.

## Integridad: cómo comprobar que nadie tocó las corridas

`audit_runs.py` no se fía de `results.jsonl`. Parte del fixture original,
**reproduce los tool calls que cada agente registró en su log** y compara el
resultado con los archivos que quedaron en el directorio de corrida. Además
exige que ningún archivo del directorio quede sin explicación.

```
verificadas: 24/24   sospechosas: 0/24
```

Es decir: el contenido final de cada corrida lo produjeron los tool calls del
agente, no una edición manual. Si alguien (persona o agente) hubiera escrito un
arreglo por fuera, la fila saldría `NO COINCIDE`.

Los fixtures tampoco se pueden tocar sin que se note: `fixtures/SHA256SUMS`
guarda la huella de los 16 archivos, y tanto `precheck.py` como
`bench_runner.py` la verifican antes de medir. Si un fixture cambia —aunque sea
para dejarlo roto— el hash no coincide y la corrida se aborta. Para regenerar las
huellas tras un cambio intencionado:

```bash
python benchmarks/harness_compare/precheck.py --write-sums
```



