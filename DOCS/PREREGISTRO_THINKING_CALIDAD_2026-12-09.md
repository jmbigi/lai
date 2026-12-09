# Pre-registro: ¿degradar el recorte de thinking la calidad? (2026-12-09)

**Regla 18:** la predicción y el criterio de falsación se escriben **antes** de
medir. Este documento no se edita tras la corrida; el resultado va a
`DOCS/MEDICION_THINKING_CALIDAD_2026-12-09.md`.

**Regla 12:** `n = 6` por brazo ⇒ **PRELIMINAR**. Toda cifra lleva denominador,
IC de Wilson 95 % y el contexto de la corrida. Un 0 % se reportaría como cota
superior (≈ 3/n), nunca como 0 % exacto.

## Pregunta

`reasoning_effort=none` (recorte de thinking) reduce tiempo/tokens (ya medido:
4.07/3.47 s → 0.89/0.73 s en una tarea trivial). ¿**Reduce también la tasa de
acierto** en tareas de código reales, por debajo de una calidad mínima?

## Hipótesis

**H1:** en tareas pequeñas pero no triviales, `reasoning_effort=none` mantiene
la tasa de acierto dentro del margen permitido (calidad mínima) y baja tiempo y
tokens.

## Calidad mínima (fijada de antemano)

Se considera **aceptable** habilitar el recorte por defecto solo si, con
`n=6` por brazo:

1. **Acierto OFF ≥ 5/6** (83.3 %) **y**
2. **Acierto OFF ≥ Acierto ON − 1 tarea** (no más de 16.7 pp peor).

Si no se cumple, el recorte **se queda opt-in** (no se activa por defecto).

## Criterio de falsación

- **H1 se rechaza** si se incumple (1) o (2). ⇒ recorte opt-in, no por defecto.
- **H1 se confirma** si se cumplen (1) y (2) **y** OFF es más rápido en mediana.
- **Inconcluyente** si hay errores de entorno (OOM, modelo no disponible) o si
  ambos brazos quedan por debajo de 3/6 (el experimento no discrimina).

## Protocolo (una sola variable)

| Elemento | Valor |
|---|---|
| Modelo | `qwen3:8b` (Q4_K_M, 5.2 GB), mismo blob |
| Servidor | Ollama 0.32.14, RTX 3070 Laptop 8 GB |
| Brazo A | thinking ON (por defecto) |
| Brazo B | `LAI_AUTO_THINK=0` (única variable) |
| Temperatura | 0.2 (la de `auto`) |
| `--max-iterations` | 6 |
| `--max-seconds` | 90 por corrida |
| Orden | intercalado por tarea (A, B) para reducir deriva |
| Tareas | 6 (ver abajo), cada una en un repo git limpio |

### Tareas (verificación objetiva por ejecución)

| # | Petición | Archivo | Salida esperada |
|---|---|---|---|
| 1 | función `suma(a,b)` + `__main__` imprime `suma(2,3)` | `prog.py` | `5` |
| 2 | `es_par(n)` + imprime `es_par(4)`, `es_par(7)` | `prog.py` | `True False` |
| 3 | `invertir(s)` + imprime `invertir('abc')` | `prog.py` | `cba` |
| 4 | `factorial(n)` iterativa + imprime `factorial(5)` | `prog.py` | `120` |
| 5 | `contar_vocales(s)` + imprime `contar_vocales('murcielago')` | `prog.py` | `5` |
| 6 | `maximo(lista)` sin `max()` + imprime `maximo([3,9,2])` | `prog.py` | `9` |

**Criterio de acierto (independiente de `lai`):** `prog.py` existe, `python3
prog.py` termina con código 0 y la salida esperada aparece como una de sus
líneas no vacías. Se registra además el código de salida de `auto` y el
consumo de tokens que reporta.