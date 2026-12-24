# Plan para mejorar datos y etapas previas — categoría 14 (2026-12-24)

**Reglas:** 0, 12, 15, 17, 18, 22, 24, 26, 34.
**Categoría:** 14. **No cambia la nota por sí solo.**
**Contexto:** P4 (328 parches) y P5-716 (716 parches, checkpoint-16) no
resolvieron ninguna tarea en las pruebas parciales. El problema no es solo el
modelo: los datos y el contexto de entrenamiento son demasiado estrechos.

## 1. Diagnóstico medido de los datos P5

Auditoría local (`experiments/swe_specialize_real/audit_p5_data.py`):

| Métrica | Train (572) | Val (144) |
|---|---:|---:|
| Repos | 8 | 8 |
| Bloque medio | 48 líneas (p90 53) | 48 (p90 53) |
| Cambios por parche, mediana | **4 líneas** | 3 |
| Parches con ≤2 líneas cambiadas | **203/572 = 35,5 %** | 57/144 = 39,6 % |
| Issue truncado a 2000 chars | **184/572 = 32,2 %** | 53/144 = 36,8 % |
| Completion con `def`/`class` | 472/572 = 82,5 % | 116/144 = 80,6 % |
| Repo dominante | compose 132, conda 121, conan 120 | compose/conan/conda |
| Repo minoritario | spaCy 9 | spaCy 2 |
| Duplicados de completion | 2 | 0 |

### Lectura

1. **Contexto incompleto:** bloque fijo de 48 líneas; 17,5 % de los targets no
   contienen una definición de función/clase. El modelo ve fragmentos, no la
   función completa ni sus llamadas.
2. **Issue truncado:** un tercio de los issues se corta a 2000 caracteres;
   puede perderse la causa raíz o el contrato esperado.
3. **Datos fáciles/desbalanceados:** 35 % de los parches cambian ≤2 líneas y
   tres repos concentran ~65 % del train; el modelo aprende formato y estilo,
   no corrección semántica.
4. **Sin contexto de tests:** no se incluyen tests públicos existentes ni
   llamadas; el modelo no tiene señal de comportamiento esperado.
5. **Sin negativos:** solo ve parches gold; no aprende a distinguir una
   corrección plausible de una incorrecta.

## 2. Hipótesis y prioridad

| H | Hipótesis | Cambio | Prioridad |
|---|---|---|---|
| H1 | El bloque pierde la función/contrato | Contexto AST de función completa + imports + call sites | **Alta** |
| H2 | El issue truncado pierde la causa | Resumen/extracto completo del issue, presupuesto adaptativo | **Alta** |
| H3 | Sin tests, no hay señal semántica | Incluir tests públicos existentes y nombres/asserts; nunca tests ocultos | **Alta** |
| H4 | Datos fáciles y desbalanceados | Estratificar por repo y por líneas cambiadas; incluir ejemplos duros | Media |
| H5 | Falta contraste correcto/incorrecto | Negativos duros (parche revertido/mutado) para ranking/contraste | Media |
| H6 | 716 ejemplos es poco | Ampliar a ~1.500–2.000 con los mismos filtros de calidad | Media |
| H7 | El modelo 3B no puede | No cambiar de tamaño; medir techo con datos mejores | Límite |

## 3. Fases y puertas

### D0 — Auditoría y limpieza (30–45 min)

- Deduplicar completions idénticas.
- Verificar que ningún repo/ID/test de evaluación esté en el corpus.
- Medir truncamiento y balance; conservar hash.
- **Puerta G0:** 0 duplicados, 0 fugas, hashes congelados.

### D1 — Contexto de función completa (45–60 min)

- Localizar la función/clase modificada con AST y extraer:
  - firma, docstring y cuerpo completo;
  - imports y constantes del módulo;
  - 2–4 call sites/definiciones relacionadas del mismo repo.
