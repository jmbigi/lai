# Registro SWE de modelos locales

> Generado por `python swebench/registry.py --doc`. **No editar a mano**:
> el origen es `swebench/data/registry.jsonl` (Regla 13).

Corridas registradas: **64**. Modelos: **23** (`Qwen2.5-0.5B-Instruct`, `gpt-oss:20b`, `hf.co/MenteEAI/MenteE-Code-3B-GGUF:q4_k_m`, `lai-d1d2-3b:latest`, `lai-edits-3b:latest`, `lai-mini-coder-1.7b:latest`, `lai-p5-ck16:latest`, `lai-swe-real-3b:latest`, `lai-t1a-e8-3b:latest`, `lai-v10-3b-chat:latest`, `lai-v10-3b:latest`, `nanbeige/Nanbeige4.3-3B:q4_k_m`, `ollama_chat/lai-mini-coder-1.7b:latest`, `openset-llm`, `patch_refiner (deterministic)`, `qwen2.5-0.5b`, `qwen2.5-coder:7b`, `qwen2.5:1.5b`, `qwen3-8b`, `qwen3:1.7b`, `qwen3:8b`, `refuseless/deepseek-v4.1-flash-fast`, `v10-0.5b`).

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
| 2026-12-24 | `lai-p5-ck16:latest` | agentless-block | 5 | 0 | 0.0 % | [0.0 % – 43.4 %] | ⚠ preliminar |
| 2026-12-24 | `lai-p5-ck16:latest` | agentless-block | 5 | 0 | 0.0 % | [0.0 % – 43.4 %] | ⚠ preliminar |
| 2026-12-24 | `lai-p5-ck16:latest` | agentless-block | 10 | 0 | 0.0 % | [0.0 % – 27.8 %] | ⚠ preliminar |
| 2026-12-24 | `lai-p5-ck16:latest` | agentless-block | 9 | 0 | 0.0 % | [0.0 % – 29.9 %] | ⚠ preliminar |
| 2026-12-24 | `lai-d1d2-3b:latest` | agentless-block-d1d2 | 29 | 0 | 0.0 % | [0.0 % – 11.7 %] | ⚠ preliminar |
| 2026-12-24 | `refuseless/deepseek-v4.1-flash-fast` | opencode-agent | 29 | 23 | 79.3 % | [61.6 % – 90.2 %] | ⚠ preliminar |
| 2026-12-25 | `lai-d1d2-3b:latest` | lai-auto | 6 | 0 | 0.0 % | [0.0 % – 39.0 %] | ⚠ preliminar |
| 2026-12-25 | `openset-llm` | lai-auto-emulado | 3 | 0 | 0.0 % | [0.0 % – 56.1 %] | ⚠ preliminar |
| 2026-12-25 | `qwen3:8b` | lai-auto | 6 | 1 | 16.7 % | [3.0 % – 56.4 %] | ⚠ preliminar |
| 2026-12-25 | `lai-p5-ck16:latest` | lai-auto | 6 | 0 | 0.0 % | [0.0 % – 39.0 %] | ⚠ preliminar |
| 2026-12-25 | `qwen2.5-coder:7b` | lai-auto | 6 | 0 | 0.0 % | [0.0 % – 39.0 %] | ⚠ preliminar |
| 2026-12-25 | `lai-edits-3b:latest` | lai-auto | 6 | 0 | 0.0 % | [0.0 % – 39.0 %] | ⚠ preliminar |
| 2026-12-25 | `nanbeige/Nanbeige4.3-3B:q4_k_m` | lai-auto | 3 | 1 | 33.3 % | [6.1 % – 79.2 %] | ⚠ preliminar |
| 2026-12-25 | `lai-edits-3b:latest` | lai-auto-emulado | 3 | 0 | 0.0 % | [0.0 % – 56.1 %] | ⚠ preliminar |
| 2026-12-25 | `lai-d1d2-3b:latest` | lai-auto-emulado | 3 | 0 | 0.0 % | [0.0 % – 56.1 %] | ⚠ preliminar |
| 2026-12-25 | `lai-p5-ck16:latest` | lai-auto-emulado | 3 | 0 | 0.0 % | [0.0 % – 56.1 %] | ⚠ preliminar |
| 2026-12-25 | `hf.co/MenteEAI/MenteE-Code-3B-GGUF:q4_k_m` | lai-auto | 6 | 1 | 16.7 % | [3.0 % – 56.4 %] | ⚠ preliminar |
| 2026-12-25 | `lai-t1a-e8-3b:latest` | ctx 16384, agentless-edits | 6 | 0 | 0.0 % | [0.0 % – 39.0 %] | ⚠ preliminar |
| 2026-12-25 | `lai-t1a-e8-3b:latest` | ctx 16384, agentless-edits-multi | 6 | 0 | 0.0 % | [0.0 % – 39.0 %] | ⚠ preliminar |
| 2026-12-25 | `lai-t1a-e8-3b:latest` | ctx 16384, agentless-edits-repair | 6 | 0 | 0.0 % | [0.0 % – 39.0 %] | ⚠ preliminar |
| 2026-12-25 | `lai-t1a-e8-3b:latest` | ctx 16384, agentless-edits-selftest | 6 | 0 | 0.0 % | [0.0 % – 39.0 %] | ⚠ preliminar |
| 2026-12-25 | `lai-t1a-e8-3b:latest` | ctx 16384, agentless-edits-aggregate | 6 | 0 | 0.0 % | [0.0 % – 39.0 %] | ⚠ preliminar |
| 2026-12-28 | `lai-mini-coder-1.7b:latest` | ctx 32768, agentless-bash-agent | 6 | 0 | 0.0 % | [0.0 % – 39.0 %] | ⚠ preliminar |
| 2026-12-28 | `ollama_chat/lai-mini-coder-1.7b:latest` | ctx 40960, mini-swe-agent-native | 6 | 0 | 0.0 % | [0.0 % – 39.0 %] | ⚠ preliminar |
| 2026-12-28 | `lai-t1a-e8-3b:latest` | ctx 16384, agentless-hint-search | 6 | 2 | 33.3 % | [9.7 % – 70.0 %] | ⚠ preliminar |
| 2026-12-28 | `lai-t1a-e8-3b:latest` | ctx 16384, agentless-hint-search | 29 | 3 | 10.3 % | [3.6 % – 26.4 %] | ⚠ preliminar |
| 2026-12-28 | `lai-t1a-e8-3b:latest` | ctx 16384, agentless-t5-focus | 6 | 3 | 50.0 % | [18.8 % – 81.2 %] | ⚠ preliminar |
| 2026-12-28 | `lai-t1a-e8-3b:latest` | ctx 16384, agentless-t5-focus | 29 | 6 | 20.7 % | [9.8 % – 38.4 %] | ⚠ preliminar |
| 2026-12-28 | `lai-t1a-e8-3b:latest` | ctx 16384, agentless-t5-focus | 29 | 6 | 20.7 % | [9.8 % – 38.4 %] | ⚠ preliminar |
| 2026-12-28 | `qwen2.5:1.5b` | — | 1 | 0 | 0.0 % | [0.0 % – 79.3 %] | ⚠ preliminar |
| 2026-12-30 | `lai-t1a-e8-3b:latest` | ctx 16384, agentless-t5-focus | 30 | 6 | 20.0 % | [9.5 % – 37.3 %] | ✔ reportable |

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

