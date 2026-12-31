# CAMBIOS_2026-12-31_GENERACION_PROYECTOS_ROBUSTA

**Fecha:** 2026-12-31
**Reglas aplicables:** 0, 10, 15, 16, 17, 22
**Estado:** implementado y verificado localmente con modelo CPU.

---

## Antes (medido en código y en vivo)

`lai project` pedía JSON en texto libre y lo parseaba con
`serde_json::from_str` y un fallback `find('[')..rfind(']')` seguido de
`unwrap_or_default()`.

Primera prueba local con `qwen2.5-coder-1.5b-instruct` (GGUF Q4_K_M,
`llama-server` en `127.0.0.1:18080`) y la descripción de una calculadora Python:
el proceso terminó con **exit 0** sin crear archivos, mostrando
`⚠️  Could not parse project structure from model output`. El modelo había
devuelto JSON dentro de un bloque ```json con saltos de línea literales dentro
de `content`, y prosa posterior. El fallback incluía la prosa por usar
`rfind(']')`; el error de `serde_json` se descartaba con `unwrap_or_default()`.

Otros riesgos observados en revisión:

- `target.join(file_path)` aceptaba `../` o rutas absolutas (escape del
  proyecto).
- Entradas sin `path`/`content` se omitían en silencio; rutas duplicadas se
  sobrescribían.
- `unwrap()` en creación de directorios, escritura y permisos.
- La rama de error al ejecutar tests imprimía `✅ Project generated ...` sin
  veredicto.
- `has_python_tests` solo miraba `test_*.py` en la raíz: un proyecto con
  `tests/test_*.py` quedaba sin ejecutar sus tests (falso «sin oráculo»).
- Los modelos pequeños envolvían archivos de código completos en cercas
  markdown (```python), lo que rompía la verificación de sintaxis.

## Después (implementado)

- Salida estructurada: `LlmClient::chat_with_json_schema_messages` envía JSON
  Schema en `/v1/chat/completions`. Para llama.cpp usa el campo nativo
  `json_schema`; para backend Ollama usa
  `response_format: {type: "json_schema", json_schema: {name, strict, schema}}`.
  `cmd_project` define el esquema del array de archivos (`path`, `content`,
  `executable`, todos requeridos, `additionalProperties: false`) y usa
  temperatura 0.2.
- Respaldo determinista de parseo: `extract_json_array` acepta JSON directo o
  cercado, extrae el array equilibrado respetando strings (no `rfind`) y
  reintenta reparando caracteres de control literales con
  `repair_json_control_chars` (ya existente para tool calls). Un array vacío,
  truncado o inválido devuelve error explícito.
- `cmd_project` ahora falla con **exit 1** si la respuesta se trunca
  (`finish_reason=length`), si el JSON no se puede extraer/está vacío o si la
  validación/escritura falla; imprime salida cruda solo como diagnóstico.
- `write_project_files` valida todo antes de escribir: entradas objeto, `path`
  string no vacío, `content` string obligatorio, `executable` booleano
  opcional, sin `..`/absolutas/prefijos y sin duplicados normalizados
  (`./a.py` y `a.py`). Propaga errores sin `unwrap`.
- `strip_markdown_code_fence` quita una cerca externa ```...``` en extensiones
  de código; preserva Markdown (porque sus cercas son contenido legítimo).
- `has_python_tests` busca `test_*.py` en raíz y subdirectorios (hasta
  profundidad 4), ignorando `.git`, `node_modules`, `target`, `__pycache__`,
  venvs y builds. Ahora un layout `tests/` ejecuta pytest.
- `--git` y `--install` dejan de usar `unwrap()` y reportan fallo con exit 1.
  No se ejecutó `--install` en las pruebas (evita `pip install` global).
- Rama de error de `run_tests` muestra `⚠️` en lugar de `✅` cuando no hay
  veredicto de tests.

## Fuentes externas (Regla 17)

- llama.cpp, ejemplo de salida JSON estructurada con JSON Schema:
  https://github.com/ggml-org/llama.cpp/blob/master/examples/json_schema_pydantic_example.py
- Documentación de JSON repair para salidas de LLM (fences, prosa, control
  chars, truncamiento como problema de presupuesto):
  https://feezankhattak.com/blog/fix-invalid-json-from-llm
