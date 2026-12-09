# Pre-registro 2: thinking ON vs OFF, protocolo corregido (2026-12-09)

**Sustituye a** `PREREGISTRO_THINKING_CALIDAD_2026-12-09.md`, cuya corrida
resultó **INCONCLUYENTE** por dos defectos de medición, no por el modelo:

1. `--max-seconds 90` es un presupuesto **duro**: casi todas las corridas
   terminaron con `rc=3` (presupuesto agotado) o timeout, sin llegar a editar.
2. La tarea 2 esperaba `True False` en una sola línea; el modelo imprimió
   `True\nFalse` (correcto) y se contó como fallo.

**Regla 18:** predicción y falsación se fijan aquí, antes de medir. El resultado
va a `DOCS/MEDICION_THINKING_CALIDAD_2026-12-09.md` (sección "Corrida 2").

**Regla 12:** `n = 6` por brazo ⇒ **PRELIMINAR**.

## Cambios respecto a la corrida 1 (justificados, no por el resultado)

| Elemento | Corrida 1 | Corrida 2 |
|---|---|---|
| Perfil de herramientas | `auto` (Full, 27 tools) | `bash` (1 tool, prompt mínimo) |
| `--max-seconds` | 90 (cortaba) | **240** |
| `--max-iterations` | 6 | 5 |
| Chequeo de acierto | igualdad de línea | **tokens normalizados** (`True\nFalse` == `True False`) |
| Timeout del proceso | 150 s | 260 s |

La única variable experimental sigue siendo `LAI_AUTO_THINK` (thinking ON/OFF).

## Calidad mínima (idéntica a la corrida 1)

Aceptable para habilitar por defecto solo si:

1. **Acierto OFF ≥ 5/6** (83.3 %), **y**
2. **Acierto OFF ≥ Acierto ON − 1 tarea** (≤ 16.7 pp peor).

Si no, el recorte **se queda opt-in**.

## Falsación

- **H1 rechazada** si se incumple (1) o (2) ⇒ opt-in, no por defecto.
- **H1 confirmada** si se cumplen (1) y (2) **y** OFF es más rápido (mediana).
- **Inconcluyente** si hay errores de entorno o si ambos brazos quedan < 3/6.

## Protocolo

| Elemento | Valor |
|---|---|
| Modelo | `qwen3:8b` (Q4_K_M) |
| Brazo A / B | thinking ON (defecto) / `LAI_AUTO_THINK=0` |
| Perfil | `--profile bash` |
| Temperatura | 0.2 (defecto de `auto`) |
| `--max-iterations` | 5 |
| `--max-seconds` | 240 |
| Orden | intercalado por tarea (A, B) |
| Acierto | `prog.py` corre con rc 0 y sus tokens de salida == tokens esperados |

### Tareas (idénticas)

| # | Petición | Salida esperada (tokens) |
|---|---|---|
| 1 | `suma(a,b)` + `suma(2,3)` | `5` |
| 2 | `es_par(n)` + `es_par(4)`, `es_par(7)` | `True False` |
| 3 | `invertir(s)` + `invertir('abc')` | `cba` |
| 4 | `factorial(n)` iterativa + `factorial(5)` | `120` |
| 5 | `contar_vocales(s)` + `contar_vocales('murcielago')` | `5` |
| 6 | `maximo(lista)` sin `max()` + `maximo([3,9,2])` | `9` |