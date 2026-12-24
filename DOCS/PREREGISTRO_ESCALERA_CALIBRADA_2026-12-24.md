# Pre-registro: escalera de dificultad calibrada (2026-12-24)

**Reglas:** 12, 18, 22, 24, 34, 35.
**Estado:** pre-registrado antes de medir los niveles.
**No sube la nota 14.** Es un banco de diagnóstico.

## 1. Hipótesis

- **H1 (monotonía).** La tasa de acierto de la referencia decrece con el nivel:
  `L1 ≥ L2 ≥ L3`, porque L2 añade una mutación y L3 dos más (y más contexto, que
  no compensa el aumento de defectos).
- **H2 (banda informativa).** Al menos **un** nivel cae en la banda **30–70 %**
  para la referencia (`deepseek/deepseek-v4.1-flash-1214`).
- **H3 (brecha de tamaño).** El 3B local (`lai-v10-3b-chat`) queda **por debajo**
  de la referencia en todos los niveles, con la misma información.

## 2. Predicción numérica

| Nivel | Referencia esperada | 3B local esperado |
|---|---:|---:|
| L1 (1 mutación) | 55–80 % | 15–40 % |
| L2 (2 mutaciones + test) | 30–60 % | 5–20 % |
| L3 (3 mutaciones + cabecera) | 15–40 % | 0–10 % |

## 3. Criterio de falsación

- **H1 falsada** si `L1 < L3` (el contexto extra compensa los defectos).
- **H2 falsada** si los tres niveles quedan **> 70 %** o **< 30 %** para la
  referencia. En ese caso el banco **no discrimina** y se declara; se rediseña
  (más contextos/operadores) antes de medir nada más.
- **H3 falsada** si el 3B iguala o supera a la referencia en algún nivel con
  `n ≥ 8` tareas en ese nivel.

## 4. Reglas de ejecución (no ajustar tras ver resultados)

1. Mismo prompt, `temperature = 0`, `max_tokens = 1536`, una sola respuesta.
2. Sin tests ocultos, sin parche gold en el prompt, sin reintentos guiados.
3. `n` por nivel = número de tareas válidas construidas (objetivo 8 por nivel).
4. Se reportan **todas** las tareas, incluidas las que el modelo no responde.
5. Si una tarea se cae por infraestructura, se marca y **no** se reintenta
   selectivamente.
6. No se cambia el banco después de ver la tasa de la referencia; un cambio
   exige nuevo pre-registro y nueva medición.

## 5. Uso permitido de los resultados

- **Sí:** decidir si el cuello está en el modelo, en el arnés o en los datos;
  fijar un umbral legítimo `T ≤ R` (Regla 35); orientar O4.
- **No:** subir la nota 14, sustituir la puerta de 29, declarar capacidad SWE
  real, ni presentar la escalera como benchmark externo.

Assisted-by: DeepSeek V4.1 Flash (opencode)
Revisado-por: pendiente de revisión humana