- Artículo de structured outputs en vLLM/OpenAI-compatible (`response_format`
  con `json_schema`):
  https://kevindavila.dev/en/blog/vllm-structured-outputs-tool-calling
- Comprobación local con `curl` contra `llama-server` 18080: el campo
  `json_schema` de nivel superior fue aplicado y devolvió un array JSON válido
  sin cercas.

## Verificación ejecutada (local, CPU)

- `cargo test --lib project_verification_tests`: **20 passed, 0 failed**
  (`/tmp/opencode/lai-test-project3a.log`). Cubre extracción con cercas y
  newlines literales, rechazo de truncado/vacío, rechazo de traversal,
  validación atómica antes de escribir, strip de cercas y proyectos válidos.
- `cargo test --lib detect_test_command_uses_project_language`: **1 passed**
  (`/tmp/opencode/lai-test-project3b.log`), incluido layout `tests/` y
  exclusión de `node_modules`.
- `cargo build --bin lai`: OK (`/tmp/opencode/lai-build6.log`).
- `cargo fmt --check`: **no ejecutado**; `rustfmt` no está instalado en el
  toolchain y no se instalaron componentes globales.
- Pruebas en vivo con `target/debug/lai project --model local-coder-1.5b
  --base-url http://127.0.0.1:18080/v1 --yes`:
  - Calculadora Python (`/tmp/opencode/proj-calc5`): exit **0**, creó
    `calculadora.py`, `test_calculadora.py` (importa `Calculadora` real),
    `README.md`; `✅ Tests passed.`; verificación manual `python3 -m pytest -q`:
    **5 passed** (el test usa `unittest.TestCase` y sí prueba la clase real).
  - Saludo con layout `tests/` (`/tmp/opencode/proj-saludo4`): exit **0**,
    creó `src/saludo.py`, `tests/test_saludo.py`, `README.md`;
    `✅ Tests passed.`; el test importa `from src.saludo import saludar`.
  - Web estático (`/tmp/opencode/proj-web2`): exit **0**, creó
    `index.html`, `styles.css`, `app.js`, `README.md` con contenido funcional
    básico; aviso `⚠️ ... sin oráculo de comportamiento: no se detectó
    framework de tests; solo se verificó sintaxis`. HTML/CSS no tienen
    validador en `validate_syntax` (solo `.py/.rs/.js/.ts/.jsx/.tsx/.go`), así
    que el aviso es honesto pero limitado.
  - Caso fallido observado antes de esta ronda (`/tmp/opencode/proj-calc4`):
    archivos envueltos en ```python dieron exit 1 por fallo de sintaxis; tras
    `strip_markdown_code_fence` se repitió el caso de calculadora con éxito.
- Casos de fallo previos que confirman rechazo explícito:
  - Ruta duplicada `tests.py`: exit 1 con mensaje `ruta duplicada en la salida
    del modelo: tests.py`.
  - Código truncado del modelo (`raise ValueError(`): exit 1 por fallo de
    sintaxis, proyecto visible para inspección.
- Límite real del modelo probado: `qwen2.5-coder-1.5b-instruct` Q4_K_M es
  flaky; en una ejecución web anterior (`/tmp/opencode/proj-web`) escribió
  contenidos que solo eran el nombre del archivo (`README.md`, `src/app.js`
  con texto `app.js`), y una vez duplicó `tests.py`. Las guardas deterministas
  detectan sintaxis inválida/duplicados/rutas, pero no detectan contenido
  semánticamente pobre cuando el archivo es sintácticamente válido. Una
  segunda ejecución web con instrucción explícita generó contenido funcional.

## Riesgos remanentes (declarados, no resueltos aquí)

- Los tests generados se ejecutan sin sandbox (salida no confiable del modelo,
  P0.13); solo usar con modelos locales en repositorios confiables.
- `--install` puede ejecutar `pip install -r requirements.txt` global o
  `npm install`; no se ejecutó en pruebas y debería revisarse en un cambio
  aparte.
- `cmd_project` no tiene timeout explícito por petición.
- La validación de rutas no resuelve symlinks preexistentes dentro del target;
  un symlink malicioso podría escapar.
- HTML/CSS no se validan sintácticamente; proyectos sin tests solo reciben
  verificación de sintaxis de lenguajes soportados.

Assisted-by: DeepSeek V4.1 Flash (opencode)
Revisado-por: pendiente (operador).