## Progreso — `hf.co/MenteEAI/MenteE-Code-3B-GGUF:q4_k_m`

```
Progreso de `hf.co/MenteEAI/MenteE-Code-3B-GGUF:q4_k_m` (1 corrida(s) registrada(s))

  2026-12-25  lai-mente-3b                     1/6 = 16.7 % [3.0 % – 56.4 %]  lai-auto

Los deltas solo son interpretables si las corridas comparten muestra y harness (Regla 12). Compruébalo con `swebench/compare.py`.
```

## Progreso — `lai-d1d2-3b:latest`

```
Progreso de `lai-d1d2-3b:latest` (3 corrida(s) registrada(s))

  2026-12-24  d1d2-29-20261224                 0/29 = 0.0 % [0.0 % – 11.7 %]  agentless-block-d1d2
  2026-12-25  lai-new-lai-d1d2-3b-latest       0/6 = 0.0 % [0.0 % – 39.0 %]  (+0.0 pp)  lai-auto
  2026-12-25  emu-lai-d1d2-3b-latest           0/3 = 0.0 % [0.0 % – 56.1 %]  (+0.0 pp)  lai-auto-emulado

Los deltas solo son interpretables si las corridas comparten muestra y harness (Regla 12). Compruébalo con `swebench/compare.py`.
```

