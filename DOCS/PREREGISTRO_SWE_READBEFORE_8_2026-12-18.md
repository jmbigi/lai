# Pre-registro: read-before-edit en SWE, reintento 8 instancias (2026-12-18)

**Regla 18.** **Reglas:** 0, 10, 12, 13, 14, 15, 18, 21, 22, 24, 26.
**Requisito:** REQ-061. **Categoría:** 14.
**Autor:** agente. **Revisión humana:** pendiente (operador).
**Estado:** escrito antes de ejecutar.

---

## 1. Contexto medido

Tras la localización determinista (`retry8-localizacion-20261218`), el
`qwen2.5-coder:7b` **encuentra ya la ruta real**:

```
→ edit astropy/modeling/separable.py
✗ Error: edit: el texto no aparece en 'astropy/modeling/separable.py',
  ni siquiera ignorando la indentación.
```

El fallo pasó de «ruta inexistente» a «`old_string` inventado». La causa es que
el modelo edita **sin leer** el archivo: adivina la firma/el fragmento.

`lai` ya tiene la protección `LAI_ENFORCE_READ_BEFORE_EDIT=1`, que rechaza
`edit`/`replace_lines`/`write_file` sobre un archivo no leído en la sesión y
sobre contenido obsoleto (hash). Nunca se midió en SWE.

## 2. Hipótesis

- **H-E1:** con read-before-edit, al menos **1 de las 8** produce un parche no
  vacío (antes 0/8).
- **H-E2:** la protección **no aumenta** los fallos de infraestructura ni los
  timeouts.
- **H-E3:** no empeora el coste por instancia de forma desproporcionada
  (>2×).

Predicción: H-E1 plausible (forzar `read_file` da contenido real), pero el
modelo puede quedarse leyendo y no editar; si eso ocurre, se publica negativo.

## 3. Diseño congelado

| Elemento | Valor |
|---|---|
| Instancias | las mismas 8 del piloto y del reintento anterior |
| Modelo | `qwen2.5-coder:7b` (Ollama local, GPU) |
| Binario | `swebench/bin/lai` recompilado de este árbol |
| Intervención | `--env LAI_ENFORCE_READ_BEFORE_EDIT=1` (una variable) |
| Config | perfil `full`, 10 iteraciones, ctx 16384, timeout 1800 s, red host |
| Evaluación | `swebench/evaluate.py` oficial, timeout 1800, red none |
| Registro | fila nueva `retry8-readbefore-20261218`; la anterior no se toca |
| Comparación | contra `retry8-localizacion-20261218` (mismas 8, mismo binario sin la variable) |

## 4. Regla de decisión

1. Si H-E1 se cumple → se documenta el desbloqueo (parche producido) y se mide
   la resolución; si hay resueltas, se reporta con denominador 8 PRELIMINAR.
2. Si sigue 0/8 pero el mecanismo cambia (llega a editar el contenido real), se
   publica el avance de etapa y se propone la siguiente.
3. Si empeora (más timeouts o el modelo se queda leyendo), se publica negativo
   y la variable no se activa por defecto.
4. Cualquier fallo de infraestructura se cuenta aparte.

## 5. Límites

- n=8 PRELIMINAR; cero resueltas = cota superior ≈3/n, nunca 0 % de capacidad.
- Muestra por disponibilidad; un modelo y un binario.
- Comparación entre corridas (no pareada por instancia).

## 6. Referencias

SWE-agent/ACI (arXiv:2405.15793) y Agentless (arXiv:2407.01489): leer antes de
modificar es parte del bucle determinista. Cifras externas = contexto.

---

Assisted-by: DeepSeek V4.1 Flash (refuseless) — agente; revisión humana
pendiente. Inferencia y evaluación 100 % locales.
