# Cambios 2026-12-06 — Síntesis de datos verificados por contrato

**Regla 10** — registro antes/después.

## Antes

- El pipeline de especialistas generaba/entrenaba con datos sin un oráculo
  independiente por muestra.
- `lai code` aceptaba sintaxis; el siguiente paso natural era usar el mismo
  contrato para decidir qué datos de entrenamiento son aceptables.

## Después

- `lai_rust/src/specialist_data.rs`: *rejection sampling* con contrato.
  - `TaskSpec { id, task, entry, contract }` y `SynthesisConfig`.
  - `load_tasks` lee JSONL (`{"id","task","contract":[...]}`) y normaliza.
  - `build_prompt` incluye la tarea y los casos de aceptación.
  - `verify_candidate` ejecuta el contrato contra el candidato; solo los que
    pasan entran en `AcceptedSample`.
  - Deduplicación por completion normalizada y decontaminación por tarea.
  - Split train/val determinista por hash del id y semilla.
  - `SynthesisReport` con intentos, aceptados, rechazados, duplicados,
    contaminados y tasa de aceptación por tarea.
- `lai specialist synthesize` (`specialist.rs`):
  - `tasks_path`, `output_dir`, `--model`, `--base-url`, `--candidates`,
    `--val-fraction`, `--seed`, `--max-per-task`.
  - `LlmGenerator` usa `LlmClient` local y extrae el bloque Python de la
    respuesta.
  - Escribe `train.jsonl`, `val.jsonl` (si hay) y `manifest.json`.

## Verificación

| Comando | Resultado |
|---|---|
| `cargo fmt --check` | OK |
| `cargo clippy --all-targets -- -D warnings` | OK |
| `cargo test` | **548 passed**, 21 ignored, 0 failed |
| `cargo test specialist_data` | incluido en la suite de librería |
| `python3 scripts/check_metarules.py` | OK (103) |

## Límites declarados

- La calidad de los datos depende de que el operador escriba contratos
  correctos; un contrato vacío se rechaza (`bail`), no se acepta por defecto.
- Un modelo débil produce **menos** datos, no datos peores: esa es la garantía.
- No se ejecutó un entrenamiento real con estos datos en esta sesión.

Assisted-by: DeepSeek V4.1 Flash (opencode)
Revisado-por: pendiente de revisión humana
