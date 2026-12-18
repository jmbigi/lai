# Medición: reintento SWE 8 instancias con localización determinista (2026-12-18)

**Pre-registro:** `DOCS/PREREGISTRO_SWE_REINTENTO_8_2026-12-18.md`.
**Reglas:** 12, 13, 18, 21, 22, 24, 26. **REQ-061. Categoría 14.**
**Registro:** `retry8-localizacion-20261218` en `swebench/data/registry.jsonl`.
**Etiqueta:** **PRELIMINAR** (n=8 < 30).

---

## 1. Diseño

Las **mismas 8 instancias** del piloto 0/8 (`qwen2.5-coder:7b`,
`piloto-20261214-postfix`), con el binario actual (parser CLI, pistas de
directorio/ruta) y una intervención nueva: **localización determinista en la
pista de error**. Si el modelo inventa una ruta, el binario busca el directorio
ancestro real y lista hasta 8 archivos candidatos ordenados por prefijo común
con el nombre inventado. No inventa rutas: lee el sistema de archivos.

## 2. Resultado

| Corrida | Parches no vacíos | Resueltas | Motivo dominante |
|---|---:|---:|---|
| `piloto-20261214-postfix` (antes) | 0/8 | 0/8 | `explored_without_edit`, `tool_edit_not_found` |
| `retry8-localizacion-20261218` (después) | **0/8** | **0/8** | `tool_edit_not_found`, `explored_without_edit` |

- Wilson: **0/8 = 0,0 % [0,0 – 32,4] %** (cota superior ≈ 3/n, Regla 12).
- Infraestructura: 0 errores; los 8 son fallos del agente dentro de presupuesto.
- H-S1/H-S2 **falsadas**: no hubo ningún parche evaluable.

### Lo que sí cambió (mecanismo, medido en el log)

Antes, el modelo repetía la ruta inventada:

```
→ edit astropy/modeling/compound.py  ✗ No such file
→ read_file /testbed/astropy/modeling/compound.py  ✗ No such file
```

Ahora **encuentra el archivo real**:

```
→ edit astropy/modeling/separable.py
✗ Error: edit: el texto no aparece en 'astropy/modeling/separable.py',
  ni siquiera ignorando la indentación.
```

El fallo se movió **aguas abajo**: de «ruta inexistente» a «el `old_string`
no coincide con el contenido real». Es una mejora de localización, no de
resolución.

## 3. Lectura honesta

1. **La localización determinista funciona como mecanismo** (el modelo pasa de
   inventar `compound.py` a editar `separable.py`), pero **no produce parches**
   porque el modelo no lee el contenido antes de editar y su `old_string` es
   inventado.
2. Con 0/8 la categoría 14 **no se mueve**; el cuello sigue siendo capacidad de
   generación de parche correcto, no el parser ni la ruta.
3. Esto refuerza el resultado de la escalera: con `qwen3:1.7b` (28/32 en tareas
   sintéticas) la siguiente campaña SWE tiene una base mejor; con 7b en SWE real
   el problema es el contenido del parche.

## 4. Decisión

- **Nota 14 permanece en 45.** Resultado negativo publicado; se conserva la
  localización determinista (mejora el mecanismo y está cubierta por tests).
- Siguiente intervención priorizada: **exigir lectura antes de editar** en el
  perfil SWE (`LAI_ENFORCE_READ_BEFORE_EDIT=1`) y medir si convierte
  `tool_edit_not_found` en parches; alternativa: campaña SWE con `qwen3:1.7b`
  (que sí cierra tareas sintéticas) como escalada local medida.

## 5. Límites

- n=8 PRELIMINAR, muestra por disponibilidad; cero resueltas se publica como
  cota superior, nunca como 0 % de capacidad.
- Un modelo y un binario; comparación entre corridas (no pareada).
- La evaluación oficial se ejecutó igualmente: 8 `empty_patch`, 0 resueltas.

## 6. Reproducir

```bash
./swebench/build_lai_for_swebench.sh
python3 swebench/run_eval.py --instance django__django-12209 \
  --instance pytest-dev__pytest-5809 --instance scikit-learn__scikit-learn-14141 \
  --instance astropy__astropy-12907 --instance astropy__astropy-13033 \
  --instance astropy__astropy-13236 --instance sphinx-doc__sphinx-8595 \
  --instance sympy__sympy-20916 --model qwen2.5-coder:7b \
  --max-iterations 10 --timeout 1800 --context-window 16384 --keep-going --force
python3 swebench/evaluate.py --predictions swebench/data/predictions/qwen2.5-coder_7b.jsonl \
  --run-id retry8-localizacion-20261218 --timeout 1800 --keep-going --force
```

---

Assisted-by: DeepSeek V4.1 Flash (refuseless) — agente; revisión humana
pendiente. Inferencia y evaluación 100 % locales.
