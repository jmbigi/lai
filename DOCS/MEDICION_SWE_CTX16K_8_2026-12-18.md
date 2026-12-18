# Medición: SWE con contexto real 16k en el servidor (2026-12-18)

**Pre-registro:** `DOCS/PREREGISTRO_SWE_CTX16K_8_2026-12-18.md`.
**Reglas:** 12, 13, 14, 18, 21, 22, 24, 26. **REQ-061. Categoría 14.**
**Registro:** `retry8-ctx16k-20261218`. **Etiqueta:** PRELIMINAR (n=8).

---

## 1. Intervención

Se reinició Ollama con `OLLAMA_CONTEXT_LENGTH=16384` (PID concreto, sin tocar
otros procesos) y se **verificó la ventana efectiva** antes y durante la
corrida:

```
/api/ps → [('qwen2.5-coder:7b', 16384)]
```

Nada más cambió: mismo modelo, mismo binario, mismas 8 instancias, misma
configuración.

## 2. Resultado

| Corrida | Contexto efectivo | Parches | Evaluables | Resueltas | Placeholders |
|---|---|---:|---:|---:|---:|
| `retry8-localizacion` | 8192 | 0/8 | 0 | 0/8 | — |
| `retry8-readbefore` | 8192 | 0/8 | 0 | 0/8 | — |
| `retry8-numctx` | **4096** | 0/8 | 0 | 0/8 | 5/8 |
| **`retry8-ctx16k`** | **16384** | **1/8** | **1** | **0/8** | **0/8** |

- Primer **parche no vacío en 5 corridas**: `sphinx-doc__sphinx-8595`,
  982 bytes, `evaluated`, **no resuelta**.
- Wilson de resolución: 0/8 = **[0 – 32,4] %** (cota superior ≈3/n).
- Infraestructura: 0 errores.

## 3. Contraste con las hipótesis

| Hipótesis | Veredicto |
|---|---|
| H-C1: ≥1 de 8 produce parche | **Se cumple** (1/8, el primero) |
| H-C2: bajan los placeholders | **Se cumple**: 5/8 → **0/8** |
| H-C3: sin timeouts ni infra | Se cumple (0 infra) |

## 4. Qué falla ahora (leído en el log)

El modelo ya **lee, localiza y edita**, pero el parche es sintácticamente
inválido:

```
→ edit sphinx/ext/autodoc/__init__.py  ✗ el texto no aparece
→ edit (old_string:"for obj in members:")  ✗ IndentationError
→ replace_lines(704, new_content: "for obj in members:\n if not obj.__all__:…")
→ replace_lines(708…), (709…)  ✗ IndentationError en cada intento
```

El parche final **duplica bucles `for objname, obj in members:` anidados** y
rompe la indentación. Es un fallo de **corrección semántica y de reparación
iterativa**, no de contexto, ruta o herramienta.

## 5. Lectura honesta

1. La cadena de diagnóstico de esta sesión queda cerrada con evidencia:

   | Etapa | Estado medido |
   |---|---|
   | tool calling (parser CLI) | resuelto (`6427b3a`) |
   | ruta inventada | resuelto (localización determinista) |
   | editar sin leer | resuelto (`LAI_ENFORCE_READ_BEFORE_EDIT`) |
   | contexto truncado | **resuelto** (16k efectivos, placeholders 0/8) |
   | **corrección del parche** | **abierto** (IndentationError, código duplicado) |

2. Cada arreglo movió el fallo una etapa y **ninguno subió la resolución**: 0/8
   en las cinco corridas. Es consistente con la escalera de modelos: el 7b
   resuelve 31/32 en tareas sintéticas de un archivo, pero en repos reales el
   parche correcto exige más capacidad.
3. El siguiente cuello ya no es de arnés. Las opciones medidas disponibles:
   **campaña con `qwen3:1.7b`** (28/32 sintético) o un modelo local mayor
   registrado como escalada (Regla 26).

## 6. Decisión

- **Nota 14 permanece en 45.** Se publica el avance de mecanismo (1/8 parches,
  0 placeholders) sin reclamar capacidad.
- Se conserva el arreglo de `num_ctx` y la verificación de ventana efectiva.
- El servidor Ollama queda con `OLLAMA_CONTEXT_LENGTH=16384` (mejor régimen para
  SWE); se documenta para que sea reproducible.

## 7. Límites

- n=8 PRELIMINAR; muestra por disponibilidad; un modelo y un binario.
- Comparación entre corridas; el parche no resuelto no se reintenta con otra
  semilla (no se persigue ruido).
- El contador de placeholders es un indicador textual, no semántico.

## 8. Reproducir

```bash
# Servidor con contexto real (verificar después en /api/ps)
OLLAMA_CONTEXT_LENGTH=16384 ollama serve

./swebench/build_lai_for_swebench.sh
python3 swebench/run_eval.py --instance django__django-12209 \
  --instance pytest-dev__pytest-5809 --instance scikit-learn__scikit-learn-14141 \
  --instance astropy__astropy-12907 --instance astropy__astropy-13033 \
  --instance astropy__astropy-13236 --instance sphinx-doc__sphinx-8595 \
  --instance sympy__sympy-20916 --model qwen2.5-coder:7b \
  --max-iterations 10 --timeout 1800 --context-window 16384 --keep-going --force
python3 swebench/evaluate.py --predictions swebench/data/predictions/qwen2.5-coder_7b.jsonl \
  --run-id retry8-ctx16k-20261218 --timeout 1800 --keep-going --force
```

---

Assisted-by: DeepSeek V4.1 Flash (refuseless) — agente; revisión humana
pendiente. Inferencia y evaluación 100 % locales.
