# CAMBIOS 2026-12-18 — Read-before-edit y `--env` en SWE (fallo movido a la condensación)

**Fecha:** 2026-12-18
**Reglas:** 10, 12, 13, 14, 15, 18, 21, 22, 24, 26 · **REQ-061** · Categoría 14
**Estado:** medido; **nota 14 sin cambio (45)**

---

## 1. Problema

Tras la localización determinista, el `qwen2.5-coder:7b` editaba ya la ruta
correcta pero con un `old_string` inventado, porque **editaba sin leer**. `lai`
ya tenía la protección `LAI_ENFORCE_READ_BEFORE_EDIT`, nunca medida en SWE, y
`swebench/run_eval.py` **no permitía pasar variables** al contenedor.

## 2. Cambios

### Arnés SWE

- `run_eval.py`: `--env KEY=VALUE` (repetible) → `docker -e`, con validación de
  clave alfanumérica (`validate_env_item`). Test nuevo en `test_run_eval.py`
  (62 tests en verde).
- Permite medir intervenciones de entorno sin tocar el binario ni el guion.

### Medición (n=8, PRELIMINAR)

| Corrida | Parches | Resueltas | Infra |
|---|---:|---:|---:|
| `piloto-20261214-postfix` | 0/8 | 0/8 | 0 |
| `retry8-localizacion-20261218` | 0/8 | 0/8 | 0 |
| `retry8-readbefore-20261218` | **0/8** | **0/8** | 0 |

Wilson `[0 – 32,4] %`. H-E1 falsada; sin fallos de infra.

## 3. Lo que el log demuestra (avance de etapa)

```
→ edit astropy/modeling/separable.py
✗ el archivo no se ha leído en esta sesión. Léelo primero con read_file…
→ read_file ({"path":"astropy/modeling/separable.py", …})
```

La guarda **funciona**. El modelo obedece y lee. Después:

```
🧹 Contexto condensado: 34506 → 27680 caracteres
→ read_file ({"start_line":"N", …})              ✗ parámetros inválidos
→ edit ({"old_string":"old_code_here", …})       ✗ sin path
→ edit ({"path":"<path>"})                       ✗ no existe
```

El modelo **pierde el contenido leído al condensar** y emite placeholders. El
cuello se movió: localización → contenido → **condensación de contexto**.

## 4. Decisión

- **Nota 14 permanece en 45.** Tercer 0/8 consecutivo con el mismo modelo; se
  publica y no se infla.
- Se conserva `--env` (utilidad del arnés, cubierta por tests) y la guarda.
- Siguiente palanca derivada del log: **anclar la última lectura del archivo
  objetivo al condensar** y añadir un indicador de placeholders
  (`<path>`, `old_code_here`, `start_line` no numérico) como señal de pérdida.
- Alternativa: campaña SWE con `qwen3:1.7b` (28/32 sintético) para separar
  capacidad de condensación.

## 5. Verificación ejecutada

| Comando | Resultado |
|---|---|
| `pytest swebench/test_run_eval.py` | 62 passed (test nuevo de `--env`) |
| `swebench/build_lai_for_swebench.sh` | binario glibc 2.35 OK |
| `swebench/run_eval.py … --env LAI_ENFORCE_READ_BEFORE_EDIT=1` | 0/8 parches, 0 infra |
| `swebench/evaluate.py` | 8 `empty_patch`, 0 resueltas |
| `swebench/registry.py --register` | fila `retry8-readbefore-20261218` |
| `check_metarules` / `check_docs_index` / `check_autonomy_scores` | OK |

## 6. Límites

- n=8 PRELIMINAR, muestra por disponibilidad; cero resueltas = cota superior.
- Un modelo y un binario; comparación entre corridas.

---

Assisted-by: DeepSeek V4.1 Flash (refuseless) — agente; revisión humana
pendiente. Inferencia y evaluación 100 % locales.
