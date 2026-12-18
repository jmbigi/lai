# Medición: read-before-edit en SWE, 8 instancias (2026-12-18)

**Pre-registro:** `DOCS/PREREGISTRO_SWE_READBEFORE_8_2026-12-18.md`.
**Reglas:** 12, 13, 18, 21, 22, 24, 26. **REQ-061. Categoría 14.**
**Registro:** `retry8-readbefore-20261218`. **Etiqueta:** PRELIMINAR (n=8).

---

## 1. Intervención

Una sola variable respecto al reintento anterior:
`LAI_ENFORCE_READ_BEFORE_EDIT=1`. La guarda rechaza `edit` sobre un archivo no
leído en la sesión (y sobre contenido obsoleto por hash).

## 2. Resultado

| Corrida | Parches | Resueltas | Infra |
|---|---:|---:|---:|
| `piloto-20261214-postfix` | 0/8 | 0/8 | 0 |
| `retry8-localizacion-20261218` | 0/8 | 0/8 | 0 |
| `retry8-readbefore-20261218` | **0/8** | **0/8** | 0 |

Wilson 0/8 = **[0 – 32,4] %** (cota superior ≈3/n). H-E1 **falsada**; H-E2 se
cumple (sin fallos de infra ni timeouts); H-E3 no aplica (sin parches).

## 3. Lo que sí demuestra el log

La guarda **funciona y se ve en la traza**:

```
→ edit astropy/modeling/separable.py
✗ el archivo 'separable.py' no se ha leído en esta sesión. Léelo primero…
→ read_file ({"path":"astropy/modeling/separable.py", …})
```

El modelo obedece y lee el archivo. Después:

```
→ read_file ({"start_line":"N","end_line":"N", …})   ✗ (parámetros inválidos)
→ edit ({"old_string":"old_code_here","new_string":"new_code_here"})  ✗ sin path
→ edit ({"path":"<path>"})  ✗ no existe
```

Se degrada a **placeholders** (`<path>`, `old_code_here`) tras la condensación
de contexto (`Contexto condensado: 34506 → 27680 caracteres`). El cuello ya no
es la guarda ni la localización: es la **pérdida de contenido tras condensar**.

## 4. Lectura honesta

1. Tres intervenciones de arnés seguidas (localización, read-before-edit y las
   tres anteriores) mueven el fallo **etapa a etapa** pero no producen parche:
   0/8 en las tres corridas.
2. El log señala un candidato concreto y nuevo: al condensar el contexto se
   eliden las salidas de `read_file` y el modelo pierde el contenido que acaba
   de leer; entonces inventa placeholders.
3. Esto es coherente con la escalera de modelos: el 7b **sí** resuelve tareas
   sintéticas (31/32) donde no hay condensación; en SWE con repos grandes el
   contexto se condensa y el parche se pierde.

## 5. Decisión

- **Nota 14 permanece en 45.** Tercer resultado negativo consecutivo en SWE con
  el mismo modelo; se publica y no se infla.
- Siguiente palanca priorizada (derivada del log, no de una intuición):
  **preservar el contenido leído al condensar** (anclar el archivo objetivo y
  su rango leído, p. ej. no elidir la última lectura del archivo que se va a
  editar). Alternativa: campaña con `qwen3:1.7b` (28/32 sintético) para
  comprobar si el problema es de condensación o de capacidad.

## 6. Límites

- n=8 PRELIMINAR; muestra por disponibilidad; cero resueltas = cota superior.
- Un modelo y un binario; comparación entre corridas.
- La guarda solo actúa sobre `edit`/`write_file`; no sobre `replace_lines`
  cuando el perfil lo permita (aquí perfil `full`, sí aplica).

## 7. Reproducir

```bash
./swebench/build_lai_for_swebench.sh
python3 swebench/run_eval.py --instance django__django-12209 \
  --instance pytest-dev__pytest-5809 --instance scikit-learn__scikit-learn-14141 \
  --instance astropy__astropy-12907 --instance astropy__astropy-13033 \
  --instance astropy__astropy-13236 --instance sphinx-doc__sphinx-8595 \
  --instance sympy__sympy-20916 --model qwen2.5-coder:7b \
  --max-iterations 10 --timeout 1800 --context-window 16384 \
  --env LAI_ENFORCE_READ_BEFORE_EDIT=1 --keep-going --force
python3 swebench/evaluate.py --predictions swebench/data/predictions/qwen2.5-coder_7b.jsonl \
  --run-id retry8-readbefore-20261218 --timeout 1800 --keep-going --force
```

---

Assisted-by: DeepSeek V4.1 Flash (refuseless) — agente; revisión humana
pendiente. Inferencia y evaluación 100 % locales.
