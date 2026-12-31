# Conocimiento de LAI para modelos locales (REQ-062, Regla Primera)

Base Q&A y evaluación para entrenar/probar un modelo local en los conceptos
fundamentales de LAI. **Estado 2026-12-23:** piloto exploratorio **negativo**
(base 1/8, adaptador 0/8); la estrategia siguiente es RAG con citas
(`DOCS/PREREGISTRO_LAI_KNOWLEDGE_2026-12-23.md`).

## Archivos

- `build.py` — genera `train.jsonl` (20 Q&A) y `test.jsonl` (8 retenidas).
- `train.jsonl` / `test.jsonl` — datos disjuntos.
- `eval_qa.py` — base vs adaptador con chat template y grupos de palabras clave.
- `results/` — salidas JSON reales de las corridas.
- `adapter_15b/` — adaptador local del piloto (artefacto, no publicado).

## Fuentes locales

- `DOCUMENTACION_REGLAS.md` (Regla 0, Regla Primera, 4, 12, 13, 18, 20, 21, 30).
- `AGENTS.md`, `README.md`, `DOCS/ARQUITECTURA_TECNICA_LAI.md`,
  `DOCS/decisions/` (ADR).
- `.docs/requirements/REQ-062-desafios-ia.md`.

## Referencias externas (Regla 17)

- Hu et al. (2021), *LoRA*, arXiv:2106.09685.
- Dettmers et al. (2023), *QLoRA*, arXiv:2305.18403.
- Zhou et al. (2023), *LIMA*, arXiv:2305.11206.
- Lewis et al. (2020), *Retrieval-Augmented Generation*, arXiv:2005.11401.
- Qwen2.5, arXiv:2412.15115.

## Verificación

```bash
cd experiments/lai_knowledge && python3 build.py
python3 eval_qa.py --model /home/kubuntu/models/hf/Qwen2.5-1.5B-Instruct --device cuda \
  --json-out results/base_qa.json
python3 eval_qa.py --model /home/kubuntu/models/hf/Qwen2.5-1.5B-Instruct \
  --adapter adapter_15b --device cuda --json-out results/adapter_qa.json
```

Resultado del piloto: base 1/8, adaptador 0/8. No se declara mejora.
