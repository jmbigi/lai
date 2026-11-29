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

## 8. Resultado **provisional** (corrida mixta, no limpia)

> ⚠ **Corrección de honestidad (Regla 6).** Al auditar los metadatos se comprobó
> que la corrida `qwen3-8b-n62-fixes` **no** es una re-ejecución limpia: reutiliza
> parches válidos de corridas anteriores y solo regeneró **4** de las 27
> instancias vacías con el binario final. Los otros parches nuevos venían de
> binarios intermedios. Por tanto la tabla siguiente **no es una comparación de
> una variable**; es un estado acumulado. La medición válida es la corrida
> limpia `qwen3-8b-n62-clean` (en curso al escribir esto).

| Métrica | Antes (`-n62-ctx16384`) | Después (`-n62-fixes`) |
|---|---:|---:|
| Parches vacíos | **27 (43.5 %)** | **19 (30.6 %)** |
| Parches producidos | 35 | **43** |
| Resueltas | 8 | **8** |
| Tasa extremo a extremo | 12.9 % [6.7 – 23.4] | 12.9 % [6.7 – 23.4] |
| Tasa sobre evaluables | 22.9 % | 18.6 % |
| Diferencia (compare.py) | — | **+0.0 pp, p = 1.000** |

**Lectura (provisional):** se observaron 8 parches que antes eran vacíos y
**ninguno resolvió**. Eso apunta a que una parte del «parche vacío» era fallo del
harness y el resto es capacidad del modelo. Pero al ser una corrida mixta, la
cifra exacta de cuántos vacíos elimina el harness queda pendiente de la corrida
limpia.

Si los 19 vacíos restantes se resolvieran a la misma tasa que los evaluables
(8/43 = 18.6 %), el techo esperado sería ≈ 11.5/62 ≈ 18.5 %. Eso es una
**estimación aritmética, no una medición**.

## 9. Verificación

| Comprobación | Resultado |
|---|---|
| `cargo test` | ✅ 261 tests |
| `cargo fmt` / `clippy -D warnings` | ✅ |
| `pytest swebench` | ✅ 187 tests |
| `ruff check .` / `check_docs.py` | ✅ |
| Dedup canónico activo en logs | ✅ `repeated call #4, #5, #6` |
| Evaluación de las 62 con los arreglos | ✅ 8/62, 0 errores de infra |
| `compare.py` antes/después | ✅ +0.0 pp, p=1.000 |

## 10. Lo que NO se ha probado (Regla 6)

- **Segundo modelo.** Sigue sin haber un segundo GGUF medido; la tabla de
  modelos tiene una fila.
- **Efecto de la pista de región.** Se implementó y se probó con tests, pero en
  los logs revisados la similitud era < 55 % y no se mostró; no hay medición de
  cuántas instancias se desbloquean por ella.
- **Corrida limpia con el binario final.** Lanzada como `qwen3-8b-n62-clean`
  sobre las 62 instancias con `--force`; sus resultados se registrarán aparte
  (Regla 13). La corrida `-n62-fixes` queda documentada como **mixta** y no debe
  citarse como comparación de una variable.
