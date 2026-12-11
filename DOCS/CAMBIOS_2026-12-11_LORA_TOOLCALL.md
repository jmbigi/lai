# Cambios 2026-12-11 — LoRA tool-call Qwen2.5-0.5B

Registro antes/después (Regla 10) del primer entrenamiento LoRA para clasificación de tool calls en LAI.

- **Autor:** jmbigi
- **Assisted-by:** DeepSeek V4.1 Flash (opencode)
- **Revisión humana:** pendiente

## 1. Contexto

Primera corrida de entrenamiento LoRA local (CPU) para especializar Qwen2.5-0.5B-Instruct en clasificación de intención de tool calls de LAI (16 tools). Pipeline: dataset sintético → LoRA r=16 → evaluación GPU.

## 2. Dataset (data/toolcall/)

Generado con `gen_toolcall_dataset.py` basado en schema de tools de LAI:

| Split | Ejemplos | Single-tool | Multi-tool | Negativos |
|---|---|---|---|---|
| train | 664 | 414 (62%) | 250 (38%) | — |
| val | 83 | — | — | — |
| test | 83 | 60 (72%) | 23 (28%) | — |

Tools cubiertos (train): read_file (233), edit (174), grep (102), write_file (80), list_dir (71), run_command (69), todo (68), replace_lines (64), apply_patch (26), load_tools (18), bash (16), find_files (15), repo_map (13), run_python (12).

## 3. Entrenamiento

| Parámetro | Valor |
|---|---|
| Base model | Qwen2.5-0.5B-Instruct (local HF) |
| LoRA rank | 16 |
| Alpha | 32 |
| Dropout | 0.05 |
| Learning rate | 5e-5 |
| Epochs | 3 |
| Max seq len | 2048 |
| Grad accumulation | 4 |
| Batch efectivo | 4 |
| Device | CPU (entrenamiento) |
| Train runtime | 4408 s (~73 min) |
| Trainable params | 8.8M (1.75%) |
| Peak RSS | 2.5 GB |

Loss: 2.05 → 0.066 (3 epochs).

## 4. Evaluación (GPU RTX 3070)

| Métrica | Valor |
|---|---|
| Exact Match Rate | 22/83 = 26.5% |
| Tool Precision | 47.0% |
| Tool Recall | 35.9% |
| Tool F1 | 39.4% |

**Análisis de errores:**
- 27.7% del test son multi-tool (modelo entrenado 37.7% multi-tool pero no generaliza bien)
- Herramientas raras en train (bash, apply_patch, find_files, repo_map, load_tools, run_python) → F1 bajo
- Modelo genera JSON correcto + explicación en español → requiere extractor robusto
- Casos single-tool: ~83% accuracy (5/6 en smoke test)

## 5. Comparativa con DeBERTa Tool Classifier

| Modelo | Tarea | Micro F1 | Params | Entrenamiento |
|---|---|---|---|---|
| DeBERTa-v3-small | Tool selection (multi-label) | **1.000** | 141M | 2 min GPU |
| Qwen2.5-0.5B LoRA | Tool call generation | 0.394 | 502M (8.8M trainable) | 73 min CPU |

**Conclusión:** DeBERTa classifier (Tool RAG style TinyAgent) es superior para selección de tools. LoRA generativo requiere más datos multi-tool y fine-tuning de formato.

## 6. Registro SWE (Regla 13)

`run_id: lora_toolcall_qwen0.5b_20261211` en `swebench/data/registry.jsonl`.

## 7. Próximos pasos

1. Aumentar dataset multi-tool a 5k-10k ejemplos
2. Añadir loss de formato JSON estricto
3. Entrenar con más epochs / learning rate scheduling
4. Evaluar en benchmarks reales (XLAM, DispatchQA)
5. Quantization INT4/INT8 para inferencia CPU

## 8. Verificación

| Comando | Resultado |
|---|---|
| `cargo test --lib` | 707 passed |
| `python3 check_metarules.py` | OK (110) |
| `python3 check_docs_index.py` | OK |
| LoRA train (CPU) | 73 min, loss 2.05→0.066 |
| LoRA eval (GPU) | 26.5% EM, 39.4% F1 |

## 9. Referencias

- TinyAgent (arXiv:2409.00608): DeBERTa tool RAG recall 0.998
- DispatchQA (EMNLP 2025): sintético query→function_call
- Salesforce XLAM: 60k function calling samples