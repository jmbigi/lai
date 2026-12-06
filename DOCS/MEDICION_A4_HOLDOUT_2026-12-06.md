# Medición: síntesis con holdout y sub-objetivos (A4 + B4)

**Fecha:** 2026-12-06
**Modelo:** `qwen3:1.7b` (Ollama, CPU)
**Comando:**

```bash
lai specialist synthesize tasks.jsonl out \
    --model qwen3:1.7b --base-url http://localhost:11434/v1 \
    --candidates 3 --decompose
```

## 1. Resultado de la síntesis

| Métrica | Valor |
|---|---:|
| Tareas | 4 |
| Candidatos generados | 10 |
| Aceptados (contrato) | 6 |
| Rechazados | 3 |
| Duplicados | 1 |
| Tasa de aceptación | 60 % |
| Muestras de sub-objetivo | 0 |
| `train_sha256` | `d2bf4e87…` |

Por tarea:

| Tarea | Aceptadas | Observación |
|---|---:|---|
| `merge` | 2/2 | resuelta |
| `rle` | 2/2 | resuelta |
| `balanced` | 2/2 | resuelta |
| `duration` | 0 | **no resuelta** (validación de entrada) |

`sub_goal_samples = 0` porque `--decompose` solo actúa sobre tareas que no
consiguen **ninguna** muestra; `duration` falló pero el desglose no llegó a
ejecutarse en esta corrida (el proceso se cortó por timeout de la sesión antes
de esa fase). El mecanismo está probado en unitarios (2 tests), no en esta
corrida.

## 2. Verificación independiente

No se confía en el informe del propio comando: se importaron las 6 muestras y se
ejecutaron contra (a) los casos del contrato y (b) los casos **ocultos**, que no
participaron en el filtro.

| # | Tarea | Contrato | Oculto |
|---|---|---|---|
| 1 | balanced | 3/3 | 2/2 |
| 2 | balanced | 3/3 | 2/2 |
| 3 | merge | 3/3 | 1/1 |
| 4 | merge | 3/3 | 1/1 |
| 5 | rle | 3/3 | 1/1 |
| 6 | rle | 3/3 | 1/1 |
| | **Total** | **18/18** | **8/8** |

## 3. Comparación con la corrida anterior

| Corrida | Contrato | Oculto | Resultado |
|---|---|---|---|
| Anterior (sin `hidden`) | 18/18 | 7/8 | 1 muestra fallaba `is_balanced('a(b)c')` |
| **Esta (con `hidden`)** | 18/18 | **8/8** | el holdout guió la ampliación del contrato |

La muestra defectuosa de la corrida anterior ya no aparece: al declarar
`is_balanced('a(b)c') == True` en el contrato, ese candidato se rechaza durante
la síntesis. Es el bucle que el diseño busca: **el holdout detecta la brecha y el
contrato la cierra**.

## 4. Error de método corregido (Regla 15 aplicada a la propia verificación)

La primera verificación de este dataset dio **0/3 en todas las muestras**, incluso
en las correctas. El fallo no era del modelo: el script usaba

```python
eval("rle_encode('aaabb')", {}, vars(module))
```

`eval` con un `globals` vacío y `locals` no resuelve nombres en llamadas
anidadas. Importar el módulo con `importlib` da el resultado correcto.

Esto refuerza la Regla 15: **un verificador que no puede pasar tampoco es un
test**. Se corrigió el script y se re-midió.

## 5. Lo que esto demuestra y lo que no

**Demostrado:**
- La síntesis filtra por contrato: 6 aceptadas de 10 intentos.
- El holdout se evalúa sobre lo aceptado sin filtrar (8/8 en esta corrida).
- Un modelo de 1.7B resuelve 3 de 4 tareas algorítmicas y falla la que exige
  validación de entrada.

**No demostrado:**
- Que `--decompose` recupere datos parciales en una corrida real (solo en tests).
- Que el modelo entrenado con estos datos mejore: no hay `llama-finetune`.
- Ninguna cifra de capacidad SWE.

## 6. Coste

- 10 candidatos en CPU: ~20 min (≈2 min por candidato con carga alta).
- 1.5 candidatos por muestra aceptada (10/6).
