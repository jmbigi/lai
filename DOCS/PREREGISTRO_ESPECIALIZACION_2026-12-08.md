# Pre-registro: ¿un 0,5B especializado compite con un 8B generalista? (2026-12-08)

**Regla 18.** Escrito **antes** de sintetizar datos, entrenar o evaluar. Si el
resultado contradice la predicción, se publica igual.

**Autor:** agente (DeepSeek V4.1 Flash). **Revisión humana:** pendiente.
**Estado:** pre-registrado; síntesis/entrenamiento/evaluación aún no ejecutados.

---

## 1. Hipótesis

Un modelo pequeño **especializado con datos verificados por contrato** iguala o
supera a un generalista 16× mayor **en las tareas de su distribución**, con
menor latencia; **no** lo supera en tasa bruta fuera de distribución.

| Comparación | Predicción | Racional |
|---|---|---|
| `especialista` vs `qwen3:8b`, tareas de su distribución | `especialista` ≥ `8b` en tasa, menor latencia | Datos curados + esquema fijo compensan tamaño (phi-1, arXiv:2306.11644) |
| `especialista` vs `qwen2.5:0.5b` base | `especialista` > base | Aísla el efecto del ajuste |
| Casos ocultos | `especialista` mantiene la ventaja | Si cae solo en ocultos, memorizó el contrato |

**Criterio de falsación:** si el especialista **no supera al base** en la muestra
de su distribución, o **no iguala al 8B** en ninguna métrica (tasa o latencia),
la especialización no compensa y se documenta el resultado negativo.

---

## 2. Defecto de diseño detectado (debe corregirse antes de medir)

El pipeline documentado en `experiments/especializacion/README.md` sintetiza los
datos de entrenamiento desde `tasks.jsonl` **y evalúa sobre el mismo
`tasks.jsonl`**. Eso es fuga de datos: el modelo puede memorizar los contratos
que luego se usan como examen. El modelo ya entrenado
(`models/qwen2.5-0.5b-ft-20261207.gguf`, 1,9 GB) **no puede evaluarse sobre esas
12 tareas** y presentarse como generalización.

**Corrección obligatoria:**

1. **Conjunto A (entrenamiento):** las 12 tareas actuales de `tasks.jsonl`.
2. **Conjunto B (evaluación):** 12 tareas nuevas, nunca usadas en síntesis,
   con contratos y casos ocultos propios (`heldout/tasks.jsonl`).
3. La evaluación se hace **solo** sobre B. A se usa solo para entrenar.
4. El nuevo modelo se entrena desde cero con datos sintetizados de A; el modelo
   viejo se conserva como referencia histórica, no como resultado del experimento.

---

## 3. Diseño experimental

| Elemento | Decisión |
|---|---|
| Muestra | 12 tareas de B, cada una con contrato visible (3–4 casos) y 2 ocultos |
| Brazos | `qwen3:8b` (generalista), `qwen2.5:0.5b` (base), `especialista` (LoRA) |
| Métrica primaria | Contrato visible superado (binaria, por tarea y repetición) |
| Métrica secundaria | Casos ocultos superados sobre la **misma** solución generada |
| Métrica terciaria | Latencia por tarea (mediana e IQR) |
| Repeticiones | 1 piloto de 3 tareas para estimar varianza; `n` derivado de esa sd (media pareada), mínimo 3 repeticiones |
| Decodificación | Misma temperatura (`LAI_TEMPERATURE=0.2`), mismo `--max-seconds`, mismo binario de lai (SHA registrado) |
| Juez | El contrato ejecutable; nunca juicio del agente |
| Estadística | Wilson 95 % por brazo; McNemar exacto pareado por (tarea, repetición) para especialista vs base y especialista vs 8B |
| Etiqueta | **PRELIMINAR** si n < 30; jamás se publica como concluyente |

**Presupuesto de equidad (Regla 18.2):** los tres brazos reciben el mismo
`--max-seconds`, la misma temperatura, el mismo prompt y el mismo arnés. El
especialista se sirve con `llama-server` local; el 8B y el base, con Ollama. Se
registra el binario y el endpoint de cada brazo.

---

## 4. Amenazas y controles

| Amenaza | Control |
|---|---|
| Fuga train/test | A y B disjuntos por construcción; B no se usa en `synthesize` |
| Memorización de contratos | Casos ocultos evaluados sobre la solución ya generada, no regenerando |
| Cuantización desigual | El especialista se evalúa en `Q4_K_M` (380 MB) y se declara; no se compara fp32 con Q4 sin decirlo |
| Diferencias de servidor | Mismo binario de lai; endpoints y versiones registrados en el JSON |
| Contaminación por carga | No se ejecuta entrenamiento ni síntesis durante una medición en curso; el runner aborta si `measure_variance.py` está vivo |
| Varianza alta | Piloto para derivar `n`; sin `n` derivado no se publica McNemar |

---

## 5. Secuencia de ejecución (tras liberar la GPU)

1. `lai specialist synthesize experiments/especializacion/tasks.jsonl \
   experiments/especializacion/data --model qwen3:8b --candidates 4 --decompose`
2. `lai specialist pipeline models/qwen2.5-0.5b-fp32.gguf \
   experiments/especializacion/data/train.jsonl \
   experiments/especializacion/especialista-20261208.gguf \
   experiments/especializacion/especialista-20261208-q4.gguf \
   --epochs 1 --rank 8 --specialist-for CodeEdit`
3. Servir el cuantizado con `llama-server` en un puerto local y evaluar los tres
   brazos con `evaluate.py --tasks heldout/tasks.jsonl --binary <sha congelado>`.

El runner `experiments/especializacion/run_after_measurement.sh` automatiza la
secuencia con guardas; no se ejecuta mientras haya una medición en curso.

---

## 6. Qué se publicará

- `heldout/resultados.md` y `heldout/resultados.json` con: n por brazo, tasa,
  IC 95 %, McNemar exacto, latencias, contexto (SHA del binario, commit, modelo,
  temperatura, endpoints).
- Un resultado negativo se publica con el mismo detalle que uno positivo.
- No se afirmará «especialización > tamaño» con n = 12; como máximo,
  «PRELIMINAR: compatible/no compatible con la hipótesis».

---

## 7. Referencias verificadas

- Zelikman et al., *STaR*, NeurIPS 2022, arXiv:2203.14465 — rejection sampling
  con verificación.
- Gunasekar et al., *Textbooks Are All You Need*, arXiv:2306.11644 — datos
  curados en modelos pequeños; evidencia externa, no reproducida por lai.
- Li et al., *Survey of Small Language Models for Agentic Systems*,
  arXiv:2510.03847.
- Pre-registro hermano: `DOCS/PREREGISTRO_JERARQUICO_2026-12-08.md`.

---

## 8. Enmienda antes de ejecutar (2026-12-08)

No se ha ejecutado ninguna corrida ni visto ningún resultado todavía. Se fija
antes de la primera medición:

- **Timeouts.** Un timeout es un límite de recursos, no un fallo de corrección.
  Se reporta aparte y se excluye de la tasa primaria y de McNemar; la tasa se
  calcula sobre corridas completadas. Si un brazo supera el 20 % de timeouts, el
  resultado se declara **INCONCLUSO por presupuesto insuficiente**, nunca a favor
  del otro brazo.
- **Binario congelado.** El SHA-256 del binario de lai se verifica antes de cada
  corrida; si cambia, la evaluación aborta (Regla 18.3). Una recompilación a
  mitad mezclaría versiones.
- **Casos ocultos.** Si la corrida agotó el tiempo, el caso oculto se marca como
  no aplicable (`null`), no como fallo.