- Sustituir el bloque de 48 líneas por contexto AST acotado a tokens.
- Si no hay función identificable, conservar bloque pero marcarlo.
- **Puerta G1:** ≥90 % de ejemplos con función/clase; ≤10 % de issues
  truncados; 0 tests de evaluación.

### D2 — Contexto de tests públicos (45–60 min)

- Extraer tests existentes que mencionen la función/archivo (solo tests ya
  presentes en el repo base; **nunca** el `test_patch` oculto).
- Incluir nombre del test y asserts relevantes, sin convertir el test en
  instrucción.
- Si no hay tests, marcar `no_public_test`; no inventar.
- **Puerta G2:** cobertura de tests públicos ≥50 % de los ejemplos; 0 tests
  ocultos; no se usa el oráculo para seleccionar.

### D3 — Negativos duros y verificación (1–2 h)

- Verificar que cada gold aplica y compila en su base; descartar los que no.
- Generar negativos deterministas: revertir el hunk, mutar operadores, cambiar
  una condición; conservar solo los que aplican/compilan.
- Opción de entrenamiento: SFT con positivos + un objetivo de ranking/contraste
  (sin modelo mayor). Si no se implementa, usar los negativos solo para
  selección/auditoría.
- **Puerta G3:** 100 % de gold aplica/compila; negativos etiquetados; sin
  fugas.

### D4 — Muestreo estratificado (30 min)

- Estratificar por repo y por `changed_lines`: 1–2, 3–5, 6+.
- Evitar que compose/conda/conan dominen; cap por repo.
- **Puerta G4:** ninguna cuota de repo >25 %; todas las franjas representadas;
  hash del split.

### D5 — Entrenamiento y evaluación (3–4 h)

- Qwen2.5-3B QLoRA, misma receta; 1–2 épocas; validación gradual.
- Evaluación final **solo** en las 29 S0-válidas, pareada contra control
  (`lai-v10-3b-chat` + Agentless block = 0/29), oráculo oculto.
- **Puerta final:** ≥6 ganancias netas y 0 regresiones (p<0,05). Si no, no sube
  la nota.

## 4. Prueba rápida de “luz” (90 min)

Antes de un entrenamiento completo:

1. Reconstruir **100 ejemplos** con D1 + D2.
2. Entrenar un adaptador corto (20–30 min) o evaluar el prompt con el modelo
   base en 5 tareas.
3. Medir: aplicabilidad, compilación y resolución en 5 tareas.
4. Si no hay ningún parche aplicable/resuelto, **parar** y no gastar 4 h.
5. Si hay señal, continuar D4/D5.

## 5. Tiempo y decisión

| Fase | Tiempo | Resultado |
|---|---:|---|
| D0 | 30–45 min | corpus limpio |
| D1 | 45–60 min | contexto de función |
| D2 | 45–60 min | tests públicos |
| D3 | 1–2 h | gold verificado + negativos |
| D4 | 30 min | split estratificado |
| D5 | 3–4 h | entrenamiento/evaluación |
| **Total** | **6–8 h** | incierto |

Atajo: **D1 + D2 + prueba de 5 tareas en ~90 min**; si no hay luz, no seguir.
La ejecución gradual es opcional (Regla 34); el operador puede parar, elegir
solo una fase o pedir una corrida completa.

## 6. Referencias

- SWE-bench arXiv:2310.06770; Agentless arXiv:2407.01489; FLAMES
  arXiv:2410.16655; PSearch arXiv:2507.01827.
- Retrieval/código específico: ReCode arXiv:2509.02330; RelRepair
  arXiv:2509.16701; TreeRA arXiv:2612.38524.
- Modelos pequeños y herramientas: arXiv:2610.33958.
- Datos/currículo: SWE-smith arXiv:2504.21798 (contexto; sus resultados usan
  32B/trayectorias externas y no se copian como propios).

Assisted-by: DeepSeek V4.1 Flash (opencode)
Revisado-por: pendiente de revisión humana
