# Pre-registro — P3 baseline válido n=30 y auditoría de oráculo (2026-12-24)

**Reglas:** 0, 12, 15, 17, 18, 21, 22, 24, 26.
**Categoría:** 14 (la nota **no** se modifica con este paso).
**Estado:** congelado antes de ejecutar. Medición de factibilidad y línea base,
no de mejora.

## 0. Motivación

La campaña n=30 anterior **no es evidencia válida** de capacidad:

1. `experiments/swe_strategy/runs/baseline_n30.jsonl` contiene 30 parches vacíos,
   pero el `meta` compartido `lai-v10-3b-chat_latest.meta.json` corresponde a
   la intervención Agentless (14/30 parches) y los logs se sobrescribieron.
   Ambos brazos usaban el mismo slug de predicciones/meta/logs; el baseline
   copió un archivo obsoleto antes de que la intervención lo pisara.
2. `swebench/run_eval.py` exponía los nombres `FAIL_TO_PASS` en el prompt
   (`test_hint`) y en `LAI_TEST_CMD`; eso viola la estrategia revisada
   (oráculo oculto, paridad de información).

Correcciones ya implementadas y probadas (72 tests en
`swebench/test_run_eval.py`):

- `--run-name` separa predicciones, meta, configuración y logs por brazo;
- `--no-oracle-hints` elimina `test_hint` y `LAI_TEST_CMD`;
- se escribe `.config.json` con SHA-256 del binario y `oracle_hints: false`.

## 1. Pregunta e hipótesis

**Pregunta:** con el arnés corregido, sin pistas del oráculo oculto y con
artefactos aislados, ¿cuántas de las 30 tareas SWE reales resuelve el baseline
local `lai-v10-3b-chat:latest` (`Qwen2.5-3B` + QLoRA v10, ≤3B, 4-bit) usando
`lai auto`?

**Hipótesis operativa:** el baseline válido resuelve entre 0 y 2 tareas de 30;
si resolve 0/30, la cota superior 95 % es ≈3/30 (regla del tres) y no se podrá
atribuir una mejora de 20 pp a n=30.

- **Falsación de la línea base trivial:** si el baseline resuelve ≥3/30, hay
  señal real que permite planificar una intervención pareada; si resuelve
  0/30, se publica la cota superior y se decide honestamente si el modelo es
  demasiado débil para la puerta actual.
- No se afirma que el baseline sea inmune a memorización paramétrica; la
  limitación se declara y no se usa como prueba de capacidad general.

## 2. Muestra congelada

- `experiments/swe_strategy/sample_n30.json`: 30 instancias, 5 repos × 6
  (django, sympy, sphinx-doc, matplotlib, scikit-learn), SHA-256 de instancias
  `9777d5c17639903b4bab5bb239524793ea23bd601d0ef48239863b56d92ec228`.
- No se seleccionan ni descartan instancias tras observar resultados.
- **Auditoría S0:** las 30 instancias se auditan con
  `swebench/validity_audit.py`: gold patch ×2 debe resolver con conjuntos
  F2P/P2P estables; parche no-op debe fallar sin romper P2P; patch gold y
  test_patch deben ser disjuntos; imagen registrada por ID. Piloto previo
  (3/3: django-15814, sympy-13877, sphinx-7454) en
  `swebench/data/validity/s0-validity-20261224/report.md`; la auditoría
  completa es requisito para usar el baseline.

## 3. Brazo y comando congelados

- Modelo: `lai-v10-3b-chat:latest` en Ollama local (`127.0.0.1:11434`).
- Binario contenedor: `/home/kubuntu/models/lai_swe_bin/lai`, SHA-256
  `9f43db47c4bbbf46128eda8b7269acabf6d0b7b85babbc92fb396e51d5306de0`.
- Arnés: `experiments/swe_strategy/run_n30.py baseline` con
  `swebench/run_eval.py --run-name baseline_n30_v2 --no-oracle-hints
  --max-iterations 5 --timeout 600 --force`, perfil `full`, planner `hybrid`,
  `LAI_AUTO_TESTS=0`, `LAI_SWEBENCH_INSTALL_BWRAP=0`.
- Sin tests ocultos en el prompt ni `LAI_TEST_CMD`; el agente solo ve el issue
  y el repositorio base.
- Evaluación: `swebench/evaluate.py` sobre las 30 predicciones, red del
  contenedor de evaluación `none`, run-id `baseline-n30-v2-*`.
- Salidas: `swebench/data/predictions/baseline_n30_v2.{jsonl,meta.json,config.json}`,
  copiadas a `experiments/swe_strategy/runs/baseline_n30_v2.*`.

## 4. Métrica y decisión

- Principal: pass@1 sobre 30; se reporta k/30, Wilson 95 %, intervalo de
  regla del tres si k=0, infraestructura separada de fallos del agente.
- La puerta pareada posterior, si se ejecuta intervención, se fija de antemano:
  a n=30 y 0 regresiones, McNemar exacto bilateral p<0,05 exige **b≥6**
  (≥20 pp); para 10 pp en el mejor caso hace falta n≥60.
