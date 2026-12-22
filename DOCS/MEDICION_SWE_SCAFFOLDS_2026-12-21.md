# SWE: cinco andamiajes probados y el cuello real (2026-12-21)

**Reglas:** 12, 13, 17, 18, 22, 24. **Categoría 14 (sigue 45).**
**Pre-registros:** `PREREGISTRO_SWE_SCAFFOLD_V2_2026-12-21.md`,
`PREREGISTRO_SWE_LOCATE_HINT_2026-12-21.md`.
**Fuentes:** SWE-agent (arXiv:2405.15793: la interfaz agente-computadora
importa); Agentless (arXiv:2407.01489: localización → reparación → validación).

---

## 1. Qué se probó (una variable por vez, django como etapa 1)

| Andamiaje | Modelo | Iteraciones | Resultado | Fallo observado |
|---|---|---:|---|---|
| Base (prompt v1) | 0,5B | 8 | 0/5 en el piloto | prosa, sin ediciones |
| Base (prompt v1) | 3B | 8 | 0/5 en el piloto | `edit_not_found`, `repeat_identical` |
| Base (prompt v1) | 7B | 8 | 0/5 en el piloto | `finished_without_edit` |
| `--edit-hint` | 3B | 15 | 0 (django) | `edit_not_found` |
| `--locate-hint` | 7B | 10 | 0 (django) | repite `old_string` erróneo (76 % similitud) |
| `--agentless` (bloque completo) | 7B | 1+reintento | 0 (django) | bloque generado no compila (2×) |
| `--locate-hint --edit-hint` | 7B | 15 | 0 (django) | `loop_stopped` sin edición |
| `--agentless-mode diff` | 7B | 1+reintento | 0 (django) | produce diff, pero apunta a `query.py` y `git apply` falla |

## 2. Diagnóstico con evidencia

- El **7B sí localiza** el archivo con la pista determinista
  (`django/db/models/base.py`, líneas 663/846) y **sí intenta editar**.
- Falla al **reproducir el texto exacto** para `edit` (similitud 76 %; el tool
  le muestra el fragmento real y aun así repite el erróneo).
- El modo **Agentless** (pedir el bloque corregido completo) generó bloques que
  **no compilan**; no se aplicó nada.
- Con `--locate-hint` el modelo recibió números de línea, pero no usó
  `replace_lines` de forma fiable.
- **0,5B/3B/7B = 0/5**: el tamaño no es el cuello; la interfaz ayuda pero no
  basta. El cuello es la **producción de un parche localizado y correcto**.

## 3. Qué NO se afirma

- No se declara capacidad SWE (categoría 14 sigue **45**).
- No se sube nada por “haber probado”: los cinco andamiajes dieron 0 en la
  etapa 1; se publican los negativos.
- n=1 (django) en los diagnósticos; el piloto n=5 ya registrado sigue siendo
  PRELIMINAR.

## 4. Siguiente paso con más probabilidad

1. **Especialista de edición entrenado localmente** (Regla 30): usar los fallos
   reales de edición (`edit_not_found`, `old_string` desviado) como datos de
   recuperación y entrenar un adaptador que produzca `replace_lines`/parches
   correctos. Es el mismo mecanismo del servicio, aplicado a edición.
2. Duración/iteraciones mayores **solo** con un modelo mayor local (8–14B) y
   presupuesto de contexto/tiempo medido; en 8 GB el 14B se offloadea y el
   coste por instancia se dispara.
3. Si aparece ≥1 parche, repetir n≥30 y registrar (Regla 13).

---

Assisted-by: DeepSeek V4.1 Flash (refuseless) — agente; revisión humana operador (2026-12-20).
## 5. Diff unificado: más cerca, pero insuficiente

El modo `--agentless-mode diff` pidió un diff y lo aplicó con
`git apply --recount`. El 7B **sí generó un diff**, pero:
- primer intento: `error: unrecognized input` (formato inválido);
- segundo: `patch failed: django/db/models/query.py:100` (archivo/contexto
  equivocado; el bug está en `base.py`).

Resultado: 0 parches. El cuello se confirma: **el modelo no produce el parche
correcto en el archivo correcto**, aunque el andamiaje sea determinista.

## 6. Modo líneas (JSON): diagnóstico instrumentado

