# Pre-registro: reversión determinista ante error de sintaxis (2026-12-18)

**Regla 18.** **Reglas:** 0, 10, 12, 13, 14, 15, 18, 21, 22, 24, 26.
**Requisito:** REQ-061 / REQ-036. **Categoría:** 14 (y 6).
**Autor:** agente. **Revisión humana:** pendiente (operador).
**Estado:** escrito antes de ejecutar la medición.

---

## 1. Problema medido

En `retry8-ctx16k-20261218`, el 7b produjo un parche evaluable pero inválido:

```
→ edit(...)  ✗ IndentationError (línea 704)
→ replace_lines(704, …)  ✗ IndentationError (708)
→ replace_lines(708, …)  ✗ IndentationError (709)
```

El bucle **detectaba** el error de sintaxis y lo reportaba, pero **dejaba el
archivo roto**: cada reintento se aplicaba sobre código inválido y acabó
duplicando bucles `for objname, obj in members:`.

## 2. Cambio (una variable)

`snapshot_files` + `restore_snapshots` en `commands.rs`:

- antes de ejecutar una llamada de mutación se fotografía el contenido de los
  archivos afectados (≤8 MiB; los nuevos se registran como ausentes),
- si `validate_syntax` falla, el archivo **vuelve exactamente a la versión
  válida anterior** y un archivo creado inválido se elimina,
- el feedback al modelo dice qué se revirtió y pide el cambio mínimo, sin
  repetir la misma sustitución.

Opt-out `LAI_SYNTAX_ROLLBACK=0` para medir el efecto. Por defecto activada.
Tests: `syntax_rollback_restores_previous_content_and_removes_new_files`,
`snapshot_skips_huge_files`.

## 3. Hipótesis

- **H-R1:** con reversión, al menos **1 de las 8** instancias pasa de parche
  inválido a parche **sintácticamente válido** (el 7b ya generaba diff).
- **H-R2:** con `qwen3:1.7b` (4/8 parches en la corrida anterior), la reversión
  **no reduce** el número de parches evaluables y puede aumentar los que pasan
  validación.
- **H-R3:** no aumentan timeouts ni errores de infraestructura.

Predicción: H-R1 plausible; H-R2 probable que se mantenga; H-R3 se cumple.

## 4. Diseño congelado

| Elemento | Valor |
|---|---|
| Instancias | las mismas 8 del piloto/reintentos |
| Modelos | `qwen2.5-coder:7b` y `qwen3:1.7b` (dos corridas, una por modelo) |
| Servidor | `OLLAMA_CONTEXT_LENGTH=16384` verificado en `/api/ps` |
| Binario | recompilado (incluye reversión) |
| Config | perfil `full`, 10 iteraciones, ctx 16384, timeout 1800 s |
| Comparación | contra `retry8-ctx16k` (7b) y `retry8-qwen3-1.7b-sub8` (1.7b), entre corridas |
| Criterio de parche válido | `status == evaluated` **y** `python -m py_compile` del archivo tocado dentro del contenedor de evaluación (el evaluador oficial ya falla si el parche no aplica) |
| Registro | una fila por modelo |

## 5. Regla de decisión

1. Si H-R1 se cumple → se documenta como desbloqueo de validez (no de
   resolución) y se conserva la reversión por defecto.
2. Si H-R2 se falsa (menos parches) → se publica negativo y se deja la
   reversión tras la variable, apagada.
3. Si hay resueltas, se reportan con denominador 8 PRELIMINAR.
4. Infra se cuenta aparte.

## 6. Límites

- n=8 PRELIMINAR; muestra por disponibilidad.
- Comparación entre corridas (no pareada por instancia).
- La reversión no corrige el contenido: solo evita empeorarlo.

## 7. Referencias

`validate_syntax`/REQ-036 (verificación determinista), Agentless
(arXiv:2407.01489), SWE-agent/ACI (arXiv:2405.15793). Cifras externas =
contexto.

---

Assisted-by: DeepSeek V4.1 Flash (refuseless) — agente; revisión humana
pendiente. Inferencia y evaluación 100 % locales.
