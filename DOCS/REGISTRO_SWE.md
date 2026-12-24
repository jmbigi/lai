# Registro SWE de modelos locales

> Generado por `python swebench/registry.py --doc`. **No editar a mano**:
> el origen es `swebench/data/registry.jsonl` (Regla 13).

Corridas registradas: **33**. Modelos: **11** (`Qwen2.5-0.5B-Instruct`, `gpt-oss:20b`, `lai-swe-real-3b:latest`, `lai-v10-3b-chat:latest`, `lai-v10-3b:latest`, `patch_refiner (deterministic)`, `qwen2.5-0.5b`, `qwen2.5-coder:7b`, `qwen3-8b`, `qwen3:1.7b`, `v10-0.5b`).

## Tabla histórica

| Fecha | Modelo | Config | n | Resueltas | Tasa e2e | IC 95 % | Estado |
|---|---|---|---:|---:|---:|---|---|
| — | `Qwen2.5-0.5B-Instruct` | — | 0 | 0 | — | [— – —] | ✔ reportable |
| — | `patch_refiner (deterministic)` | — | 0 | 0 | — | [— – —] | ✔ reportable |
| — | `Qwen2.5-0.5B-Instruct` | — | 0 | 0 | — | [— – —] | ✔ reportable |
| 2026-11-27 | `qwen3-8b` | ctx 18432, ngl 50, full, Q4_K_M | 10 | 2 | 20.0 % | [5.7 % – 51.0 %] | ⚠ preliminar |
| 2026-11-28 | `qwen3-8b` | ctx 16384, ngl 99, full, Q4_K_M | 10 | 1 | 10.0 % | [1.8 % – 40.4 %] | ⚠ preliminar |
| 2026-11-28 | `qwen3-8b` | ctx 16384, ngl 99, full, Q4_K_M | 62 | 8 | 12.9 % | [6.7 % – 23.4 %] | ✔ reportable |
| 2026-11-29 | `qwen3-8b` | ctx 16384, ngl 99, full, Q4_K_M | 62 | 8 | 12.9 % | [6.7 % – 23.4 %] | ✔ reportable |
| 2026-11-29 | `qwen3-8b` | ctx 16384, ngl 99, full, Q4_K_M | 62 | 7 | 11.3 % | [5.6 % – 21.5 %] | ✔ reportable |
| 2026-11-30 | `qwen3-8b` | ctx 32768, ngl 99, full, Q4_K_M | 62 | 7 | 11.3 % | [5.6 % – 21.5 %] | ✔ reportable |
| 2026-12-02 | `gpt-oss:20b` | ctx 32768, bash | 10 | 1 | 10.0 % | [1.8 % – 40.4 %] | ⚠ preliminar |
| 2026-12-07 | `qwen2.5-0.5b` | ctx 16384, ngl 0, bash, Q4_K_M | 3 | 0 | 0.0 % | [0.0 % – 56.1 %] | ⚠ preliminar |
| 2026-12-07 | `qwen3:1.7b` | ctx 16384, ngl 0, bash, Q4_K_M | 30 | 1 | 3.3 % | [0.6 % – 16.7 %] | ✔ reportable |
| 2026-12-12 | `qwen3-8b` | ctx 32768, ngl 99, full, Q4_K_M | 10 | 1 | 10.0 % | [1.8 % – 40.4 %] | ⚠ preliminar |
| 2026-12-14 | `qwen2.5-coder:7b` | full | 8 | 0 | 0.0 % | [0.0 % – 32.4 %] | ⚠ preliminar |
| 2026-12-14 | `qwen3:1.7b` | ctx 16384, full | 35 | 1 | 2.9 % | [0.5 % – 14.5 %] | ✔ reportable |
| 2026-12-14 | `qwen3:1.7b` | ctx 16384, full | 35 | 1 | 2.9 % | [0.5 % – 14.5 %] | ✔ reportable |
| 2026-12-18 | `qwen3-8b` | ctx 16384, ngl 99, full | 32 | 5 | 15.6 % | [6.9 % – 31.8 %] | ✔ reportable |
| 2026-12-18 | `qwen3-8b` | ctx 16384, ngl 99, full | 32 | 5 | 15.6 % | [6.9 % – 31.8 %] | ✔ reportable |
| 2026-12-18 | `qwen3-8b` | ctx 16384, ngl 99, full | 32 | 5 | 15.6 % | [6.9 % – 31.8 %] | ✔ reportable |
| 2026-12-18 | `qwen2.5-coder:7b` | ctx 16384, full | 8 | 0 | 0.0 % | [0.0 % – 32.4 %] | ⚠ preliminar |
| 2026-12-18 | `qwen2.5-coder:7b` | ctx 16384, full | 8 | 0 | 0.0 % | [0.0 % – 32.4 %] | ⚠ preliminar |
| 2026-12-18 | `qwen2.5-coder:7b` | ctx 16384, full | 8 | 0 | 0.0 % | [0.0 % – 32.4 %] | ⚠ preliminar |
| 2026-12-18 | `qwen2.5-coder:7b` | ctx 16384, full | 8 | 0 | 0.0 % | [0.0 % – 32.4 %] | ⚠ preliminar |
| 2026-12-18 | `qwen3:1.7b` | ctx 16384, full | 35 | 0 | 0.0 % | [0.0 % – 9.9 %] | ✔ reportable |
| 2026-12-18 | `qwen3:1.7b` | ctx 16384, full | 8 | 0 | 0.0 % | [0.0 % – 32.4 %] | ⚠ preliminar |
| 2026-12-19 | `qwen3:1.7b` | ctx 16384, full | 8 | 0 | 0.0 % | [0.0 % – 32.4 %] | ⚠ preliminar |
| 2026-12-20 | `v10-0.5b` | ctx 8192, ngl 0, atomic, q4_k_m + LoRA f16 (v10 seed42) | 5 | 0 | 0.0 % | [0.0 % – 43.4 %] | ⚠ preliminar |
| 2026-12-21 | `lai-v10-3b:latest` | ctx 8192, ngl 0, atomic, q4_k_m + LoRA QLoRA 4-bit (v10 3B) | 5 | 0 | 0.0 % | [0.0 % – 43.4 %] | ⚠ preliminar |
| 2026-12-21 | `qwen2.5-coder:7b` | ctx 8192, ngl 0, atomic, q4_k_m (Qwen2.5-Coder-7B-Instruct) | 5 | 0 | 0.0 % | [0.0 % – 43.4 %] | ⚠ preliminar |
| 2026-12-24 | `lai-v10-3b-chat:latest` | full | 30 | 0 | 0.0 % | [0.0 % – 11.4 %] | ✔ reportable |
| 2026-12-24 | `lai-swe-real-3b:latest` | agentless-block | 29 | 0 | 0.0 % | [0.0 % – 11.7 %] | ⚠ preliminar |
| 2026-12-24 | `lai-v10-3b-chat:latest` | agentless-block | 29 | 0 | 0.0 % | [0.0 % – 11.7 %] | ⚠ preliminar |
| 2026-12-24 | `lai-v10-3b-chat:latest` | agentless-block-related | 29 | 0 | 0.0 % | [0.0 % – 11.7 %] | ⚠ preliminar |