- Cualquier resultado se registra en `swebench/data/registry.jsonl` y en
  `experiments/research/registry.jsonl` (`RP-2026-011`). La nota 14 sigue 45
  hasta que una intervención real pareada supere la puerta completa.

## 5. Límites

- Baseline de un solo modelo local ≤3B; no prueba ausencia de capacidad.
- Las tareas SWE-bench son anteriores al corte de entrenamiento de Qwen2.5;
  no se excluye memorización paramétrica (arXiv:2506.12286). No se usan
  `FAIL_TO_PASS`/`PASS_TO_PASS` como pistas.
- Ejecución en una sola máquina (RTX 3070 Laptop 8 GB, Ollama 4-bit); sin
  repetir seeds. La evaluación S0 verifica integridad y repetibilidad del
  oráculo, no la semántica de cada posible falso positivo.

## 6. Enmienda 1 (2026-12-24) — extracción de commits internos de `auto`

La corrida `baseline_n30_v2` se detuvo tras 9 instancias y queda **inválida**
como medición: los logs mostraban ediciones exitosas, pero el arnés guardaba
`patch=0B` y estado git vacío. Causa raíz: `lai auto` hace `git commit` tras
cada edición válida y `run_eval.py` extraía `git diff --cached` contra el
`HEAD` nuevo, no contra el commit base. No es un fallo del modelo ni del
oráculo; es un defecto de extracción del arnés.

Corrección antes de reiniciar:

- `run_eval.py` captura `LAI_PATCH_BASE=$(git rev-parse HEAD)` antes de
  ejecutar al agente y extrae `git diff --cached "$LAI_PATCH_BASE"`, que
  incluye commits internos y cambios sin commitear.
- Test de regresión con un repo git temporal que simula `auto` (`commit`
  interno) y verifica que el diff contra la base contiene el cambio.
- `run_n30.py` usa `RUN_TAG=v3` (`baseline_n30_v3`/`intervencion_n30_v3`) y
  exige el SHA-256 congelado del binario antes de iniciar; `baseline_n30_v2`
  queda conservado solo como artefacto inválido.
- Resto del protocolo sin cambios: misma muestra congelada, mismo modelo,
  `--no-oracle-hints`, `--max-iterations 5`, `--timeout 600`, evaluación con
  `swebench/evaluate.py` y red `none`.

La enmienda se registra antes de relanzar el baseline v3; los 9 no-patch de
v2 no se usan para decisión alguna.

**Límite conocido adicional:** el protocolo baseline usa `lai auto` con
`LAI_AUTO_TESTS=0` y sin `LAI_TEST_CMD` (oráculo oculto), por lo que la
aceptación interna de `auto` puede rechazar ediciones no verificadas; eso es
parte del comportamiento medido y se reporta explícitamente al interpretar el
resultado.

## 7. Enmienda 2 (2026-12-24) — S0 NO VÁLIDA y muestra primaria de 29

La auditoría completa S0 terminó con **29/30 instancias válidas**. La instancia
`django__django-10097` es inválida: el parche gold no resuelve (431/438
`FAIL_TO_PASS` pasan y 7 quedan en error), el no-op también deja 431/438 en
verde y la lista `FAIL_TO_PASS` no contiene las pruebas `URLValidator` que el
gold sí corrige. Detalle completo en
`DOCS/MEDICION_S0_VALIDEZ_2026-12-24.md` y
`swebench/data/validity/s0-validity-full-20261224/report.md`.

Decisión pre-registrada antes de evaluar las predicciones:

- **Muestra primaria: 29 instancias S0-válidas**; `django__django-10097` se
  excluye de ambos brazos y se informa aparte. La exclusión se basa solo en S0,
  no en el resultado del modelo.
- El baseline v3 se generó para las 30; su evaluación se filtrará a las 29
  válidas para el análisis primario. Los artefactos de las 30 se conservan.
- La puerta sigue siendo McNemar exacto bilateral: a n=29, `b=6, c=0` da
  p=0,03125; se exige **≥6 ganancias netas y 0 regresiones** para p<0,05.
- Si el baseline resuelve 0/29, se publica la cota superior de regla del tres
  (≈3/29) y el límite de factibilidad; no se inicia una intervención
  infundada.

Las predicciones del baseline se estaban generando en paralelo cuando se
conoció el resultado S0, pero no se inspeccionó ninguna evaluación de
resolución antes de fijar esta enmienda.

## 8. Resultado (2026-12-24)

Baseline completado: **0/30 intentos, 0/29 S0-válidas resueltas**, 19 parches
evaluados, 18 válidos, 11 vacíos y 0 errores de infraestructura. Cota superior
95 % por regla del tres ≈3/29 = **10,3 %**; Wilson 95 % [0–11,7 %]. Los 18
parches válidos fallan al menos un `FAIL_TO_PASS` y 7 rompen además algún
`PASS_TO_PASS`. No hay señal para una intervención pareada con posibilidad
realista de ≥6 ganancias netas; **no se inicia**. **Categoría 14: 45/100.**
Detalle: `DOCS/MEDICION_SWE_BASELINE_N30_2026-12-24.md`.

Assisted-by: DeepSeek V4.1 Flash (opencode)
Revisado-por: pendiente de revisión humana
