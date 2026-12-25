# Pre-registro — Qwen2.5-Coder-3B-Instruct como base ≤3B (2026-12-24)

**Reglas:** 0, 12, 15, 17, 18, 21, 22, 24, 26, 28.
**Categoría:** 14 (componente; **la nota no cambia**).
**Estado:** congelado antes de ejecutar. Sin adaptador ni entrenamiento nuevo.
**Pregunta:** con el mismo arnés determinista, ¿la base code-specific
`Qwen2.5-Coder-3B-Instruct` (3,09B, local) resuelve más tareas held-out que la
base general `Qwen2.5-3B-Instruct` (3,1B, 4-bit)?

## 1. Motivación y fuente primaria

- La categoría 14 no puede moverse con este banco; este paso solo elige la
  mejor base local ≤3B para el piloto SWE real posterior.
- Qwen2.5-Coder-3B-Instruct está descargado localmente en
  `/home/kubuntu/models/hf/Qwen2.5-Coder-3B-Instruct` (3,09B; 36 capas; GQA;
  contexto 32.768). Procedencia: model card oficial de Qwen
  (<https://huggingface.co/Qwen/Qwen2.5-Coder-3B-Instruct>) y reporte técnico
  Qwen2.5-Coder, arXiv:2409.12186 (serie code-specific de 0,5B a 32B).
- Evidencia local: la base general Qwen2.5-3B-Instruct obtuvo **5/20** con
  contexto compacto y edición AST (`compact_base_s6b/c.json`).

## 2. Hipótesis

- **H1:** Coder-3B resuelve **≥6 tareas más** que la base general 5/20, con
  **0 regresiones**, decodificación greedy y el mismo prompt/arnés.
- **H0:** Coder-3B no alcanza esa puerta (≤5 tareas más o presenta regresión).
- La puerta de cribado es exactamente McNemar bilateral p≤0,031 con 0
  regresiones (b≥6 en n=20). No es una afirmación de capacidad SWE.

## 3. Datos, brazos y control

- **Tareas:** las mismas 20 held-out ya usadas (`heldout_s6b.jsonl` +
  `heldout_s6c.jsonl`, familias `bestof_metrics` y `locate_hint`); no se
  seleccionan ni descartan tareas.
- **Brazo control (congelado):** `Qwen2.5-3B-Instruct`, 4-bit NF4, `single`
  greedy, contexto compacto, `max_new_tokens=400`; resultados existentes
  `compact_base_s6b.json` (3/10) y `compact_base_s6c.json` (2/10) = **5/20**.
- **Brazo nuevo:** `Qwen2.5-Coder-3B-Instruct`, mismo 4-bit NF4, `single`
  greedy, mismo contexto compacto, mismo arnés `swebench/scoped_repair.py`,
  mismo prompt de sistema y `max_new_tokens=400`.
- **Comando previsto:** `experiments/swe_train_s6/repair_search.py --mode single
  --context compact --model /home/kubuntu/models/hf/Qwen2.5-Coder-3B-Instruct
  --load-in-4bit` sobre cada split, con salida JSON separada.
- **Sin contaminación SWE:** no se entrena ni se adapta con los datos de
  evaluación; las tareas son funciones de módulos propios creados después del
  corte de entrenamiento de Qwen2.5-Coder (2024), por lo que no provienen de su
  corpus.

## 4. Métrica y decisión

- Principal: pass@1 pareado en 20 tareas; McNemar exacto bilateral; Wilson
  95 % por brazo; ganancias/pérdidas por tarea y por familia.
- Si se cumple H1: Coder-3B se registra como candidato para el piloto SWE real;
  **14 sigue en 45** hasta medir SWE real n≥30 con oráculo auditado.
- Si no se cumple: se conserva la base general para el piloto y se documenta
  el resultado como **no concluyente** (n=20) o negativo de selección, sin
  afirmar ausencia de capacidad.
- No se ajusta el prompt ni se reintenta con otro seed tras ver el resultado.

## 5. Límites

- n=20, un seed greedy, dos familias de módulos propios, 4-bit; la diferencia
  mínima detectable es grande (~6 tareas).
- No es SWE real ni mueve la nota 14; es selección de base con presupuesto
  acotado (~10 min).
- El resultado se registrará en `experiments/research/registry.jsonl` antes de
  ejecutar y la medición en `DOCS/MEDICION_SWE_CODER3B_2026-12-24.md`.

Assisted-by: DeepSeek V4.1 Flash (opencode)
Revisado-por: pendiente de revisión humana