## Progreso — `Qwen2.5-0.5B-Instruct`

```
Progreso de `Qwen2.5-0.5B-Instruct` (2 corrida(s) registrada(s))

    lora_toolcall_qwen0.5b_20261211  None/None = 0.0 % [0.0 % – 0.0 %]  —
    qlora_qwen0.5b_20261211_test     None/None = 0.0 % [0.0 % – 0.0 %]  (+0.0 pp)  —

Los deltas solo son interpretables si las corridas comparten muestra y harness (Regla 12). Compruébalo con `swebench/compare.py`.
```

## Progreso — `gpt-oss:20b`

```
Progreso de `gpt-oss:20b` (1 corrida(s) registrada(s))

  2026-12-02  gptoss-20b-pilot10               1/10 = 10.0 % [1.8 % – 40.4 %]  ctx 32768, bash

Los deltas solo son interpretables si las corridas comparten muestra y harness (Regla 12). Compruébalo con `swebench/compare.py`.
```

## Progreso — `lai-swe-real-3b:latest`

```
Progreso de `lai-swe-real-3b:latest` (1 corrida(s) registrada(s))

  2026-12-24  especializacion-swe-real-20261224 0/29 = 0.0 % [0.0 % – 11.7 %]  agentless-block

Los deltas solo son interpretables si las corridas comparten muestra y harness (Regla 12). Compruébalo con `swebench/compare.py`.
```

## Progreso — `lai-v10-3b-chat:latest`

