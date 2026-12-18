# CAMBIOS 2026-12-18 — Localización determinista en SWE (fallo movido aguas abajo)

**Fecha:** 2026-12-18
**Reglas:** 10, 12, 13, 14, 15, 18, 21, 22, 24, 26 · **REQ-061** · Categoría 14
**Estado:** medido; **nota 14 sin cambio (45)**

---

## 1. Problema

El reintento pre-registrado de las 8 instancias SWE que dieron 0/8 mostró que
6/8 fallaban **inventando rutas**: `astropy/modeling/compound.py` cuando el
archivo real era `separable.py`. La pista existente solo decía «usa
find_files/grep», y el modelo no la seguía.

## 2. Antes

- `missing_path_hint`: mensaje genérico («la ruta no existe… usa find_files»).
- El modelo repetía la ruta inventada hasta agotar iteraciones.
- 0/8 parches en el piloto anterior.

## 3. Después

`missing_path_hint_with(message, cwd)` + `nearby_files_hint`:

- extrae la ruta del mensaje de error,
- busca el **directorio ancestro que sí existe** dentro del workspace,
- lista hasta **8 archivos reales** ordenados por prefijo común con el nombre
  inventado (nombre exacto primero),
- declara el directorio en el mensaje.

No inventa rutas ni contenido: todo sale de `read_dir`. Test nuevo
`missing_path_hint_lists_real_candidates` (incluye orden determinista y el caso
sin `cwd`). El wrapper `missing_path_hint` queda `#[cfg(test)]` para no dejar
código muerto.

## 4. Resultado (mismas 8 instancias, binario recompilado)

| Corrida | Parches | Resueltas | Motivo |
|---|---:|---:|---|
| `piloto-20261214-postfix` | 0/8 | 0/8 | rutas inventadas, sin edición |
| `retry8-localizacion-20261218` | **0/8** | **0/8** | `tool_edit_not_found` |

Wilson **0/8 [0 – 32,4] %** (cota superior ≈3/n, PRELIMINAR). Infra: 0.

**Lo que sí cambió** (log de `astropy__astropy-12907`):

```
antes:  → edit astropy/modeling/compound.py   ✗ No such file
después:→ edit astropy/modeling/separable.py  ✗ el texto no aparece
```

El modelo ahora **encuentra el archivo real**; falla porque el `old_string` que
inventa no existe en el contenido. El fallo se movió de localización a
corrección del parche.

## 5. Decisión

- **Nota 14 permanece en 45.** La intervención mejora el mecanismo pero no la
  resolución; se publica el resultado negativo.
- Se conserva el cambio (mejora la información disponible, cubierto por tests,
  sin coste medible).
- Siguiente palanca, ya identificada por el log: **exigir lectura antes de
  editar** (`LAI_ENFORCE_READ_BEFORE_EDIT=1`) para que el `old_string` salga del
  archivo real; alternativa: campaña SWE con `qwen3:1.7b` (28/32 sintético).

## 6. Verificación ejecutada

| Comando | Resultado |
|---|---|
| `cargo fmt` / `cargo clippy -D warnings` | OK |
| `cargo test --lib` | 806 passed (test nuevo incluido) |
| `swebench/build_lai_for_swebench.sh` | binario glibc 2.35 OK |
| `swebench/run_eval.py` (8 instancias) | 0/8 parches, 0 errores de infra |
| `swebench/evaluate.py` | 8 `empty_patch`, 0 resueltas |
| `swebench/registry.py --register` | fila `retry8-localizacion-20261218` |
| `check_metarules` / `check_docs_index` / `check_autonomy_scores` | OK |

## 7. Límites

- n=8 PRELIMINAR, muestra por disponibilidad; cero resueltas se publica como
  cota superior, nunca como 0 % de capacidad.
- Un modelo, un binario; comparación entre corridas.

---

Assisted-by: DeepSeek V4.1 Flash (refuseless) — agente; revisión humana
pendiente. Inferencia y evaluación 100 % locales.
