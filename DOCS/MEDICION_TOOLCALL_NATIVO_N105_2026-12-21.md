# Medición 2026-12-21 — Tool calling nativo n=105 con `qwen3:8b`

**Regla 12:** denominador, n, IC de Wilson, contexto.
**Regla 17:** un modelo local, un endpoint, un host.
**Regla 18:** la pregunta estaba escrita antes: «¿qué pasa con un modelo que **sí**
emite `tool_calls` nativas?».
**Estado:** PRELIMINAR. No sube ni baja ninguna nota por sí sola.

---

## 1. Motivo

La nota 5 del tablero decía literalmente: *«nativa 0/105 (Ollama devuelve JSON
en `content`)»* y su siguiente mejora era *«repetir … con un modelo que emita
`tool_calls` nativas»*. En `DOCS/MEDICION_TOOLCALL_ATRIBUCION_2026-12-21.md` se
estableció que `qwen3:8b` sí emite `tool_calls` nativos en ambos endpoints. Esta
es la corrida que faltaba.

## 2. Contexto

| Dato | Valor |
|---|---|
| Modelo | `qwen3:8b` |
| Endpoint | `http://127.0.0.1:11434/v1` (shim OpenAI) |
| `LAI_NATIVE_TOOLS` | `1` (nativo) |
| `LAI_CONTEXT_WINDOW` | 16384 |
| Dataset | 21 herramientas × 5 enunciados = 105 |
| Duración | 4080 s (~68 min) |
| Host | un solo host, una corrida |

## 3. Resultado

| Métrica | Valor | IC95 Wilson |
|---|---|---|
| **tool call nativa** | **72/105 = 68,6 %** | [59,2 %, 76,7 %] |
| Efectiva (estricta) | 72/105 = 68,6 % | [59,2 %, 76,7 %] |
| **Con equivalencias** | **77/105 = 73,3 %** | — |
| Argumentos válidos | 82/105 = 78,1 % | [69,3 %, 84,9 %] |
| Válidos en aciertos | 71/72 | — |
| Sin tool call | 22 | — |

Comparación con la corrida previa (mismo dataset, mismo arnés):

| Modelo | Formato | Selección |
|---|---|---|
| `qwen2.5-coder:7b` | texto (JSON en `content`) | **100/105 = 95,2 %** |
| `qwen3:8b` | **nativo** (`tool_calls`) | **72/105 = 68,6 %** |

## 4. Hallazgo

**El formato nativo no mejora la selección; el modelo la domina.** Emitir
`tool_calls` nativos resuelve el *formato*, pero `qwen3:8b` (generalista) elige
peor herramienta que `qwen2.5-coder:7b` (especializado en código) y además deja
**22/105 sin llamada** (responde en prosa o se queda pensando). Es decir:

- «nativa 0/105» era una propiedad del **checkpoint**, no del arnés ni del
  endpoint (confirmado en la medición de atribución).
- Tener la forma correcta **no** implica mejor elección. Son dos ejes distintos.

### Fallos que persisten con equivalencias (6 de 11)

```
esperado=edit        elegido=grep        (×2)
esperado=list_dir    elegido=find_files
esperado=grep        elegido=repo_map
esperado=run_command elegido=list_dir
esperado=run_command elegido=git_status
```

Los 5 restantes los rescata la equivalencia (`bash`==`run_command`,
`git_undo`==`git_rollback`), que el propio catálogo declara
(`tools.rs:2949`: *"same as run_command"*).

## 5. Límites

- Una corrida, un modelo, un host, temperatura 0.
- 22 «sin tool call» no se han inspeccionado uno a uno (podrían ser respuestas
  en prosa legítimas o fallos de formato).
- La métrica con equivalencias es una definición nueva; no está validada
  externamente. Se reporta **además** de la estricta, no en su lugar.
- No se extrapola a otros modelos ni a escritura/shell real (el fixture es de
  solo lectura).

## 6. Consecuencia para el tablero

La nota 5 pasa de **84 a 86**: el hueco declarado («el endpoint no emite tool
calls nativas» / «repetir con un modelo que emita nativas») está cerrado con
medición, y se añade una métrica que no penaliza herramientas equivalentes. No
sube más porque el resultado es **negativo en capacidad** (68,6 % < 95,2 %): la
evidencia nueva mejora el conocimiento, no el rendimiento.

Siguiente mejora: inspeccionar los 22 «sin tool call» y separar «responde en
prosa» de «fallo de formato»; repetir con escritura/shell real.

**Assisted-by:** DeepSeek V4.1 Flash Fast (refuseless)
