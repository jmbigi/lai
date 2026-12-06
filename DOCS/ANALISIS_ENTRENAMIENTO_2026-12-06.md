# Análisis: ¿funciona lai? ¿Genera código de nivel avanzado? Contraste con la investigación

**Fecha:** 2026-12-06
**Método:** medición real en este equipo (Linux, 16 vCPU, Ollama en CPU), con
verificación independiente posterior. Todo lo no medido se marca como tal.

---

## 1. Respuesta corta

| Pregunta | Respuesta verificada |
|---|---|
| ¿Funciona `lai`? | **Sí**, el pipeline completo (generar → verificar → aceptar/rechazar) funciona de extremo a extremo. |
| ¿Genera código de nivel avanzado? | **No de forma autónoma.** Con `qwen3:1.7b` resolvió 3 de 4 tareas de nivel básico-intermedio; falló la de parsing con validación. |
| ¿La calidad depende del modelo? | **Sí, si no hay contrato.** Con `ast.parse` como único juez, un modelo débil escribe `def my_method(): pass` y se acepta. |
| ¿La metodología la hace independiente del modelo? | **Parcialmente.** Garantiza que lo aceptado es correcto *respecto al contrato*. No crea capacidad que el modelo no tiene. |

---

## 2. Evidencia medida

### 2.1. El fallo de origen (antes del rediseño)

```
$ lai --model qwen3:1.7b code 'parse_duration ...' weak_dur.py --yolo
Iteration 2 of 3
Validation passed (syntax only; no contract declared).
Written to weak_dur_nocontract.py (25 chars)
```

```python
def my_method():
    pass
```

**Conclusión:** la "validación" era `ast.parse`. La calidad dependía
enteramente del modelo porque el único juez era el propio modelo.

### 2.2. Tras el rediseño: `lai code` con contrato

Servidor controlado que devuelve respuestas fijas (para aislar el mecanismo de
la velocidad del modelo):

| Respuestas | Resultado |
|---|---|
| `def my_method(): pass` ×3 | `0/2 casos`, **archivo no creado**, exit 1 |
| Implementación correcta | `Contrato superado: 2/2`, archivo escrito |

**Conclusión:** el mecanismo funciona en ambos sentidos y no depende de que el
modelo "sepa" si acertó.

### 2.3. Síntesis de datos con el modelo real (`qwen3:1.7b`, CPU)

```
Tareas:               4
Candidatos generados: 9      (3 por tarea, tope 2 aceptadas/tarea)
Aceptados (contrato): 6
Rechazados:           3
Duplicados:           0
Decontaminados:       0
Tasa de aceptación:   66.7%
Tiempo de pared:      ~19 min (≈2 min por candidato, CPU, load avg 10)
train_sha256:         bfbe1106...
```

Por tarea:

| Tarea | Intentos | Aceptados | Observación |
|---|---|---|---|
| `merge` (intervalos) | 2 | 2 | resuelta |
| `rle` (run-length) | 2 | 2 | resuelta |
| `balanced` (paréntesis) | 2 | 2 | resuelta con matices (§3) |
| `duration` (parseo con validación) | 3 | **0** | **0/5 casos en los 3 intentos** |

**Conclusión:** un modelo de 1.7B resuelve bien tareas algorítmicas cortas y
falla de forma consistente cuando la especificación exige validación de entrada
y errores. La metodología **no convirtió** ese fallo en éxito.

### 2.4. Verificación independiente del dataset

No me fié del informe del propio comando: recargué los 6 aceptados y los ejecuté
contra (a) los casos declarados y (b) casos **no** declarados.

| # | Tarea | Declarados | No declarados |
|---|---|---|---|
| 1 | balanced | 4/4 | **2/3** (`a(b)c` → `False`, esperado `True`) |
| 2 | balanced | 4/4 | 3/3 |
| 3 | merge | 3/3 | 3/3 |
| 4 | merge | 3/3 | 3/3 |
| 5 | rle | 3/3 | 2/2 |
| 6 | rle | 3/3 | 2/2 |

**18/18 casos declarados**, pero **1 de 6 muestras** incumple un caso no
declarado: la solución mete en la pila cualquier carácter que no sea de cierre.

Al ampliar el contrato con `is_balanced('a(b)c') == True`, esa muestra pasa a
**5/6 y se rechaza**. Ese es el bucle correcto: el techo de calidad es la
**cobertura del contrato**, no el modelo.

---

## 3. El límite real: el techo es el contrato, no el modelo

Esta es la conclusión más importante y la que hay que decir sin adornos:

> Un contrato garantiza **solidez** (lo aceptado cumple lo declarado) y **no
> completitud** (puede aceptar código que falla casos no declarados).

Formalmente, si `C` es el conjunto de casos del contrato y `S` la especificación
real, solo se garantiza `pasa(C) ⇒ correcto(C)`. No se garantiza
`correcto(C) ⇒ correcto(S)`. La brecha `S \ C` es el riesgo residual.

