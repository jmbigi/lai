# Descarga y verificación de `qwen2.5-coder:14b` (2026-12-09)

**Propósito:** registrar la descarga pedida por el operador y lo que se midió al
verificarla. **Reglas:** 11 (una variable, cifras propias), 12 (n declarado),
17 (evidencia), 19 (sin extrapolar).

---

## 1. Descarga

```bash
ollama pull qwen2.5-coder:14b
```

| Dato | Valor |
|---|---|
| Tamaño | **9,0 GB** |
| Velocidad media observada | 3,3–4,2 MB/s |
| Duración | ≈45 min |
| Verificación | `verifying sha256 digest` → `success` |
| Resultado | `qwen2.5-coder:14b  9ec8897f747e  9.0 GB` |

El proceso se lanzó en segundo plano con `setsid` para no depender de la sesión
del agente; la salida quedó en `/tmp/pull14b.log`.

## 2. Verificación funcional

```bash
curl -s http://127.0.0.1:11434/v1/chat/completions -d '{
  "model":"qwen2.5-coder:14b",
  "messages":[{"role":"user","content":"Escribe solo la funcion Python que devuelve el maximo de una lista, sin explicaciones."}],
  "max_tokens":120,"temperature":0}'
```

Respuesta:

```python
def maximo(lista):
    return max(lista)
```

Correcta y sin rodeos. `usage`: 48 prompt + 15 completion.

`lai chat "Responde solo: OK"` con la configuración actual también responde `OK`
(usa `qwen2.5-coder:7b`; la configuración **no** se cambió: elegir modelo es
decisión del operador o del asistente `lai init`).

## 3. Lo que se midió del rendimiento (y por qué importa)

```
$ ollama ps
NAME                 ID              SIZE       PROCESSOR          CONTEXT
qwen2.5-coder:14b    9ec8897f747e    10.0 GB    31%/69% CPU/GPU    4096
```

**El modelo no cabe en la GPU.** Este equipo tiene 8 GB de VRAM; el modelo
ocupa 10,0 GB, así que Ollama reparte **69 % en CPU**. Consecuencia medida:

| Métrica | Valor |
|---|---|
| 100 tokens generados | **10,47 s de pared** (≈9,6 tok/s) |
| Contexto cargado | 4096 |

Comparación con el 7B en este mismo equipo (medido el 2026-12-09 con
`llama-server`, CPU pura): ≈4,5 tok/s. Es decir, el 14B **no es más rápido**
pese a tener el doble de parámetros, porque la mayor parte corre en CPU igual.

> **Advertencia honesta:** el asistente `lai init` recomendó `qwen2.5-coder:14b`
> para este hardware. Con 8 GB de VRAM esa elección implica reparto CPU/GPU y
> contexto limitado a 4096 por defecto. Para uso interactivo conviene el 7B, o
> el 14B con contexto reducido y asumiendo la latencia.

## 4. Qué NO se midió

- Calidad comparada 14B vs 7B en tareas reales: haría falta el A/B con la misma
  muestra y pre-registro (Regla 18). No se hizo.
- Consumo de energía: no se midió con RAPL.
- Estabilidad en sesiones largas (contexto 4096 es el cargado; el modelo soporta
  más, pero a costa de más CPU).

## 5. Estado

- Modelo disponible y funcional.
- `lai init` sigue mostrando ahora el progreso **real** de descarga
  (`DOCS/CAMBIOS_2026-12-09_INIT_PROGRESO_REAL.md`): la barra simulada se
  eliminó en esta misma sesión.