`--agentless-mode lines` pide `{start_line, end_line, new_content}` sobre una
ventana numerada. Con instrumentación (preview de la respuesta):

- Intento 1: el modelo devolvió **JSON anidado** (`new_content` contenía otro
  objeto JSON con otro rango) y, al aplicarlo, el archivo quedó con un bloque
  de documentación `.txt` → `invalid syntax (line 1)`.
- Intento 2: `INVALID_JSON` (el objeto quedó truncado por longitud).
- El localizador eligió un `.txt` de documentación (el issue menciona
  `QuerySet`), no `django/db/models/query.py`.

Resultado: **0 parches**. Dos causas concretas y accionables: (a) restringir
la localización a archivos de código y excluir docs; (b) parsear de forma
robusta el JSON anidado o exigir un formato más simple.

## Medición 2026-12-21 (cierre) — el piloto 0/5 medía un binario obsoleto

**Hallazgo:** `swebench/run_eval.py` monta `swebench/bin/lai` (hardcodeado). Ese
binario era del **2026-12-20 12:22** y no contenía los arreglos del 2026-12-21
(descripciones del catálogo, localizador sin docs). El piloto SWE n=5 se ejecutó
contra él, así que atribuía al modelo fallos ya corregidos.

Evidencia:

```
swebench/bin/lai            -> 12-20 12:22, sin "Stage files so they are included"
lai_rust/target/release/lai -> 12-21 23:42, con el fix
```

Al intentar medir con el binario nuevo aparecieron dos bloqueos encadenados:

1. **Permisos**: `swebench/bin/lai` pertenece a `root`; sobrescribirlo requiere
   `sudo`, prohibido (P0.5).
2. **glibc**: el binario del host requiere `GLIBC_2.39` y el contenedor de
   SWE-bench tiene una glibc anterior:
   `lai: /lib/x86_64-linux-gnu/libc.so.6: version 'GLIBC_2.39' not found`.

**Arreglo 1 (aplicado):** `run_eval.py` acepta `LAI_SWEBENCH_BIN` para medir un
build concreto sin tocar el binario de root.

**Arreglo 2 (en curso):** `swebench/build_lai_for_swebench.sh`, que compila
**dentro** del contenedor contra su glibc. Es el único camino válido para SWE.

**Consecuencia:** el 0/5 anterior **no es evidencia sobre el modelo** hasta
repetirlo con un binario compatible. La nota 14 sigue en 45 y no se mueve.

## Causa raíz del 0/5: las herramientas de escritura ignoraban `working_dir`

Con el binario correcto (glibc 2.35) y `bubblewrap` instalado en el contenedor,
el agente **sí** trabajaba (80 s, sin errores de sandbox, 3 `edit`), pero
`git status` seguía vacío.

Log del contenedor:

```
→ edit ({"path":"astropy/modeling/separable.py", ...})
  ✓ Done
...
⛔ La misma edición ya se aplicó y verificó; se detiene el bucle
LAI_GIT_STATUS_BEGIN
LAI_GIT_STATUS_END
```

`edit` reportaba éxito y el archivo **no cambiaba**. Causa: en
`ToolRegistry`, `read_file` recibía `ctx.working_dir`, pero **`write_file`,
`edit` y `replace_lines` lo ignoraban** (`|args, _ctx|`) y resolvían el `path`
relativo contra el **cwd del proceso**. Con path relativo (`pkg/a.py`) y cwd
distinto del workspace, la escritura no llegaba al proyecto.

### Arreglo

- `write_file_tool_in`, `edit_file_tool_in`, `replace_lines_tool_in`: resuelven
  el path con `resolve_tool_path(path, working_dir)`, igual que `read_file`.
- Los `register_tool` pasan `ctx.working_dir`.
- Tests: `working_dir_tests` (2) — escriben, editan y reemplazan líneas con
  path relativo y comprueban el contenido en el workspace; y conservan el
  comportamiento previo cuando no hay `working_dir`.

```
cargo test --lib working_dir_tests   -> 2 passed
cargo test                            -> 831 passed, 0 failed
```

**Consecuencia:** el 0/5 de los pilotos anteriores queda **invalidado como
medición del modelo**: el agente no podía escribir. La nota 14 sigue en 45
hasta repetir la campaña con este arreglo.
