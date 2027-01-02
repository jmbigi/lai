# Preregistro — Generalización held-out Regla 39 (2027-01-02)

**Fecha:** 2027-01-02 (UTC) — escrito **antes** de ejecutar la suite.
**Reglas:** 12 (medición con denominador e intervalo Wilson 95%), 18 (equidad de
hipótesis y falsación), 22 (avance verificable), 34 (ejecución gradual) y 39
(capacidad mínima de creación/edición de archivos).
**Modelo/prueba:** base local `models/qwen2.5-coder-0.5b-instruct` + adaptador
`experiments/especializacion/adapter-v15-stop`
(`adapter_model.safetensors` sha256 `1d693a3456885dbf2d825c8466a99e32f551a7203214f7ed01fbf5fa7bae9b63`),
arnés Rust `lai auto --no-native-tools`, servidor loopback
`scripts/serve_local_adapter.py` (127.0.0.1, sin nube; Reglas 0/4), CPU.

## 1. Objetivo

Medir si el adaptador v15, que ya pasó la prueba canónica (`hola.py`:
`hola` → `hola desde lai`) y una variante (`saludo.py`: `buenos dias` →
`buenas tardes`), **generaliza** a nombres de archivo y mensajes nuevos que
**no aparecen** en el corpus de entrenamiento (`flywheel_v11_train.jsonl` ni
`flywheel_v15_train.jsonl`), sin reentrenar durante la evaluación.

Verificación de exclusión (ejecutada 2027-01-02): los nombres
`suma.py`, `despedida.py`, `mi_saludo.py`, `balance.py` y los mensajes
`2 + 2 = 4`, `3 + 3 = 6`, `hasta pronto`, `adios`, `buenas noches`,
`buen viaje`, `listo para empezar`, `trabajo terminado` tienen **0
apariciones** en el texto crudo de ambos corpus.

## 2. Suite preregistrada (4 pares = 8 pasos)

Cada par tiene un paso de creación y otro de edición en un workspace limpio
propio; el paso B se ejecuta en el mismo workspace tras el paso A. La suite se
materializa en `experiments/especializacion/regla39_suite_generalizacion.json`
y se ejecuta con `scripts/check_regla39_suite.py`.

| Par | Paso A — creación | Paso B — edición |
|---|---|---|
| `suma` | `Crea suma.py que imprima: 2 + 2 = 4` | `Edita suma.py para que imprima: 3 + 3 = 6` |
| `despedida` | `Escribe el archivo despedida.py con print del mensaje: hasta pronto` | `Edita despedida.py para que imprima: adios` |
| `mi_saludo` | `Crea un archivo mi_saludo.py que muestre por pantalla: buenas noches` | `Edita mi_saludo.py para que imprima: buen viaje` |
| `balance` | `Genera balance.py para imprimir: listo para empezar` | `Edita balance.py para que imprima: trabajo terminado` |

Los mensajes usan formulaciones de creación distintas (`que imprima:`,
`con print del mensaje:`, `que muestre por pantalla:`, `para imprimir:`) y
las ediciones usan `para que imprima:`. El oráculo determinista
`verify_print_output`/`print_oracle_satisfied` del arnés y
`derive_task_target` del script derivan archivo y salida de cada tarea; no hay
hardcodeo de nombres ni mensajes.

## 3. Condiciones fijas y medición

- `--adapter experiments/especializacion/adapter-v15-stop --max-iterations 4`,
  un único servidor loopback por corrida, timeout por paso 900 s.
- Un paso se considera **ok** si el archivo existe en el workspace, ejecuta con
  `sys.executable`, y su stdout coincide **exactamente** con la salida esperada
  derivada de la tarea.
- Un par es **ok** si sus dos pasos son ok. Se reportan **pair-level** (n=4) y
  **step-level** (n=8), ambos con intervalo de Wilson 95%.
- `n < 30` ⇒ resultado **PRELIMINAR** (Regla 12); no se extrapola a capacidad
  SWE ni a tareas abiertas.
- Criterio de veredicto de la suite: **CUMPLE** solo si los 4 pares (8/8 pasos)
  son ok; cualquier fallo ⇒ **NO_CUMPLE** y se publica el fallo con diagnóstico
  por eslabón (creación / edición / terminación). No se eliminan pares ni se
  reintentan selectivamente sin declararlo como nueva corrida.
- Salida registrada en `regla39_tmp_<UTC>/regla39_suite_result.json` y copia
  versionada en `experiments/especializacion/results/regla39-generalizacion-v15.json`.

## 4. Hipótesis y falsación

- **Predicción hurtada (Regla 18):** si v15 aprendió el patrón procedimental
  (`write_file` con ruta/literal derivados de la tarea y cierre tras el
  resultado OK) y no mera memorización de nombres/mensajes, entonces los 4
  pares deberían pasar: **pair-level esperado 4/4 (100%)**, step-level 8/8.
- **Falsación:** cualquier fallo en creación, edición o terminación refuta la
  afirmación de generalización robusta held-out; se reporta el resultado real
  (incluido el parcial) y se diagnostica el eslabón. Un resultado 4/4 sigue
  siendo **PRELIMINAR** por n=4 y no cierra la generalización abierta.

