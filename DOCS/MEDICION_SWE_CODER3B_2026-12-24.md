# Medición — Qwen2.5-Coder-3B-Instruct como base ≤3B (2026-12-24)

**Reglas:** 12, 15, 17, 18, 21, 22, 24, 26, 28. **Categoría:** 14 (componente;
**la nota sigue en 45**). **Pre-registro:** `DOCS/PREREGISTRO_SWE_CODER3B_2026-12-24.md`
(RP-2026-010). **Estado:** hipótesis refutada en este piloto.

## 1. Diseño

- Pregunta: con el mismo arnés determinista y las mismas 20 tareas held-out,
  ¿`Qwen2.5-Coder-3B-Instruct` (3,09B, local, 4-bit NF4) supera a la base
  general `Qwen2.5-3B-Instruct` (3,1B, 4-bit NF4)?
- Brazo control congelado: `compact_base_s6b.json` + `compact_base_s6c.json`
  = **5/20** (contexto compacto, una muestra greedy, `max_new_tokens=400`).
- Brazo nuevo: mismo `experiments/swe_train_s6/repair_search.py --mode single
  --context compact --load-in-4bit`, salida separada:
  - `experiments/swe_train_s6/results/coder3b_single_s6b.json`
  - `experiments/swe_train_s6/results/coder3b_single_s6c.json`
- Fuente primaria del modelo: reporte técnico Qwen2.5-Coder
  (<https://arxiv.org/abs/2409.12186>) y model card local
  `/home/kubuntu/models/hf/Qwen2.5-Coder-3B-Instruct/README.md`.
- Las tareas son módulos propios creados después de 2024, sin datos de
  evaluación en entrenamiento; no es SWE real.

## 2. Resultado (n=20, PRELIMINAR)

| Brazo | S6b | S6c | Total | Wilson 95 % |
|---|---:|---:|---:|---|
| Base general `Qwen2.5-3B-Instruct` | 3/10 | 2/10 | **5/20** (25 %) | [0,112; 0,469] |
| `Qwen2.5-Coder-3B-Instruct` | 1/10 | 3/10 | **4/20** (20 %) | [0,081; 0,416] |

- Ganancias del Coder: `locate_hint-000`.
- Regresiones: `bestof_metrics-001`, `locate_hint-001`.
- McNemar exacto bilateral: 1 ganancia, 2 pérdidas, **p=1,0**.
- Por familia (Coder vs base): `bestof_metrics` 2/10 vs 3/10;
  `locate_hint` 2/10 vs 2/10.
- **Puerta pre-registrada (≥11/20 y 0 regresiones): NO cumplida.** La
  hipótesis H1 queda refutada en este banco de cribado; no se cambia el modelo
  base por Coder-3B para SWE con este arnés.

## 3. Límites

- n=20, un seed greedy, dos familias de módulos propios, 4-bit; la diferencia
  mínima detectable es grande (~6 tareas). No prueba ausencia de capacidad.
- "Coder" es un nombre comercial de la familia: el resultado local indica que
  en este arnés de edición AST/contexto compacto no supera a la base general.
- No usa SWE real, no tiene tests ocultos de SWE-bench y no mueve la nota 14.

## 4. Decisión

- Se conserva temporalmente `Qwen2.5-3B-Instruct` como base para el piloto SWE
  válido (P3), sin adoptar Coder-3B.
- Registrar el resultado en `experiments/research/registry.jsonl` como
  `RP-2026-010 / refuted` y dejar constancia en `DOCS/AVANCES.md`.

Assisted-by: DeepSeek V4.1 Flash (opencode)
Revisado-por: pendiente de revisión humana