```
Progreso de `lai-v10-3b-chat:latest` (3 corrida(s) registrada(s))

  2026-12-24  baseline-n30-v3-20261224T133850Z 0/30 = 0.0 % [0.0 % – 11.4 %]  full
  2026-12-24  control-block-v10-20261224       0/29 = 0.0 % [0.0 % – 11.7 %]  (+0.0 pp)  agentless-block
  2026-12-24  r1-related-v10-20261224          0/29 = 0.0 % [0.0 % – 11.7 %]  (+0.0 pp)  agentless-block-related

Los deltas solo son interpretables si las corridas comparten muestra y harness (Regla 12). Compruébalo con `swebench/compare.py`.
```

## Progreso — `lai-v10-3b:latest`

```
Progreso de `lai-v10-3b:latest` (1 corrida(s) registrada(s))

  2026-12-21  piloto-v10-3b-20261221           0/5 = 0.0 % [0.0 % – 43.4 %]  ctx 8192, ngl 0, atomic, q4_k_m + LoRA QLoRA 4-bit (v10 3B)

Los deltas solo son interpretables si las corridas comparten muestra y harness (Regla 12). Compruébalo con `swebench/compare.py`.
```

## Progreso — `patch_refiner (deterministic)`

```
Progreso de `patch_refiner (deterministic)` (1 corrida(s) registrada(s))

    patch_refiner_measurement_20261211 None/None = 0.0 % [0.0 % – 0.0 %]  —

Los deltas solo son interpretables si las corridas comparten muestra y harness (Regla 12). Compruébalo con `swebench/compare.py`.
```

## Progreso — `qwen2.5-0.5b`

```
Progreso de `qwen2.5-0.5b` (1 corrida(s) registrada(s))

  2026-12-07  20261207-020730-qwen2.5-0.5b     0/3 = 0.0 % [0.0 % – 56.1 %]  ctx 16384, ngl 0, bash, Q4_K_M

Los deltas solo son interpretables si las corridas comparten muestra y harness (Regla 12). Compruébalo con `swebench/compare.py`.
```

## Progreso — `qwen2.5-coder:7b`

```
Progreso de `qwen2.5-coder:7b` (6 corrida(s) registrada(s))

  2026-12-14  piloto-20261214-postfix          0/8 = 0.0 % [0.0 % – 32.4 %]  full
  2026-12-18  retry8-localizacion-20261218     0/8 = 0.0 % [0.0 % – 32.4 %]  (+0.0 pp)  ctx 16384, full
  2026-12-18  retry8-readbefore-20261218       0/8 = 0.0 % [0.0 % – 32.4 %]  (+0.0 pp)  ctx 16384, full
  2026-12-18  retry8-numctx-20261218           0/8 = 0.0 % [0.0 % – 32.4 %]  (+0.0 pp)  ctx 16384, full
  2026-12-18  retry8-ctx16k-20261218           0/8 = 0.0 % [0.0 % – 32.4 %]  (+0.0 pp)  ctx 16384, full
  2026-12-21  piloto-7b-20261221               0/5 = 0.0 % [0.0 % – 43.4 %]  (+0.0 pp)  ctx 8192, ngl 0, atomic, q4_k_m (Qwen2.5-Coder-7B-Instruct)

Los deltas solo son interpretables si las corridas comparten muestra y harness (Regla 12). Compruébalo con `swebench/compare.py`.
```

## Progreso — `qwen3-8b`

```
Progreso de `qwen3-8b` (10 corrida(s) registrada(s))

  2026-11-27  qwen3-8b-final                   2/10 = 20.0 % [5.7 % – 51.0 %]  ctx 18432, ngl 50, full, Q4_K_M
  2026-11-28  qwen3-8b-20261128-local          1/10 = 10.0 % [1.8 % – 40.4 %]  (-10.0 pp)  ctx 16384, ngl 99, full, Q4_K_M
  2026-11-28  qwen3-8b-n62-ctx16384            8/62 = 12.9 % [6.7 % – 23.4 %]  (+2.9 pp)  ctx 16384, ngl 99, full, Q4_K_M
  2026-11-29  qwen3-8b-n62-fixes               8/62 = 12.9 % [6.7 % – 23.4 %]  (+0.0 pp)  ctx 16384, ngl 99, full, Q4_K_M
  2026-11-29  qwen3-8b-n62-clean               7/62 = 11.3 % [5.6 % – 21.5 %]  (-1.6 pp)  ctx 16384, ngl 99, full, Q4_K_M
  2026-11-30  qwen3-8b-n62-editproto           7/62 = 11.3 % [5.6 % – 21.5 %]  (+0.0 pp)  ctx 32768, ngl 99, full, Q4_K_M
  2026-12-12  qwen3-8b-toolrag-20261212        1/10 = 10.0 % [1.8 % – 40.4 %]  (-1.3 pp)  ctx 32768, ngl 99, full, Q4_K_M
  2026-12-18  refiner-n32-baseline-20261218    5/32 = 15.6 % [6.9 % – 31.8 %]  (+5.6 pp)  ctx 16384, ngl 99, full
  2026-12-18  refiner-n32-tratamiento-20261218 5/32 = 15.6 % [6.9 % – 31.8 %]  (+0.0 pp)  ctx 16384, ngl 99, full
  2026-12-18  refiner-n32-tratamiento2-20261218 5/32 = 15.6 % [6.9 % – 31.8 %]  (+0.0 pp)  ctx 16384, ngl 99, full

Los deltas solo son interpretables si las corridas comparten muestra y harness (Regla 12). Compruébalo con `swebench/compare.py`.
```

