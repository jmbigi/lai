# Pre-registro: comparación de tamaños 0,5B vs 1,5B vs 3B (2026-12-20)

**Estado:** congelado **antes** de entrenar o evaluar los modelos de 1,5B y 3B.
**Reglas:** 12, 15, 16, 17, 18, 19, 22, 24, 25, 26, 27, 28. **REQ-013/REQ-060.**
**Categoría:** 13 (Especialización con modelos pequeños).

---

## 1. Pregunta

¿El efecto de especialización de v10 (LoRA r16 + flywheel de 8 estilos generado
por profesor local) **se mantiene, crece o desaparece** al aumentar el tamaño del
alumno de 0,5B a 1,5B y 3B, con los mismos datos y el mismo protocolo?

No se pregunta «qué modelo es mejor»; se pregunta si la **palanca de
especialización** sigue aportando cuando el modelo base ya es más capaz.

## 2. Hipótesis pre-registrada (direccional)

**H1 (rendimientos decrecientes, no desaparición):** el modelo adaptado superará
a su propia base en L2 en los tres tamaños, pero la mejora absoluta (Δ en pp)
será **menor o igual** en 3B que en 0,5B, porque la base más grande ya resuelve
más tareas y queda menos margen (efecto techo del banco, no del modelo).

**Falsación de H1:** si en 1,5B o 3B el adaptado **no supera** a su base
(Δ ≤ 0 y sin significación), la especialización se declara **no transferible
hacia arriba** con este protocolo y la nota 13 se queda en 60, limitando la
afirmación a ≤ 0,5B.

## 3. Diseño (una variable: tamaño del alumno)

| Elemento | 0,5B (ya medido) | 1,5B (nuevo) | 3B (nuevo) |
|---|---|---|---|
| Modelo base | `Qwen2.5-0.5B-Instruct` | `Qwen2.5-1.5B-Instruct` | `Qwen2.5-3B-Instruct` |
| Licencia | Apache-2.0 | **Apache-2.0** | **qwen-research** (solo medición) |
| Revisión HF | — | `989aa798…` | `aa8e7253…` |
| Datos | `v10_combined.jsonl` (996) | **idénticos** | **idénticos** |
| LoRA | r16, α32, lr 5e-5, 4 épocas, early stop | **idéntico** | **idéntico** |
| Seed | 42 | 42 | 42 |
| Evaluación | `canary_L2` (96) | **idéntico** | **idéntico** |
| Arnés | `agentic_ab.py`, 2 pares | **idéntico** | **idéntico** |

- La **única** variable es el tamaño del alumno. Mismo dataset, mismos
  hiperparámetros, mismo test, mismo arnés.
- Cada tamaño se compara **contra su propia base** (no contra otro tamaño), y
  todos los brazos de un tamaño usan el mismo servidor (`llama-server`,
  `--ctx-size 8192 --jinja`, misma cuantización q4_k_m, `-ngl 99` si cabe).
- El 3B se usa **solo para medir**: su licencia `qwen-research` no permite
  distribuirlo; no se commitean pesos ni adaptador, solo métricas y SHA-256.

## 4. Resultado primario y secundarios

- **Primario:** Δ_s = éxito(adaptado) − éxito(base) en L2, por tamaño, con
  **McNemar exacto pareado** (mismas 96 tareas), Wilson 95 % por brazo y
  **bootstrap agrupado por familia** (32 conglomerados) para el IC95 de Δ.
- **Secundario:** tasa base por tamaño (¿el banco discrimina?), tasa adaptada por
  tamaño, mutaciones válidas, falsos positivos, latencia.
- **Potencia:** con n=96 pares y discordancia esperada q≈10 %, el MDE a 80 % es
  **≈9,4 pp** (`scripts/paired_power.py`). Un Δ menor no será distinguible de 0
  con este n y se declarará **no concluyente**, no «nulo».

## 5. Regla de decisión (congelada)

Para cada tamaño nuevo se calcula Δ, p y IC95 bootstrap por familia:

