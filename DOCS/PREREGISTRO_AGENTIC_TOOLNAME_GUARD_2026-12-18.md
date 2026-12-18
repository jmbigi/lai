# Pre-registro: guarda de "nombre de herramienta como ruta" (2026-12-18)

**Regla 18.** **Reglas:** 0, 10, 12, 14, 15, 18, 21, 22, 24, 26.
**Requisito:** REQ-060. **Categoría:** 13 (y 5, tool calling).
**Autor:** agente. **Revisión humana:** pendiente (operador).
**Estado:** escrito antes de implementar y medir.

---

## 1. Diagnóstico medido (no hipótesis)

Análisis de los **58 ensayos fallidos** del A/B pareado (`paired-repair-n32`),
leyendo los logs:

| Motivo dominante | Casos |
|---|---:|
| `path` = nombre de herramienta o derivado (`todo`, `todo.md`, `time.py`) | **20 (34,5 %)** |
| `edit` con `old_string == new_string` | 3 |
| `edit` sobre archivo que ya contiene el texto | 2 |
| Otros errores de herramienta | 18 |
| Sin error de herramienta (fallo de corrección) | 15 |

Ejemplo textual del log (`b07.base.log`):

```
→ read_file ({"path":"todo"})
✗ Error: read_file .../todo: No such file or directory (os error 2)
→ edit ({"old_string":"todo","new_string":"3","path":"todo"})
```

El modelo **confunde el nombre de una herramienta con el archivo de la tarea**.
Es determinista, no requiere más cómputo y no cambia el modelo.

## 2. Cambio propuesto (una variable)

Al recibir un error de ruta inexistente cuyo **basename** coincide con el
nombre de una herramienta conocida (o con `todo`, `todos`, `todo.md`,
`todos.md`), devolver una pista que:

1. diga explícitamente que eso es una **herramienta, no un archivo**,
2. liste los **archivos reales** del workspace (los que existen, sin inventar),
3. indique que si la tarea pide crear un archivo, use `write_file` con el
   nombre que la tarea indica.

Se implementa en `commands.rs` como `tool_name_as_path_hint(message, cwd)` y se
antepone a las demás pistas de recuperación. Control por entorno
`LAI_TOOL_NAME_GUARD=0` para el A/B pareado (por defecto activada si el
resultado es positivo; si es negativa, apagada).

## 3. Hipótesis

- **H-G1:** la guarda reduce los fallos por ruta=herramienta y **aumenta las
  tareas resueltas** en el brazo tratado.
- **H-G2:** no aumenta los falsos positivos del gate (aceptación con artefacto
  incorrecto).
- **H-G3:** no empeora el coste por éxito.

## 4. Diseño congelado

| Elemento | Valor |
|---|---|
| Diseño | **pareado intra-corrida**: mismo servidor y modelo, dos ensayos por tarea, orden alternado |
| Brazos | control `LAI_TOOL_NAME_GUARD=0` vs tratamiento `=1` |
| Modelo | `adapted-0.5b` (`:18081`, el de la corrida pareada anterior) |
| Batería | `tasks_v1.json` (32 tareas, misma que la referencia pareada) |
| Config | `atomic`, ctx 8192, temp 0,2, 4 iteraciones, `--preflight 4` |
| Referencia cruzada | `paired-repair-n32.json` (3/32 ambos brazos) |
| Éxito | aceptación + artefacto + verificador oculto |

## 5. Regla de decisión

1. Si `tratamiento_only > control_only` con McNemar p<0,05 → replicar con
   **n≥51** y, si confirma, activar por defecto y documentar con números.
2. Si hay mejora direccional sin p<0,05 en n=32 → replicar a n≥51 antes de
   activar por defecto; mientras tanto, off por defecto y se declara.
3. Si no hay señal → publicar negativo y no replicar.
4. Si H-G2 se falsa (más falsos positivos) → no se activa.

## 6. Límites

- Un modelo y un set; el diagnóstico de logs es de 58 ensayos de una corrida.
- La guarda solo actúa cuando ya hubo un error; no previene el primer intento.
- No se mide el canario en esta corrida.

## 7. Referencias

Toolformer (arXiv:2302.04761), SWE-agent/ACI (arXiv:2405.15793): la interfaz de
la herramienta (mensajes de error accionables) es parte del rendimiento del
agente. Cifras externas = contexto.

---

Assisted-by: DeepSeek V4.1 Flash (refuseless) — agente; revisión humana
pendiente. Inferencia 100 % local.
