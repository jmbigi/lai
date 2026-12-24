# Anti-trampa: qué hace válida una medición y qué la invalida (2026-12-24)

**Reglas:** 12, 15, 18, 21, 24, 35.
**Objetivo:** que la comparación con `deepseek-v4.1-flash-fast` (refuseless) y
`openrouter/free` (OpenRouter) sea **feasible y honesta**, no un teatro.

## 1. Invariantes (si falla una, la corrida no cuenta)

| Invariante | Cómo se garantiza | Verificación |
|---|---|---|
| Mismo protocolo en ambos brazos | Mismo `agentless_repair.py`, mismas tareas, mismo `max_tokens`, mismo timeout | script común `run_eval.py` |
| Oráculo oculto | `--no-oracle-hints`; nunca se envían `FAIL_TO_PASS`/`PASS_TO_PASS` | `scripts/check_no_oracle_leak.py` |
| Parche gold nunca en el prompt | El prompt solo lleva issue + bloque + tests **públicos** del repo | `check_no_oracle_leak.py` |
| Muestra congelada | `experiments/swe_strategy/sample_n30.json` con SHA-256 | no se añaden/quitan tareas tras medir |
| Sin ajuste post-hoc | Pre-registro de hipótesis y umbrales antes de correr | `DOCS/PREREGISTRO_*.md` |
| Sin reintento selectivo | Un fallo de infraestructura se marca, no se reintenta a conveniencia | metadatos + `run_verdict` |
| Denominador completo | `resueltas / intentadas`, no `resueltas / evaluadas` | `run_parallel.run_verdict` |
| Corrida interpretable | vacías > 50 % o errores de infra ⇒ **NO VÁLIDA** | `run_verdict` (5 tests) |

## 2. Evidencia de no-fuga (ejecutada)

```text
python3 scripts/check_no_oracle_leak.py
archivos revisados: 960
Sin fugas del oráculo en los prompts revisados.
```

Comprueba, para cada prompt de cada corrida, que no aparezcan las claves del
oráculo ni líneas añadidas por el parche gold (excluyendo las que el propio
enunciado del issue cita, que son contexto legítimo).

## 3. Evidencia de factibilidad (medida, no supuesta)

| Prueba | `deepseek-v4.1-flash-fast` | `openrouter/free` | Local 3B |
|---|---:|---:|---:|
| Banco L1 (1 defecto) | **9/9 = 100 %** | 6/9 = 67 % | 5/9 = 56 % |
| Banco L2 (2 defectos) | **5/7 = 71 %** | 1/7 = 14 % | 1/7 = 14 % |
| Banco L3 (3 defectos) | **2/4 = 50 %** | 2/4 = 50 % | 0/4 = 0 % |
| SWE Dev6 (`block`) | 1 resuelta (`django-13417`) | — | 0/6 |
| SWE Dev6 (`edits`) | en curso | — | 5/6 parches, 0 resueltas |

**Conclusión de factibilidad:** las pruebas **son realizables** por las dos
referencias permitidas: el ancla resuelve tareas SWE reales y acierta 50–100 %
en el banco; `openrouter/free` acierta 45 % global. Lo que **no** está probado es
que un 3B local las resuelva.

## 4. Qué sería trampa (y se rechaza)

1. Mostrar tests ocultos o el parche gold al modelo.
2. Elegir tareas después de ver qué resuelve cada modelo.
3. Usar un protocolo distinto para la referencia y para el candidato.
4. Contar como resuelta una tarea sin pasar el oráculo oficial.
5. Reportar `resueltas/evaluadas` cuando hay 25 vacías.
6. Reintentar solo las tareas donde el modelo falló, hasta que acierte.
7. Entrenar con las 29 tareas de evaluación.

## 5. Límites declarados

- `openrouter/free` es un router variable: se usa como **control**, no como
  ancla. El ancla es `deepseek-v4.1-flash-fast`.
- El banco L1–L3 usa funciones del propio repo: mide **dificultad**, no
  generalización.
- Los intervalos con n=4–9 son anchos; ninguna conclusión se apoya en una sola
  celda.

Assisted-by: DeepSeek V4.1 Flash (opencode)
Revisado-por: pendiente de revisión humana