1. **«Se mantiene»**: Δ > 0 y p < 0,05 en **1,5B y 3B** → la palanca escala; se
   publica la curva y la nota 13 puede subir **solo** si además Δ_3B ≥ +5 pp.
2. **«Rendimientos decrecientes»**: Δ > 0 con p < 0,05 en al menos uno, y el IC95
   de Δ_3B queda por debajo del IC95 de Δ_0,5B (sin solaparse) → se declara
   disminución, no techo; la nota **no sube**.
3. **«Techo del banco»**: base_3B ≥ 80 % → el test no discrimina en 3B; no se
   concluye nada sobre la técnica y se exige un banco más difícil.
4. **«No se mantiene»**: Δ ≤ 0 en 1,5B o 3B → la técnica es específica de
   modelos pequeños; nota 13 se queda en 60 y la afirmación se limita a ≤ 0,5B.
5. **«No concluyente»**: p ≥ 0,05 y IC95 incluye 0 y +10 pp → falta potencia;
   se publica tal cual y **no** se usa para subir ni bajar la nota.

Cualquier desviación (p. ej. 3B no cabe en 8 GB y se usa QLoRA 4-bit, o no se
puede entrenar) se documenta como **desviación del protocolo** con su efecto
sobre la comparabilidad; no se silencia.

## 6. Qué NO se afirmará

- No se declara «techo de capacidad» de los modelos pequeños por un banco
  sintético de operaciones simples.
- No se generaliza a SWE (categoría 14 sigue aparte).
- No se compara con modelos de otras familias ni con APIs cloud (Regla 0).
- No se usa el 3B como dependencia del producto (licencia research).

## 7. Fuentes externas (Reglas 17 y 25)

- Qwen2.5 Technical Report, Alibaba (Asia), arXiv:2412.15115 — arquitectura y
  datos de la familia Qwen2.5 usada en los tres tamaños.
- Kaplan et al., *Scaling Laws for Neural Language Models*, arXiv:2001.08361 —
  relación empírica capacidad↔tamaño.
- Hoffmann et al., *Training Compute-Optimal Large Language Models*,
  arXiv:2203.15556 — rendimientos decrecientes con el tamaño.
- Biderman et al., *LoRA Learns Less and Forgets Less*, arXiv:2405.09673
  (TMLR 2024) — el ajuste LoRA no reproduce el *full fine-tuning* y su efecto
  depende del régimen; justifica medir, no asumir.

**Limitación declarada (Regla 25):** no se encontró literatura primaria
específica y verificable sobre «ganancia de LoRA vs tamaño» procedente de
África o Latinoamérica; se declara en vez de inventar citas. La evidencia local
manda sobre las cifras externas (Reglas 11 y 24).

---

Assisted-by: DeepSeek V4.1 Flash (refuseless) — agente; revisión humana pendiente.

## 8. Desviaciones registradas durante la ejecución (2026-12-20)

1. **Backend de inferencia.** El `llama-server` local no tiene CUDA y
   recompilarlo falla con CUDA 12.9/glibc. Para usar la GPU, 1,5B y 3B se
   sirven con Ollama (GGUF q4_k_m + LoRA). Cada tamaño se compara contra su
   propia base en el mismo backend; la fila 0,5B histórica usó `llama-server`.
2. **3B no cabe en fp16.** El entrenamiento fp16 del 3B agotó memoria a los
   125 pasos (OOM, 8 GB). Se usa **QLoRA 4-bit NF4** (`--load-in-4bit`) para el
   3B. Esto introduce una diferencia de método (cuantización del base) frente a
   0,5B/1,5B, que se declara y se tiene en cuenta al interpretar la curva.
3. **Brazos en pasadas separadas.** Por los swaps de Ollama en 8 GB, cada brazo
   se ejecuta completo con `--only-arm` y se empareja con
   `scripts/merge_ab_arms.py`; el McNemar sigue siendo pareado por tarea.