Esto es exactamente **Goodhart**: cuando el contrato se convierte en la meta, el
modelo optimiza el contrato, no la intención. Medido aquí: 1 de 6 muestras.

Mitigaciones aplicadas o disponibles:

1. **Ampliar el contrato** (demostrado: rechaza la muestra defectuosa).
2. **Casos ocultos** reservados para evaluación, no para el filtro.
3. **Diversidad de candidatos** en vez de una sola respuesta aceptada.
4. **Tasa de aceptación publicada** (66.7 %), que hace visible cuánto acierta.

---

## 4. Contraste con la investigación

| Idea usada en `lai` | Referencia conocida | Qué coincide | Qué difiere |
|---|---|---|---|
| Filtrar candidatos ejecutando tests antes de aceptarlos | **AlphaCode** (Li et al., *Science*, 2022): genera muchos programas y los filtra con los tests de ejemplo, luego agrupa por comportamiento | Mismo principio: el oráculo, no el modelo, decide | AlphaCode usa tests *del problema*; aquí el operador declara el contrato |
| Entrenar con muestras filtradas por corrección | **STaR** (Zelikman et al., 2022): *bootstrapping* con razonamientos que llevan a la respuesta correcta | Mismo principio de *rejection sampling* | STaR filtra por respuesta final; aquí por ejecución de código |
| `pass@k` como métrica de generación | **Chen et al., 2021** (HumanEval): estimador insesgado de `pass@k` | Implementado en `swebench/bestof_metrics.py` | — |
| Distinguir generar de seleccionar | `pass@k` vs `best@k` (brecha de selección) | Implementado y testeado (17 tests) | Sin campaña ejecutada aún |
| Selección con tests generados | **CodeT** (Chen et al., 2022): tests generados para elegir entre candidatos | Idea compatible, no implementada | — |
| Riesgo de optimizar la métrica | **Specification gaming / Goodhart** (Amodei et al., 2016; Goodhart) | §3 lo mide empíricamente (1/6) | — |
| Benchmarks contaminados | Preocupación por contaminación en SWE-bench Verified | El plan 2.0 lo cita; **no verificado aquí** | No puedo confirmar la fuente original |
| Modelos pequeños especializados | Literatura de destilación/especialización (LoRA/QLoRA) | `lai specialist train` delega en `llama-finetune` | No se ejecutó entrenamiento en esta sesión |

**Nota de honestidad:** no he verificado cifras concretas de esos papers en esta
sesión; los cito por nombre y año porque son trabajos establecidos, no por haber
reproducido sus resultados. No afirmo ningún número de ellos.

---

## 5. ¿Es "nivel avanzado"?

Criterio operativo: una tarea es *avanzada* si requiere razonamiento
multi-paso, restricciones no triviales y casos límite.

| Nivel | Ejemplo | `qwen3:1.7b` con contrato |
|---|---|---|
| Básico | `rle_encode`, `merge_intervals` | ✅ resuelto |
| Intermedio | `is_balanced` con ignorar no-paréntesis | ✅/⚠️ depende del contrato |
| Intermedio-avanzado | `parse_duration` con `ValueError` | ❌ 0/3 |
| Avanzado | parche multi-archivo en un repo real | ❌ no probado aquí; SWE-bench histórico 11–13 % |

**Conclusión:** con 1.7B y esta metodología se obtiene código correcto para
tareas algorítmicas acotadas. Para tareas avanzadas hace falta más capacidad
(modelo mayor) o descomposición + contratos por paso. La metodología sube el
**suelo** (nada incorrecto se acepta), no el **techo** (lo que el modelo puede
concebir).

---

## 6. Coste medido

| Métrica | Valor |
|---|---|
| Candidatos por muestra aceptada | 9/6 = **1.5** |
| Tiempo por candidato (CPU, 1.7B) | ≈ 2 min |
| Tiempo por muestra aceptada | ≈ 3 min |
| Tareas fallidas | 1 de 4 (25 %) |

Con GPU el tiempo por candidato baja en órdenes de magnitud; el número de
candidatos necesarios (1.5) no depende del hardware, solo del modelo y del
contrato.

---

## 7. Qué queda demostrado y qué no

**Demostrado aquí:**
- `lai` ejecuta el ciclo completo y rechaza código incorrecto sin crear archivos.
- La síntesis filtra por contrato y publica tasa de aceptación real.
- La verificación independiente confirma 18/18 casos declarados.
- La cobertura del contrato es el límite: 1/6 muestras falla fuera del contrato.
- Un modelo de 1.7B resuelve 3/4 tareas algorítmicas y falla la de validación.

**No demostrado (y no se afirma):**
- Que un modelo pequeño entrene hasta igualar a uno grande.
- Que la calidad sea independiente del modelo: solo lo es *respecto al contrato*.
- Cualquier mejora en SWE-bench.
- Nivel avanzado autónomo en repositorios reales.
