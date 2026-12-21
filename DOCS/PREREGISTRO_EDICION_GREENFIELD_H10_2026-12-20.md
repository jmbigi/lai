# Pre-registro H10 — Emisión de herramientas en proyecto vacío / greenfield (2026-12-20)

**Estado:** preregistro antes de implementar el fallback/driver y antes de cualquier corrida de modelo. Esta preparación no ejecuta LLM ni declara éxito.
**Reglas:** 12, 15, 17, 18, 22, 24, 26, 27, 31. **Categoría:** 6 — Edición y aplicación de parches.
**Antecedentes:** sesiones de usuario `406bfced` (perfil Full) y `c36737fa` (perfil Atomic), `qwen2.5-coder:7b` vía Ollama `127.0.0.1:11434`, `lai_rust/target/release/lai auto` en proyecto nuevo `~/proyectos/mi-proyecto`; más piloto H9 de edición multiarchivo existente (`DOCS/MEDICION_EDICION_MULTIARCHIVO_H9_2026-12-20.md`).

---

## 1. Problema observado, no inferido

En los dos intentos greenfield, el workspace quedó sin archivos de proyecto (`README.md`, `src/`, `tests/` ausentes; solo `.lai/`). El log muestra:

1. El modelo entra en fases de especificación/planeación (`BUG`, `FILES`, `ROOT_CAUSE`, `FIX_APPROACH`, `PHASE 2/3`).
2. Emite llamadas de herramienta como texto Python dentro de bloques: `write_file("README.md", ...)`, `replace_lines(...)`, `run_command("pytest ...")`.
3. El arnés no las recibe como tool calls nativas; repite “No tool call emitted; asking the model to act (1/3) … (3/3)”.
4. Cierra con `Task completed (no tool calls requested)` y el gate final corrige: `no se realizó ninguna edición` / `los tests no pasaron o no se ejecutaron`.

Esto es distinto del fallo H9 en repositorios con archivos existentes: ahí sí hubo tool calls nativas en varios casos, pero la reparación de `service.py` se atascó con `IndentationError`, `NameError`, `AssertionError: 0` y 12 timeouts de 300 s. H10 no repite H9 ni cambia el umbral de H9; aborda el cuello greenfield de formato/emisión y fallback.

El desbloqueo manual del proyecto del usuario creó `README.md`, `requirements.txt`, `src/mi_proyecto/__init__.py`, `src/mi_proyecto/calculadora.py` y `tests/test_calculadora.py`; `PYTHONPATH=. python3 -m pytest -q` → **5 passed**. Ese workaround no es evidencia de que `lai auto` haya funcionado.

## 2. Hipótesis H10

En tareas greenfield de alcance mínimo, una corrección determinística y temprana de formato —cuando el modelo produce nombres de herramientas en prosa sin tool calls nativas— aumenta las llamadas válidas y la creación de archivos no vacíos frente al bucle actual de reintentos idénticos sin corrección de formato.

**Variable única:** intervención de fallback/corrección de emisión de herramientas. Mismo modelo local, mismo prompt base de proyecto mínimo, mismo perfil de herramientas, mismo sandbox, mismo límite de iteraciones y timeout por caso.

No se mezcla con: memoria episódica, enrutamiento entre modelos, LoRA/profesor cloud, reparación multiarchivo avanzada ni SWE-bench.

## 3. Intervención futura (implementación pendiente)

Cuando exista lane limpio y se implemente el cambio, el fallback debería:

1. Detectar contenido sin tool calls nativas con nombres claros de herramientas (`write_file`, `replace_lines`, `run_command`, etc.).
2. Inyectar una sola corrección corta y estructurada pidiendo el formato nativo válido; no repetir el plan completo ni simular ejecución.
3. Si tras esa corrección sigue sin haber tool call nativa, terminar temprano con código/clasificación `harness_format_failure`, sin gastar 3 reintentos idénticos ni declarar éxito.
4. Registrar crudo: contenido del modelo, tool calls nativas detectadas, correcciones inyectadas, reintentos, timeouts, archivos escritos y verificación oculta.

**Actualización pre-ejecución (2026-12-20, antes de cualquier corrida H10):** la revisión de código y de los resúmenes de sesión (`406bfced`, `c36737fa`; los JSON en `.lai/sessions` son resúmenes de 624/647 bytes, no transcripciones completas) mostró un hueco determinístico más inmediato: `parse_cli_tool_calls` rechazaba el estilo `write_file(...)` con paréntesis. El fallback de parser `parse_python_call_tool_calls` se implementó y publicó en `df46a59` con pruebas unitarias (`cargo test --lib commands::`: 97 passed, 1 ignored preexistente); no hubo corrida de modelo n=30 ni subida de puntaje. La primera medición H10 con lane limpio evaluará ese parser ya implementado en proyecto greenfield; la corrección de prompt y la parada temprana `harness_format_failure` quedan como H10b separado si el parser no basta. El umbral sigue congelado en ≥24/30 y #6 permanece 80 si la medición es negativa.

**Smoke real de plomería n=1 (2026-12-20, no es H10 n=30):** con lane de evaluación del productor inactivo (`training_service`/monitor de estado vivos, sin `agentic_ab`, `ood_confirm`, `merge_ab_arms`, recovery ni build), qwen2.5-coder:7b por Ollama y binario debug con `df46a59`/`3e5257c`, `lai --base-url http://127.0.0.1:11434/v1 --model qwen2.5-coder:7b auto ... --profile atomic --planner deterministic --max-iterations 2 --max-seconds 180 --sandbox`, sesión `cfb59770`. El modelo emitió JSON desnudo: primero `read_file("saludo.py")` falló por archivo ausente; tras la retroalimentación del bucle emitió `write_file`, que se ejecutó y creó `saludo.py`; `py_compile` OK y la aceptación final fue OK (`lai_rc=0`). En esta corrida no se activó el parser Python nuevo —el modelo usó JSON desnudo—; ese parser queda cubierto por pruebas unitarias y smoke con mock, no por este piloto. Es evidencia de que el flujo greenfield ya no termina sin archivos en esa tarea simple, pero n=1 no estima tasa H10 ni mueve #6.

