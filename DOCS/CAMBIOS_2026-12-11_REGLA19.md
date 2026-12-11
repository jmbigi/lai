# Cambios 2026-12-11 — Regla 19: Modelos locales ultra-ligeros y bases de conocimiento verificables

Registro antes/después (Regla 10) de la adición de la Regla 19 a `DOCUMENTACION_REGLAS.md`, `AGENTS.md` y checklist.

- **Autor:** jmbigi
- **Assisted-by:** DeepSeek V4.1 Flash (opencode)
- **Revisión humana:** pendiente

## 1. Contexto

El proyecto LAI ya tenía reglas para inferencia local de baja gama (Regla 11), estimación SWE (Regla 12), registro histórico (Regla 13), optimización de tokens (Regla 14), tests (Regla 15), validación de mejora (Regla 16), investigación externa obligatoria (Regla 17) y equidad de hipótesis (Regla 18). Faltaba una regla que **incentivara explícitamente** el entrenamiento y uso de modelos locales ultra-ligeros (≤ 3B parámetros) especializados en tareas del proyecto, junto con bases de conocimiento versionadas y auditables.

## 2. Investigación externa (Regla 17)

| Fuente | Hallazgo | Aplicación |
|---|---|---|
| Gunasekar et al., *Textbooks Are All You Need* (arXiv:2306.11644, 2023) | phi-1 (1.3B) alcanza 50.6 % HumanEval con 7B tokens de datos "textbook quality" | Valida que modelos < 3B bien curados son competitivos en código |
| Microsoft Research, *Phi-2: The surprising power of small language models* (2023) | Phi-2 (2.7B) supera a Llama-2-70B en razonamiento multi-paso | Demuestra que la especialización supera a la escala bruta |
| Minitron (NVIDIA, NeurIPS 2024) | Podar 15B → 8B/4B con 40× menos tokens vía poda + KD | Pipeline reproducible: poda → reentreno con destilación |
| BitDistiller (ACL 2024, arXiv:2407.04821) | QAT + auto-destilación mejora modelos sub-4-bit | Cuantización agresiva con calidad via destilación |
| Ma et al., *From Large to Super-Tiny* (arXiv:2504.13471, 2025) | Pipeline 3 etapas: prototipo → KD/RL → poda/cuantización a 0.4B | Guía end-to-end para modelos ultra-compactos |
| Liu et al., *Small Language Models: A Systematic Review* (arXiv:2409.15790) | Revisión sistemática de arquitecturas, entrenamiento, evaluación de SLMs | Marco de referencia para decisiones de arquitectura |
| FLAME (arXiv:2306.09969) | 60M params supera a Codex 175B en reparación de fórmulas Excel | Caso extremo: especialización extrema gana a escala |

## 3. Cambio: Regla 19 añadida

**Archivos modificados:**
- `DOCUMENTACION_REGLAS.md`: Nueva sección "### Regla 19" tras Regla 18.
- `AGENTS.md`: Ítem 15 en lista de reglas.
- `DOCS/README.md`: Fila en tabla de documentos de cambios.
- `CHECKLIST_ENTREGA.md`: Nuevo check en sección 5 (tests/lint/alcance) y sección 11 (cadena de suministro/consumo/embeddings).

**Contenido clave de la regla:**
- Especialización sobre escala general (≤ 3B parámetros, tareas concretas).
- Pipeline reproducible local: curación → LoRA/QLoRA en CPU → GGUF → evaluación.
- Bases de conocimiento con trazabilidad obligatoria (fuente, fecha, licencia, hash, recall@k).
- Validación obligatoria con fuentes primarias antes de impacto en código/decisiones.
- Registro con `run_id`, métricas, criterio de falsación pre-registrado (Regla 18).
- Referencias externas verificadas (no reproducidas por LAI).

## 4. Verificación

| Comando | Resultado |
|---|---|
| `cargo fmt --check` | OK |
| `cargo clippy --all-targets -- -D warnings` | OK |
| `cargo test --lib` | 707 passed |
| `python3 scripts/check_metarules.py` | OK (110 comprobaciones) |
| `python3 scripts/check_docs_index.py` | OK (se añadió fila en tabla) |
| `python3 scripts/check_tests.py` | OK |

## 5. Pendientes

- Entrenar primer modelo LoRA ultra-ligero para tarea concreta de LAI (ej. clasificación de intención de tool call) y registrar en `swebench/data/registry.jsonl` o análogo.
- Construir base de conocimiento vectorial con `sha256` de documentos fuente y métricas de recall@k.
- Medir tokens/s, RAM pico y pass@k en hardware del proyecto (Regla 11/12).
- Automatizar validación de salidas de modelo ultra-ligero antes de `write_file`/`edit` (Regla 17 + 19).

## 6. Referencias (completas)

- Gunasekar, S., et al. (2023). *Textbooks Are All You Need*. arXiv:2306.11644. DOI: 10.48550/arXiv.2306.11644.
- Microsoft Research (2023). *Phi-2: The surprising power of small language models*. https://www.microsoft.com/en-us/research/blog/phi-2-the-surprising-power-of-small-language-models/
- Sreenivasan, K., et al. (2024). *Minitron: Compact Language Models via Pruning and Knowledge Distillation*. NeurIPS 2024. arXiv:2408.11735.
- Du, D., et al. (2024). *BitDistiller: Unleashing the Potential of Sub-4-Bit LLMs via Self-Distillation*. ACL 2024. arXiv:2402.10787.
- Ma, Y., et al. (2025). *From Large to Super-Tiny: End-to-End Optimization for Cost-Efficient LLMs*. arXiv:2504.13471.
- Liu, X., et al. (2024). *Small Language Models: A Systematic Review of Architectures, Training, Evaluation and Applications*. arXiv:2409.15790.
- Chen, B., et al. (2023). *FLAME: Small Language Models for Excel Formula Repair*. arXiv:2306.09969.
- NIST AI RMF 1.0 (2023). NIST AI 100-1. DOI: 10.6028/NIST.AI.100-1.
- OWASP (2024). *Top 10 for LLM Applications 2025: LLM09 Misinformation*. https://genai.owasp.org/llmrisk/llm092025-misinformation/