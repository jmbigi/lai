# Cambios 2026-11-29 — Arreglos del harness tras analizar los 27 parches vacíos

Registro según **Regla 10**. Continúa `DOCS/CAMBIOS_2026-11-29_REGISTRO.md`.

## 0. Punto de partida

Del análisis de los 27 parches vacíos de la corrida `qwen3-8b-n62-ctx16384`:

| Causa observada | Ocurrencias |
|---|---:|
| `edit` con `old_string` **idéntico** a `new_string` | 75 |
| `edit` cuyo texto no aparece en el archivo | ~60 |
| Rutas tipo `testbed/...` que no existen | 9 |
| Condensaciones de contexto por instancia | hasta 16 |
| Sesiones que solo leen y nunca editan | 9 |

## 1. `edit` con `old_string == new_string`

**ANTES:** mensaje genérico «son idénticos, reescribe». El modelo repetía la
llamada: en `astropy-14096` **5 veces seguidas**.

**DESPUÉS:** se distingue el caso. Si el texto **ya está en el archivo**, el
mensaje dice que el cambio está aplicado, que no repita la llamada y que
verifique con tests. Si no está, se mantiene el mensaje de reescritura.

## 2. Detección de repeticiones canónica

**ANTES:** la firma de una llamada era `nombre + JSON serializado`. El mismo
`edit` con las claves en otro orden contaba como llamada distinta, así que la
detección de bucles no se activaba.

**DESPUÉS:** `canonical_json()` ordena las claves (recursivamente) antes de
comparar. Verificado en el log: ahora imprime `repeated call #4, #5, #6`.

## 3. Pista de la región más parecida cuando `edit` falla

**ANTES:** «el texto no aparece». El modelo no sabía cómo era el texto real y
reintentaba a ciegas.

**DESPUÉS:** se calcula la ventana del archivo más parecida (Jaro-Winkler) y se
incluye **con sus números de línea y la similitud**. Si no hay nada parecido
(< 55 %), no se inventa pista.

## 4. Condensación que conserva extracto

**ANTES:** al elidir una salida antigua se sustituía por una línea
(«salida elidida: N caracteres»). El modelo, sin contenido, volvía a leer el
mismo archivo.

**DESPUÉS:** se conservan 1 200 caracteres (cabeza y cola) con una nota que
indica cuánto se omitió y cómo pedir el resto.

## 5. Rutas `testbed/...`

**ANTES:** el modelo escribía `testbed/foo.py` (sin `/`), la ruta no existía
desde el CWD y la herramienta fallaba.

**DESPUÉS:** `resolve_input_path()` prueba también `/<ruta>` cuando la relativa
no existe, y lo dice en la respuesta.

## 6. Doble escalada y nudges

**ANTES:** una sola escalada al 50 % del presupuesto y 2 nudges.

**DESPUÉS:** además, un aviso **FINAL** al 75 % («una sesión que solo lee es una
sesión fallida: haz UNA edición ya»), y 3 nudges con el número de turnos
restantes.

## 7. `run_eval.py --force` ya no borra trabajo en silencio

**ANTES:** relanzar con `--force` y obtener un parche vacío **sobrescribía** el
parche anterior sin avisar. Ocurrió de verdad al relanzar 27 instancias: el
archivo de predicciones quedó con 0 parches.

**DESPUÉS:** copia de seguridad automática en `data/archive/` antes de
reescribir, y aviso explícito cuando una corrida pierde un parche que antes
existía.

## 8. Resultado de la corrida limpia (`qwen3-8b-n62-clean`)

Corrida completa de las 62 instancias con el binario final, sin reutilizar
parches:

| Métrica | Antes (`-ctx16384`) | Después (`-clean`) |
|---|---:|---:|
| Parches vacíos | **27 (43.5 %)** | **17 (27.4 %)** |
| Parches producidos | 35 | **45** |
| Resueltas | 8 | **7** |
| Tasa e2e | 12.9 % [6.7 – 23.4] | **11.3 % [5.6 – 21.5]** |
| Tasa sobre evaluables | 22.9 % | **15.6 %** |
| `compare.py` | — | **−1.6 pp, p = 0.688** |

**Los arreglos no mejoraron la resolución.** Produjeron un 29 % más de parches y
una resolución estadísticamente indistinguible (de hecho, una menos). Es un
resultado negativo y se publica como tal (Regla 6).

**Motivos de los 17 vacíos restantes** (clasificación automática):

| Motivo | Casos |
|---|---:|
| `tool_edit_not_found` | 6 |
| `tool_repeat_identical` | 5 |
| `tool_already_applied` | 4 |
| `truncated_output` | 1 |
| `finished_without_edit` | 1 |

Solo 1 de 17 es «terminó sin editar». Los otros 16 son el modelo formulando mal
el `edit`. Eso es capacidad, no herramienta.

**Consecuencia para el proyecto:** seguir puliendo el harness ya no mueve la
aguja. Las vías que quedan son (a) un modelo mayor, (b) un formato de edición
que el 8B maneje mejor (p. ej. `apply_patch` con diff completo en lugar de
`old_string` exacto), o (c) más intentos por instancia (pass@k declarado).

## 9. Verificación

| Comprobación | Resultado |
|---|---|
| `cargo test` | ✅ 263 tests |
| `cargo fmt` / `clippy -D warnings` | ✅ |
| `pytest swebench` | ✅ 203 tests |
| `ruff check .` / `check_docs.py` | ✅ |
| Dedup canónico activo en logs | ✅ `repeated call #4, #5, #6` |
| Corrida limpia de las 62 | ✅ 45 parches, 17 vacíos, 0 errores de infra |
| `compare.py` antes/después | ✅ −1.6 pp, p = 0.688 (no significativa) |
| Clasificación automática de vacíos | ✅ 17/17 clasificados |

## 10. Lo que NO se ha probado (Regla 6)

- **Segundo modelo.** Sigue sin haber un segundo GGUF medido; la tabla de
  modelos tiene una fila.
- **Efecto de la pista de región.** Se implementó y se probó con tests, pero en
  los logs revisados la similitud era < 55 % y no se mostró; no hay medición de
  cuántas instancias se desbloquean por ella.
- **Formato de edición alternativo.** No se probó `apply_patch` con diff
  completo como formato principal; los logs sugieren que el 8B falla más al
  copiar `old_string` exacto que al generar un diff.
- **pass@k.** Todas las cifras siguen siendo pass@1.
