# Prerregistro — Regla 39 v16: edición de literales exactos (2027-01-02)

## 1. Contexto y pregunta

- La suite held-out v15 (`DOCS/PREREGISTRO_REGLA39_GENERALIZACION_2027-01-02.md`)
  dio **NO_CUMPLE** 3/4 pares / 7/8 pasos con `adapter-v15-stop`, tanto con el
  arnés original como tras el fix `FUZZY_EDIT_THRESHOLD = 0.97` (commit
  `71d8a08`, resultados `regla39-generalizacion-v15.json` y
  `regla39-generalizacion-v15-postfix.json`).
- Diagnóstico post-fix: el `edit` de `suma` ya no corrompe el archivo (4
  rechazos con pista exacta `print('2 + 2 = 4')`), pero el modelo repite el
  mismo `edit` inválido: `old_string: print('2 + 2')` y `new_string:
  print('3 + 3')`, ambos recortados frente a `print('2 + 2 = 4')` /
  `print('3 + 3 = 6')`. No llama a `read_file` ni copia la línea exacta.
- Pregunta preregistrada: ¿puede un adaptador **v16** entrenado con 96 muestras
  nuevas de `read_file → edit` con literales completos (`print('expr')`,
  incluyendo operadores y ` = resultado`) completar la suite v15 sin
  contaminarla con sus nombres, archivos `.py`, mensajes ni mensajes finales?

## 2. Datos v16 (antes de entrenar)

- Generador determinista:
  `experiments/especializacion/data/gen_flywheel_v16_literals.py`
- Salidas:
  - `experiments/especializacion/data/flywheel_v16_literals_train.jsonl`
    (solo nuevas): **96** muestras `literal_edit_read`,
    sha256 `DB4FF14BC3AADFF9A7FFD9C803B7E925FAF2D0755946B8B71F47003A05517A09`.
  - `experiments/especializacion/data/flywheel_v16_train.jsonl`
    (base v15 551 + nuevas 96 = **647**), sha256
    `8F343077950EB2B192BB2219AA728BFB8563F45FADD2E1D59963733D9C87E062`.
- Fórmula de cada muestra (6 mensajes, 96/96):
  `user` (tarea de edición) → `assistant` `read_file` → `tool` (línea exacta
  con número de línea) → `assistant` `edit` (`old_string` y `new_string` son
  la línea completa `print('...')`) → `tool` (`Edited … 1 reemplazo(s)`) →
  `assistant` (final). No se entrenan llamadas inválidas: eso reforzaría el
  defecto.
- Cobertura: 12 nombres nuevos (`resta`, `producto`, `cociente`, `potencia`,
  `area`, `perimetro`, `volumen`, `promedio`, `importe`, `descuento`,
  `propina`, `interes`) × 8 pares de expresiones aritméticas (p. ej.
  `4 + 4 = 8` → `4 + 5 = 9`), con 4 redacciones de tarea y 4 de final.
- **Auditoría mecánica de no contaminación** (incluida en el generador, contra
  `regla39_suite_generalizacion.json`, sha256 `313bfd9d…`):
  - nuevas v16: sin nombres held-out (`suma`, `despedida`, `mi_saludo`,
    `balance`), sin `*.py` held-out y sin mensajes held-out;
  - base v15 y combinado v16: sin archivos `*.py` ni mensajes held-out.
  - Matiz honesto: la base v15 contiene la palabra genérica «suma» en prompts
    legacy («la suma de los elementos»); no contiene `suma.py`, las tareas ni
    los mensajes de la suite. Las nuevas v16 tampoco la contienen.

## 3. Entrenamiento preregistrado

- Modelo base: `models/qwen2.5-coder-0.5b-instruct`; resume de
  `experiments/especializacion/adapter-v15-stop` (sha256 `1d693a34…`).
- Comando:

```bash
venv\Scripts\python.exe experiments/especializacion/train_lora.py \
  --model models/qwen2.5-coder-0.5b-instruct \
  --train experiments/especializacion/data/flywheel_v16_train.jsonl \
  --val experiments/especializacion/data/flywheel_v10_val.jsonl \
  --out experiments/especializacion/adapter-v16-literals \
  --resume-adapter experiments/especializacion/adapter-v15-stop \
  --epochs 1 --lr 1e-4 --warmup-steps 10
```

- Se conservan los mismos hiperparámetros que v15 (1 época, lr 1e-4, warmup 10,
  seed por defecto) para aislar la variable «datos de literales exactos»
  (Regla 11: una variable a la vez). Se publican steps, train/eval loss, runtime
  y hashes reales en `DOCS/CAMBIOS_…` y `results/README.md`.

## 4. Evaluación preregistrada

- **Benchmark primario (fijado):** misma suite v15
  (`experiments/especializacion/regla39_suite_generalizacion.json`,
  sha256 `313bfd9d…`), binario corregido (umbral 0.97) y adaptador v16:

```bash
venv\Scripts\python.exe scripts/check_regla39_suite.py \
  --adapter experiments/especializacion/adapter-v16-literals \
  --max-iterations 4 \
  --result-out experiments/especializacion/results/regla39-generalizacion-v16.json
```

- **Regresión sin olvido:** E2E canónico y variante con
  `scripts/check_regla39_hola.py` (o equivalentes) deben seguir **CUMPLE**.
- **Métrica:** pares y pasos exactos + Wilson 95 %; `n<30` PRELIMINAR
  (Reglas 12/24/35). Sin cambio del tablero por sí solo (Regla 21).
- **Predicción:** el `suma` edit se completa (4/4 pares, 8/8 pasos) sin
  corrupción; el resto se mantiene CUMPLE.
- **Falsación:** cualquier fallo refuta «v16 recupera la edición de literales
  exactos en la suite fijada»; se publica el resultado real sin exclusiones y se
  diagnostica el eslabón (lectura, `old_string`, `new_string` o iteraciones).
- **Límite de validez:** la suite v15 ya se observó para motivar v16, por lo
  que este resultado es una **regresión en benchmark fijado**, no una medición
  fresca de generalización; una afirmación de generalización nueva exigiría una
  suite v16b preregistrada con nombres/mensajes ausentes de v11/v15/v16
  (pendiente, no se ejecuta aquí).

## 5. Reglas aplicadas

Reglas 0, 4, 11, 12, 14–18, 21, 22, 24, 26, 27, 34, 35, 38 y 39. Solo datos y
evaluación locales; sin cloud/API keys; resultados negativos se publican; el
prerregistro §1–4 no se edita tras ejecutar (los resultados se añaden como
sección posterior, como en `PREREGISTRO_REGLA39_GENERALIZACION_2027-01-02.md`).
