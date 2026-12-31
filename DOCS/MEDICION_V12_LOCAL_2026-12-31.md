# Medición v12 local: LoRA tool-call en CPU

Fecha: 2026-12-31
Estado: completado — hipótesis pre-registrada confirmada.

---

## Resumen ejecutivo

Adaptador LoRA r16 entrenado localmente en CPU con dataset limpio v12 (666 pares únicos) mejora coincidencia exacta de JSON tool-call de **0 % → 93.55 %** en 62 ejemplos heldout OOD. McNemar exacta bilateral p = 6.94e-18. Hipótesis pre-registrada (delta ≥5 pp, p<0.05) **confirmada con fuerza extrema**.

---

## Datos

### Entrenamiento
- Archivo: `experiments/especializacion/data/v12_clean_train.jsonl`
- 666 pares únicos (SHA256 `d491b7b06182c11f8148e9149fc322ad31279f913c207482621689caac37c86d`)
- Composición:
  - 174 `flywheel_v10_train` (edits, 5 familias OOD)
  - 378 `transcripts_v4_train` (edits)
  - 114 `create_transcripts_v6` deduplicados (write_file)
- Completions: 552 `edit` + 114 `write_file`; todas `{tool, args}`

### Heldout (test)
- Archivo: `experiments/especializacion/data/v12_heldout.jsonl`
- 62 pares únicos (SHA256 `22e1a74e9b75b595a3d463fc35dc118894b814a37c89887eb7b73127323881a8`)
- Composición:
  - 20 `flywheel_v10_val` (familias OOD no vistas en train)
  - 42 `transcripts_v4_train_val`
- Todos `edit`
- Verificación: **cero prompts y cero pares en común** con train

---

## Configuración fija (pre-registrada)

| Parámetro | Valor |
|-----------|-------|
| Modelo base | `models/qwen2.5-coder-0.5b-instruct` (Qwen2.5-Coder-0.5B-Instruct local, `model.safetensors` SHA256 `f9523886352217ded3aeeef552b381af79d568c6d49a4b9e423288cea56b0a44`) |
| LoRA | rango 16, alpha 32, dropout 0.05, módulos q/k/v/o/gate/up/down |
| Entrenamiento | lr 1e-4, 1 epoch, batch 1, grad_accum 8, gradient checkpointing ON, max_seq_len 256, warmup 5, seed 42, threads 3, CPU fp32 |
| Adaptador salida | `experiments/especializacion/adapter-v12-cpu` (gitignored) |

Benchmark descartó `batch-size 4` sin gradient checkpointing: 239.0 s / 5055.6 MB pico vs 117.3 s baseline. Configuración segura mantenida.

---

## Resultados

### Base (modelo sin adaptador)
```json
{
  "exact": {"successes": 0, "total": 62, "rate": 0.0, "wilson": [0.0, 0.0583]},
  "json": {"successes": 61, "total": 62, "rate": 0.9839, "wilson": [0.9141, 0.9971]},
  "tool": {"successes": 0, "total": 62, "rate": 0.0, "wilson": [0.0, 0.0583]}
}
```

### LoRA v12 (adapter-v12-cpu)
```json
{
  "exact": {"successes": 58, "total": 62, "rate": 0.9355, "wilson": [0.8455, 0.9746]},
  "json": {"successes": 62, "total": 62, "rate": 1.0, "wilson": [0.9417, 1.0]},
  "tool": {"successes": 62, "total": 62, "rate": 1.0, "wilson": [0.9417, 1.0]}
}
```

### Comparación pareada (McNemar exacta bilateral)
```
common_n: 62
adapted_only: 58
base_only: 0
delta_pp: 93.55
mcnemar_p: 6.938893903907228e-18
```

---

## Métricas de entrenamiento

- Train loss final: 0.08377
- Train runtime: 3347 s (55.8 min)
- Samples/sec: 0.199
- Steps/sec: 0.025
- Pico RAM: 2754.8 MB
- Parámetros entrenables: 8,798,208 / 502,830,976 (1.75%)

Archivo: `experiments/especializacion/adapter-v12-cpu/metrics.json`

---

## Evaluador

`experiments/especializacion/eval_tool_json.py` — determinista:
- Extrae primer objeto JSON balanceado de la generación
- Canonicaliza `{tool, args}` / `tool_calls` / envelope legacy
- Métricas: exact match semántico, JSON válido, tool correcto
- Wilson 95 % + McNemar exacta bilateral
- Modo greedy, mismo chat template que `train_lora.py`
- Tests unitarios: `tests/test_eval_tool_json.py` (7 passed)

---

## Contexto y limitaciones

- **CPU only**: 3 vCPU AMD EPYC sin AVX512, 7.7 GB RAM, sin GPU.
- **n=62 heldout**: PRELIMINAR (Regla 12). Wilson 95 % exact: [84.6 %, 97.5 %].
- **Dataset sintético**: plantillas fijas, familias OOD limitadas (flywheel 5 familias heldout).
- **No cierre semántico**: mejora formato/estructura tool-call, no razonamiento de código.
- **Fuga histórica invalidada**: `data/toolcall/test.jsonl` 100 % contenido en train; medición 91.6 % EM no usada.
- **Entrenamiento local**: `/home/admin/venv-lora` (torch 2.15.0+cpu, transformers 5.27.0, peft 0.22.0). Sin cloud, sin API keys (Regla 0).

---

## Fuentes externas (Regla 17)

1. Biderman et al. 2024, "LoRA Learns Less and Forgets Less", TMLR / arXiv:2405.09673v2. LoRA regulariza/olvida menos; r=16 aprende menos; código IFT requiere ranks altos; lr óptimo LoRA mayor; medir aprendizaje y olvido.
2. HF PEFT LoRA docs: `use_rslora=True` escala alpha/sqrt(r); `use_dora=True` descompone magnitud/dirección; recomendación actual `alpha=r` sin rsLoRA ratio 1:1. `https://huggingface.co/docs/peft/main/en/conceptual_guides/lora`
3. LoRA Without Regret (Schulman et al. 2025, HF TRL docs): aplicar LoRA a todas las matrices (MLP+atención), lr ~10× full FT, rank suficiente, batch efectivo <32. `https://huggingface.co/docs/trl/en/lora_without_regret`

Usadas como contexto, no como resultados propios.

---

## Conclusión

Hipótesis pre-registrada **confirmada**: LoRA v12 local mejora exact_ok en **≥5 pp con p<0.05** (real: +93.55 pp, p≈0). Evidencia medible, reproducible, documentada. Adaptador y métricas gitignored; evidencia en este documento y JSONs en `/tmp/opencode/`.

---

Assisted-by: DeepSeek V4.1 Flash (opencode)
Revisado-por: operador (2026-12-31)