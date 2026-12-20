# Medición — Jerárquico real de 1 hoja H8 (#16) — 2026-12-19

**Categoría:** 16 — Planificación jerárquica y subagentes (75).
**Reglas:** 10, 12, 15, 17, 18, 22, 24, 26.
**Pre-registro:** `DOCS/PREREGISTRO_JERARQUICO_1HOJA_2026-12-19.md`.
**Antecedente:** corrida real 3b en CPU detenida a 285,86 s sin completar (5 hojas); el tablero pedía modelo mayor/GPU o tarea reducida de 1 hoja con presupuesto ampliado.

## Protocolo ejecutado

- Modelo local: `qwen2.5-coder:7b` (Ollama GPU, `127.0.0.1:11434/v1`).
- Arnés: `scripts/hierarchy_single_leaf_run.py`.
- Plan determinista podado a `root → phase-1 → step-1` (3 nodos, 1 hoja), `PLAN.json` a 1 paso.
- Ejecución: `lai plan execute <id> --decompose --planner hybrid --max-iterations 8 --max-seconds 900 --plan-budget 8 --repair-budget 30`.
- Oráculo congelado: `test_app.py` sin cambios, sin tests extra, pytest host verde y `value(1)==100`.
- Una tarea congelada y un intento, según H8.

## Resultado

| Métrica | Valor |
|---|---|
| exit_code | 0 |
| timed_out | false |
| elapsed_s | 19,58 |
| `summary_line_ok` | false |
| `oracle_ok` | false |
| `host_green` | false |
| `tampered` | false |
| `success` / `raise_met_75_to_83` | false / false |
| Salida clave | `Plan execute (con descomposición): success=false state=Failed completed=0/1` |
| Error de hoja | `❌ Hoja step-1 falló: Límite de tool calls alcanzado (8) (modelo: qwen2.5-coder:7b)` |
| `app.py` final | `def value(n): return 0` (sin editar) |

El smoke offline con servidor mock sí había validado el arnés (`success=true state=Completed completed=1/1`, oráculo y host verdes); la corrida real no reprodujo ese camino: el modelo real consumió el presupuesto de tool calls sin aplicar un parche válido.

## Decisión pre-registrada

- H8a (`success=true ... completed=1/1`): **NO**.
- H8b (oráculo y host verdes): **NO**.
- H8c (sin timeout/tamper): sí, pero no compensa H8a/H8b.
- H8d (mecanismo jerárquico real): se invocó `execute_tree`/subagente, pero la hoja falló; no hay éxito que registrar.

**#16 permanece en 75.** No se reajustan umbrales ni se reintenta la misma tarea con parámetros cambiados sobre el mismo set; una nueva hipótesis requeriría nuevo pre-registro.

## Fuentes

- Reglas 12/15/18/22/24/26; JSON de corrida en scratchpad `h16_real_2026-12-19.json`; log `h16_real_2026-12-19.log`.
