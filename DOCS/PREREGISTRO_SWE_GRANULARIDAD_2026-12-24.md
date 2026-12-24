# Pre-registro — entrenamiento con granularidad de función (2026-12-24)

**Reglas:** 12, 15, 17, 18, 21, 22, 24, 26, 28. **Categoría:** 14 (componente).
**Restricción:** mismo modelo local `Qwen2.5-3B-Instruct` (≤3B, 4-bit). **No**
se usan modelos mayores ni cloud.

## 1. Contexto medido

- Diff de una pasada, 20 held-out: **0/20** (11/20 aplicables).
- Edición AST de la función objetivo, 1 propuesta: **3/20** (19/20 aplicables,
  McNemar p=0,25) — `DOCS/MEDICION_SWE_BUSQUEDA_2026-12-24.md`.
- Búsqueda 4×2 con feedback: **1/10**, igual que 1 propuesta, 2,6× generaciones.
- Conclusión: el arnés ya elimina el fallo de aplicación; el cuello es la
  **corrección semántica** del 3B. Variable siguiente: **datos con la misma
  granularidad que el arnés**.

## 2. Hipótesis

H1: un adaptador QLoRA entrenado con pares *archivo con bug completo → función
corregida* (paridad exacta con el prompt de inferencia) resuelve más tareas
held-out que el modelo base con el mismo arnés.

H0: no mejora; la granularidad de los datos no basta.

## 3. Diseño congelado

- Datos: mutaciones AST en módulos reales con tests (`estimate.py`,
  `compare.py`, `registry.py`); se conserva una tarea solo si el test falla y la
  referencia vuelve a verde. `prompt = scoped_repair.build_prompt(...)`,
  `completion = función corregida completa`.
- Split por módulo: entrenamiento en esos 3 módulos; evaluación en
  `bestof_metrics` y `locate_hint` (20 tareas, nunca vistas).
- Tamaño esperado: ≤45 train / ≤5 val (cap 15 por módulo). Si el generador
  produce menos de 20 filas, el experimento se declara **insuficiente** y no se
  interpreta.
- Entrenamiento: QLoRA NF4, r16/α32, lr 2e-5, 2 épocas, `max_seq_len` 1024,
  eval batch 1, seed 42.
- Evaluación: `repair_search.py --mode single` (1 propuesta greedy, sin
  feedback) sobre `heldout_s6b` + `heldout_s6c` = 20 tareas.
- Control pareado: base **3/20** (mismos archivos, mismo arnés, mismo prompt).

### Enmienda 1 (2026-12-24, antes de ver resultados del adaptador)

El prompt con el **archivo completo** no cabe en la ventana de entrenamiento:
`estimate.py` 19,5 KB, `registry.py` 16,5 KB y `compare.py` 12,6 KB equivalen a
4.000–6.000 tokens, frente a `max_seq_len` 1024. Se adopta **contexto compacto**:
imports/constantes de nivel superior + la función objetivo (157–623 tokens,
mediana 424 en las 20 tareas held-out). Se mantiene la granularidad de función
(el objetivo sigue siendo reescribir solo la función).

Consecuencia metodológica: el control debe re-medirse con el **mismo** prompt
compacto (`results/compact_base_*.json`); no se compara contra el 3/20 obtenido
con el prompt de archivo completo. El criterio de decisión no cambia.

## 4. Criterio de decisión

- **Señal:** adaptador resuelve **≥6 tareas más** que el base con **0
  regresiones** → McNemar exacto p≤0,031.
- **Negativo:** mejora <6 o cualquier regresión no compensada; se publica y la
  nota 14 sigue en 45.
- **No se sube la nota 14** con este experimento: faltan SWE real n≥30,
  Δ≥10 pp, McNemar p<0,05 y oráculo íntegro.

## 5. Sesgos y límites declarados

- n=20 → PRELIMINAR (Regla 12); Wilson amplio.
- El feedback/oráculo usa la suite pública del repositorio; no es PASS_TO_PASS /
  FAIL_TO_PASS oculto de SWE-bench.
- Datos pequeños y de 3 módulos; el adaptador puede sobreajustar al estilo.
- Si el `eval_loss` sube o el adaptador degrada tareas resueltas, se reporta como
  regresión y se descarta.

### Enmienda 2 (2026-12-24, tras el primer adaptador y **antes** de la segunda evaluación)

Resultado del primer adaptador (37 filas): **6/20** frente a base **5/20**
(McNemar p=1,0). No se interpreta como falsación definitiva: 37 filas no tienen
potencia (Regla 18). Se repite la **misma hipótesis** con más datos verificados:

- Módulos de entrenamiento ampliados a 9 (se excluyen `bestof_metrics` y
  `locate_hint`, que siguen siendo held-out): `estimate`, `compare`, `registry`,
  `evaluate`, `summarize`, `prepare`, `docker_env`, `agentless_repair`,
  `run_eval`.
- Cap 25 por módulo (objetivo ≥150 filas). Se añade **verificación de baseline
  verde** por módulo: si el test original no pasa, el módulo se omite (antes se
  podían generar filas falsas).
- Evaluación idéntica: mismas 20 tareas held-out, prompt compacto, 1 propuesta.
- Control: base compacto **5/20**. Criterio sin cambios: ≥6 tareas más y 0
  regresiones (McNemar p≤0,031).
- Si tampoco hay señal con ≥150 filas, entonces sí se publica el negativo de la
  granularidad como conclusión, no como falta de datos.

Assisted-by: DeepSeek V4.1 Flash (opencode)
Revisado-por: pendiente de revisión humana
