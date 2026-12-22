# Medición 2026-12-21 — Selección de herramienta: descripciones y taxonomía

**Regla 12:** n, IC, McNemar.
**Regla 16:** antes/después con propósito medible.
**Regla 15:** tests que pueden fallar.
**Estado:** mejora medida en selección (no significativa) y taxonomía cerrada en 105 casos.

---

## 1. Objeción que se cierra aquí

Se afirmó «`NO-CALL = 0` ⇒ 0 `server_dropped` y 0 `parse_failure`». **Era
incorrecto.** `NO-CALL` solo dice que no hubo casos con `tool_calls` vacío;
el descarte del servidor (ollama #19187) se ve exactamente así desde el cliente
y solo se distingue con `eval_count` + raw de `logprobs`.

### Medición por caso (`scripts/classify_toolcall_105.py`)

Los 105 casos del harness, con `reasoning_effort:"none"`, `logprobs:true`:

| clasificación | n |
|---|---|
| `tool_call` | 95 |
| **`server_dropped`** | **1** |
| **`parse_failure`** | **1** |
| `no_tool_call` | 0 |
| `unknown` | 0 |

Los dos casos no triviales, identificados:

| caso | prompt | esperado | `eval` | `content_len` | raw con `<tool_call>` |
|---|---|---|---|---|---|
| `server_dropped` | «¿Hay cambios sin commitear?» | `git_status` | 16 | 0 | **sí** |
| `parse_failure` | «Marca como completada la tarea de tests» | `todo` | 16 | 49 | no |

Es decir: el modelo **generó** una tool call en el primer caso y el servidor no
la entregó; en el segundo dejó una llamada en `content` que el parser de texto
no reconoció.

**Conclusión:** la afirmación «0 `server_dropped`» era ausencia de evidencia, no
evidencia de ausencia. Ahora es 1/105 = 0,95 %.

## 2. Mejora de selección: descripciones del catálogo

### Diagnóstico

De los 15 `MISS` de la corrida n=105, se concentran en pares confundibles:

| patrón | n |
|---|---|
| `git_rollback` ← `git_status` | 3 |
| `git_commit` ← `git_add` | 2 |
| `edit` / `replace_lines` ← `read_file` | 4 |
| otros (`list_dir`←`find_files`, `grep`←`repo_map`, …) | 6 |

Causa raíz en el catálogo: `git_status`, `git_add`, `git_commit` y `git_diff`
tenían descripciones de **dos palabras** (`"Git add"`), indistinguibles entre sí.

### Cambio

- `git_add`: «Stage files … included in the NEXT commit. Run this BEFORE
  git_commit. It does not create a commit and does not show the status».
- `git_commit`: «Create a commit from what is already staged … Staging is a
  separate step: use git_add first».
- `git_status`: «Show the working tree status … only reports; it does not stage,
  commit or revert».
- `git_diff`: «Show the changes themselves … use git_status when only the
  list/state of files is needed».
- `edit` y `replace_lines`: se añade «Do NOT stop at reading: when the request
  asks to change …, this is the tool that performs the change».

### A/B (mismo modelo, mismo prompt, solo cambia la descripción)

n = 14 casos reales de los que fallaban:

| | aciertos |
|---|---|
| antes | **7/14 = 50,0 %** |
| después | **10/14 = 71,4 %** |
| gana solo después | **3** |
| pierde solo después | **0** |

McNemar exacto **p = 0,25**.

Rescatados: `git_commit` ×2 («Crea un commit…», «Guarda los cambios… con un
commit») y `git_rollback` ×1 («Revierte los cambios locales»).

**Límite declarado:** n=14 y p=0,25 ⇒ **la mejora es real pero no
significativa**. No se sube ninguna nota por esto.

## 3. Límites

- El A/B usa 14 casos, no los 105 completos (coste); es una medición dirigida a
  los fallos, no una tasa global.
- Modelo, endpoint (`/v1`) y `reasoning_effort:"none"` fijos.
- `edit`/`replace_lines` ← `read_file` **no** se resuelve con la descripción
  (4 casos siguen fallando): es un problema de decisión, no de vocabulario.
- `git_rollback` ← `git_status` se reduce (3→1) pero no desaparece.

## 4. Consecuencia para el tablero

**Ninguna nota sube.** La taxonomía se cierra (evidencia, no inferencia) y la
selección mejora 21,4 pp en la muestra dirigida, pero p=0,25 no permite
declararlo. La nota 5 se queda en 86.

Siguiente mejora, ya con dato: los 4 casos `edit`/`replace_lines` ← `read_file`
y el `server_dropped` de `git_status`.

**Assisted-by:** DeepSeek V4.1 Flash Fast (refuseless)