## Progreso — `lai-edits-3b:latest`

```
Progreso de `lai-edits-3b:latest` (2 corrida(s) registrada(s))

  2026-12-25  lai-new-lai-edits-3b-latest      0/6 = 0.0 % [0.0 % – 39.0 %]  lai-auto
  2026-12-25  emu-lai-edits-3b-latest          0/3 = 0.0 % [0.0 % – 56.1 %]  (+0.0 pp)  lai-auto-emulado

Los deltas solo son interpretables si las corridas comparten muestra y harness (Regla 12). Compruébalo con `swebench/compare.py`.
```

## Progreso — `lai-mini-coder-1.7b:latest`

```
Progreso de `lai-mini-coder-1.7b:latest` (1 corrida(s) registrada(s))

  2026-12-28  t2-mini-coder-dev6               0/6 = 0.0 % [0.0 % – 39.0 %]  ctx 32768, agentless-bash-agent

Los deltas solo son interpretables si las corridas comparten muestra y harness (Regla 12). Compruébalo con `swebench/compare.py`.
```

## Progreso — `lai-p5-ck16:latest`

```
Progreso de `lai-p5-ck16:latest` (6 corrida(s) registrada(s))

  2026-12-24  p5-ck16-partial-20261224         0/5 = 0.0 % [0.0 % – 43.4 %]  agentless-block
  2026-12-24  p5-ck16-partial2-20261224        0/5 = 0.0 % [0.0 % – 43.4 %]  (+0.0 pp)  agentless-block
  2026-12-24  p5-ck16-partial3-20261224        0/10 = 0.0 % [0.0 % – 27.8 %]  (+0.0 pp)  agentless-block
  2026-12-24  p5-ck16-partial4-20261224        0/9 = 0.0 % [0.0 % – 29.9 %]  (+0.0 pp)  agentless-block
  2026-12-25  lai-new-lai-p5-ck16-latest       0/6 = 0.0 % [0.0 % – 39.0 %]  (+0.0 pp)  lai-auto
  2026-12-25  emu-lai-p5-ck16-latest           0/3 = 0.0 % [0.0 % – 56.1 %]  (+0.0 pp)  lai-auto-emulado

Los deltas solo son interpretables si las corridas comparten muestra y harness (Regla 12). Compruébalo con `swebench/compare.py`.
```

## Progreso — `lai-swe-real-3b:latest`

```
Progreso de `lai-swe-real-3b:latest` (1 corrida(s) registrada(s))

  2026-12-24  especializacion-swe-real-20261224 0/29 = 0.0 % [0.0 % – 11.7 %]  agentless-block

Los deltas solo son interpretables si las corridas comparten muestra y harness (Regla 12). Compruébalo con `swebench/compare.py`.
```

## Progreso — `lai-t1a-e8-3b:latest`

```
Progreso de `lai-t1a-e8-3b:latest` (11 corrida(s) registrada(s))

  2026-12-25  t1a-e8-edits-dev6                0/6 = 0.0 % [0.0 % – 39.0 %]  ctx 16384, agentless-edits
  2026-12-25  t1b-edits-multi-dev6             0/6 = 0.0 % [0.0 % – 39.0 %]  (+0.0 pp)  ctx 16384, agentless-edits-multi
  2026-12-25  t1c-edits-repair-dev6            0/6 = 0.0 % [0.0 % – 39.0 %]  (+0.0 pp)  ctx 16384, agentless-edits-repair
  2026-12-25  t1d-edits-selftest-dev6          0/6 = 0.0 % [0.0 % – 39.0 %]  (+0.0 pp)  ctx 16384, agentless-edits-selftest
  2026-12-25  t1e-edits-aggregate-dev6         0/6 = 0.0 % [0.0 % – 39.0 %]  (+0.0 pp)  ctx 16384, agentless-edits-aggregate
  2026-12-28  t4-hint-dev6                     2/6 = 33.3 % [9.7 % – 70.0 %]  (+33.3 pp)  ctx 16384, agentless-hint-search
  2026-12-28  t4-hint-n29                      3/29 = 10.3 % [3.6 % – 26.4 %]  (-23.0 pp)  ctx 16384, agentless-hint-search
  2026-12-28  t5-focus-dev6                    3/6 = 50.0 % [18.8 % – 81.2 %]  (+39.7 pp)  ctx 16384, agentless-t5-focus
  2026-12-28  t5-focus-n29                     6/29 = 20.7 % [9.8 % – 38.4 %]  (-29.3 pp)  ctx 16384, agentless-t5-focus
  2026-12-28  t5-focus-n29-v2                  6/29 = 20.7 % [9.8 % – 38.4 %]  (+0.0 pp)  ctx 16384, agentless-t5-focus
  2026-12-30  t5-focus-n30-confirm             6/30 = 20.0 % [9.5 % – 37.3 %]  (-0.7 pp)  ctx 16384, agentless-t5-focus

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

## Progreso — `nanbeige/Nanbeige4.3-3B:q4_k_m`

```
Progreso de `nanbeige/Nanbeige4.3-3B:q4_k_m` (1 corrida(s) registrada(s))

  2026-12-25  lai-new-nanbeige-parcial         1/3 = 33.3 % [6.1 % – 79.2 %]  lai-auto