## 4. Diseño de evaluación futuro

- Driver objetivo: `greenfield_toolcall_campaign.py` o extensión explícita de `edit_multifile_real_campaign.py --mode greenfield`; no usar el workaround manual como brazo LAI.
- Tareas: proyectos Python mínimos e independientes, con archivos esperados y test oculto; semillas y prompts congelados antes de correr.
- Muestra objetivo: **n=30** para estimar tasa con Wilson 95 %. Pilotos manuales n<30 son preliminares y no suben nota.
- Modelo: `qwen2.5-coder:7b` local por Ollama, `LAI_MEMORY_INJECT=0`, `LAI_TOOL_CLASSIFIER=0`, contexto y timeout declarados en el run.
- Lane: sin A/B productor, sin `recovery_flywheel`, sin `training_service` ni runners pesados compartidos; la contención GPU invalidó una corrida previa y no debe repetirse.

Métricas primarias:

1. `valid_native_tool_call_rate`: casos con al menos una tool call nativa válida.
2. `nonempty_file_rate`: archivos objetivo creados con contenido no vacío.
3. `oracle_ok` / `HIDDEN_OK`: cuando el proyecto mínimo tiene test oculto.
4. `no_tool_call_retries`, `format_corrections`, `timeouts`, `harness_format_failure`.
5. `tampered_visible_tests` y falsas aceptaciones; deben ser 0 en el diseño.

Criterio de decisión congelado:

- **H10a — mecanismo activo:** la corrección se dispara solo ante prosa-herramienta/sin tool call y queda registrada; no se activa en llamadas nativas válidas.
- **H10b — eficacia:** éxito de archivos/oráculo ≥24/30 (0,80) y `valid_native_tool_call_rate` ≥24/30; sin aumento de timeouts ni tamper. Si n<30, se publica como preliminar y no mueve el tablero.
- **H10c — negativo:** si no hay mejora, hay más `harness_format_failure`/timeouts, o el modelo sigue sin emitir herramientas tras la corrección, H10 se documenta negativa y **#6 permanece 80**; no se reajustan umbrales ni se reinterpretan timeouts como éxitos.

## 5. Qué NO es H10

- No es repetición de H9 (`--visible-tests`, max-iterations 8, reparación multiarchivo): H9 ya midió ese régimen y fue negativo.
- No es entrenamiento v11 ni evaluación SWE; `recovery_v11` es insumo de la vía #13 y no sube #14.
- No es autorización para usar profesor cloud ni API keys; cualquier excepción cloud sigue acotada por Regla 29 y verificación local.
- No edita puntajes sin corrida válida.

## 6. Fuentes

- Logs de usuario/sesión LAI: `406bfced` (Full) y `c36737fa` (Atomic), `~/proyectos/mi-proyecto`; salida terminal pegada por el operador el 2026-12-20.
- `DOCS/MEDICION_EDICION_MULTIARCHIVO_H9_2026-12-20.md` y crudos `edit_h9_real30_2026-12-20.{json,log}`.
- `DOCS/PREREGISTRO_EDICION_MULTIARCHIVO_H9_2026-12-20.md`.
- Reglas 12, 15, 17, 18, 22, 24, 26, 27, 29, 31.

### Fuentes primarias externas (contexto, no resultados LAI)

La búsqueda/fetch hospedado falló con `400 insufficient credits`; las fuentes se obtuvieron por GET directo de documentos públicos el 2026-12-20. Ninguna cifra externa se presenta como medición de lai.

- Ollama API: `tools` es la lista de herramientas para el modelo, `message.tool_calls` son las llamadas JSON solicitadas y `format` admite `json` o un JSON schema. Fuente: <https://raw.githubusercontent.com/ollama/ollama/main/docs/api.md>.
- llama.cpp server: soporta function calling/tool use y respuesta JSON restringida por esquema; `parallel_tool_calls` depende de la plantilla Jinja del modelo. Fuente: <https://raw.githubusercontent.com/ggml-org/llama.cpp/master/tools/server/README.md>.
- Ficha oficial del modelo base Qwen2.5-Coder-7B-Instruct (Qwen/China): identifica la familia y tarjeta del modelo servido localmente; no sustituye la medición de Ollama/LAI. Fuente: <https://huggingface.co/Qwen/Qwen2.5-Coder-7B-Instruct/raw/main/README.md>.

Implicación para investigación: la ruta nativa depende de plantilla/servidor; el fallback determinístico de H10 ataca el caso observado de llamadas en prosa. La decodificación restringida por gramática/JSON schema queda como hipótesis futura H11 preregistrable por separado, no como cambio post-hoc al umbral o variable de H10.

### Validación offline del driver (2026-12-20, sin modelo)

`python3 scripts/greenfield_toolcall_campaign.py --dry-run` seleccionó **30/30** tareas con `rc=0`; no invocó `lai`, Ollama ni red, y no creó workspaces ni archivo `--out`. `pytest tests/test_greenfield_toolcall_campaign.py -q` → **16 passed**; `ruff check` y `py_compile` de los dos archivos nuevos → OK. Esto valida banco determinístico, CLI, rutas, argv y entorno congelado; no mide eficacia con `qwen2.5-coder:7b`. La corrida real H10 n=30 sigue pendiente de lane GPU limpio y binario trazable; **#6 permanece 80**.

---

Assisted-by: Command Code (commandcode.ai)
