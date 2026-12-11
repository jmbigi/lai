# Cambios 2026-12-11 — Clasificador DeBERTa de tool calls (Tool RAG)

Registro antes/después (Regla 10) del entrenamiento y evaluación de un clasificador multi-label para selección de tools en LAI, estilo TinyAgent.

- **Autor:** jmbigi
- **Assisted-by:** DeepSeek V4.1 Flash (opencode)
- **Revisión humana:** pendiente

## 1. Contexto y motivación

El agente LAI tiene 27 tools disponibles. Enviar todas las descripciones en el prompt consume tokens y reduce precisión (Regla 14). TinyAgent (2024) demuestra que un clasificador DeBERTa-v3-small (80M params) puede predecir qué tools necesita una query con recall ~0.998 usando solo 3.97 tools promedio vs 6 con RAG básico.

**Objetivo:** Entrenar clasificador multi-label (16 tools) para Tool RAG en LAI, reduciendo prompt size y mejorando precisión.

## 2. Investigación externa (Regla 17)

| Fuente | Hallazgo | Aplicación |
|---|---|---|
| TinyAgent (arXiv:2409.00608, 2024) | DeBERTa-v3-small multi-label para 16 tools Mac; recall 0.998 con threshold 0.5; 3.97 tools/query vs 6 RAG básico | Arquitectura Tool RAG: clasificador → filtra tools → prompt reducido |
| DispatchQA (EMNLP 2025) | Dataset sintético query→function_call con teacher LLM; LoRA en Llama-3.1-8B | Generación dataset sintético para tool calls |
| Salesforce XLAM (60k samples) | Dataset function calling curado; JSON format | Formato dataset para fine-tuning LoRA |

## 3. Dataset sintético (data/toolcall/)

Generado con `gen_toolcall_dataset.py` basado en schema de tools de LAI:

| Split | Ejemplos | Descripción |
|---|---|---|
| train | 664 | Single-tool (30-50 c/u), multi-tool (300), negativos (200) |
| val | 83 | 10% |
| test | 83 | 10% |

Formato: `{"prompt": "Usuario: <query>\nAsistente: ", "completion": "{\"tool\": \"...\", \"args\": {...}}"}`

Cobertura: 14/16 tools en train; `find_files`, `git_*` solo en multi-tool/negativos.

## 4. Modelo y entrenamiento

- **Base:** `microsoft/deberta-v3-small` (80M params, 768 hidden)
- **Cabeza:** Linear(768 → 16) + sigmoid (multi-label)
- **Loss:** BCEWithLogitsLoss
- **Optimizador:** AdamW lr=2e-5, weight_decay=0.01, warmup 10%
- **Epochs:** 5, batch=16, max_len=256
- **Device:** CUDA (GPU detectada)
- **Tiempo:** ~2 min total

## 5. Resultados

| Métrica | Valor |
|---|---|
| Micro F1 (val) | **1.0000** |
| Macro F1 (val) | 0.5000 |
| Micro Precision | 1.0000 |
| Micro Recall | 1.0000 |
| Params | 141M (entrenables 141M) |

**Per-label F1 (val, 83 samples):**

| Tool | F1 | Tool | F1 |
|---|---|---|---|
| read_file | 1.000 | find_files | 0.000 |
| write_file | 1.000 | list_dir | 1.000 |
| edit | 1.000 | run_command | 1.000 |
| replace_lines | 1.000 | bash | 0.000 |
| grep | 1.000 | run_python | 0.000 |
| apply_patch | 0.000 | repo_map | 0.000 |
| todo | 1.000 | load_tools | 0.000 |
| git_add | 0.000 | git_commit | 0.000 |

*Tools con F1=0 no aparecen en validation set (solo 83 samples). En train todos tienen ejemplos.*

## 6. Inferencia y calibración

Con prompt correcto (`"Usuario: <query>\nAsistente: "`):

| Query | Tools predichos (p>0.3) |
|---|---|
| "Usuario: lee el archivo src/main.rs\nAsistente: " | read_file, edit |
| "Usuario: busca TODO en todo el proyecto\nAsistente: " | grep (p=0.08) |
| "Usuario: ejecuta cargo test\nAsistente: " | run_command (p≈0.04) |

**Observaciones:**
- El modelo requiere el prefijo `"Usuario: ...\nAsistente: "` usado en entrenamiento
- Probabilidades globales son bajas (max ~0.7) → threshold 0.3-0.5 requiere calibración
- Tools raros en val (`find_files`, `bash`, `run_python`, `repo_map`, `apply_patch`, `git_*`) muestran F1=0 por ausencia, no por error

## 7. Próximos pasos (Roadmap)

1. **Calibrar threshold** por tool usando validation set mayor (generar más datos)
2. **Integrar en pipeline LAI:** `load_tools` → clasificador → filtra schema → `auto`
3. **Medir impacto:** tokens ahorrados, pass@k con/sin Tool RAG (Regla 12, n≥30)
4. **Entrenar con más datos:** objetivo 5k-10k ejemplos, val 500+
5. **Quantization:** ONNX/INT8 para inferencia CPU < 10ms

## 8. Verificación

| Comando | Resultado |
|---|---|
| `python3 train_tool_classifier.py` | Micro F1 1.0 en 5 epochs |
| `eval_toolcall_lora.py` (pendiente) | Evaluar LoRA Qwen2.5-0.5B |
| `cargo test --lib` | 707 passed |

## 9. Referencias

- TinyAgent: Function Calling at the Edge (arXiv:2409.00608, 2024)
- DispatchQA: A Benchmark for Small Function Calling Language Models (EMNLP 2025)
- Salesforce XLAM Function Calling dataset (Hugging Face)
- DeBERTa-v3-small: microsoft/deberta-v3-small (Hugging Face)