Los deltas solo son interpretables si las corridas comparten muestra y harness (Regla 12). Compruébalo con `swebench/compare.py`.
```

## Progreso — `ollama_chat/lai-mini-coder-1.7b:latest`

```
Progreso de `ollama_chat/lai-mini-coder-1.7b:latest` (1 corrida(s) registrada(s))

  2026-12-28  t3-mini-swe-agent-dev6           0/6 = 0.0 % [0.0 % – 39.0 %]  ctx 40960, mini-swe-agent-native

Los deltas solo son interpretables si las corridas comparten muestra y harness (Regla 12). Compruébalo con `swebench/compare.py`.
```

## Progreso — `openset-llm`

```
Progreso de `openset-llm` (1 corrida(s) registrada(s))

  2026-12-25  lai-openset3                     0/3 = 0.0 % [0.0 % – 56.1 %]  lai-auto-emulado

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
Progreso de `qwen2.5-coder:7b` (7 corrida(s) registrada(s))

  2026-12-14  piloto-20261214-postfix          0/8 = 0.0 % [0.0 % – 32.4 %]  full
  2026-12-18  retry8-localizacion-20261218     0/8 = 0.0 % [0.0 % – 32.4 %]  (+0.0 pp)  ctx 16384, full
  2026-12-18  retry8-readbefore-20261218       0/8 = 0.0 % [0.0 % – 32.4 %]  (+0.0 pp)  ctx 16384, full
  2026-12-18  retry8-numctx-20261218           0/8 = 0.0 % [0.0 % – 32.4 %]  (+0.0 pp)  ctx 16384, full
  2026-12-18  retry8-ctx16k-20261218           0/8 = 0.0 % [0.0 % – 32.4 %]  (+0.0 pp)  ctx 16384, full
  2026-12-21  piloto-7b-20261221               0/5 = 0.0 % [0.0 % – 43.4 %]  (+0.0 pp)  ctx 8192, ngl 0, atomic, q4_k_m (Qwen2.5-Coder-7B-Instruct)
  2026-12-25  lai-local-qwen2-5-coder-7b       0/6 = 0.0 % [0.0 % – 39.0 %]  (+0.0 pp)  lai-auto

Los deltas solo son interpretables si las corridas comparten muestra y harness (Regla 12). Compruébalo con `swebench/compare.py`.
```

## Progreso — `qwen2.5:1.5b`

```
Progreso de `qwen2.5:1.5b` (1 corrida(s) registrada(s))

  2026-12-28  t5-focus-n30-real                0/1 = 0.0 % [0.0 % – 79.3 %]  —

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

## Progreso — `qwen3:8b`

```
Progreso de `qwen3:8b` (1 corrida(s) registrada(s))

  2026-12-25  lai-local-qwen3-8b               1/6 = 16.7 % [3.0 % – 56.4 %]  lai-auto

Los deltas solo son interpretables si las corridas comparten muestra y harness (Regla 12). Compruébalo con `swebench/compare.py`.
```

## Progreso — `refuseless/deepseek-v4.1-flash-fast`

```
Progreso de `refuseless/deepseek-v4.1-flash-fast` (1 corrida(s) registrada(s))

  2026-12-24  oc29-ref                         23/29 = 79.3 % [61.6 % – 90.2 %]  opencode-agent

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