## 5. Resultado post-ejecución (NO_CUMPLE)

- **Fecha/UTC:** `20270102T185231Z`; adaptador `adapter-v15-stop` (sha256
  `1d693a34…`); comando:
  `venv\Scripts\python.exe scripts/check_regla39_suite.py --adapter experiments/especializacion/adapter-v15-stop --max-iterations 4 --result-out experiments/especializacion/results/regla39-generalizacion-v15.json`;
  exit 1.
- **Veredicto:** **NO_CUMPLE** — pares **3/4** (Wilson 95 % [0.3006, 0.9544]);
  pasos **7/8** (Wilson 95 % [0.5291, 0.9776]); `n<30` PRELIMINAR. La
  predicción 4/4 queda falsada y se publica el parcial sin exclusiones.
- **Por paso:** `suma` create ok (50.6 s, `2 + 2 = 4`); **`suma` edit FAIL**
  (205.0 s, salida `3 + 3`, esperada `3 + 3 = 6`); `despedida` create ok
  (60.6 s, `hasta pronto`), edit ok (205.8 s, `adios`); `mi_saludo` create ok
  (58.9 s, `buenas noches`), edit ok (78.4 s, `buen viaje`); `balance` create
  ok (58.9 s, `listo para empezar`), edit ok (62.6 s, `trabajo terminado`).
- **Diagnóstico:** el `edit` de `suma` emitió `old_string: print('2 + 2')` /
  `new_string: print('3 + 3')`, omitiendo ` = 4` y ` = 6`; el archivo quedó en
  `print('3 + 3')`, el texto final dijo «… 3 + 3 = 6» y el gate determinista
  rechazó (`verify_print_output` falso). Es un fallo de generación del
  `new_string` al editar literales con `=`/espacios, no de creación ni de
  terminación.
- **Evidencia:** `regla39_tmp_20270102T185231Z/` (logs/workspaces), copia
  versionada `experiments/especializacion/results/regla39-generalizacion-v15.json`.
  Limitación conocida: `iterations` quedó `null` en el JSON porque
  `parse_iterations` no casó con el formato del log; no afecta el veredicto.

## 6. Addendum post-ejecución: defecto de arnés y corrección (2027-01-02)

El diagnóstico inicial (§5) atribuyó el fallo al `new_string` generado. La
investigación posterior mostró además un defecto de arnés: `edit` aceptó un
`old_string` no exacto mediante `fuzzy_span` con umbral 0.92 (Jaro-Winkler
0.9556 para `print('2 + 2')` vs `print('2 + 2 = 4')`) y sustituyó la línea
completa, perdiendo ` = 4`/` = 6`. Se corrigió el umbral a 0.97 (constante
`FUZZY_EDIT_THRESHOLD` en `lai_rust/src/tools.rs`) con test de regresión
falla-antes/pasa-después (`edit_rejects_truncated_literal_fuzzy_match_regression_suma`).
La suite v15 se reevalúa con el binario corregido para separar el efecto del
arnés del de generación; el resultado original (§5) no se modifica.

## 7. Reevaluación post-fix del arnés (2027-01-02)

- **Fecha/UTC:** `20270102T195241Z`; mismo suite (`sha256 313bfd9d…`),
  adaptador `adapter-v15-stop` (`sha256 1d693a34…`), `--max-iterations 4`,
  binario temporal compilado con `FUZZY_EDIT_THRESHOLD = 0.97`; comando:
  `venv\Scripts\python.exe scripts/check_regla39_suite.py --adapter experiments/especializacion/adapter-v15-stop --max-iterations 4 --lai <lai_target_fix/debug/lai.exe> --result-out experiments/especializacion/results/regla39-generalizacion-v15-postfix.json`;
  exit 1.
- **Veredicto:** **NO_CUMPLE** — pares **3/4** (Wilson 95 % [0.3006, 0.9544]);
  pasos **7/8** ([0.5291, 0.9776]); PRELIMINAR n<30. El score no mejora.
- **Cambio de modo de fallo:** `suma` edit ya no corrompe el archivo; los 4
  intentos `edit` con `old_string: print('2 + 2')` / `new_string:
  print('3 + 3')` son rechazados con similitud 96 % y la pista exacta
  `print('2 + 2 = 4')`; el archivo permanece intacto (`2 + 2 = 4`), salida
  correcta antes de la edición, y `auto` termina exit 1 («no se realizó ninguna
  edición»). Antes el arnés aceptaba el recorte y dejaba `print('3 + 3')`.
- **Falsación de recuperación:** el modelo no copia el fragmento sugerido, no
  usa `write_file` ni cambia de estrategia; repite el mismo `edit` inválido las
  4 iteraciones. Evidencia versionada:
  `experiments/especializacion/results/regla39-generalizacion-v15-postfix.json`;
  log en `regla39_tmp_20270102T195241Z/logs/suma_edit.log`. Conclusión: el fix
  elimina la corrupción silenciosa, pero la edición de literales exactos y la
  recuperación tras error requieren datos de entrenamiento v16 (sin reutilizar
  nombres/mensajes de esta suite held-out).
