# Pre-registro 3: calidad thinking ON/OFF a n=30 (2026-12-09)

**Regla 18:** predicción y falsación fijadas antes de medir.
**Regla 12:** `n = 30` por brazo ⇒ fuera de PRELIMINAR solo si se alcanza el
denominador; cada cifra lleva IC de Wilson 95 %.

Sustituye como medición definitiva a `PREREGISTRO_THINKING_CALIDAD_2_...` (que
quedó en `n=6`, PRELIMINAR, con calidad 6/6 vs 6/6 y sin ventaja de velocidad).

## Pregunta

¿`reasoning_effort=none` (recorte de thinking) **degrada la calidad** en tareas
de código por debajo de la calidad mínima, con `n=30` por brazo?

## Hipótesis

**H2:** con `n=30`, la tasa de acierto de OFF no cae por debajo de la calidad
mínima ni del brazo ON más allá de 10 pp.

## Calidad mínima (fijada de antemano)

Aceptable para habilitar por defecto solo si:

1. **Acierto OFF ≥ 0,90** (27/30), **y**
2. **Acierto OFF ≥ Acierto ON − 3 tareas** (≤ 10 pp peor).

Si no, el recorte **se queda opt-in**.

## Falsación

- **H2 rechazada** si se incumple (1) o (2) ⇒ opt-in.
- **H2 confirmada** si se cumplen (1) y (2).
- **Inconcluyente** si errores de entorno impiden completar ≥ 60 corridas.

## Protocolo (idéntico a la corrida 2, más repeticiones)

| Elemento | Valor |
|---|---|
| Modelo | `qwen3:8b` (Q4_K_M) |
| Brazos | thinking ON (defecto) / `LAI_AUTO_THINK=0` |
| Perfil | `--profile bash` |
| `--max-iterations` / `--max-seconds` | 5 / 240 |
| Tareas | las 6 de la corrida 2 |
| Repeticiones | **5 por tarea y brazo** ⇒ 30 por brazo (60 corridas) |
| Orden | por repetición: tarea×{A,B} |
| Acierto | `prog.py` rc 0 y tokens de salida == esperados |

### Tareas

| # | Salida esperada |
|---|---|
| suma | `5` |
| es_par | `True False` |
| invertir | `cba` |
| factorial | `120` |
| contar_vocales | `5` |
| maximo | `9` |