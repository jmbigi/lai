# Cambios 2026-12-22 — mejoras CPU para especialización y localización SWE

## 1. Problema y alcance

El operador pidió experimentos **sin GPU, solo CPU**, y mejorar dos categorías
del tablero:

- **13 — Especialización con modelos pequeños: 60.**
- **14 — Calidad de resolución SWE: 45.**

No se sube ninguna nota del tablero: no hay una medición nueva de capacidad
≤7 días que lo justifique (Regla 21). Este cambio prepara infraestructura
ejecutable y mejora el diagnóstico; la mejora de calidad se medirá después.

## 2. Antes → después

| Área | Antes | Después |
|---|---|---|
| Error de timeout en `auto` | `Error: error sending request for url (...)`; el usuario no sabía si era red, modelo o límite de tiempo | Si el error encadenado es un timeout de `reqwest`, se imprime modelo, límite configurado y alternativas locales (`--max-seconds 120`, 0.5B, `lai chat`) |
| Ranking de líneas en `swebench/locate_hint.py` | Cada keyword aportaba solo su primera aparición; un comentario podía eclipsar la definición | `line_score` pondera keywords, definiciones/clases y comentarios; `best_snippets` devuelve hasta 4 líneas ordenadas y deduplicadas |
| Reparador Agentless | `best_line` contaba solo keywords, sin el ranking de `locate_hint` | Reutiliza `locate_hint.line_score`; una definición real gana a una mención en comentario |
| Preparación de entrenamiento CPU | No había comprobación ligera; `train_lora.py` falla al importar si faltan `peft`/`datasets` | `experiments/especializacion/cpu_readiness.py` valida modelo, JSONL y dependencias sin importar torch/PEFT; `--require-deps` falla si falta algo |

## 3. Cambios concretos

### `lai_rust/src/commands.rs`

- Nuevo `llm_timeout_message(model, max_seconds)`.
- Nuevo `llm_timeout_hint(error, model, max_seconds)`: recorre `error.chain()`,
  detecta `reqwest::Error::is_timeout()` y devuelve un mensaje accionable.
- El bucle `auto` imprime el error original y, si aplica, la pista.
- Tests: `timeout_message_names_model_limit_and_local_alternatives` y
  `timeout_hint_ignores_non_timeout_errors`.

### `swebench/locate_hint.py`

- `MAX_SNIPPETS` 2 → 4.
- `DEFINITION_PREFIXES` (`def `, `class `, `async def `).
- `line_score`: +2 por keyword, +3 por definición/clase, −1 por comentario.
- `best_snippets`: ordena por score y línea, deduplica.
- `rank` usa `best_snippets` una vez por fichero.

### `swebench/agentless_repair.py`

- `best_line` usa `locate_hint.line_score`; mantiene el desempate por la primera
  línea. No cambia el contrato de `attempt`, `attempt_diff` ni `attempt_lines`.

### `experiments/especializacion/cpu_readiness.py`

Comprueba, sin cargar el modelo:

- `config.json`, pesos `.safetensors`/`.bin`, tokenizer;
- JSONL de train/validación con `prompt` y `completion` no vacíos;
- dependencias `torch`, `transformers`, `peft`, `datasets`, `accelerate`,
  `safetensors` mediante `importlib.util.find_spec`.

Salida legible o `--json`; código 1 si falta modelo/dataset, 0 si solo faltan
dependencias. `--require-deps` convierte las dependencias en error.

## 4. Verificación ejecutada

```text
python -m pytest swebench/test_locate_hint.py experiments/especializacion/test_cpu_readiness.py -q
9 passed, 2 warnings in 1.76s
```

Los 2 warnings son opciones `asyncio_mode`/`asyncio_default_fixture_loop_scope`
de pytest sin el plugin asyncio; son preexistentes y no afectan a estos tests.

```text
python experiments/especializacion/cpu_readiness.py
modelo: C:\Desa\lai\models\qwen2.5-coder-0.5b-instruct  OK
train: 174 filas  OK
val: 20 filas  OK
deps faltantes: peft, datasets
listo para validar: True
listo para entrenar: False
```

```text
cargo fmt --check
OK

cargo test --lib auto_harness_tests::timeout -- --nocapture
test commands::auto_harness_tests::timeout_hint_ignores_non_timeout_errors ... ok
test commands::auto_harness_tests::timeout_message_names_model_limit_and_local_alternatives ... ok
2 passed; 0 failed; 827 filtered out

cargo test --lib
817 passed; 0 failed; 12 ignored; finished in 33.84s

cargo clippy --all-targets -- -D warnings
OK
```

El primer `clippy` detectó un `needless_borrow` en `llm_timeout_hint(&e, &llm.model(), ...)`;
se corrigió a `llm.model()` y ambas comprobaciones quedaron verdes.

```text
python -m pytest swebench/test_locate_hint.py experiments/especializacion/test_cpu_readiness.py -q
9 passed, 2 warnings in 2.13s
```

Los dos avisos son de configuración de `pytest-asyncio` (`asyncio_mode` y
`asyncio_default_fixture_loop_scope`), ya presentes antes de este cambio.

## 5. Lo que NO se ejecutó y por qué

- **Entrenamiento LoRA real:** falta `peft` y `datasets`; el sistema usa Python
  3.14 y `requirements-train.txt` fija versiones que no están instaladas.
  `cpu_readiness.py` lo declara en vez de fallar con un `ImportError` opaco.
- **Medición SWE real:** `swebench/measure_localizer_hit.py` requiere Docker e
  imágenes SWE-bench; Docker no está disponible en este equipo. No se presenta
  una cifra SWE nueva.
- **Cambio de notas 13/14:** sin medición real no se toca el tablero.

## 6. Fuentes (Regla 17)

- Xia et al., *Agentless: Demystifying LLM-based Software Engineering Agents*,
  arXiv:2407.01489 — localización y reparación en dos fases, base del pipeline.
- Jimenez et al., *SWE-bench: Can Language Models Resolve Real-World GitHub
  Issues?*, arXiv:2310.06770 — definición del benchmark y de la evaluación.
- Hu et al., *LoRA: Low-Rank Adaptation of Large Language Models*,
  arXiv:2106.09685 — adaptadores de bajo rango.
- Dettmers et al., *QLoRA: Efficient Finetuning of Quantized LLMs*,
  arXiv:2305.14314 — entrenamiento eficiente en recursos limitados.
- Hugging Face PEFT, documentación de `PeftModel`/`LoraConfig`:
  https://huggingface.co/docs/peft — base del pipeline `train_lora.py`.

No se usan cifras externas como resultados de lai; solo como patrón de diseño.

## 7. Reversión

Cambios aislados y sin migraciones:

- revertir el commit devuelve el mensaje de timeout genérico y el ranking
  anterior;
- `cpu_readiness.py` y sus tests son nuevos y no afectan al runtime;
- no se modifican datos, modelos ni adaptadores existentes.