## Progreso — `qwen3:1.7b`

```
Progreso de `qwen3:1.7b` (6 corrida(s) registrada(s))

  2026-12-07  20261207-2200-qwen3-1.7b-tier0   1/30 = 3.3 % [0.6 % – 16.7 %]  ctx 16384, ngl 0, bash, Q4_K_M
  2026-12-14  piloto-20261214-qwen31_7b        1/35 = 2.9 % [0.5 % – 14.5 %]  (-0.5 pp)  ctx 16384, full
  2026-12-14  piloto-20261214-conversion       1/35 = 2.9 % [0.5 % – 14.5 %]  (+0.0 pp)  ctx 16384, full
  2026-12-18  retry8-qwen3-1.7b-20261218       0/35 = 0.0 % [0.0 % – 9.9 %]  (-2.9 pp)  ctx 16384, full
  2026-12-18  retry8-qwen3-1.7b-sub8-20261218  0/8 = 0.0 % [0.0 % – 32.4 %]  (+0.0 pp)  ctx 16384, full
  2026-12-19  retry8-qwen3-rollback-20261218   0/8 = 0.0 % [0.0 % – 32.4 %]  (+0.0 pp)  ctx 16384, full

Los deltas solo son interpretables si las corridas comparten muestra y harness (Regla 12). Compruébalo con `swebench/compare.py`.
```

## Progreso — `v10-0.5b`

```
Progreso de `v10-0.5b` (1 corrida(s) registrada(s))

  2026-12-20  piloto-v10-20261220              0/5 = 0.0 % [0.0 % – 43.4 %]  ctx 8192, ngl 0, atomic, q4_k_m + LoRA f16 (v10 seed42)

Los deltas solo son interpretables si las corridas comparten muestra y harness (Regla 12). Compruébalo con `swebench/compare.py`.
```

## Motivos de parche vacío (acumulado)

| Motivo | Casos |
|---|---:|
| `finished_without_edit` | 15 |
| `tool_edit_not_found` | 11 |
| `tool_repeat_identical` | 10 |
| `tool_path_missing` | 10 |
| `truncated_output` | 9 |
| `tool_already_applied` | 9 |
| `tool_patch_rejected` | 5 |
| `loop_stopped` | 5 |
| `no_tool_calls` | 4 |
| `explored_without_edit` | 1 |

Clasificado automáticamente de la salida del agente (`run_eval.classify_empty_reason`). Un parche vacío por fallo de herramienta es arreglable; uno por `finished_without_edit` es capacidad del modelo.

## Cómo añadir una corrida

```bash
python swebench/registry.py --register <run_id> \
  --context 16384 --ngl 99 --hardware 'RTX 3070 Laptop 8GB' \
  --llama-build b12567 --profile full --max-iterations 30 \
  --sample swebench/data/sample62.txt
python swebench/registry.py --doc > DOCS/REGISTRO_SWE.md
```

## Reglas del registro

- Cada `run_id` aparece **una sola vez**; reemplazarlo exige `--force`
  y deja copia en `swebench/data/archive/`.
- Lo desconocido se guarda como `null`, nunca como 0.
- Las tasas se publican con intervalo de Wilson 95 % y, si hay varios
  repositorios, con el intervalo por clusters.
- `n < 30` se marca **preliminar** y no sirve para comparar modelos.
- Comparar dos filas exige la misma muestra y el mismo harness
  (`swebench/compare.py` lo verifica).
