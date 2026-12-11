# Cambios 2026-12-11 — Regla 17: Investigación externa obligatoria y referencias verificables

Registro antes/después (Regla 10) del refuerzo de la Regla 17 en `DOCUMENTACION_REGLAS.md`, `AGENTS.md`, `CHECKLIST_ENTREGA.md` y `scripts/check_metarules.py`.

- **Autor:** jmbigi
- **Assisted-by:** DeepSeek V4.1 Flash (opencode)
- **Revisión humana:** pendiente

## 1. Contexto

La Regla 17 original (desde 2026-11-21) exigía "cambios basados en estudios científicos y referencias confiables" pero no especificaba:
- Que la investigación debe ocurrir **antes** del cambio, no después.
- Que las IAs/LLMs son solo apoyo, nunca fuente única.
- Qué fuentes son aceptables (documentación oficial, estándares, papers con DOI/arXiv, repositorios reconocidos, benchmarks reproducibles).
- Qué hacer cuando no hay literatura aplicable (declarar y medir localmente).
- Referencias externas verificadas que fundamentan la regla.

## 2. Investigación externa (Regla 17)

| Fuente | Hallazgo | Aplicación |
|---|---|---|
| NIST AI RMF 1.0 (NIST AI 100-1, 2023) | Validez, fiabilidad, supervisión humana, transparencia y rendición de cuentas como características de IA confiable | Fundamenta la exigencia de evidencia verificable y supervisión humana |
| OWASP LLM09:2025 Misinformation | Alucinación, sobreconfianza, generación de código inseguro; mitigación: RAG, fine-tuning, validación cruzada, verificación automática | Justifica que LLMs no son fuentes fiables sin verificación externa |
| Dziri et al., *Faith and Fate: Limits of Transformers on Compositionality* (NeurIPS 2023, arXiv:2305.18654) | Transformers reducen razonamiento composicional a matching de subgrafos; fallan en generalización OOD; errores se propagan exponencialmente | Demuestra límites fundamentales de LLMs para razonamiento complejo sin verificadores externos |
| Kambhampati et al., *LLMs Can't Plan, But Can Help Planning in LLM-Modulo Frameworks* (ICML 2024, arXiv:2402.01817) | LLMs no planifican ni se autoverifican; necesitan verificadores externos (críticos duros) con garantías de solidez | Arquitectura Generate-Test-Critique con verificadores simbólicos; LLM como generador de candidatos y reformulador |

## 3. Cambio: Regla 17 reforzada

**Archivos modificados:**
- `DOCUMENTACION_REGLAS.md`: Nueva redacción completa de "### Regla 17: Investigación externa obligatoria y referencias verificables" (reemplaza versión anterior).
- `AGENTS.md`: Ítem 13 actualizado con redacción operativa y referencias.
- `CHECKLIST_ENTREGA.md`: Sección 5 ampliada con check explícito de investigación externa.
- `scripts/check_metarules.py`: Verificaciones deterministas de que la regla y el checklist existen y no desaparecen.

**Contenido clave añadido:**
- Investigación **previa** (antes de escribir, no para justificar después).
- IA/LLM = apoyo para localizar/contrasar fuentes, nunca evidencia única.
- Fuentes aceptadas: documentación oficial, estándares, papers DOI/arXiv, repositorios reconocidos, benchmarks reproducibles.
- Blogs/foros solo como pistas para llegar a fuente primaria.
- Referencias obligatorias en documento de cambios / commit / PR (URL/DOI, fecha, qué decisión respalda).
- Si no hay literatura: declarar ausencia + medición/test local.
- Verificación automática en `check_metarules.py` (existencia de la regla y del checklist).
- Referencias metodológicas completadas con NIST AI RMF 1.0, OWASP LLM09:2025, Dziri et al. (NeurIPS 2023), Kambhampati et al. (ICML 2024).

## 4. Verificación

| Comando | Resultado |
|---|---|
| `cargo fmt --check` | OK |
| `cargo clippy --all-targets -- -D warnings` | OK |
| `cargo test --lib` | 707 passed |
| `python3 scripts/check_metarules.py` | OK (110 comprobaciones) |
| `python3 scripts/check_docs_index.py` | OK (tras añadir este documento) |
| `python3 scripts/check_tests.py` | OK |

## 5. Pendientes

- Añadir comprobación en `check_metarules.py` de que el documento de cambio incluye una sección "Referencias" con al menos una URL/DOI válida (heurística básica).
- Documentar en `DOCS/REGLA17_INVESTIGACION.md` guía práctica de búsqueda y evaluación de fuentes.
- Aplicar la regla reforzada a las reglas pendientes (19 ya hecha) y a futuros cambios.

## 6. Referencias (completas)

- Tabassi, E. (2023). *Artificial Intelligence Risk Management Framework (AI RMF 1.0)*. NIST Trustworthy and Responsible AI, NIST AI 100-1. DOI: 10.6028/NIST.AI.100-1. https://doi.org/10.6028/NIST.AI.100-1
- OWASP (2024). *LLM09:2025 Misinformation*. OWASP Top 10 for LLM Applications 2025. https://genai.owasp.org/llmrisk/llm092025-misinformation/
- Dziri, N., Lu, X., Sclar, M., Li, X. L., Jiang, L., Lin, B. Y., West, P., Bhagavatula, C., Le Bras, R., Hwang, J. D., Sanyal, S., Welleck, S., Ren, X., Ettinger, A., Harchaoui, Z., & Choi, Y. (2023). *Faith and Fate: Limits of Transformers on Compositionality*. NeurIPS 2023. arXiv:2305.18654. DOI: 10.48550/arXiv.2305.18654
- Kambhampati, S., Valmeekam, K., Guan, L., Verma, M., Stechly, K., Bhambri, S., Saldyt, L. P., & Murthy, A. B. (2024). *Position: LLMs Can't Plan, But Can Help Planning in LLM-Modulo Frameworks*. ICML 2024 (Proceedings of Machine Learning Research, vol. 235, pp. 22895–22907). arXiv:2402.01817.